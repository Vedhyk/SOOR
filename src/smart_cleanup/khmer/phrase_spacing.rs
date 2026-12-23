//! Opt-in phrase-level spacing for long unspaced Khmer runs (Labs › Khmer
//! phrase spacing). Uses `icu_segmenter`'s compiled Khmer dictionary to find
//! word boundaries, merges shattered out-of-vocabulary syllables, and inserts
//! ASCII spaces only at natural phrase/clause breaks instead of between every
//! word.

use icu_segmenter::WordSegmenter;
use regex::Regex;
use std::sync::LazyLock;

const MIN_RUN_CHARS: usize = 20;
const MIN_PHRASE_BEFORE_OPENER: usize = 6;
const MIN_PHRASE_BEFORE_LONG_NOUN: usize = 6;
const LONG_NOUN_CHARS: usize = 8;
const MAX_PHRASE_CHARS: usize = 22;

static KHMER_RUN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\x{1780}-\x{17d3}\x{17dd}]+").unwrap());

const PHRASE_OPENERS: &[&str] = &[
    "ឱ្យ",
    "ឲ្យ",
    "ព្រោះ",
    "ដើម្បី",
    "សម្រាប់",
    "ដែល",
    "ប៉ុន្តែ",
    "ហើយ",
    "នៅពេល",
    "កាលពី",
    "ប្រសិនបើ",
    "ទោះបី",
    "ដោយ",
    "ជាមួយ",
    "មុន",
    "បន្ទាប់",
    "ក្រោយ",
    "ចាប់ពី",
    "រហូតដល់",
    "និង",
];

// Prefix openers that ICU sometimes fuses onto the following noun/clause
// (for example, `និងកីឡា`).
const FUSED_OPENERS: &[&str] = &["និង", "សម្រាប់", "ដើម្បី", "ព្រោះ", "នៅពេល", "កាលពី", "ប៉ុន្តែ"];

// Clause/location openers that trigger a break only after a fuller phrase.
const LONG_CLAUSE_OPENERS: &[&str] = &[
    "នៅ",
    "ថ្ងៃនេះ",
    "ថ្ងៃស្អែក",
    "ម្សិលមិញ",
    "ប៉ុន្តែ",
    "ទោះបីជា",
    "បាន",
    "ត្រូវ",
    "សូម",
];

// Avoid splitting right before trailing particles, time-of-day words, or
// sentence modifiers.
const TIGHT_SUFFIXES: &[&str] = &[
    "នេះ",
    "នោះ",
    "ហើយ",
    "ដែរ",
    "ផង",
    "ទេ",
    "ៗ",
    "។",
    "៕",
    "៖",
    "ជានិច្ច",
    "ណាស់",
    "ពេក",
    "បន្តិច",
    "វិញ",
    "មកវិញ",
    "រសៀល",
    "ព្រឹក",
    "ល្ងាច",
    "យប់",
];

// Short standalone Khmer words that must not be glued onto neighbors when
// rejoining shattered OOV syllables.
const KNOWN_SHORT: &[&str] = &[
    "ឱ្យ",
    "ឲ្យ",
    "បង",
    "អូន",
    "ថា",
    "នៅ",
    "ជា",
    "ឬ",
    "ពី",
    "ទៅ",
    "មក",
    "បាន",
    "មាន",
    "និង",
    "តែ",
    "ក៏",
    "ដ៏",
    "គឺ",
    "ដល់",
    "លើ",
    "ក្រោម",
    "មុន",
    "ល្អ",
    "មួយ",
    "ពីរ",
    "បី",
];

fn is_punct_token(token: &str) -> bool {
    matches!(token, "។" | "៕" | "៖" | "ៗ")
}

