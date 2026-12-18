//! Offline, aggregate-only comparison of raw model output and final text.
use super::{Parakeet, benchmark_decode};
use crate::{
    smart_cleanup::khmer::{clean, process},
    transcription::service::AudioClip,
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, fs::File, io::BufReader, path::PathBuf, time::Instant};
use unicode_normalization::UnicodeNormalization;

#[derive(Deserialize)]
struct Case {
    category: Category,
    reference: String,
    #[serde(flatten)]
    source: Source,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Source {
    Wav(PathBuf),
    Hypothesis(String),
}

#[derive(Clone, Copy, Deserialize, serde::Serialize, Ord, PartialOrd, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Category {
    Khmer,
    Mixed,
    Names,
    Business,
    Numbers,
    Noisy,
    Formal,
    Informal,
    Currency,
    Date,
    Time,
    Technical,
}

// One Levenshtein row, bounded by the short-utterance corpus limit.
fn edits<T: Eq>(expected: &[T], actual: &[T]) -> usize {
    let mut row: Vec<_> = (0..=actual.len()).collect();
    for (i, a) in expected.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, b) in actual.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(a != b)).min(1 + above.min(row[j]));
            diagonal = above;
        }
    }
    row[actual.len()]
}

#[derive(Default)]
struct Score {
    chars: usize,
    tokens: usize,
    char_errors: usize,
    token_errors: usize,
    exact: usize,
}
impl Score {
    fn add(&mut self, reference: &str, text: &str) {
        let r: String = reference.trim().nfc().collect();
        let h: String = text.trim().nfc().collect();
        let a: Vec<_> = r.chars().collect();
        let b: Vec<_> = h.chars().collect();
        assert!(
            !a.is_empty() && a.len() <= 2048 && b.len() <= 2048,
            "expected short utterances"
        );
        self.chars += a.len();
        self.char_errors += edits(&a, &b);
        let a: Vec<_> = r.split_whitespace().collect();
        let b: Vec<_> = h.split_whitespace().collect();
        self.tokens += a.len();
        self.token_errors += edits(&a, &b);
        self.exact += usize::from(r == h);
    }
    fn report(&self) -> serde_json::Value {
        json!({"cer":self.char_errors as f64/self.chars as f64,
               "whitespace_token_error_rate":self.token_errors as f64/self.tokens as f64,
               "exact_matches":self.exact})
    }
}

#[derive(Default)]
struct Group {
    raw: Score,
    baseline: Score,
    cleaned: Score,
    formatted: Score,
    hinted: Score,
    hinted_final: Score,
    helped: usize,
    hurt: usize,
    hinted_ms: Vec<u64>,
    cleanup_us: Vec<u64>,
    decode_ms: Vec<u64>,
    audio_ms: u64,
}

fn percentile(values: &mut [u64], p: usize) -> Option<u64> {
    values.sort_unstable();
    values
        .get((values.len() * p).div_ceil(100).checked_sub(1)?)
        .copied()
}

impl Group {
    fn report(&mut self) -> serde_json::Value {
        let recognition = (!self.hinted_ms.is_empty()).then(|| json!({
            "with_hints":self.hinted.report(), "with_hints_and_formatting":self.hinted_final.report(),
            "hinted_decode_p95_ms":percentile(&mut self.hinted_ms,95),
            "exact_gained":self.helped,"exact_lost":self.hurt
        }));
        json!({"recognition":recognition,"formatted":self.formatted.report(),"cases":self.cleanup_us.len(),"raw":self.raw.report(),"baseline":self.baseline.report(),
            "cleaned":self.cleaned.report(),"cleanup_p50_us":percentile(&mut self.cleanup_us,50),
            "cleanup_p95_us":percentile(&mut self.cleanup_us,95),
            "decode_p95_ms":percentile(&mut self.decode_ms,95),
            "real_time_factor":(self.audio_ms>0).then(||self.decode_ms.iter().sum::<u64>() as f64/self.audio_ms as f64)})
    }
}

