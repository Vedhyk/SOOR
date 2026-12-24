//! One interactive CLI draft per physical Khmer capture. Only the listener
//! owns the controls. A finished job can consume its own reply exactly once.
use crate::{audio::CaptureInstant, transcription::Heard};
mod mic_server;

/// History label for text produced by the signed-in SOOR helper.
pub(crate) const SOOR_HELPER_LABEL: &str = "SOOR helper";

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Read, Write},
    process::Stdio,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::{Duration, Instant},
};

// A cold CLI may spend a few seconds finalizing a long recording and
// initializing its external editor; cap at 15 s so a stalled CLI never blocks
// the dictation worker for half a minute.
const HANDOFF: Duration = Duration::from_millis(15_000);
// Brief provisional window so a quick double-tap doesn't tear down the warm
// CLI on the first tap release, while starting much faster than 300 ms hold.
const PROVISIONAL_HOLD: Duration = Duration::from_millis(80);
static STATUS: AtomicU8 = AtomicU8::new(0);
static OWNING: AtomicBool = AtomicBool::new(false);
static CONNECTING: AtomicBool = AtomicBool::new(false);
static ACTIVE_MIC: Mutex<Option<Arc<mic_server::MicServer>>> = Mutex::new(None);

// Default to the native macOS microphone path (matching standalone `agy` CLI).
// Opt in to the loopback `ANTIGRAVITY_MIC` pre-roll server with `SOOR_AGY_PRE_ROLL=1`.
fn pre_roll_enabled() -> bool {
    std::env::var_os("SOOR_AGY_PRE_ROLL").is_some_and(|v| v == "1")
        && std::env::var_os("ANTIGRAVITY_MIC").is_none()
}

fn set_active_mic(mic: Option<Arc<mic_server::MicServer>>) {
    if let Ok(mut guard) = ACTIVE_MIC.lock() {
        *guard = mic;
    }
}

/// Feeds 16 kHz mono `f32` capture samples (including pre-roll) to the active
/// loopback `ANTIGRAVITY_MIC` server when `SOOR_AGY_PRE_ROLL=1` and Antigravity
/// owns the capture. Strictly non-blocking so the audio owner never stalls.
pub(crate) fn push_pcm(samples: &[f32]) {
    if !OWNING.load(Ordering::Relaxed) || samples.is_empty() {
        return;
    }
    if let Ok(guard) = ACTIVE_MIC.try_lock()
        && let Some(mic) = guard.as_ref()
    {
        mic.push_f32(samples);
    }
}
#[allow(dead_code)]
pub fn recording() -> bool {
    STATUS.load(Ordering::Relaxed) == 2
}
/// True as soon as SOOR helper starts connecting or is actively recording,
/// so the HUD displays the cloud indicator immediately on lock instead of
/// waiting 1-3 s for the remote voice socket.
pub fn show_cloud() -> bool {
    STATUS.load(Ordering::Relaxed) == 2 || CONNECTING.load(Ordering::Relaxed)
}
/// True across threads while SOOR Signature (Antigravity) owns the active
/// Khmer dictation capture, so the audio worker skips redundant local Whisper
/// prewarm and background pause-chunk inference that would be discarded.
pub fn owns_capture() -> bool {
    OWNING.load(Ordering::Relaxed)
}
/// True while SOOR Signature (Antigravity) owns the start chime for the
/// current press (armed with a ready session, connecting, or recording), so
/// `recognition` does not play a premature or duplicate chime before the
/// remote microphone is actually open.
pub fn owns_start_tone() -> bool {
    WIDGET.with_borrow(|c| {
        let Some(s) = c.session.as_ref() else {
            return false;
        };
        s.active || (c.armed.is_some() && s.ready)
    })
}
static SETUP: AtomicU8 = AtomicU8::new(0);
static LOGIN_PROBE: std::sync::Once = std::sync::Once::new();
pub fn setup_action() -> Option<&'static str> {
    (SETUP.load(Ordering::Relaxed) == 1).then_some("Sign in")
}

