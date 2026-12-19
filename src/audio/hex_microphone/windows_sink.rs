//! SOOR Microphone virtual output backend for Windows.
//!
//! Routes the shared [`render`] pipeline (`Capture Ring -> NeuralClearVoiceChain -> HexMicEngine`)
//! into an installed virtual audio cable output device (e.g. VB-CABLE, Steam
//! Streaming Microphone, Voicemeeter, or a custom SOOR virtual cable) using
//! `cpal` (WASAPI). Call apps such as Discord, Zoom, or OBS then select the
//! matching virtual microphone endpoint as their input.

#[cfg(target_os = "windows")]
use super::*;
#[cfg(target_os = "windows")]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
#[cfg(target_os = "windows")]
use cpal::{SampleFormat, Stream, StreamConfig};

/// Preferred Windows virtual output device name fragments, in priority order.
const VIRTUAL_SINK_PATTERNS: &[&str] = &[
    "soor microphone",
    "cable input",
    "steam streaming microphone",
    "voicemeeter input",
];

/// Returns true when `name` matches a supported Windows virtual audio cable
/// playback endpoint (e.g. VB-CABLE's `CABLE Input`).
#[allow(dead_code)]
pub(crate) fn is_windows_virtual_sink_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    VIRTUAL_SINK_PATTERNS
        .iter()
        .any(|pattern| lower.contains(pattern))
}

/// Priority rank for matching Windows virtual audio cable endpoints (lower is better).
#[allow(dead_code)]
pub(crate) fn virtual_sink_priority(name: &str) -> Option<usize> {
    let lower = name.trim().to_ascii_lowercase();
    VIRTUAL_SINK_PATTERNS
        .iter()
        .position(|pattern| lower.contains(pattern))
}

/// Running Windows virtual microphone output stream. Dropping it stops playback.
#[cfg(target_os = "windows")]
#[allow(dead_code)]
pub struct WindowsVirtualSink {
    stream: Stream,
    device_name: String,
}

#[cfg(target_os = "windows")]
#[allow(dead_code)]
impl WindowsVirtualSink {
    /// Returns the selected virtual cable output device name.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }
}

#[cfg(target_os = "windows")]
impl Drop for WindowsVirtualSink {
    fn drop(&mut self) {
        SINK_STREAMING.store(false, Ordering::Release);
    }
}

/// Finds the best available Windows virtual cable playback endpoint and starts
/// streaming the filtered `SOOR Microphone` audio into it.
#[cfg(target_os = "windows")]
#[allow(dead_code)]
pub fn start_virtual_sink() -> Result<WindowsVirtualSink, String> {
    let host = cpal::default_host();
    let devices = host
        .output_devices()
        .map_err(|err| format!("failed to enumerate output devices: {err}"))?;

    let mut best: Option<(usize, String, cpal::Device)> = None;
    for device in devices {
        let Ok(description) = device.description() else {
            continue;
        };
        let name = description.name().to_owned();
        let Some(priority) = virtual_sink_priority(&name) else {
            continue;
        };
        if best.as_ref().is_none_or(|(p, _, _)| priority < *p) {
            best = Some((priority, name, device));
        }
    }

    let (_, device_name, device) = best.ok_or_else(|| {
        "no virtual audio cable output found (install VB-CABLE or Steam Streaming Microphone)"
            .to_string()
    })?;

    let supported = device
        .default_output_config()
        .map_err(|err| format!("could not query output format for {device_name}: {err}"))?;
    let channels = (supported.channels() as usize).max(1);
    let sample_rate = supported.sample_rate();
    let config: StreamConfig = supported.config();

    CAPTURE_RING.clear();
    let mut engine = current_tuned_config().build_engine();
    let mut clear_voice = NeuralClearVoiceChain::new(sample_rate, ClearVoiceConfig::default());
    let err_fn = |err| tracing::warn!("Windows virtual sink error: {err}");

    let stream = match supported.sample_format() {
        SampleFormat::F32 => device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    fill_interleaved_f32(&mut engine, &mut clear_voice, channels, data);
                },
                err_fn,
                None,
            )
            .map_err(|err| format!("failed to build f32 output stream: {err}"))?,
        SampleFormat::I16 => device
            .build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    fill_interleaved_i16(&mut engine, &mut clear_voice, channels, data);
                },
                err_fn,
                None,
            )
            .map_err(|err| format!("failed to build i16 output stream: {err}"))?,
        other => {
            return Err(format!(
                "unsupported virtual sink sample format on {device_name}: {other:?}"
            ));
        }
    };

    stream
        .play()
        .map_err(|err| format!("failed to start virtual sink playback: {err}"))?;
    SINK_STREAMING.store(true, Ordering::Release);

    Ok(WindowsVirtualSink {
        stream,
        device_name,
    })
}