fn evaluate(cases: Vec<Case>, base: &std::path::Path) -> serde_json::Value {
    assert!(!cases.is_empty(), "empty corpus");
    let audio = matches!(cases[0].source, Source::Wav(_));
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.source, Source::Wav(_)) == audio),
        "keep audio and text in separate reports"
    );
    let mut groups = BTreeMap::<Category, Group>::new();
    let mut model = None;
    for (index, case) in cases.into_iter().enumerate() {
        let group = groups.entry(case.category).or_default();
        let raw = match case.source {
            Source::Hypothesis(s) => s,
            Source::Wav(path) => {
                let file = File::open(base.join(path))
                    .unwrap_or_else(|_| panic!("cannot read case {index}"));
                let clip = AudioClip::decode_wav(BufReader::new(file)).expect("invalid WAV");
                assert!(
                    (1..=30_000).contains(&clip.duration_ms),
                    "expected 1–30000 ms WAV"
                );
                let transcriber = model.get_or_insert_with(|| {
                    assert!(crate::dictation::vocabulary::terms().is_empty());
                    let path = PathBuf::from(
                        std::env::var_os("SOOR_BENCH_MODEL").expect("missing SOOR_BENCH_MODEL"),
                    );
                    Parakeet::load_for_benchmark(&path)
                        .unwrap_or_else(|_| panic!("model load failed"))
                });
                // Alternate first pass to spread model warm-up across both arms.
                let mut decode =
                    |enabled| benchmark_decode(transcriber, &clip.samples, Some(enabled));
                let ((text, elapsed), (hinted, second)) = if index % 2 == 0 {
                    (decode(false), decode(true))
                } else {
                    let with = decode(true);
                    (decode(false), with)
                };
                group.hinted_ms.push(second.as_millis() as u64);
                let previous = group.hinted.exact;
                group.hinted.add(&case.reference, &hinted);
                let improved = group.hinted.exact > previous;
                let original = case.reference.trim().nfc().eq(text.trim().nfc());
                group.helped += usize::from(!original && improved);
                group.hurt += usize::from(original && !improved);
                group
                    .hinted_final
                    .add(&case.reference, &process(&hinted, &[], true, true));
                group.audio_ms += clip.duration_ms;
                group.decode_ms.push(elapsed.as_millis() as u64);
                text
            }
        };
        group.raw.add(&case.reference, &raw);
        group.baseline.add(
            &case.reference,
            &crate::khmer_spacing::normalize(raw.clone()),
        );
        let cleaned = clean(&raw, &[]);
        let start = Instant::now();
        let formatted = process(&raw, &[], true, true);
        group.cleanup_us.push(start.elapsed().as_micros() as u64);
        group.cleaned.add(&case.reference, &cleaned);
        group.formatted.add(&case.reference, &formatted);
    }
    json!(
        groups
            .iter_mut()
            .map(|(k, v)| (k, v.report()))
            .collect::<BTreeMap<_, _>>()
    )
}

#[test]
#[ignore = "requires a local SOOR_KHMER_CORPUS manifest"]
fn khmer_corpus_report() {
    let path = PathBuf::from(std::env::var_os("SOOR_KHMER_CORPUS").expect("missing manifest"));
    let cases = serde_json::from_reader(File::open(&path).expect("cannot open manifest"))
        .unwrap_or_else(|_| panic!("invalid manifest"));
    println!("{}", evaluate(cases, path.parent().unwrap()));
}

#[test]
fn fixture_matches_and_report_is_private() {
    let cases =
        serde_json::from_str(include_str!("../../../tests/fixtures/soor-khmer.json")).unwrap();
    let report = evaluate(cases, std::path::Path::new("."));
    for group in report.as_object().unwrap().values() {
        assert_eq!(group["cleaned"]["cer"], 0.0);
        assert!(group["decode_p95_ms"].is_null());
    }
    assert_ne!(report["mixed"]["raw"]["cer"], 0.0);
    assert!(report.to_string().is_ascii());
}

#[test]
fn khmer_formatting_fixture_has_no_regressions() {
    for fixture in [
        include_str!("../../../tests/fixtures/soor-khmer.json"),
        include_str!("../../../tests/fixtures/soor-khmer-formatting.json"),
        include_str!("../../../tests/fixtures/soor-khmer-conversation.json"),
    ] {
        let cases: Vec<Case> = serde_json::from_str(fixture).unwrap();
        for case in &cases {
            let Source::Hypothesis(input) = &case.source else {
                panic!()
            };
            let out = process(input, &[], true, true);
            assert_eq!(out, case.reference);
            assert_eq!(process(&out, &[], true, true), out);
        }
        let report = evaluate(cases, std::path::Path::new("."));
        for group in report.as_object().unwrap().values() {
            assert!(group["recognition"].is_null());
            assert_eq!(group["formatted"]["cer"], 0.0);
        }
    }
}

#[test]
fn scores_count_deletions_insertions_and_substitutions() {
    assert_eq!(edits(b"kitten", b"sitting"), 3);
    let mut score = Score::default();
    score.add("កខ", "ក");
    score.add("គ", "");
    assert_eq!(score.char_errors, 2);
    assert_eq!(score.chars, 3);
    assert_eq!(percentile(&mut [50, 3, 10], 50), Some(10));
    assert_eq!(percentile(&mut [], 95), None);
}

mod validation;
