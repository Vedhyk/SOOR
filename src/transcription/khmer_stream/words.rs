//! Word-level timestamp alignment for streaming transducer outputs.
//! Splits Khmer runs with SOOR's offline CRF `word_splitter` while keeping
//! punctuation attached to the preceding word.

use crate::smart_cleanup::khmer::word_splitter;

pub(crate) const MAX_TOKEN_SECONDS: f64 = 0.2;
pub(crate) const FRAME_SECONDS: f64 = 0.04;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TimedWord {
    pub(crate) text: String,
    pub(crate) start: f64,
    pub(crate) end: f64,
}

#[inline]
fn is_khmer(c: char) -> bool {
    ('\u{1780}'..='\u{17ff}').contains(&c) || ('\u{19e0}'..='\u{19ff}').contains(&c)
}

#[inline]
fn is_punct(c: char) -> bool {
    matches!(
        c,
        '.' | ','
            | '!'
            | '?'
            | ';'
            | ':'
            | '។'
            | '៕'
            | '៖'
            | 'ៗ'
            | '('
            | ')'
            | '['
            | ']'
            | '"'
            | '\''
            | '“'
            | '”'
            | '«'
            | '»'
    )
}

#[inline]
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn char_times(tokens: &[(&str, f64)], start: f64, end: f64) -> (Vec<char>, Vec<f64>, Vec<f64>) {
    let mut chars = Vec::new();
    let mut begins = Vec::new();
    let mut ends = Vec::new();
    let mut prev = start;
    for &(piece, raw_t) in tokens {
        let t = raw_t.max(prev).min(end);
        let mut t0 = prev.max(t - MAX_TOKEN_SECONDS);
        if t0 >= t {
            t0 = start.max(t - FRAME_SECONDS);
        }
        let text = piece.replace('▁', " ");
        let n = text.chars().filter(|&c| c != ' ').count().max(1);
        let mut i = 0usize;
        for c in text.chars() {
            chars.push(c);
            if c == ' ' {
                begins.push(t0);
                ends.push(t0);
                continue;
            }
            begins.push(t0 + (t - t0) * i as f64 / n as f64);
            i += 1;
            ends.push(t0 + (t - t0) * i as f64 / n as f64);
        }
        prev = t;
    }
    (chars, begins, ends)
}

fn script_spans(chars: &[char]) -> Vec<(usize, usize, bool)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut kind: Option<bool> = None;
    for (i, &c) in chars.iter().chain(std::iter::once(&' ')).enumerate() {
        if c.is_whitespace() {
            if let Some(a) = start {
                out.push((a, i, kind.unwrap_or(false)));
            }
            start = None;
            kind = None;
            continue;
        }
        let k = (!is_punct(c)).then(|| is_khmer(c));
        if start.is_none() {
            start = Some(i);
            kind = k;
        } else if let (Some(kk), Some(cur)) = (k, kind)
            && kk != cur
        {
            out.push((start.unwrap(), i, cur));
            start = Some(i);
            kind = Some(kk);
        } else if kind.is_none() {
            kind = k;
        }
    }
    out
}

fn split_khmer_keep_punct(text: &str) -> Vec<String> {
    let parts = word_splitter::split_run(text);
    if parts.is_empty() || parts.concat() != text {
        return vec![text.to_owned()];
    }
    let mut words: Vec<String> = Vec::new();
    let mut lead = String::new();
    for p in parts {
        if p.chars().all(is_punct) {
            if let Some(last) = words.last_mut() {
                last.push_str(&p);
            } else {
                lead.push_str(&p);
            }
        } else if !lead.is_empty() {
            words.push(format!("{lead}{p}"));
            lead.clear();
        } else {
            words.push(p);
        }
    }
    if !lead.is_empty() {
        words.push(lead);
    }
    words
}

/// Aligns emitted token timestamps onto Khmer and Latin words.
pub(crate) fn build_words(tokens: &[(&str, f64)], start: f64, end: f64) -> Vec<TimedWord> {
    if tokens.is_empty() {
        return Vec::new();
    }
    let end = end.max(start + FRAME_SECONDS);
    let (chars, begins, ends) = char_times(tokens, start, end);
    let mut out = Vec::new();
    for (a, b, khmer) in script_spans(&chars) {
        let text: String = chars[a..b].iter().collect();
        let parts = if khmer {
            split_khmer_keep_punct(&text)
        } else {
            vec![text]
        };
        let mut cursor = a;
        for part in parts {
            let len = part.chars().count();
            let j = cursor + len;
            let ws = begins[cursor];
            let we = ends[j - 1].max(ws + 0.01);
            out.push(TimedWord {
                text: part,
                start: round2(ws),
                end: round2(we),
            });
            cursor = j;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_khmer_and_latin_tokens_with_crf_word_splitter() {
        let tokens = [
            ("▁សួស្តី", 0.40),
            ("ខ្ញុំ", 0.72),
            ("ឈ្មោះ", 1.00),
            ("▁SOOR", 1.32),
            ("។", 1.40),
        ];
        let words = build_words(&tokens, 0.0, 1.5);
        let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, vec!["សួស្តី", "ខ្ញុំ", "ឈ្មោះ", "SOOR។"]);
        assert!(words.windows(2).all(|w| w[0].start <= w[1].start));
        assert!(words.iter().all(|w| w.end >= w.start));
    }
}
