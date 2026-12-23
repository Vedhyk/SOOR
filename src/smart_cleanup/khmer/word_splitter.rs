//! Offline Khmer word splitter for SOOR using a linear-chain CRF + Viterbi
//! decoder over Khmer character clusters (KCC).
//!
//! Model weights in `resources/khmer/word_model.json.gz` are derived from
//! `khmer-nltk 1.6` (Apache License 2.0, `sklearn_crf_ner_10000`) pruned at
//! `|w| >= 0.05`. The model is decompressed and parsed lazily on first use so
//! SOOR startup time is unaffected.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::GzDecoder;
use serde::Deserialize;

const MODEL_BYTES: &[u8] = include_bytes!("../../../resources/khmer/word_model.json.gz");

#[derive(Deserialize)]
struct RawModel {
    transitions: [f32; 4],
    weights: HashMap<String, f32>,
}

struct WordModel {
    /// `[go_go, go_start, start_go, start_start]`
    transitions: [f32; 4],
    weights: HashMap<String, f32>,
}

static MODEL: OnceLock<WordModel> = OnceLock::new();

fn load_model() -> &'static WordModel {
    MODEL.get_or_init(|| {
        let mut decoder = GzDecoder::new(MODEL_BYTES);
        let mut json = String::with_capacity(MODEL_BYTES.len() * 4);
        decoder
            .read_to_string(&mut json)
            .expect("embedded SOOR Khmer word model gzip is valid");
        let raw: RawModel =
            serde_json::from_str(&json).expect("embedded SOOR Khmer word model JSON is valid");
        WordModel {
            transitions: raw.transitions,
            weights: raw.weights,
        }
    })
}

fn is_consonant_or_indep_vowel(c: char) -> bool {
    matches!(c, '\u{1780}'..='\u{17b3}')
}

fn is_dependent_vowel(c: char) -> bool {
    matches!(c, '\u{17b4}'..='\u{17c8}')
}

const SUBSCRIPT: char = '\u{17d2}';

fn is_diacritic(c: char) -> bool {
    matches!(c, '\u{17c9}'..='\u{17d0}')
}

fn is_symbol(c: char) -> bool {
    matches!(
        c,
        '\u{17d4}'
            | '\u{17d5}'
            | '\u{17d7}'
            | '\u{17d8}'
            | '\u{17d9}'
            | '\u{17da}'
            | '\u{17db}'
            | ','
            | '.'
            | '?'
            | ' '
    )
}

fn is_number(c: char) -> bool {
    matches!(c, '\u{17e0}'..='\u{17e9}' | '0'..='9')
}

fn is_khmer_unit(c: char) -> bool {
    ('\u{1780}'..='\u{17ff}').contains(&c) || is_symbol(c) || ('\u{19e0}'..='\u{19ff}').contains(&c)
}

fn starts_cluster(c: char) -> bool {
    !is_khmer_unit(c)
        || is_consonant_or_indep_vowel(c)
        || is_symbol(c)
        || is_number(c)
        || ('\u{19e0}'..='\u{19ff}').contains(&c)
}

/// Splits a space-free text run into Khmer character clusters (KCC).
/// Runs of digits and runs of non-Khmer scripts remain grouped together.
fn clusters(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(chars.len());
    let mut start_byte = 0;
    for (idx, &(_, c)) in chars.iter().enumerate() {
        let next = chars.get(idx + 1).map(|&(_, ch)| ch);
        if !is_khmer_unit(c) && next.is_some_and(|n| n != ' ' && !is_khmer_unit(n)) {
            continue;
        }
        if is_number(c) && next.is_some_and(is_number) {
            continue;
        }
        let end_cluster = !is_khmer_unit(c)
            || next.is_none()
            || next == Some(' ')
            || (next.is_some_and(starts_cluster) && c != SUBSCRIPT);
        if end_cluster {
            let end_byte = chars.get(idx + 1).map_or(text.len(), |&(b, _)| b);
            out.push(&text[start_byte..end_byte]);
            start_byte = end_byte;
        }
    }
    out
}

fn char_type(c: char) -> &'static str {
    if c.is_ascii_alphanumeric() {
        "NS"
    } else if is_consonant_or_indep_vowel(c) {
        "C"
    } else if is_dependent_vowel(c) {
        "W"
    } else if is_number(c) {
        "NS"
    } else if c == SUBSCRIPT {
        "S"
    } else if is_diacritic(c) {
        "D"
    } else {
        "NS"
    }
}

fn cluster_type<'a>(cluster: &str, buf: &'a mut String) -> &'a str {
    let len = cluster.chars().count();
    if len == 1 {
        let c = cluster.chars().next().unwrap();
        char_type(c)
    } else {
        use std::fmt::Write;
        buf.clear();
        let _ = write!(buf, "K{len}");
        buf.as_str()
    }
}

fn is_no_space(cluster: &str) -> bool {
    cluster.chars().next().is_some_and(|c| char_type(c) == "NS")
}

fn add_feature(model: &WordModel, key: &str, sum: &mut f32) {
    if let Some(&w) = model.weights.get(key) {
        *sum += w;
    }
}

