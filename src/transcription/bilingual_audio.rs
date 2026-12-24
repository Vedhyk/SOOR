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
    let same_len = std::fs::metadata(&path)
        .map(|meta| meta.len() == WEIGHTS.len() as u64)
        .unwrap_or(false);
    if !same_len {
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

// Keep comparable context on either side of each quiet cut instead of
// leaving a short tail. The strict sentence decoder accepts up to 12 s and
// falls back to the normal 7 s budget if the token sequence is incomplete.
pub(super) fn sentences(samples: &[f32], offset: usize) -> Vec<Span> {
    const MAX: usize = 12 * SECOND;
    const QUIET: usize = SECOND / 10;
    let mut ranges = Vec::new();
    let mut cursor = 0;
    while samples.len() - cursor > MAX {
        let remaining = samples.len() - cursor;
        let count = remaining.div_ceil(MAX);
        let ideal = remaining / count;
        let low = (ideal - SECOND).max(remaining.saturating_sub((count - 1) * MAX));
        let high = (ideal + SECOND).min(MAX);
        let cut = cursor
            + low
            + super::gguf_session::quietest_span(&samples[cursor + low..cursor + high], QUIET);
        ranges.push((offset + cursor..offset + cut, false));
        cursor = cut;
    }
    if cursor < samples.len() {
        ranges.push((offset + cursor..offset + samples.len(), false));
    }
    ranges
}

// A long Khmer window can hide a shorter English phrase. Score overlapping
// frames and combine adjacent English evidence before decoding anything.
pub(crate) fn spans(samples: &[f32], conversational: bool) -> Vec<Span> {
    let width = 3 * SECOND;
    if samples.len() <= width {
        return vec![(0..samples.len(), english(samples))];
    }
    let last = samples.len() - width;
    let score = |range: std::ops::Range<usize>| english_score(&samples[range]);
    let frames = if conversational {
        conversation_frames(last, score)
    } else {
        english_frames(last, score)
    };
    partition(samples, frames.into_iter())
}

// Score alternate three-second windows first. Their overlap still covers
// the whole clip. When either neighbor is uncertain, restore the one-second
// stride so a language transition keeps the original boundary resolution.
fn conversation_frames(
    last: usize,
    mut score: impl FnMut(std::ops::Range<usize>) -> f32,
) -> Vec<std::ops::Range<usize>> {
    let width = 3 * SECOND;
    let mut points = Vec::new();
    let mut left = score(0..width);
    points.push((0, left));
    let mut start = 0;
    while start < last {
        let end = (start + 2 * SECOND).min(last);
        let right = score(end..end + width);
        // A brief aside can hide between two low-scoring windows.
        // Always inspect short utterances at the original resolution.
        let steady = (left < 0.001 && right < 0.001) || (left > 0.99 && right > 0.99);
        if end - start > SECOND && (last <= 3 * SECOND || !steady) {
            let mid = start + SECOND;
            points.push((mid, score(mid..mid + width)));
        }
        points.push((end, right));
        start = end;
        left = right;
    }
    let mut frames = Vec::new();
    let borderline = |p| (0.35..ENGLISH_THRESHOLD).contains(&p);
    for (i, &(start, confidence)) in points.iter().enumerate() {
        if confidence >= ENGLISH_THRESHOLD {
            frames.push(start..start + width);
        } else if borderline(confidence) {
            let prior = i.checked_sub(1).map(|j| points[j]);
            let next = points.get(i + 1);
            if let Some((left, _)) = prior.filter(|&(_, p)| borderline(p)) {
                let overlap = start..left + width;
                if score(overlap.clone()) >= ENGLISH_THRESHOLD {
                    frames.push(overlap);
                }
            } else if confidence >= 0.45
                && prior.is_some_and(|(_, p)| p < 0.35)
                && next.is_some_and(|&(_, p)| p < 0.35)
            {
                // A short English aside with Khmer on both sides needs
                // stronger independent evidence than a sustained switch.
                let middle = start + SECOND / 2..start + width - SECOND / 2;
                if score(middle.clone()) >= 0.80 {
                    frames.push(middle);
                }
            }
        }
    }
    frames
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

#[test]
fn bilingual_conversation_limits_detector_work_on_steady_speech() {
    for probability in [0.0, 1.0] {
        let mut calls = 0;
        let frames = conversation_frames(10 * SECOND, |_| {
            calls += 1;
            probability
        });
        assert_eq!(calls, 6);
        let audio = vec![0.; 13 * SECOND];
        assert_eq!(
            partition(&audio, frames.into_iter()),
            vec![(0..audio.len(), probability > 0.5)]
        );
    }
}

#[test]
fn bilingual_conversation_requires_confirmation_for_a_short_aside() {
    for (last, background, evidence) in [(2, 0.0, 0.79), (2, 0.0, 0.85), (7, 0.01, 0.85)] {
        let frames = conversation_frames(last * SECOND, |range| {
            if range.len() == 2 * SECOND {
                evidence
            } else if range.start == SECOND {
                0.47
            } else {
                background
            }
        });
        assert_eq!(frames.len(), usize::from(evidence >= 0.8));
        if let Some(frame) = frames.first() {
            assert_eq!(*frame, 24_000..56_000);
        }
    }
}

#[test]
fn bilingual_conversation_preserves_fractional_tail_and_switch() {
    let len = 8 * SECOND + 7000;
    let frames = conversation_frames(len - 3 * SECOND, |r| {
        assert!(r.end <= len);
        if r.start >= 3 * SECOND { 0.99 } else { 0. }
    });
    assert_eq!(frames.first().unwrap().start, 3 * SECOND);
    let spans = partition(&vec![0.; len], frames.into_iter());
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].0.end, spans[1].0.start);
    assert_eq!(spans[1].0.end, len);
}

#[test]
fn khmer_sentence_planner_preserves_offsets_and_bounded_context() {
    for len in [
        0,
        1,
        12 * SECOND,
        12 * SECOND + 1,
        17 * SECOND,
        24 * SECOND - 1,
        24 * SECOND,
        47 * SECOND,
        61 * SECOND,
    ] {
        let mut cursor = 91;
        let spans = sentences(&vec![0.1; len], cursor);
        assert_eq!(spans.len(), len.div_ceil(12 * SECOND));
        for (range, english) in spans {
            assert!(!english);
            assert_eq!(range.start, cursor);
            assert!(!range.is_empty() && range.len() <= 12 * SECOND);
            if len > 12 * SECOND {
                assert!(range.len() >= 5 * SECOND);
            }
            cursor = range.end;
        }
        assert_eq!(cursor, 91 + len);
    }
}

#[test]
fn khmer_sentence_planner_finds_quiet_break_near_middle() {
    let mut samples = vec![0.4; 18 * SECOND];
    samples[9 * SECOND..9 * SECOND + SECOND / 10].fill(0.);
    let ranges = sentences(&samples, 0);
    assert_eq!(ranges[0].0.end, 9 * SECOND + SECOND / 20);
    assert_eq!(ranges[1].0.start, ranges[0].0.end);
}
