//! Only a Khmer shortcut recording, with explicit consent, can take this path.
//! Never include audio, API keys, or remote response bodies in diagnostics.
use crate::transcription::Heard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static ENABLED: AtomicBool = AtomicBool::new(false);
pub(crate) fn configure(enabled: bool) {
    ENABLED.store(enabled, Ordering::Release);
}
pub(crate) fn requested(hint: Option<&str>) -> bool {
    #[cfg(target_os = "macos")]
    if crate::antigravity::enabled() {
        return false;
    }
    hint == Some("km") && ENABLED.load(Ordering::Acquire)
}

fn multipart(samples: &[f32], boundary: &str) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    for (name, value) in [
        ("model_id", "scribe_v2"),
        // Let Scribe detect mixed speech instead of forcing Khmer.
        ("tag_audio_events", "false"),
    ] {
        body.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .bytes(),
        );
    }
    body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n").bytes());
    let mut wav = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut wav,
        hound::WavSpec {
            channels: 1,
            sample_rate: 16000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .ok()?;
    for &s in samples {
        writer
            .write_sample((s.clamp(-1., 1.) * 32767.) as i16)
            .ok()?;
    }
    writer.finalize().ok()?;
    body.extend(wav.into_inner());
    body.extend(format!("\r\n--{boundary}--\r\n").bytes());
    Some(body)
}

pub(crate) fn transcribe(samples: &[f32]) -> Option<Heard> {
    if !requested(Some("km")) || samples.is_empty() {
        return None;
    }
    let key = crate::api_key::Key::Scribe
        .read()
        .or_else(|| std::env::var("ELEVENLABS_API_KEY").ok())?;
    if key.trim().is_empty() {
        return None;
    }
    const URL: &str = "https://api.elevenlabs.io/v1/speech-to-text";
    let boundary = "SOOR-16k-clip-7F458B9D";
    let body = multipart(samples, boundary)?;
    let mut response = crate::net::agent(URL, |c| {
        c.max_redirects(0)
            .timeout_global(Some(Duration::from_secs(15)))
    })
    .post(URL)
    .header("xi-api-key", key.trim())
    .header(
        "Content-Type",
        format!("multipart/form-data; boundary={boundary}"),
    )
    .send(body.as_slice())
    .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let json: serde_json::Value =
        serde_json::from_str(&response.body_mut().read_to_string().ok()?).ok()?;
    let text = json.get("text")?.as_str()?.trim();
    (!text.is_empty()).then(|| Heard {
        text: text.into(),
        language: Some("km".into()),
        source_label: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn khmer_request_is_a_mono_wav() {
        let request = super::multipart(&[0.1, -0.5], "test").unwrap();
        assert!(!String::from_utf8_lossy(&request).contains("language_code"));
        let start = request
            .windows(4)
            .position(|bytes| bytes == b"RIFF")
            .unwrap();
        let reader = hound::WavReader::new(&request[start..]).unwrap();
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().sample_rate, 16000);
        assert_eq!(reader.duration(), 2);
    }
}
