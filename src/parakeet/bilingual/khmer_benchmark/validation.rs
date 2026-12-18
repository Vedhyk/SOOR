//! One checkpoint per test process. Only numeric summaries leave the runner.
use super::*;
use crate::dictation::vocabulary::{self, csv};
use std::io::Write;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    wav: PathBuf,
    reference: String,
    #[serde(default)]
    accent: u8,
    #[serde(default)]
    noisy: bool,
    // The runner assigns ephemeral numbers after checking consent and splits.
    #[serde(default)]
    participant: Option<usize>,
    #[serde(default)]
    domain: Option<Domain>,
    #[serde(default)]
    focus: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Domain {
    Conversation,
    Name,
    Address,
    Business,
    Mixed,
    Number,
}

impl Domain {
    fn label(self) -> &'static str {
        match self {
            Self::Conversation => "conversation",
            Self::Name => "name",
            Self::Address => "address",
            Self::Business => "business",
            Self::Mixed => "mixed",
            Self::Number => "number",
        }
    }
}

#[derive(Default)]
struct Metrics {
    score: Score,
    ms: Vec<u64>,
    duration: u64,
    failures: usize,
    speakers: BTreeMap<usize, (usize, usize)>,
    targets: usize,
    hits: usize,
    reasons: BTreeMap<&'static str, usize>,
}

fn normalized(s: &str) -> String {
    s.nfc()
        .flat_map(char::to_lowercase)
        .filter(|&c| c.is_alphanumeric() || matches!(c, '\u{17b4}'..='\u{17d3}' | '\u{17dd}' | 'ៗ'))
        .collect()
}

impl Metrics {
    fn record(
        &mut self,
        reference: &str,
        hypothesis: Option<&str>,
        ms: u64,
        row: &Sample,
        duration: u64,
    ) {
        self.failures += usize::from(hypothesis.is_none());
        let text = normalized(hypothesis.unwrap_or_default());
        let before = self.score.char_errors;
        self.score.add(reference, &text);
        if let Some(id) = row.participant {
            let (errors, chars) = self.speakers.entry(id).or_default();
            *errors += self.score.char_errors - before;
            *chars += reference.chars().count();
        }
        if let Some(target) = row.focus.as_deref() {
            let target = normalized(target);
            assert!(
                !target.is_empty() && reference.contains(&target),
                "invalid focus phrase"
            );
            self.targets += 1;
            self.hits += usize::from(text.contains(&target));
        }
        self.ms.push(ms);
        self.duration += duration;
    }
    fn summary(&mut self) -> serde_json::Value {
        let s = &self.score;
        let speaker_cer = (!self.speakers.is_empty()).then(|| {
            self.speakers
                .values()
                .map(|&(e, c)| e as f64 / c as f64)
                .sum::<f64>()
                / self.speakers.len() as f64
        });
        json!({"speakers": self.speakers.len(), "speaker_mean_cer":speaker_cer,
        "target_hits":self.hits,"targets":self.targets,"clips":self.ms.len(),"audio_ms":self.duration,"decode_failures":self.failures,"failure_types":self.reasons,
        "exact":s.exact,"edits":s.char_errors,"characters":s.chars,
        "cer":s.char_errors as f64/s.chars as f64,
        "rtf": self.ms.iter().sum::<u64>() as f64/self.duration as f64,
        "p50_ms":percentile(&mut self.ms,50),"p95_ms":percentile(&mut self.ms,95)})
    }
}

fn peak_mib() -> Option<f64> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        // SAFETY: getrusage initializes a writable rusage on success.
        let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } == 0 {
            let peak = unsafe { usage.assume_init() }.ru_maxrss as f64;
            return Some(
                peak / if cfg!(target_os = "macos") {
                    1048576.
                } else {
                    1024.
                },
            );
        }
    }
    None
}

