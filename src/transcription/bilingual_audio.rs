//! A Khmer fine-tune may predict its training language even on clear English.
//! Identify speech independently, without loading a second transcription model.
use std::sync::{LazyLock, Mutex};
use transcribe_cpp::{Backend, LangIdSession, LangIdSessionOptions, Model, ModelOptions};

const WEIGHTS: &[u8] =
    include_bytes!("../../resources/langid/lang-id-voxlingua107-ecapa-Q8_0.gguf");
static DETECTOR: LazyLock<Mutex<Option<LangIdSession>>> = LazyLock::new(|| Mutex::new(load()));

fn load() -> Option<LangIdSession> {
    let directory = crate::app_paths::models_dir().ok()?;
    std::fs::create_dir_all(&directory).ok()?;
    let path = directory.join("voxlingua107-063e6cb0.gguf");
    if std::fs::read(&path).ok().as_deref() != Some(WEIGHTS) {
        crate::durable::write_private(&path, WEIGHTS).ok()?;
    }
    let model = Model::load_with(
        path,
        &ModelOptions {
            backend: Backend::Cpu,
            ..Default::default()
        },
    )
    .ok()?;
    model
        .langid_session_with(&LangIdSessionOptions { n_threads: 2 })
        .ok()
}

// Score against all 107 languages. A two-way softmax can give high English
// confidence on unrelated speech. Leave short or uncertain windows in Khmer.
pub(super) fn english(samples: &[f32]) -> bool {
    english_score(samples) >= ENGLISH_THRESHOLD
}

const ENGLISH_THRESHOLD: f32 = 0.55;
fn english_score(samples: &[f32]) -> f32 {
    if samples.len() < SECOND {
        return 0.;
    }
    let mut guard = DETECTOR.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = guard.as_mut() else {
        return 0.;
    };
    let Ok(result) = session.run(samples, &Default::default()) else {
        return 0.;
    };
    result
        .candidates
        .iter()
        .find(|c| c.code == "en")
        .map_or(0., |c| c.p)
}

const SECOND: usize = 16_000;
type Span = (std::ops::Range<usize>, bool);

// A long Khmer window can hide a shorter English phrase. Score overlapping
// frames and combine adjacent English evidence before decoding anything.
pub(super) fn spans(samples: &[f32]) -> Vec<Span> {
    let width = 3 * SECOND;
    if samples.len() <= width {
        return vec![(0..samples.len(), english(samples))];
    }
    let last = samples.len() - width;
    let frames = english_frames(last, |range| english_score(&samples[range]));
    partition(samples, frames.into_iter())
}

// If both sides of a switch are uncertain, recheck halfway between them.
// Never lower the confidence required to switch the decoder to English.
fn english_frames(
    last: usize,
    mut score: impl FnMut(std::ops::Range<usize>) -> f32,
) -> Vec<std::ops::Range<usize>> {
    let mut frames = Vec::new();
    let mut previous = None;
    for start in (0..last).step_by(SECOND).chain(std::iter::once(last)) {
        let confidence = score(start..start + 3 * SECOND);
        let borderline = (0.35..ENGLISH_THRESHOLD).contains(&confidence);
        if confidence >= ENGLISH_THRESHOLD {
            frames.push(start..start + 3 * SECOND);
        } else if borderline
            && let Some(left) = previous
            && start - left == SECOND
        {
            // Test the two seconds common to both windows so the Khmer
            // on either side doesn't hide a brief English phrase.
            let overlap = start..left + 3 * SECOND;
            if score(overlap.clone()) >= ENGLISH_THRESHOLD {
                frames.push(overlap);
            }
        }
        previous = borderline.then_some(start);
    }
    frames
}

fn partition(samples: &[f32], frames: impl Iterator<Item = std::ops::Range<usize>>) -> Vec<Span> {
    let mut phrases: Vec<std::ops::Range<usize>> = Vec::new();
    for frame in frames {
        // Keep a full second without English evidence available to Khmer.
        // The two boundary searches each reach half a second into this gap.
        if let Some(previous) = phrases.last_mut()
            && frame.start < previous.end + SECOND
        {
            previous.end = frame.end;
        } else {
            phrases.push(frame)
        }
    }
    let mut spans = Vec::new();
    let mut cursor = 0;
    // Stay close to a switch while preferring a short gap between words.
    let boundary = |at: usize| {
        let start = at.saturating_sub(SECOND / 2);
        let end = (at + SECOND / 2).min(samples.len());
        start + super::gguf_session::quietest_span(&samples[start..end], SECOND / 16)
    };
    for phrase in phrases {
        let start = if phrase.start < SECOND {
            0
        } else {
            boundary(phrase.start)
        };
        let end = if samples.len() - phrase.end < SECOND {
            samples.len()
        } else {
            boundary(phrase.end)
        };
        if cursor < start {
            spans.push((cursor..start, false));
        }
        spans.push((start..end, true));
        cursor = end;
    }
    if cursor < samples.len() {
        spans.push((cursor..samples.len(), false));
    }
    spans
}

#[test]
fn bilingual_partition_covers_samples_once() {
    let audio = vec![0.; 12 * SECOND];
    let spans = partition(
        &audio,
        [3 * SECOND..6 * SECOND, 4 * SECOND..7 * SECOND].into_iter(),
    );
    assert_eq!(
        spans.iter().map(|s| s.1).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert_eq!(spans[0].0.start, 0);
    assert_eq!(spans.last().unwrap().0.end, audio.len());
    assert!(spans.windows(2).all(|p| p[0].0.end == p[1].0.start));
}

#[test]
fn bilingual_short_khmer_phrase_between_english_spans() {
    let audio = vec![0.; 7 * SECOND];
    let spans = partition(&audio, [0..3 * SECOND, 4 * SECOND..7 * SECOND].into_iter());
    assert_eq!(
        spans.iter().map(|s| s.1).collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(spans.iter().all(|s| !s.0.is_empty()));
    assert_eq!(spans.iter().map(|s| s.0.len()).sum::<usize>(), audio.len());
}

#[test]
fn bilingual_overlap_must_confirm_a_switch() {
    let mut calls = vec![];
    let spans = english_frames(2 * SECOND, |range| {
        calls.push(range.clone());
        if range.len() == 2 * SECOND {
            0.85
        } else if range.start == 2 * SECOND {
            0.01
        } else {
            0.47
        }
    });
    assert_eq!(calls.len(), 4);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0], SECOND..3 * SECOND);
    assert!(english_frames(SECOND, |_| 0.51).is_empty());
    assert!(english_frames(SECOND, |_| 0.01).is_empty());
}