/// Rejoins consecutive short fragments not in `KNOWN_SHORT` so out-of-vocabulary
/// spellings like `ជម្រុញ` (`ជ` + `ម្រុ` + `ញ`) are never broken with spaces.
fn merge_broken_syllables<'a>(raw_words: &'a [&'a str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(raw_words.len());
    let mut i = 0;
    while i < raw_words.len() {
        let w = raw_words[i];
        if KNOWN_SHORT.contains(&w) {
            out.push(w.to_owned());
            i += 1;
            continue;
        }
        if w.chars().count() <= 2 && !is_punct_token(w) {
            let mut buf = String::from(w);
            i += 1;
            while i < raw_words.len()
                && !KNOWN_SHORT.contains(&raw_words[i])
                && raw_words[i].chars().count() <= 4
            {
                buf.push_str(raw_words[i]);
                i += 1;
            }
            if let Some(prev) = out.last_mut()
                && buf.chars().count() <= 2
            {
                prev.push_str(&buf);
            } else {
                out.push(buf);
            }
            continue;
        }
        out.push(w.to_owned());
        i += 1;
    }
    out
}

fn is_phrase_opener(word: &str, prev_len: usize) -> bool {
    if PHRASE_OPENERS.contains(&word) && prev_len >= MIN_PHRASE_BEFORE_OPENER {
        return true;
    }
    if LONG_CLAUSE_OPENERS.contains(&word) && prev_len >= MIN_PHRASE_BEFORE_OPENER {
        return true;
    }
    prev_len >= MIN_PHRASE_BEFORE_OPENER && FUSED_OPENERS.iter().any(|p| word.starts_with(p))
}

fn has_any_opener(word: &str) -> bool {
    PHRASE_OPENERS.contains(&word)
        || LONG_CLAUSE_OPENERS.contains(&word)
        || FUSED_OPENERS.iter().any(|p| word.starts_with(p))
}