// Stationary white noise at 15 dB relative to whole-clip RMS, reproducible
// across models. Does not represent crowd, wind or microphone noise.
fn add_noise(samples: &mut [f32]) {
    let rms = (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
    let gain = rms * 3f32.sqrt() / 10f32.powf(0.75);
    let mut seed = 173u32;
    for x in samples {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        *x = (*x + gain * (2. * (seed as f32 / u32::MAX as f32) - 1.)).clamp(-1., 1.);
    }
}

#[test]
#[ignore = "requires local labeled WAVs and a checkpoint"]
fn khmer_validation_run() {
    let manifest = PathBuf::from(std::env::var_os("SOOR_VALIDATION").unwrap());
    let samples: Vec<Sample> = serde_json::from_reader(File::open(&manifest).unwrap())
        .expect("invalid validation manifest");
    assert!(!samples.is_empty());
    let path = PathBuf::from(std::env::var_os("SOOR_BENCH_MODEL").unwrap());
    let hints = std::env::var_os("SOOR_VALIDATE_HINTS").is_some();
    let enhance = std::env::var_os("SOOR_VALIDATE_ENHANCE").is_some();
    let conversation = std::env::var_os("SOOR_VALIDATE_CONVERSATION").is_some();
    let mut entries = Vec::new();
    if let Some(path) = std::env::var_os("SOOR_VALIDATE_CSV") {
        let imported = csv::read(std::path::Path::new(&path))
            .unwrap_or_else(|_| panic!("invalid validation vocabulary"));
        let summary = csv::merge(&mut entries, &imported);
        assert!(conversation && !entries.is_empty() && summary.skipped == 0);
    }
    let start = Instant::now();
    let mut model =
        Parakeet::load_for_benchmark(&path).unwrap_or_else(|_| panic!("checkpoint load failed"));
    let load_ms = start.elapsed().as_millis();
    let mut groups = BTreeMap::<String, Metrics>::new();
    let mut elapsed_ms = 0;
    for (i, row) in samples.into_iter().enumerate() {
        let reference = normalized(&row.reference);
        assert!(!reference.is_empty() && reference.chars().count() <= 2048);
        let file = File::open(manifest.parent().unwrap().join(&row.wav))
            .unwrap_or_else(|_| panic!("missing clip {i}"));
        let mut clip = AudioClip::decode_wav(BufReader::new(file)).expect("invalid WAV");
        assert!((1..=30000).contains(&clip.duration_ms));
        if row.noisy {
            add_noise(&mut clip.samples);
        }
        let start = Instant::now();
        if enhance {
            clip.samples = crate::voice_enhancement::enhance(clip.samples);
        }
        let heard = vocabulary::benchmark_terms(&entries, || {
            super::super::try_benchmark_decode(&mut model, &clip.samples, Some(hints))
        });
        let ms = start.elapsed().as_millis() as u64;
        let hypothesis = heard
            .as_ref()
            .map_err(|reason| *reason)
            .and_then(|(text, _)| {
                if text.chars().count() > 2048 {
                    Err("oversized")
                } else if normalized(text).is_empty() {
                    Err("empty")
                } else {
                    Ok(text.as_str())
                }
            });
        let condition = if row.noisy { "noise15" } else { "original" };
        let mixed = mixed_reference(&reference);
        let mut record = |suffix: &str, result: Result<&str, &'static str>, time| {
            let mut names = vec![
                format!("{condition}{suffix}"),
                format!("{condition}_accent_{}{suffix}", row.accent),
            ];
            if mixed {
                names.push(format!("{condition}_mixed{suffix}"));
            }
            if let Some(domain) = row.domain {
                names.push(format!("{condition}_domain_{}{suffix}", domain.label()));
            }
            for group in names {
                let metrics = groups.entry(group).or_default();
                if let Err(reason) = result {
                    *metrics.reasons.entry(reason).or_default() += 1;
                }
                metrics.record(&reference, result.ok(), time, &row, clip.duration_ms);
            }
        };
        if conversation {
            let cleaned = hypothesis.map(|text| clean(text, &entries));
            let final_ms = start.elapsed().as_millis() as u64;
            let final_text = cleaned.as_deref().map_err(|e| *e).and_then(|s| {
                let compact = normalized(s);
                if compact.chars().count() > 2048 {
                    Err("oversized")
                } else if compact.is_empty() {
                    Err("empty")
                } else {
                    Ok(s)
                }
            });
            record("_cleaned", final_text, final_ms);
        }
        record("", hypothesis, ms);
        elapsed_ms += ms;
        if i == 0 || (i + 1) % 5 == 0 {
            eprintln!("validation completed {} clips in {elapsed_ms} ms", i + 1);
        }
    }
    let scores = groups
        .iter_mut()
        // Suppress small native-speaker subgroups, including mixed clips.
        .filter(|(_, m)| m.speakers.is_empty() || m.speakers.len() >= 3)
        .map(|(k, v)| (k, v.summary()))
        .collect::<BTreeMap<_, _>>();
    let report = json!({"short_windows":std::env::var_os("SOOR_VALIDATE_SHORT_WINDOWS").is_some(),"conversation":conversation,"vocabulary_size":entries.len(),"retry":std::env::var_os("SOOR_VALIDATE_RETRY").is_some(),"load_ms":load_ms,"peak_rss_mib":peak_mib(),"hints":hints,"enhance":enhance,"groups":scores});
    let mut output = File::options()
        .create_new(true)
        .write(true)
        .open(std::env::var_os("SOOR_VALIDATION_RESULT").unwrap())
        .unwrap();
    writeln!(output, "{report}").unwrap();
}

