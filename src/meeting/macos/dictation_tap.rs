//! Lightweight macOS system-audio tap for Labs › Include system audio.
//!
//! Reuses meetings' Core Audio process tap (`Scope::All`) and
//! ScreenCaptureKit fallback without touching meeting recording state or
//! spawning a second transcription model. When the lab is off, nothing here
//! runs, opens, or prompts.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::system_audio::{ProcessTapSource, Scope};
use super::{
    ScreenCaptureSource, SystemAudioAuthorization, screen_recording_permitted,
    system_audio_authorization,
};
use crate::meeting::capture::{LiveSource, PacketSink};
use crate::meeting::{AudioPacket, MeetingSource, SAMPLE_RATE};

/// Maximum buffered system audio per dictation clip (5 minutes at 16 kHz).
const MAX_SAMPLES: usize = SAMPLE_RATE as usize * 60 * 5;
/// Bounded packet queue between the tap callback/poll and the collector.
const QUEUE_CAPACITY: usize = 64;

/// A running system-audio tap owned by a single dictation capture.
pub(crate) struct DictationSystemAudio {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<Vec<f32>>>,
}

impl DictationSystemAudio {
    /// Starts capturing all macOS system audio (excluding Hex's own sounds)
    /// into a bounded 16 kHz mono buffer.
    ///
    /// Returns `None` if neither System Audio Recording nor Screen Recording
    /// permission is available, or if opening the tap fails; dictation then
    /// continues with microphone audio alone.
    pub(crate) fn start() -> Option<Self> {
        let auth = system_audio_authorization();
        let screen_permitted = screen_recording_permitted();
        let can_tap = matches!(
            auth,
            SystemAudioAuthorization::Granted | SystemAudioAuthorization::Unknown
        );
        if !can_tap && !screen_permitted {
            tracing::debug!(
                ?auth,
                screen_permitted,
                "dictation system audio skipped: permission not granted"
            );
            return None;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("dictation-system-audio".into())
            .spawn(move || collect(stop_worker, can_tap, screen_permitted))
            .ok()?;

        Some(Self {
            stop,
            worker: Some(worker),
        })
    }

    /// Stops the tap and returns the captured 16 kHz mono samples.
    pub(crate) fn stop_and_take(mut self) -> Vec<f32> {
        self.stop.store(true, Ordering::Release);
        self.worker
            .take()
            .and_then(|worker| worker.join().ok())
            .unwrap_or_default()
    }
}

impl Drop for DictationSystemAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // If not stopped via `stop_and_take`, still signal stop immediately;
        // do not block shutdown or drop path indefinitely.
        if let Some(worker) = self.worker.take() {
            let _ = thread::Builder::new()
                .name("dictation-system-audio-drop".into())
                .spawn(move || {
                    let _ = worker.join();
                });
        }
    }
}

fn collect(stop: Arc<AtomicBool>, can_tap: bool, screen_permitted: bool) -> Vec<f32> {
    let (sender, receiver) = mpsc::sync_channel::<AudioPacket>(QUEUE_CAPACITY);
    let sink = PacketSink {
        source: MeetingSource::System,
        sender,
        drops: Arc::new(AtomicU64::new(0)),
        delivered: Arc::new(AtomicU64::new(0)),
        clock: Instant::now(),
        system_silence: None,
    };
    let tap_failures = Arc::new(AtomicU32::new(0));

    let mut source: Box<dyn LiveSource> = if can_tap {
        match ProcessTapSource::start(Scope::All, tap_failures) {
            Ok(source) => Box::new(source),
            Err(error) if screen_permitted => {
                tracing::warn!(%error, "dictation system audio tap failed; using ScreenCaptureKit");
                match ScreenCaptureSource::start(&sink) {
                    Ok(source) => Box::new(source),
                    Err(error) => {
                        tracing::warn!(%error, "dictation ScreenCaptureKit fallback failed");
                        return Vec::new();
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, "dictation system audio tap failed");
                return Vec::new();
            }
        }
    } else {
        match ScreenCaptureSource::start(&sink) {
            Ok(source) => Box::new(source),
            Err(error) => {
                tracing::warn!(%error, "dictation ScreenCaptureKit capture failed");
                return Vec::new();
            }
        }
    };

    let mut samples = Vec::new();
    while !stop.load(Ordering::Acquire) {
        if let Err(error) = source.poll(&sink) {
            tracing::warn!(%error, "dictation system audio poll ended early");
            break;
        }
        drain_packets(&receiver, &mut samples);
        thread::sleep(Duration::from_millis(10));
    }
    drop(source);
    drain_packets(&receiver, &mut samples);
    samples
}

fn drain_packets(receiver: &mpsc::Receiver<AudioPacket>, out: &mut Vec<f32>) {
    while let Ok(packet) = receiver.try_recv() {
        if packet.sample_rate != SAMPLE_RATE || packet.samples.is_empty() {
            continue;
        }
        let remaining = MAX_SAMPLES.saturating_sub(out.len());
        if remaining == 0 {
            continue;
        }
        let take = packet.samples.len().min(remaining);
        out.extend_from_slice(&packet.samples[..take]);
    }
}