fn cluster_score(
    model: &WordModel,
    k: &[&str],
    i: usize,
    key: &mut String,
    tbuf: &mut String,
) -> f32 {
    let n = k.len();
    let mut sum = 0.0_f32;

    macro_rules! feat {
        ($prefix:literal $(, $s:expr)+) => {{
            key.clear();
            key.push_str($prefix);
            $(key.push_str($s);)+
            add_feature(model, key, &mut sum);
        }};
    }

    feat!("kcc:", k[i]);
    key.clear();
    key.push_str("t:");
    key.push_str(cluster_type(k[i], tbuf));
    add_feature(model, key, &mut sum);
    if is_no_space(k[i]) {
        add_feature(model, "ns", &mut sum);
    }

    if i >= 1 {
        feat!("kcc[-1]:", k[i - 1]);
        key.clear();
        key.push_str("kcc[-1]t:");
        key.push_str(cluster_type(k[i - 1], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[-1:0]:", k[i - 1], k[i]);
        if is_no_space(k[i - 1]) {
            add_feature(model, "ns-1", &mut sum);
        }
    } else {
        add_feature(model, "BOS", &mut sum);
    }

    if i >= 2 {
        feat!("kcc[-2]:", k[i - 2]);
        key.clear();
        key.push_str("kcc[-2]t:");
        key.push_str(cluster_type(k[i - 2], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[-2:-1]:", k[i - 2], k[i - 1]);
        feat!("kcc[-2:0]:", k[i - 2], k[i - 1], k[i]);
    }

    if i >= 3 {
        feat!("kcc[-3]:", k[i - 3]);
        key.clear();
        key.push_str("kcc[-3]t:");
        key.push_str(cluster_type(k[i - 3], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[-3:0]:", k[i - 3], k[i - 2], k[i - 1], k[i]);
        feat!("kcc[-3:-1]:", k[i - 3], k[i - 2], k[i - 1]);
        feat!("kcc[-3:-2]:", k[i - 3], k[i - 2]);
    }

    if i + 1 < n {
        feat!("kcc[+1]:", k[i + 1]);
        key.clear();
        key.push_str("kcc[+1]t:");
        key.push_str(cluster_type(k[i + 1], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[+1:0]:", k[i], k[i + 1]);
        if is_no_space(k[i + 1]) {
            add_feature(model, "ns+1", &mut sum);
        }
    } else {
        add_feature(model, "EOS", &mut sum);
    }

    if i + 2 < n {
        feat!("kcc[+2]:", k[i + 2]);
        key.clear();
        key.push_str("kcc[+2]t:");
        key.push_str(cluster_type(k[i + 2], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[+1:+2]:", k[i + 1], k[i + 2]);
        feat!("kcc[0:+2]:", k[i], k[i + 1], k[i + 2]);
        if is_no_space(k[i + 2]) {
            add_feature(model, "ns+2", &mut sum);
        }
    }

    if i + 3 < n {
        feat!("kcc[+3]:", k[i + 3]);
        key.clear();
        key.push_str("kcc[+3]t:");
        key.push_str(cluster_type(k[i + 3], tbuf));
        add_feature(model, key, &mut sum);
        feat!("kcc[+2:+3]:", k[i + 2], k[i + 3]);
        feat!("kcc[+1:+3]:", k[i + 1], k[i + 2], k[i + 3]);
        feat!("kcc[0:+3]:", k[i], k[i + 1], k[i + 2], k[i + 3]);
    }

    sum
}

/// Splits a single space-free Khmer run into words via Viterbi decoding.
pub(crate) fn split_run(run: &str) -> Vec<String> {
    let k = clusters(run);
    if k.len() < 2 {
        return k.into_iter().map(str::to_owned).collect();
    }
    let model = load_model();
    let [go_go, go_start, start_go, start_start] = model.transitions;
    let mut key = String::with_capacity(64);
    let mut tbuf = String::with_capacity(8);

    let first_favour = cluster_score(model, &k, 0, &mut key, &mut tbuf);
    let mut go = 0.0_f32;
    let mut start = first_favour;
    let mut back: Vec<(bool, bool)> = Vec::with_capacity(k.len() - 1);

    for i in 1..k.len() {
        let x = cluster_score(model, &k, i, &mut key, &mut tbuf);
        let a = go + go_go;
        let b = start + start_go;
        let c = go + go_start;
        let d = start + start_start;
        back.push((b > a, d > c));
        go = a.max(b);
        start = c.max(d) + x;
    }

    let mut is_start = start > go;
    let mut starts = vec![false; k.len()];
    for i in (1..k.len()).rev() {
        starts[i] = is_start;
        is_start = if is_start {
            back[i - 1].1
        } else {
            back[i - 1].0
        };
    }

    let mut words = vec![k[0].to_owned()];
    for i in 1..k.len() {
        if starts[i] {
            words.push(k[i].to_owned());
        } else if let Some(last) = words.last_mut() {
            last.push_str(k[i]);
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_oov_and_compound_khmer_accurately() {
        assert_eq!(
            split_run("ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋានឱ្យស្រស់បំព្រងជានិច្ច។"),
            vec![
                "ចូលរួម",
                "ជម្រុញ",
                "ថែរក្សា",
                "បរិស្ថាន",
                "រមណីយដ្ឋាន",
                "ឱ្យ",
                "ស្រស់បំព្រង",
                "ជានិច្ច",
                "។",
            ]
        );
        assert_eq!(
            split_run("ក្រសួងអប់រំយុវជននិងកីឡាបានប្រកាសលទ្ធផលប្រឡងបាក់ឌុប។"),
            vec![
                "ក្រសួង",
                "អប់រំ",
                "យុវជន",
                "និង",
                "កីឡា",
                "បាន",
                "ប្រកាស",
                "លទ្ធផល",
                "ប្រឡង",
                "បាក់ឌុប",
                "។",
            ]
        );
    }
}
