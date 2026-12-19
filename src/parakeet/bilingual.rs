use super::*;
mod krama;
type ReadDraft = Box<dyn FnOnce(&[f32]) -> Result<crate::transcription::Heard, String> + Send>;
pub(super) fn draft(
    hint: Option<&str>,
    shortcut: bool,
    pre_roll: usize,
    target: TranscriptionTarget,
) -> Option<ReadDraft> {
    #[cfg(target_os = "macos")]
    if hint == Some("km")
        && shortcut
        && matches!(target, TranscriptionTarget::Paste)
        && crate::antigravity::enabled()
    {
        let result = crate::antigravity::finish();
        return Some(Box::new(move |audio| {
            result
                .and_then(|draft| draft.for_clip(audio, pre_roll))
                .ok_or_else(|| {
                    "SOOR Signature did not finish. Try again or switch to the local model in Settings."
                        .to_string()
                })
        }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (hint, shortcut, pre_roll, target);
    None
}

pub(super) fn hint(
    language: Option<&'static str>,
    selection: &TranscriptionSelection,
    target: TranscriptionTarget,
) -> Option<&'static str> {
    language.filter(|_| {
        selection.language == "km"
            && matches!(
                target,
                TranscriptionTarget::Paste | TranscriptionTarget::RawPaste
            )
    })
}
#[derive(Default)]
pub(super) struct Processing {
    cloud: bool,
    enhance: bool,
}

impl Processing {
    pub(super) fn capture(hint: Option<&str>) -> Self {
        Self {
            cloud: crate::cloud::requested(hint),
            enhance: hint.is_some()
                && crate::labs::feature_on(crate::labs::Feature::VoiceEnhancement),
        }
    }

    // A partial transcript decoded before filtering cannot replace the filtered clip.
    pub(super) fn needs_clip(&self) -> bool {
        self.cloud || self.enhance
    }
}

pub(super) fn decode(
    model: &mut WarmTranscriber,
    selection: &TranscriptionSelection,
    samples: Vec<f32>,
    screen_terms: &[String],
    hint: Option<&str>,
    processing: Processing,
) -> Result<crate::transcription::Heard, String> {
    if processing.cloud
        && let Some(result) = crate::cloud::transcribe(&samples)
    {
        return Ok(result);
    }
    let samples = if processing.enhance {
        crate::voice_enhancement::enhance(samples)
    } else {
        samples
    };
    if let Some(heard) = krama::try_transcribe_pure_khmer(&samples, hint) {
        return Ok(heard);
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
            Processing::default(),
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
        decode(
            &mut warm,
            &selection,
            clip.samples,
            &[],
            Some("km"),
            Processing::default(),
        )
    })
    .unwrap();
    let text = crate::khmer_spacing::normalize(heard.text);
    eprintln!("{text}");
    assert!(text.chars().any(|c| ('ក'..='អ').contains(&c)));
    assert!(text.chars().any(|c| c.is_ascii_alphabetic()));
    if let Ok(expected) = std::env::var("SOOR_EXPECT_ENGLISH") {
        let (before, after) = text.split_once(&expected).expect("missing English phrase");
        for side in [before, after] {
            assert!(side.chars().any(|c| ('ក'..='អ').contains(&c)));
        }
    }
}

#[test]
#[ignore = "manual comparison using SOOR_COMPARE_WAV and the installed local model"]
fn voice_enhancement_compare() {
    use crate::transcription::{Transcriber, service::AudioClip};
    let selection = crate::bilingual::default_model();
    let mut warm = WarmTranscriber::serving(Transcriber::load_selection(&selection).unwrap());
    let file = std::fs::File::open(std::env::var_os("SOOR_COMPARE_WAV").unwrap()).unwrap();
    let clip = AudioClip::decode_wav(std::io::BufReader::new(file)).unwrap();
    for enhance in [false, true] {
        let processing = Processing {
            cloud: false,
            enhance,
        };
        let heard = crate::dictation::vocabulary::for_dictation(|| {
            decode(
                &mut warm,
                &selection,
                clip.samples.clone(),
                &[],
                Some("km"),
                processing,
            )
        })
        .unwrap();
        let text = crate::khmer_spacing::normalize(heard.text);
        assert!(!text.is_empty() && !text.contains(char::REPLACEMENT_CHARACTER));
        eprintln!("enhance={enhance} {text}");
    }
}

#[test]
#[ignore = "manual offline evaluation with SOOR_COMPARE_WAV and optional SOOR_CONTROL_WAVS"]
fn mixed_word_comparison() {
    use crate::transcription::{Transcriber, service::AudioClip};
    let selection = crate::bilingual::default_model();
    let mut warm = WarmTranscriber::serving(Transcriber::load_selection(&selection).unwrap());
    let positive = std::path::PathBuf::from(std::env::var_os("SOOR_COMPARE_WAV").unwrap());
    let controls = std::env::var_os("SOOR_CONTROL_WAVS").unwrap_or_default();
    let expected = std::env::var("SOOR_EXPECT_WORD").unwrap();
    let mut failures = Vec::new();
    for (index, path) in std::iter::once(positive)
        .chain(std::env::split_paths(&controls).filter(|p| !p.as_os_str().is_empty()))
        .enumerate()
    {
        let file = std::fs::File::open(path).unwrap();
        let clip = AudioClip::decode_wav(std::io::BufReader::new(file)).unwrap();
        for enhance in [false, true] {
            let heard = crate::dictation::vocabulary::for_dictation(|| {
                decode(
                    &mut warm,
                    &selection,
                    clip.samples.clone(),
                    &[],
                    Some("km"),
                    Processing {
                        cloud: false,
                        enhance,
                    },
                )
            })
            .unwrap();
            let text = crate::khmer_spacing::normalize(heard.text);
            let found = text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case(&expected));
            if index == 0 {
                eprintln!("enhance={enhance} {text}");
            }
            if text.trim().is_empty() || found != (index == 0) {
                failures.push((index, enhance));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "unexpected recognition in {failures:?}"
    );
}

#[test]
#[ignore = "SOOR_EVAL_MANIFEST points to a local JSON array of [WAV path, expected phrase] pairs"]
fn mixed_language_corpus() {
    use crate::transcription::{Transcriber, service::AudioClip};
    let selection = crate::bilingual::default_model();
    let mut warm = WarmTranscriber::serving(Transcriber::load_selection(&selection).unwrap());
    let file = std::fs::File::open(std::env::var_os("SOOR_EVAL_MANIFEST").unwrap()).unwrap();
    let cases: Vec<(std::path::PathBuf, String)> = serde_json::from_reader(file).unwrap();
    assert!(!cases.is_empty());
    let mut missed = Vec::new();
    for (index, (path, expected)) in cases.into_iter().enumerate() {
        let file = std::fs::File::open(path).unwrap();
        let clip = AudioClip::decode_wav(std::io::BufReader::new(file)).unwrap();
        let heard = crate::dictation::vocabulary::for_dictation(|| {
            decode(
                &mut warm,
                &selection,
                clip.samples,
                &[],
                Some("km"),
                Processing::default(),
            )
        })
        .unwrap();
        let text = crate::khmer_spacing::normalize(heard.text);
        assert!(!text.is_empty() && !text.contains(char::REPLACEMENT_CHARACTER));
        if !text.to_lowercase().contains(&expected.to_lowercase()) {
            missed.push(index);
        }
        if std::env::var_os("SOOR_SHOW_TRANSCRIPTS").is_some() {
            eprintln!("case {index} {text}");
        }
    }
    assert!(missed.is_empty(), "phrase missing in cases {missed:?}");
}

/// Compare local checkpoints without the example sentence, screen words,
/// saved vocabulary, or cleanup. The scoring reference stays outside this process.
#[test]
#[ignore = "requires SOOR_COMPARE_WAV, SOOR_BENCH_MODEL and a new SOOR_BENCH_RESULT path"]
fn unprompted_local_benchmark() {
    use crate::transcription::service::AudioClip;
    use std::io::Write;
    let path = std::path::PathBuf::from(std::env::var_os("SOOR_BENCH_MODEL").unwrap());
    let wav = std::fs::File::open(std::env::var_os("SOOR_COMPARE_WAV").unwrap()).unwrap();
    let clip = AudioClip::decode_wav(std::io::BufReader::new(wav)).unwrap();
    assert!(crate::dictation::vocabulary::terms().is_empty());
    let mut model = Parakeet::load_for_benchmark(&path).unwrap();
    let (text, elapsed) = benchmark_decode(&mut model, &clip.samples, None);
    assert!(!text.trim().is_empty());
    let result = serde_json::json!({"model":model.name(),"seconds":elapsed.as_secs_f64(),"duration_ms":clip.duration_ms,"text":crate::khmer_spacing::normalize(text)});
    let mut out = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(std::env::var_os("SOOR_BENCH_RESULT").unwrap())
        .unwrap();
    out.write_all(result.to_string().as_bytes()).unwrap();
}

#[cfg(test)]
fn benchmark_decode(
    model: &mut Parakeet,
    samples: &[f32],
    hints: Option<bool>,
) -> (String, std::time::Duration) {
    try_benchmark_decode(model, samples, hints).expect("local benchmark decode failed")
}

#[cfg(test)]
fn try_benchmark_decode(
    model: &mut Parakeet,
    samples: &[f32],
    hints: Option<bool>,
) -> Result<(String, std::time::Duration), &'static str> {
    let mut options = model.text_run_options();
    let qwen = model.name().contains("qwen3");
    if hints.is_some() || !qwen {
        options.language = Some("km".into());
    }
    // Keep the older, explicitly unprompted checkpoint test independent.
    options.prompt = (hints.is_none() && !qwen).then(String::new);
    options.vocabulary.clear();
    let start = Instant::now();
    let limit = if qwen {
        Some(24 * 16000)
    } else {
        model.max_audio_samples
    };
    let heard = crate::dictation::vocabulary::benchmark_hints(hints.unwrap_or(false), || {
        model.session.transcribe_chunked(samples, &options, limit)
    })
    .map_err(|error| {
        if crate::transcription::gguf_session::output_truncated(&error) {
            "truncated"
        } else if error.chain().any(|cause| {
            matches!(
                cause.downcast_ref::<transcribe_cpp::Error>(),
                Some(transcribe_cpp::Error::OutputRepetition { .. })
            )
        }) {
            "repetition"
        } else if error.to_string().starts_with("Incomplete Khmer text.") {
            "incomplete_unicode"
        } else {
            "other"
        }
    })?;
    Ok((heard.text, start.elapsed()))
}

#[cfg(test)]
mod khmer_benchmark;
