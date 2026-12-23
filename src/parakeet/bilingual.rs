use super::*;
mod krama;
pub(super) type ReadDraft =
    Box<dyn FnOnce(&[f32]) -> Result<crate::transcription::Heard, String> + Send>;

/// Run a prepared SOOR helper draft, or decode locally when there is none.
/// On macOS a Khmer-only helper draft retries on the local bilingual model
/// when the audio contains English speech.
pub(super) fn finish_or_decode(
    model: &mut WarmTranscriber,
    selection: &TranscriptionSelection,
    samples: Vec<f32>,
    screen_terms: &[String],
    hint: Option<&str>,
    processing: Processing,
    draft: Option<ReadDraft>,
) -> Result<crate::transcription::Heard, String> {
    if let Some(read) = draft {
        let heard = read(&samples)?;
        #[cfg(target_os = "macos")]
        return finish_draft(
            model,
            selection,
            &samples,
            screen_terms,
            hint,
            processing,
            heard,
        );
        #[cfg(not(target_os = "macos"))]
        return Ok(heard);
    }
    decode(model, selection, samples, screen_terms, hint, processing)
}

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

fn has_khmer_script(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{1780}'..='\u{17ff}' | '\u{19e0}'..='\u{19ff}'))
}

fn has_latin_letter(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphabetic())
}

/// Only a Khmer-only helper draft with English speech in the clip needs the
/// local bilingual model. A draft that already contains Latin letters kept
/// its code-switching without help.
fn draft_needs_local_bilingual(draft: &crate::transcription::Heard) -> bool {
    draft.source_label.as_deref() == Some(crate::antigravity::SOOR_HELPER_LABEL)
        && has_khmer_script(&draft.text)
        && !has_latin_letter(&draft.text)
}

fn prefer_local_transcript(local: &crate::transcription::Heard) -> bool {
    has_khmer_script(&local.text) && has_latin_letter(&local.text)
}

/// Keep a SOOR helper draft, or retry it on the local bilingual model when
/// the draft lost English words (the helper transliterated them as Khmer)
/// and the audio detector confirms English speech. Another helper draft is
/// kept when the local transcript does not contain both scripts. Only counts
/// and timing are logged, never dictated text.
#[cfg(target_os = "macos")]
pub(super) fn finish_draft(
    model: &mut WarmTranscriber,
    selection: &TranscriptionSelection,
    samples: &[f32],
    screen_terms: &[String],
    hint: Option<&str>,
    processing: Processing,
    draft: crate::transcription::Heard,
) -> Result<crate::transcription::Heard, String> {
    if !draft_needs_local_bilingual(&draft) {
        return Ok(draft);
    }
    let spans = crate::transcription::bilingual_audio::spans(samples, true);
    let english_spans = spans.iter().filter(|(_, english)| *english).count();
    if english_spans == 0 {
        return Ok(draft);
    }
    let started = Instant::now();
    let local = match decode(
        model,
        selection,
        samples.to_vec(),
        screen_terms,
        hint,
        Processing {
            cloud: false,
            enhance: processing.enhance,
        },
    ) {
        Ok(local) => local,
        Err(error) => {
            tracing::warn!(
                english_spans,
                spans = spans.len(),
                elapsed_ms = started.elapsed().as_millis() as u64,
                %error,
                "SOOR helper draft kept after local bilingual retry failed"
            );
            return Ok(draft);
        }
    };
    if prefer_local_transcript(&local) {
        tracing::info!(
            english_spans,
            spans = spans.len(),
            draft_chars = draft.text.chars().count(),
            local_chars = local.text.chars().count(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "SOOR helper draft replaced with local bilingual transcript"
        );
        Ok(local)
    } else {
        tracing::info!(
            english_spans,
            spans = spans.len(),
            draft_chars = draft.text.chars().count(),
            local_chars = local.text.chars().count(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "SOOR helper draft kept; local transcript lacked both scripts"
        );
        Ok(draft)
    }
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

#[cfg(all(test, target_os = "macos"))]
mod draft_fallback_tests {
    use super::*;

    fn helper(text: &str) -> crate::transcription::Heard {
        crate::transcription::Heard::new(text.into(), Some("km".into()))
            .with_source_label(crate::antigravity::SOOR_HELPER_LABEL)
    }

    #[test]
    fn only_khmer_only_helper_drafts_need_local_retry() {
        assert!(draft_needs_local_bilingual(&helper("បងថាម៉ៃក្រូហ្វូន")));
        assert!(!draft_needs_local_bilingual(&helper("បងថា microphone")));
        assert!(!draft_needs_local_bilingual(&helper("hello world")));
        assert!(!draft_needs_local_bilingual(
            &crate::transcription::Heard::new("បងថាម៉ៃក្រូហ្វូន".into(), Some("km".into()))
        ));
    }

    #[test]
    fn local_retry_wins_only_with_both_scripts() {
        assert!(prefer_local_transcript(&crate::transcription::Heard::new(
            "បងថា microphone".into(),
            Some("km".into())
        )));
        assert!(!prefer_local_transcript(&crate::transcription::Heard::new(
            "បងថាម៉ាយក្រូហ្វូន".into(),
            Some("km".into())
        )));
        assert!(!prefer_local_transcript(&crate::transcription::Heard::new(
            "microphone".into(),
            Some("en".into())
        )));
    }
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