/// Supervises the Windows virtual audio cable output stream while
/// `app_settings::hex_microphone_enabled()` is on.
#[cfg(target_os = "windows")]
pub(super) fn run_supervisor() {
    let mut active: Option<WindowsVirtualSink> = None;
    loop {
        if !crate::app_settings::hex_microphone_enabled() {
            if active.take().is_some() {
                tracing::info!("SOOR Microphone Windows virtual sink stopped");
            }
            thread::sleep(Duration::from_millis(500));
            continue;
        }
        if active.is_none() {
            match start_virtual_sink() {
                Ok(sink) => {
                    tracing::info!(
                        device = %sink.device_name(),
                        "SOOR Microphone Windows virtual sink started"
                    );
                    active = Some(sink);
                }
                Err(err) => {
                    tracing::debug!(%err, "SOOR Microphone Windows virtual sink unavailable; retrying");
                    thread::sleep(Duration::from_secs(2));
                    continue;
                }
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(target_os = "windows")]
fn fill_interleaved_f32(
    engine: &mut HexMicEngine,
    clear_voice: &mut NeuralClearVoiceChain,
    channels: usize,
    out: &mut [f32],
) {
    if channels == 1 {
        render(engine, clear_voice, out);
        return;
    }
    let mut mono = [0.0_f32; 2048];
    let frames = (out.len() / channels).min(mono.len());
    render(engine, clear_voice, &mut mono[..frames]);
    for f in 0..frames {
        let s = mono[f];
        for c in 0..channels {
            out[f * channels + c] = s;
        }
    }
    if frames * channels < out.len() {
        out[frames * channels..].fill(0.0);
    }
}

#[cfg(target_os = "windows")]
fn fill_interleaved_i16(
    engine: &mut HexMicEngine,
    clear_voice: &mut NeuralClearVoiceChain,
    channels: usize,
    out: &mut [i16],
) {
    let mut mono = [0.0_f32; 2048];
    let frames = (out.len() / channels).min(mono.len());
    render(engine, clear_voice, &mut mono[..frames]);
    for f in 0..frames {
        let q = (mono[f].clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        for c in 0..channels {
            out[f * channels + c] = q;
        }
    }
    if frames * channels < out.len() {
        out[frames * channels..].fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_known_windows_virtual_sink_names() {
        assert!(is_windows_virtual_sink_name(
            "CABLE Input (VB-Audio Virtual Cable)"
        ));
        assert!(is_windows_virtual_sink_name(
            "Speakers (Steam Streaming Microphone)"
        ));
        assert!(is_windows_virtual_sink_name(
            "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)"
        ));
        assert!(is_windows_virtual_sink_name("SOOR Microphone"));
        assert!(!is_windows_virtual_sink_name("Realtek(R) Audio Speakers"));
        assert!(!is_windows_virtual_sink_name("MacBook Pro Speakers"));
        assert_eq!(virtual_sink_priority("SOOR Microphone"), Some(0));
        assert_eq!(
            virtual_sink_priority("CABLE Input (VB-Audio Virtual Cable)"),
            Some(1)
        );
        assert_eq!(virtual_sink_priority("Steam Streaming Microphone"), Some(2));
    }
}