fn probe_login_status() {
    LOGIN_PROBE.call_once(|| {
        let Some(cli) = agy_cli() else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("agy-login-probe".into())
            .spawn(move || {
                let signed_in = crate::desktop::background_process::command(cli)
                    .args(["login", "--status"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                if !signed_in {
                    let _ = SETUP.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
                }
            });
    });
}

pub(crate) fn agy_cli() -> Option<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/bin"));
    }
    dirs.extend([
        std::path::PathBuf::from("/opt/homebrew/bin"),
        std::path::PathBuf::from("/usr/local/bin"),
        std::path::PathBuf::from("/usr/bin"),
        std::path::PathBuf::from("/bin"),
    ]);
    dirs.into_iter()
        .map(|d| d.join("agy"))
        .find(|p| p.is_file())
}

pub fn sign_in() -> bool {
    let Some(cli) = agy_cli() else {
        return false;
    };
    let ok = crate::desktop::background_process::command(cli)
        .arg("login")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok();
    if ok {
        SETUP.store(0, Ordering::Relaxed);
        WIDGET.with_borrow_mut(|c| {
            c.session = None;
            c.retry = Some(Instant::now() + Duration::from_secs(2));
        });
    }
    ok
}

pub fn sign_out() -> bool {
    let Some(cli) = agy_cli() else {
        return false;
    };
    let ok = crate::desktop::background_process::command(cli)
        .arg("logout")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        SETUP.store(1, Ordering::Relaxed);
        STATUS.store(0, Ordering::Relaxed);
        OWNING.store(false, Ordering::Relaxed);
        CONNECTING.store(false, Ordering::Relaxed);
        set_active_mic(None);
        WIDGET.with_borrow_mut(|c| {
            c.session = None;
            c.retry = Some(Instant::now() + Duration::from_secs(2));
        });
    }
    ok
}

pub fn enabled() -> bool {
    crate::labs::feature_on(crate::labs::Feature::AntigravityDictation)
}

thread_local! {
    static WIDGET: RefCell<Controller> = RefCell::default();
}

#[derive(Default)]
struct Controller {
    session: Option<Session>,
    retry: Option<Instant>,
    armed: Option<CaptureInstant>,
}

struct Session {
    commands: SyncSender<&'static str>,
    events: Receiver<String>,
    ready: bool,
    active: bool,
    press: CaptureInstant,
    connected: Option<Duration>,
    publisher: Option<crate::dictation::live_text::Publisher>,
    mic: Option<Arc<mic_server::MicServer>>,
}