#[test]
fn khmer_validation_counts_failures_and_marks() {
    assert_eq!(normalized(" កុំ។ A!\u{200b}"), "កុំa");
    let mut metrics = Metrics::default();
    let row: Sample = serde_json::from_value(json!({"wav":"sample.wav","reference":"កុំ"})).unwrap();
    metrics.record("កុំ", None, 200, &row, 1000);
    metrics.record("កុំ", Some("កុំ។"), 100, &row, 1000);
    let result = metrics.summary();
    assert_eq!(result["cer"], 0.5);
    assert_eq!(result["decode_failures"], 1);
    assert_eq!(result["rtf"], 0.15);
    assert!(result.to_string().is_ascii());
}

#[test]
fn khmer_validation_noise_is_repeatable() {
    let mut a = vec![0.2; 16000];
    let mut b = a.clone();
    add_noise(&mut a);
    add_noise(&mut b);
    assert_eq!(a, b);
    let power = a.iter().map(|v| (v - 0.2).powi(2)).sum::<f32>() / a.len() as f32;
    assert!((10. * (0.04 / power).log10() - 15.).abs() < 0.2);
}

fn mixed_reference(reference: &str) -> bool {
    reference.contains(|c: char| c.is_ascii_alphabetic())
        && reference.contains(|c: char| matches!(c, '\u{1780}'..='\u{17b3}'))
}

#[test]
fn khmer_validation_identifies_mixed_references_without_using_predictions() {
    assert!(mixed_reference("បងsend"));
    assert!(!mixed_reference("បង 12"));
    assert!(!mixed_reference("English ១២"));
}

#[test]
fn khmer_native_metrics_weight_each_speaker_equally_and_count_failures() {
    let mut row: Sample = serde_json::from_value(json!({
        "wav":"sample.wav", "reference":"ទៅ កំពត", "focus":"កំពត",
        "participant":1, "domain":"address"
    }))
    .unwrap();
    let mut metrics = Metrics::default();
    for _ in 0..3 {
        metrics.record("ទៅកំពត", Some("ទៅ កំពត។"), 100, &row, 1000);
    }
    row.participant = Some(2);
    metrics.record("ទៅកំពត", None, 200, &row, 1000);
    let result = metrics.summary();
    assert_eq!(result["speaker_mean_cer"], 0.5);
    assert_eq!(result["cer"], 0.25);
    assert_eq!(result["target_hits"], 3);
    assert_eq!(result["targets"], 4);
    assert!(!result.to_string().contains("sample"));
    assert!(result.to_string().is_ascii());
}
