use super::*;
pub(super) fn decode(
    model: &mut WarmTranscriber,
    selection: &TranscriptionSelection,
    samples: Vec<f32>,
    screen_terms: &[String],
    hint: Option<&str>,
    cloud: bool,
) -> Result<crate::transcription::Heard, String> {
    if cloud && let Some(result) = crate::cloud::transcribe(&samples) {
        return Ok(result);
    }
    let transcriber = model
        .activate(selection)
        .map_err(|error| error.to_string())?;
    crate::dictation::vocabulary::for_capture(screen_terms, || {
        if let Some(code) = hint
            && let crate::transcription::Transcriber::Gguf(gguf) = transcriber
        {
            let mut samples = samples;
            crate::transcription::pad_gguf_samples(&mut samples, gguf.model_id());
            let mut options = gguf.text_run_options();
            options.language = Some(code.into());
            gguf.session
                .transcribe_chunked(&samples, &options, gguf.max_audio_samples)
        } else {
            transcriber.transcribe_with_language(samples)
        }
    })
    .map_err(|error| error.to_string())
}

#[test]
#[ignore = "requires the imported SOOR Khmer checkpoint and two local WAV fixtures"]
fn khmer_english_khmer_on_one_warm_session() {
    use crate::transcription::{Transcriber, service::AudioClip};
    let selection = crate::bilingual::default_model();
    let mut warm = WarmTranscriber::serving(Transcriber::load_selection(&selection).unwrap());
    let pointer = |warm: &mut WarmTranscriber| match warm.active().unwrap() {
        Transcriber::Gguf(gguf) => std::ptr::from_ref(gguf.as_ref()),
        _ => panic!("expected a multilingual GGUF"),
    };
    let original = pointer(&mut warm);
    for (language, path) in [
        ("km", "SOOR_KM_WAV"),
        ("en", "SOOR_EN_WAV"),
        ("km", "SOOR_KM_WAV"),
    ] {
        let file = std::fs::File::open(std::env::var_os(path).expect(path)).unwrap();
        let clip = AudioClip::decode_wav(std::io::BufReader::new(file)).unwrap();
        let start = Instant::now();
        let heard = decode(
            &mut warm,
            &selection,
            clip.samples,
            &[],
            Some(language),
            false,
        )
        .unwrap();
        eprintln!(
            "{language} took {:?} for {} ms",
            start.elapsed(),
            clip.duration_ms
        );
        assert_eq!(original, pointer(&mut warm));
        assert!(!heard.text.contains(char::REPLACEMENT_CHARACTER));
        assert!(!heard.text.trim().is_empty());
        assert_eq!(
            heard.text.chars().any(|c| ('ក'..='៿').contains(&c)),
            language == "km"
        );
    }
}

#[test]
#[ignore = "requires the SOOR Khmer checkpoint and a mixed-language WAV"]
fn bilingual_mixed_clip() {
    use crate::transcription::{Transcriber, service::AudioClip};
    let selection = crate::bilingual::default_model();
    let mut warm = WarmTranscriber::serving(Transcriber::load_selection(&selection).unwrap());
    let file = std::fs::File::open(std::env::var_os("SOOR_MIX_WAV").unwrap()).unwrap();
    let clip = AudioClip::decode_wav(std::io::BufReader::new(file)).unwrap();
    let heard = crate::dictation::vocabulary::for_dictation(|| {
        decode(&mut warm, &selection, clip.samples, &[], Some("km"), false)
    })
    .unwrap();
    let text = crate::khmer_spacing::normalize(heard.text);
    eprintln!("{text}");
    assert!(text.chars().any(|c| ('ក'..='អ').contains(&c)));
    assert!(text.chars().any(|c| c.is_ascii_alphabetic()));
}