impl Session {
    fn launch() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        let helper = exe
            .parent()?
            .parent()?
            .join("Helpers/SOOR Draft.app/Contents/MacOS/SoorDraft");
        let mic = if pre_roll_enabled() {
            match mic_server::MicServer::start() {
                Ok(server) => {
                    tracing::info!(
                        addr = %server.addr(),
                        "SOOR helper pre-roll mic server started"
                    );
                    Some(Arc::new(server))
                }
                Err(err) => {
                    tracing::warn!(%err, "failed to start antigravity pre-roll mic server");
                    None
                }
            }
        } else {
            None
        };
        Self::spawn(helper, "--widget", mic)
    }

    fn spawn(
        helper: std::path::PathBuf,
        mode: &'static str,
        mic: Option<Arc<mic_server::MicServer>>,
    ) -> Option<Self> {
        let mic_addr = mic.as_ref().map(|server| server.addr());
        let (commands, input) = mpsc::sync_channel::<&'static str>(2);
        let (output, events) = mpsc::sync_channel(32);
        std::thread::Builder::new()
            .name("soor-draft".into())
            .spawn(move || {
                let mut command = crate::desktop::background_process::command(helper);
                command
                    .arg(mode)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
                if let Some(addr) = mic_addr {
                    command.env("ANTIGRAVITY_MIC", addr);
                }
                let Ok(mut child) = command.spawn() else {
                    return;
                };
                let stdout = child.stdout.take().unwrap();
                let mut stdin = child.stdin.take();
                let reader = std::thread::Builder::new()
                    .name("draft-reply".into())
                    .spawn(move || {
                        for line in BufReader::new(stdout.take(1_000_000)).lines() {
                            let Ok(line) = line else { break };
                            let is_live = line.starts_with("live:");
                            match output.try_send(line) {
                                Ok(()) => {}
                                Err(mpsc::TrySendError::Full(_)) if is_live => continue,
                                Err(_) => break,
                            }
                        }
                    });
                if reader.is_err() {
                    drop(stdin.take());
                }
                let mut closing = None;
                loop {
                    if !matches!(child.try_wait(), Ok(None)) {
                        break;
                    }
                    if let Some(pipe) = &mut stdin {
                        match input.recv_timeout(Duration::from_millis(20)) {
                            Ok(command) if writeln!(pipe, "{command}").is_ok() => continue,
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            _ => drop(stdin.take()),
                        }
                    }
                    if closing.get_or_insert_with(Instant::now).elapsed()
                        > Duration::from_millis(500)
                    {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            })
            .ok()?;
        Some(Self {
            commands,
            events,
            ready: false,
            active: false,
            press: CaptureInstant::ZERO,
            connected: None,
            publisher: None,
            mic,
        })
    }
}

pub fn arm(primary: bool, at: CaptureInstant) {
    WIDGET.with_borrow_mut(|c| {
        if c.session.as_ref().is_some_and(|s| s.active) {
            c.session = None;
            CONNECTING.store(false, Ordering::Relaxed);
            set_active_mic(None);
        }
        c.armed = (primary
            && enabled()
            && crate::app_settings::transcription_selection().1.language == "km")
            .then_some(at);
        let owning = c.armed.is_some() && c.session.as_ref().is_some_and(|s| s.ready);
        if owning && let Some(mic) = c.session.as_ref().and_then(|s| s.mic.as_ref()) {
            mic.clear_buffer();
            set_active_mic(Some(Arc::clone(mic)));
        } else {
            set_active_mic(None);
        }
        OWNING.store(owning, Ordering::Relaxed);
    });
}

pub fn tick(recording: bool, locked: bool) {
    WIDGET.with_borrow_mut(|c| {
        if !enabled() {
            *c = Controller::default();
            SETUP.store(0, Ordering::Relaxed);
            STATUS.store(0, Ordering::Relaxed);
            OWNING.store(false, Ordering::Relaxed);
            CONNECTING.store(false, Ordering::Relaxed);
            set_active_mic(None);
            return;
        }
        probe_login_status();
        if !recording {
            c.armed = None;
            CONNECTING.store(false, Ordering::Relaxed);
            if c.session.as_ref().is_some_and(|s| s.active) {
                c.session = None;
                set_active_mic(None);
            }
        }
        if let Some(s) = &mut c.session {
            loop {
                match s.events.try_recv() {
                    Ok(line) if line == "ready" && !s.ready => {
                        tracing::info!("SOOR helper draft widget ready");
                        SETUP.store(0, Ordering::Relaxed);
                        s.ready = true;
                    }
                    Ok(line) if !s.ready && line == "signin" => {
                        tracing::warn!(status = %line, "SOOR helper draft widget requires sign-in");
                        SETUP.store(1, Ordering::Relaxed);
                        c.session = None;
                        CONNECTING.store(false, Ordering::Relaxed);
                        c.retry = Some(Instant::now() + Duration::from_secs(10));
                        break;
                    }
                    Ok(line) if line == "recording" && s.active => {
                        let connect_ms = CaptureInstant::now().duration_since(s.press).as_millis();
                        tracing::info!(connect_ms, "SOOR helper draft widget recording");
                        s.connected = Some(CaptureInstant::now().duration_since(s.press));
                        if crate::labs::live_text() {
                            s.publisher = Some(crate::dictation::live_text::Publisher::new());
                        }
                        STATUS.store(2, Ordering::Relaxed);
                        CONNECTING.store(false, Ordering::Relaxed);
                        crate::feedback::play(crate::feedback::Tone::DictationStart);
                    }
                    Ok(line) if s.active && line.starts_with("live:") => {
                        if let Some(publisher) = &s.publisher
                            && let Ok(text) = serde_json::from_str::<String>(&line["live:".len()..])
                        {
                            publisher.show(&crate::transcription::engine::Partial {
                                stable: String::new(),
                                tentative: normalize_khmer_transcript(&text),
                            });
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    other => {
                        tracing::warn!(
                            ?other,
                            ready = s.ready,
                            active = s.active,
                            "SOOR helper draft widget session ended"
                        );
                        c.session = None;
                        CONNECTING.store(false, Ordering::Relaxed);
                        c.retry = Some(Instant::now() + Duration::from_secs(10));
                        break;
                    }
                }
            }
        }
        // A provisional first tap must leave the warm CLI available to the
        // second tap. Locked recordings start immediately on their release.
        if let Some(press) = c.armed
            && (locked || CaptureInstant::now() >= press + PROVISIONAL_HOLD)
            && c.armed.take().is_some()
            && let Some(s) = &mut c.session
            && s.ready
        {
            s.press = press;
            s.active = s.commands.try_send("start").is_ok();
            CONNECTING.store(s.active, Ordering::Relaxed);
            if s.active {
                set_active_mic(s.mic.clone());
            } else {
                set_active_mic(None);
            }
        }
        if !c.session.as_ref().is_some_and(|s| s.active) {
            STATUS.store(
                u8::from(c.session.as_ref().is_some_and(|s| s.ready)),
                Ordering::Relaxed,
            );
        }
        let owning = c
            .session
            .as_ref()
            .is_some_and(|s| s.active || (c.armed.is_some() && s.ready));
        if !owning {
            set_active_mic(None);
        }
        OWNING.store(owning, Ordering::Relaxed);
        if c.session.is_none() && c.retry.is_none_or(|t| Instant::now() >= t) {
            c.session = Session::launch();
            c.retry = c
                .session
                .is_none()
                .then(|| Instant::now() + Duration::from_secs(10));
        }
    });
}

pub struct Draft(Session, Instant);
pub fn finish() -> Option<Draft> {
    WIDGET.with_borrow_mut(|c| {
        c.armed = None;
        OWNING.store(false, Ordering::Relaxed);
        CONNECTING.store(false, Ordering::Relaxed);
        set_active_mic(None);
        let Some(session) = c.session.as_ref() else {
            tracing::warn!("SOOR helper finish skipped: no active widget session");
            return None;
        };
        if !session.active {
            tracing::warn!(
                ready = session.ready,
                "SOOR helper finish skipped: widget session not active"
            );
            return None;
        }
        let session = c.session.take()?;
        STATUS.store(0, Ordering::Relaxed);
        if !enabled() {
            return None;
        }
        // Push 250 ms of trailing silence so the remote VAD flushes the final
        // words (e.g. a trailing English phrase) before `F5` stops capture.
        if let Some(mic) = &session.mic {
            mic.push_f32(&[0.0; 4_000]);
        }
        if session.commands.try_send("stop").is_err() {
            tracing::warn!("SOOR helper finish failed: could not send stop to widget");
            return None;
        }
        // A release during connection cannot have a complete remote clip.
        if session.connected.is_none() {
            tracing::warn!("SOOR helper finish skipped: widget did not finish connecting");
            return None;
        }
        // Eagerly pre-warm the next widget session so back-to-back fast
        // dictations do not wait on a cold launch.
        if c.session.is_none() {
            c.session = Session::launch();
        }
        Some(Draft(session, Instant::now() + HANDOFF))
    })
}
impl Draft {
    pub fn for_clip(self, audio: &[f32], _pre_roll: usize) -> Option<Heard> {
        self.0.connected?;
        if let Some(mic) = &self.0.mic {
            let (pre_roll_bytes, live_bytes, dropped_bytes, lock_misses) = mic.stats();
            tracing::info!(
                clip_ms = audio.len() / 16,
                pre_roll_ms = pre_roll_bytes / 32,
                live_ms = live_bytes / 32,
                dropped_bytes,
                lock_misses,
                "SOOR helper mic telemetry"
            );
        }
        self.heard()
    }

    fn heard(self) -> Option<Heard> {
        let mut last_live: Option<String> = None;
        loop {
            let line = match self
                .0
                .events
                .recv_timeout(self.1.saturating_duration_since(Instant::now()))
            {
                Ok(line) => line,
                Err(err) => {
                    if let Some(live) = last_live.filter(|t| is_valid_draft(t)) {
                        let text = normalize_khmer_transcript(&live);
                        tracing::info!(
                            chars = text.chars().count(),
                            "SOOR helper draft recovered from latest live text"
                        );
                        return Some(
                            Heard::new(text, Some("km".into()))
                                .with_source_label(SOOR_HELPER_LABEL),
                        );
                    }
                    tracing::warn!(?err, "SOOR helper draft handoff timed out or closed");
                    return None;
                }
            };
            if line == "recording" {
                continue;
            }
            if let Some(payload) = line.strip_prefix("live:") {
                if let Ok(live) = serde_json::from_str::<String>(payload)
                    && is_valid_draft(&live)
                {
                    last_live = Some(live);
                }
                continue;
            }
            let Ok(text) = serde_json::from_str::<String>(&line) else {
                tracing::warn!("SOOR helper draft returned invalid JSON");
                return last_live.filter(|t| is_valid_draft(t)).map(|live| {
                    Heard::new(normalize_khmer_transcript(&live), Some("km".into()))
                        .with_source_label(SOOR_HELPER_LABEL)
                });
            };
            if !is_valid_draft(&text) {
                if let Some(live) = last_live.filter(|t| is_valid_draft(t)) {
                    let recovered = normalize_khmer_transcript(&live);
                    tracing::info!(
                        chars = recovered.chars().count(),
                        "SOOR helper draft recovered from live text after empty final reply"
                    );
                    return Some(
                        Heard::new(recovered, Some("km".into()))
                            .with_source_label(SOOR_HELPER_LABEL),
                    );
                }
                tracing::warn!(
                    chars = text.chars().count(),
                    "SOOR helper draft discarded empty or invalid text"
                );
                return None;
            }
            let mut cleaned_final = normalize_khmer_transcript(&text);
            if let Some(live) = last_live.filter(|t| is_valid_draft(t)) {
                let mut cleaned_live = normalize_khmer_transcript(&live);
                if is_truncated_final(&cleaned_final, &cleaned_live) {
                    crate::dictation::vocabulary::correct_sound_alikes_text(
                        &mut cleaned_live,
                        "km",
                    );
                    tracing::info!(
                        final_chars = cleaned_final.chars().count(),
                        live_chars = cleaned_live.chars().count(),
                        "SOOR helper draft kept longer live text over truncated final reply"
                    );
                    return Some(
                        Heard::new(cleaned_live, Some("km".into()))
                            .with_source_label(SOOR_HELPER_LABEL),
                    );
                }
            }
            crate::dictation::vocabulary::correct_sound_alikes_text(&mut cleaned_final, "km");
            tracing::info!(
                chars = cleaned_final.chars().count(),
                "SOOR helper draft accepted"
            );
            return Some(
                Heard::new(cleaned_final, Some("km".into())).with_source_label(SOOR_HELPER_LABEL),
            );
        }
    }
}

fn is_valid_draft(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric) && !text.contains(['\0', char::REPLACEMENT_CHARACTER])
}

/// Detects when a fast stop causes the final reply to drop the tail of a
/// longer live transcript that started with the exact same normalized prefix.
fn is_truncated_final(final_text: &str, live_text: &str) -> bool {
    let final_chars = final_text.chars().count();
    let live_chars = live_text.chars().count();
    live_chars >= 12
        && live_chars.saturating_sub(final_chars) >= 6
        && live_text.starts_with(final_text)
}
use crate::smart_cleanup::khmer::thai_bleed::{self, is_khmer};

/// Repairs Thai bleed, Khmer Unicode and spacing without touching English
/// spellings or collapsing Khmer phrase spaces. This structural pass is safe
/// to run on tentative live text.
pub(crate) fn normalize_khmer_transcript(text: &str) -> String {
    if !text.chars().any(is_khmer) {
        return text.to_string();
    }
    let bleed = thai_bleed::repair(text);
    if bleed.repaired_runs > 0 || bleed.residual_thai_chars > 0 {
        tracing::info!(
            repaired_runs = bleed.repaired_runs,
            cognate_chars_mapped = bleed.cognate_chars_mapped,
            residual_thai_chars = bleed.residual_thai_chars,
            "SOOR helper Thai-bleed repair"
        );
    }
    crate::khmer_spacing::normalize(bleed.text)
        .trim()
        .to_string()
}

/// Structural cleanup plus conservative restoration of English loanwords the
/// helper wrote as Khmer phonetic spellings.
pub(crate) fn clean_khmer_transcript(text: &str) -> String {
    if !text.chars().any(is_khmer) {
        return text.to_string();
    }
    let structural = normalize_khmer_transcript(text);
    let entries = crate::dictation::vocabulary::enabled_entries();
    let restored = crate::smart_cleanup::khmer::restore_english(&structural, &entries);
    if crate::labs::feature_on(crate::labs::Feature::KhmerPhraseSpacing) {
        crate::smart_cleanup::khmer::phrase_spacing::apply(&restored)
    } else {
        restored
    }
}

// The CLI opens a separate microphone. A valid draft can still be missing
// the opening. Check on the inference worker, never on the capture thread.
// Supply 240 ms of context so a word crossing the connection isn't too short
// for the detector. Never splice transcripts across a Khmer cluster.
#[cfg(test)]
fn early_speech(audio: &[f32], opening: usize) -> bool {
    use crate::transcription::speech_detector::{SpeechDetection, detect_speech};
    if opening >= audio.len() {
        return true;
    }
    let end = opening.saturating_add(3840).min(audio.len());
    match detect_speech(&audio[..end]) {
        SpeechDetection::Speech(range) => range.start < opening,
        SpeechDetection::Silent => false,
        SpeechDetection::Unavailable => {
            // Without VAD require sustained energy, ignoring isolated clicks.
            audio[..opening]
                .as_chunks::<320>()
                .0
                .iter()
                .map(|frame| {
                    let mean = frame.iter().sum::<f32>() / 320.;
                    frame.iter().map(|v| (v - mean).powi(2)).sum::<f32>() > 320. * 0.00001
                })
                .scan(0, |run, loud| {
                    *run = if loud { *run + 1 } else { 0 };
                    Some(*run)
                })
                .any(|run| run >= 3)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_words_crossing_the_connection_and_respects_silence() {
        use crate::transcription::speech_detector::override_bounds_for_test;
        let audio = vec![0.; 16000];
        assert!(early_speech(&audio, audio.len()));
        for (start, early) in [(0, true), (7900, true), (9000, false)] {
            let _guard = override_bounds_for_test(Some(start..11000));
            assert_eq!(early_speech(&audio, 8000), early);
        }
        assert!(!early_speech(&audio, 8000));
        let mut audio = audio;
        audio[100] = 1.;
        assert!(!early_speech(&audio, 8000));
        for pair in audio[2000..5000].chunks_mut(2) {
            pair[0] = 0.03;
        }
        assert!(early_speech(&audio, 8000));
    }

    #[test]
    fn antigravity_bundled_widget_returns_one_unsubmitted_draft() {
        let helper = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/app/SOOR Draft.app/Contents/MacOS/SoorDraft");
        // The companion is built only by the local Mac packaging script.
        if !helper.is_file() {
            return;
        }
        let session = Session::spawn(helper, "--check-widget", None).unwrap();
        let wait = Duration::from_secs(6);
        assert_eq!(session.events.recv_timeout(wait).unwrap(), "ready");
        session.commands.send("start").unwrap();
        assert_eq!(session.events.recv_timeout(wait).unwrap(), "recording");
        session.commands.send("stop").unwrap();
        let result = Draft(session, Instant::now() + HANDOFF).heard().unwrap();
        assert_eq!(result.text, "ខ្មែរ SOOR ស្ត្រី");
        assert_eq!(result.language.as_deref(), Some("km"));
        assert_eq!(result.source_label.as_deref(), Some(SOOR_HELPER_LABEL));
    }

    #[test]
    fn clean_restores_english_loanwords_but_live_normalize_keeps_spelling() {
        let text = "បងថាម៉ៃក្រូហ្វូននិងអាសេស៊ីប៊ីលីធីមានរួចរាល់ហើយ";
        assert_eq!(
            normalize_khmer_transcript(text),
            "បងថាម៉ៃក្រូហ្វូននិងអាសេស៊ីប៊ីលីធីមានរួចរាល់ហើយ"
        );
        assert_eq!(
            clean_khmer_transcript(text),
            "បងថា microphone និង accessibility មានរួចរាល់ហើយ"
        );
        let pure = "សួស្ដីខ្ញុំចង់ទៅផ្សារ។";
        assert_eq!(clean_khmer_transcript(pure), pure);
    }

    #[test]
    fn cleans_thai_bleed_and_preserves_khmer_phrase_spaces() {
        assert_eq!(
            clean_khmer_transcript("ចូលរួមជម្រុញថែរក្សា បរិស្ថាន រមណីយដ្ឋាន ឱ្យស្រស់បំព្រងជានិច្ច។"),
            "ចូលរួមជម្រុញថែរក្សា បរិស្ថាន រមណីយដ្ឋាន ឱ្យស្រស់បំព្រងជានិច្ច។"
        );
        // Repeated spaces collapse to a single space without deleting Khmer phrase breaks.
        assert_eq!(
            normalize_khmer_transcript("ចូលរួមជម្រុញថែរក្សា   បរិស្ថាន  រមណីយដ្ឋាន ។"),
            "ចូលរួមជម្រុញថែរក្សា បរិស្ថាន រមណីយដ្ឋាន។"
        );
        assert_eq!(
            clean_khmer_transcript("daily routine ของយើង ទៅហើយ"),
            "daily routine របស់យើង ទៅហើយ"
        );
        assert_eq!(
            clean_khmer_transcript("បរិยากาศការងារ สำหรับថ្ងៃស្អែក"),
            "បរិយាកាសការងារ សម្រាប់ថ្ងៃស្អែក"
        );
        // Compound Thai runs without spaces are repaired greedily while preserving spaces.
        assert_eq!(
            clean_khmer_transcript("ខ្ញុំ ไม่ได้ ទៅ แล้วก็ ធ្វើការ"),
            "ខ្ញុំ មិនបាន ទៅ ហើយក៏ ធ្វើការ"
        );
        // Spaces around English words, Khmer phrases, and after Khmer punctuation stay intact.
        assert_eq!(
            clean_khmer_transcript("សូម ផ្ញើ invoice ឱ្យ client ផង។ អរគុណ ច្រើន"),
            "សូម ផ្ញើ invoice ឱ្យ client ផង។ អរគុណ ច្រើន"
        );
        // Thai maiyamok (`ๆ`) is converted to Khmer lek too (`ៗ`).
        assert_eq!(clean_khmer_transcript("ល្អ ណាស់ๆ ថ្ងៃ នេះ"), "ល្អ ណាស់ៗ ថ្ងៃ នេះ");
        assert_eq!(
            clean_khmer_transcript("pure thai ของสำหรับแล้ว"),
            "pure thai ของสำหรับแล้ว"
        );
        assert_eq!(
            clean_khmer_transcript("hello world without thai"),
            "hello world without thai"
        );
    }

    #[test]
    fn antigravity_recovers_latest_live_text_when_final_handoff_closes() {
        let (commands, _) = mpsc::sync_channel(2);
        let (tx, events) = mpsc::sync_channel(4);
        tx.send("recording".into()).unwrap();
        tx.send("live:\"សួស្ដី ថ្ងៃ នេះ ไม่ได้ ទៅ\"".into()).unwrap();
        drop(tx);
        let draft = Draft(
            Session {
                commands,
                events,
                ready: true,
                active: true,
                press: CaptureInstant::ZERO,
                connected: Some(Duration::ZERO),
                publisher: None,
                mic: None,
            },
            Instant::now() + Duration::from_millis(50),
        );
        let heard = draft.heard().unwrap();
        assert_eq!(heard.text, "សួស្ដី ថ្ងៃ នេះ មិនបាន ទៅ");
        assert_eq!(heard.language.as_deref(), Some("km"));
    }

    #[test]
    fn antigravity_keeps_longer_live_text_when_final_reply_is_truncated() {
        let (commands, _) = mpsc::sync_channel(2);
        let (tx, events) = mpsc::sync_channel(4);
        tx.send("recording".into()).unwrap();
        tx.send("live:\"សួស្ដីបង ថ្ងៃនេះយើងមាន meeting ម៉ោង ២\"".into())
            .unwrap();
        tx.send("\"សួស្ដីបង\"".into()).unwrap();
        let draft = Draft(
            Session {
                commands,
                events,
                ready: true,
                active: true,
                press: CaptureInstant::ZERO,
                connected: Some(Duration::ZERO),
                publisher: None,
                mic: None,
            },
            Instant::now() + Duration::from_millis(50),
        );
        let heard = draft.heard().unwrap();
        assert_eq!(heard.text, "សួស្ដីបង ថ្ងៃនេះយើងមាន meeting ម៉ោង ២");
    }

    #[test]
    fn is_truncated_final_catches_moderate_tail_loss_but_respects_rewrites() {
        // Drops a 35% tail with identical prefix -> recover live text.
        assert!(is_truncated_final(
            "សួស្ដីបងថ្ងៃនេះយើងមាន",
            "សួស្ដីបងថ្ងៃនេះយើងមាន meeting ម៉ោង ២"
        ));
        // Final differs in prefix (intentional revision) -> keep final.
        assert!(!is_truncated_final(
            "សួស្ដីអូនថ្ងៃនេះយើង",
            "សួស្ដីបងថ្ងៃនេះយើងមាន meeting ម៉ោង ២"
        ));
        // Only a tiny difference (< 6 chars) -> keep final.
        assert!(!is_truncated_final("សួស្ដីបងថ្ងៃនេះយើងមាន", "សួស្ដីបងថ្ងៃនេះយើងមានដែរ"));
    }

    #[test]
    fn antigravity_falls_back_on_empty_invalid_or_late_reply() {
        for value in [
            None,
            Some(""),
            Some("bad"),
            Some("\" \""),
            Some("\"...\""),
            Some("\"ខ្មែរ�\""),
            Some("\"\\u200b\""),
            Some("\"ខ្មែរ SOOR\""),
        ] {
            let (commands, _) = mpsc::sync_channel(2);
            let (tx, events) = mpsc::sync_channel(3);
            tx.send("recording".into()).unwrap();
            if let Some(s) = value {
                tx.send(s.to_string()).unwrap();
            }
            let draft = Draft(
                Session {
                    commands,
                    events,
                    ready: true,
                    active: true,
                    press: CaptureInstant::ZERO,
                    connected: Some(Duration::ZERO),
                    publisher: None,
                    mic: None,
                },
                Instant::now() + Duration::from_millis(5),
            );
            assert_eq!(
                draft.heard().map(|h| h.text),
                value
                    .filter(|s| s.contains("SOOR"))
                    .map(|_| "ខ្មែរ SOOR".to_string())
            );
            assert!(tx.send("\"old\"".to_string()).is_err());
        }
    }
}