fn space_khmer_run(run: &str) -> String {
    if run.chars().count() < MIN_RUN_CHARS {
        return run.to_owned();
    }
    let seg = WordSegmenter::new_dictionary(Default::default());
    let boundaries: Vec<usize> = seg.segment_str(run).collect();
    if boundaries.len() <= 2 {
        return run.to_owned();
    }
    let raw_words: Vec<&str> = boundaries
        .windows(2)
        .filter_map(|w| run.get(w[0]..w[1]))
        .filter(|s| !s.is_empty())
        .collect();
    if raw_words.len() <= 1 {
        return run.to_owned();
    }
    let words = merge_broken_syllables(&raw_words);
    if words.len() <= 1 {
        return run.to_owned();
    }

    let mut phrases: Vec<String> = vec![words[0].clone()];
    for i in 1..words.len() {
        let w = &words[i];
        let prev_len = phrases.last().map_or(0, |p| p.chars().count());
        let w_len = w.chars().count();
        let is_tight = TIGHT_SUFFIXES.contains(&w.as_str());
        let is_long_noun = w_len >= LONG_NOUN_CHARS && !is_tight;
        let next_is_long = i + 1 < words.len() && words[i + 1].chars().count() >= LONG_NOUN_CHARS;
        let next_is_opener = i + 1 < words.len() && has_any_opener(&words[i + 1]);

        let break_before_opener = is_phrase_opener(w, prev_len);
        let break_before_long_noun = is_long_noun && prev_len >= MIN_PHRASE_BEFORE_LONG_NOUN;
        let break_on_max_len = prev_len >= MAX_PHRASE_CHARS
            && w_len >= 3
            && !is_tight
            && !next_is_long
            && !next_is_opener;

        if break_before_opener || break_before_long_noun || break_on_max_len {
            phrases.push(w.clone());
        } else if let Some(last) = phrases.last_mut() {
            last.push_str(w);
        }
    }
    phrases
        .into_iter()
        .map(|p| p.replace("ហើយប៉ុន្តែ", "ហើយ ប៉ុន្តែ"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn apply_segment(segment: &str) -> String {
    if segment.is_ascii() || !KHMER_RUN.is_match(segment) {
        return segment.to_owned();
    }
    let mut out = String::with_capacity(segment.len() + 8);
    let mut pos = 0;
    for m in KHMER_RUN.find_iter(segment) {
        out.push_str(&segment[pos..m.start()]);
        out.push_str(&space_khmer_run(m.as_str()));
        pos = m.end();
    }
    out.push_str(&segment[pos..]);
    out
}

/// Inserts natural phrase-level spaces into long unspaced Khmer runs while
/// leaving short phrases, already-spaced text, URLs, emails, inline code, and
/// quoted literals untouched.
pub(crate) fn apply(input: &str) -> String {
    if input.is_ascii() || !input.chars().any(super::thai_bleed::is_khmer) {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len() + 8);
    let mut pos = 0;
    for literal in super::LITERAL.find_iter(input) {
        out.push_str(&apply_segment(&input[pos..literal.start()]));
        out.push_str(literal.as_str());
        pos = literal.end();
    }
    out.push_str(&apply_segment(&input[pos..]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_user_example_at_phrase_boundaries() {
        assert_eq!(
            apply("ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋានឱ្យស្រស់បំព្រងជានិច្ច។"),
            "ចូលរួមជម្រុញថែរក្សា បរិស្ថាន រមណីយដ្ឋាន ឱ្យស្រស់បំព្រងជានិច្ច។"
        );
    }

    #[test]
    fn spaces_common_khmer_sentences_naturally() {
        for (raw, expected) in [
            (
                "ពេលនេះគាត់កំពុងសួររកភស្តុតាងព្រោះគាត់អាចនឹងមិនបានឃើញ",
                "ពេលនេះគាត់កំពុងសួររក ភស្តុតាង ព្រោះគាត់អាចនឹងមិនបានឃើញ",
            ),
            (
                "ខ្ញុំចង់ទៅផ្សារទិញបន្លែនិងផ្លែឈើនៅពេលល្ងាច។",
                "ខ្ញុំចង់ទៅផ្សារទិញបន្លែ និងផ្លែឈើ នៅពេលល្ងាច។",
            ),
            (
                "សូមផ្ញើរបាយការណ៍ប្រចាំខែឱ្យខ្ញុំមុនម៉ោងប្រាំល្ងាច។",
                "សូមផ្ញើរបាយការណ៍ ប្រចាំខែ ឱ្យខ្ញុំ មុនម៉ោងប្រាំល្ងាច។",
            ),
            (
                "អរគុណច្រើនសម្រាប់ការជួយគាំទ្រនិងសហការកន្លងមក។",
                "អរគុណច្រើន សម្រាប់ការជួយគាំទ្រ និងសហការកន្លងមក។",
            ),
        ] {
            assert_eq!(apply(raw), expected);
        }
    }

    #[test]
    fn corpus_scores_at_least_95_percent_exact_match() {
        let cases: &[(&str, &str)] = &[
            (
                "ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋានឱ្យស្រស់បំព្រងជានិច្ច។",
                "ចូលរួមជម្រុញថែរក្សា បរិស្ថាន រមណីយដ្ឋាន ឱ្យស្រស់បំព្រងជានិច្ច។",
            ),
            (
                "ពេលនេះគាត់កំពុងសួររកភស្តុតាងព្រោះគាត់អាចនឹងមិនបានឃើញ",
                "ពេលនេះគាត់កំពុងសួររក ភស្តុតាង ព្រោះគាត់អាចនឹងមិនបានឃើញ",
            ),
            (
                "ខ្ញុំចង់ទៅផ្សារទិញបន្លែនិងផ្លែឈើនៅពេលល្ងាច។",
                "ខ្ញុំចង់ទៅផ្សារទិញបន្លែ និងផ្លែឈើ នៅពេលល្ងាច។",
            ),
            (
                "សូមផ្ញើរបាយការណ៍ប្រចាំខែឱ្យខ្ញុំមុនម៉ោងប្រាំល្ងាច។",
                "សូមផ្ញើរបាយការណ៍ ប្រចាំខែ ឱ្យខ្ញុំ មុនម៉ោងប្រាំល្ងាច។",
            ),
            (
                "ក្រសួងអប់រំយុវជននិងកីឡាបានប្រកាសលទ្ធផលប្រឡងបាក់ឌុប។",
                "ក្រសួងអប់រំយុវជន និងកីឡា បានប្រកាសលទ្ធផលប្រឡងបាក់ឌុប។",
            ),
            (
                "អរគុណច្រើនសម្រាប់ការជួយគាំទ្រនិងសហការកន្លងមក។",
                "អរគុណច្រើន សម្រាប់ការជួយគាំទ្រ និងសហការកន្លងមក។",
            ),
            (
                "សួស្តីបងថ្ងៃនេះយើងមានប្រជុំម៉ោងបីរសៀលនៅភ្នំពេញ។",
                "សួស្តីបង ថ្ងៃនេះយើងមានប្រជុំម៉ោងបីរសៀល នៅភ្នំពេញ។",
            ),
            (
                "សូមស្វាគមន៍មកកាន់ប្រាសាទអង្គរវត្តដែលជាសម្បត្តិបេតិកភណ្ឌពិភពលោក។",
                "សូមស្វាគមន៍មកកាន់ ប្រាសាទអង្គរវត្ត ដែលជាសម្បត្តិ បេតិកភណ្ឌពិភពលោក។",
            ),
            (
                "យើងត្រូវខិតខំរៀនសូត្រដើម្បីអភិវឌ្ឍចំណេះដឹងនិងជំនាញសម្រាប់អនាគត។",
                "យើងត្រូវខិតខំ រៀនសូត្រ ដើម្បីអភិវឌ្ឍ ចំណេះដឹង និងជំនាញ សម្រាប់អនាគត។",
            ),
            (
                "សូម ផ្ញើ invoice ឱ្យ client ផង។ អរគុណ ច្រើន",
                "សូម ផ្ញើ invoice ឱ្យ client ផង។ អរគុណ ច្រើន",
            ),
            ("សួស្ដីបង សុខសប្បាយទេ?", "សួស្ដីបង សុខសប្បាយទេ?"),
            ("ថ្ងៃទីសាមសិបមួយខែមេសា", "ថ្ងៃទីសាមសិបមួយខែមេសា"),
            (
                "សូមបើក https://example.org/ចូលរួមជម្រុញថែរក្សាបរិស្ថាន ដើម្បីមើល។",
                "សូមបើក https://example.org/ចូលរួមជម្រុញថែរក្សាបរិស្ថាន ដើម្បីមើល។",
            ),
            (
                "សាក `ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន` ឥឡូវ។",
                "សាក `ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន` ឥឡូវ។",
            ),
            (
                "«ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន»",
                "«ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន»",
            ),
            (
                "hello world from soor desktop",
                "hello world from soor desktop",
            ),
        ];
        let mut passed = 0;
        let mut misses = Vec::new();
        for &(raw, expected) in cases {
            let actual = apply(raw);
            if actual == expected {
                passed += 1;
            } else {
                misses.push((raw, actual, expected));
            }
        }
        let pct = (passed as f64 / cases.len() as f64) * 100.0;
        assert!(
            pct >= 95.0,
            "phrase spacing corpus {passed}/{} ({pct:.1}%) below 95%: {misses:#?}",
            cases.len()
        );
    }

    #[test]
    fn preserves_already_spaced_short_and_literal_text() {
        for s in [
            "សូម ផ្ញើ invoice ឱ្យ client ផង។ អរគុណ ច្រើន",
            "សួស្ដីបង សុខសប្បាយទេ?",
            "ថ្ងៃទីសាមសិបមួយខែមេសា",
            "សូមបើក https://example.org/ចូលរួមជម្រុញថែរក្សាបរិស្ថាន ដើម្បីមើល។",
            "សាក `ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន` ឥឡូវ។",
            "«ចូលរួមជម្រុញថែរក្សាបរិស្ថានរមណីយដ្ឋាន»",
            "hello world",
        ] {
            assert_eq!(apply(s), s);
        }
    }
}
