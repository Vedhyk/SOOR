//! Conservative final pass for the Khmer shortcut. No model, files or network.
mod format;
pub(crate) mod phrase_spacing;
pub(crate) mod thai_bleed;
pub(crate) mod word_splitter;

use crate::dictation::vocabulary::{KHMER_TERMS, VocabularyEntry};
use regex::Regex;
use std::{collections::HashMap, sync::LazyLock};

#[cfg(any(target_os = "macos", test))]
pub(crate) fn protected_quantity(word: &str) -> bool {
    format::protected(word)
}

// Leave address tokens and inline code intact, including mixed-script paths.
static LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)"[^"\n]*"|“[^”\n]*”|«[^»\n]*»|`[^`\n]*`|(?:https?://|www\.)\S+|\S+@\S+"#)
        .unwrap()
});
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\x{1780}-\x{17d3}\x{17dd}]+").unwrap());

// Curated, distinctive Khmer spellings of English terms the Khmer models
// restore. Keep entries long enough to avoid matching ordinary Khmer words.
pub(crate) const KHMER_ENGLISH_TERMS: &[(&str, &str)] = &[
    ("microphone", "មីក្រូហ្វូន"),
    ("microphone", "ម៉ៃក្រូហ្វូន"),
    ("microphone", "ម៉ាយក្រូហ្វូន"),
    ("microphone", "ម៉ីក្រូហ្វូន"),
    ("accessibility", "អាសេស៊ីប៊ីលីធី"),
    ("accessibility", "អាក់សេស៊ីប៊ីលីធី"),
    ("accessibility", "អេសេស៊ីប៊ីលីធី"),
    ("permission", "ភើមីសសិន"),
    ("permission", "ផឺមីសសិន"),
    ("permission", "ភឺមីសសិន"),
    ("permission", "ភើមិសសិន"),
    ("signature", "ស៊ីញ៉ាឆ័រ"),
    ("signature", "ស៊ីញ៉ាទួរ"),
    ("settings", "សេតធីង"),
    ("settings", "សែតធីង"),
    ("settings", "សេតទីង"),
    ("system", "ស៊ីស្ទឹម"),
    ("system", "ស៊ីស្ទេម"),
    ("audio", "អូឌីយ៉ូ"),
    ("audio", "អូឌីអូ"),
    ("keyboard", "ឃីប៊ូដ"),
    ("shortcut", "សតខាត់"),
    ("shortcut", "សតខាត"),
    ("update", "អាប់ដេត"),
    ("download", "ដោនឡូត"),
    ("install", "អ៊ីនស្តល"),
    ("install", "អ៊ីនស្តត"),
    ("version", "វើសិន"),
    ("version", "វឺសិន"),
    ("version", "វ៉ឺសិន"),
    ("error", "អ៊ែរ៉រ"),
    ("error", "អេរ៉រ"),
    ("server", "សឺវើ"),
    ("server", "ស៊ែរវើ"),
    ("server", "សេវឺ"),
    ("model", "ម៉ូដែល"),
    ("model", "ម៉ូឌែល"),
    ("engine", "អេនជីន"),
    ("engine", "អង់ជីន"),
    ("history", "ហ៊ីស្តូរី"),
    ("history", "ហ៊ីស្តរី"),
    ("meeting", "មីទីង"),
    ("meeting", "មីតធីង"),
    ("invoice", "អ៊ីនវ៉ូយ"),
    ("invoice", "អ៊ីនវយ"),
    ("payment", "បេម៉ិន"),
    ("payment", "បេមេន"),
    ("GitHub", "ហ្គីតហាប់"),
    ("GitHub", "ហ្គីតហប់"),
    ("GitHub", "ហ្គិតហាប់"),
    ("git", "ហ្គីត"),
    ("commit", "ខមមីត"),
    ("commit", "កុមមីត"),
    ("repository", "រីប៉ូស៊ីថរី"),
    ("repository", "រីផូស៊ីថរី"),
    ("terminal", "ថឺមីណល"),
    ("terminal", "តឺមីណល"),
    ("terminal", "ទឺមីណល"),
    ("interface", "អ៊ីនធឺហ្វេស"),
    ("interface", "អ៊ីនធើហ្វេស"),
    ("application", "អាប់ភ្លីខេសិន"),
    ("application", "អេបភ្លីខេសិន"),
    ("screenshot", "ស្គ្រីនសុត"),
    ("screenshot", "ស្គ្រីនឈូត"),
    ("notification", "ណូទីហ្វីខេសិន"),
    ("architecture", "អាគីតេចឺ"),
    ("architecture", "អាគីតេកឆ័រ"),
    ("function", "ហ្វាំងសិន"),
    ("function", "ហ្វង់សិន"),
    ("component", "កុមផូណិន"),
    ("component", "កុមពូណិន"),
    ("memory", "មេម៉ូរី"),
    ("memory", "មេមរី"),
    ("processor", "ប្រូសេសឺ"),
    ("processor", "ប្រូសេសស័រ"),
    ("performance", "ភើហ្វម៉ាន"),
    ("performance", "ហ្វឺម៉ាន"),
    ("latency", "ឡេតេនស៊ី"),
    ("latency", "ឡាតេនស៊ី"),
    ("token", "ថូខិន"),
    ("token", "តូខិន"),
    ("translate", "ត្រានស្លេត"),
    ("translate", "ត្រាន់ស្លេត"),
    ("translation", "ត្រានស្លេសិន"),
    ("OpenCode", "អូផេនកូដ"),
    ("OpenCode", "អូប៉ិនកូដ"),
    ("macOS", "ម៉ាកអូអេស"),
];

fn key(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, ' ' | '\u{200b}'))
        .collect()
}

fn is_word_char(ch: char) -> bool {
    matches!(ch, '\u{1780}'..='\u{17d3}' | '\u{17dd}')
}

// Embedded matches skip ordinary words shorter than an English loanword.
const EMBEDDED_MIN_KEY_CHARS: usize = 5;

// Some models split a name into several syllables. Match only complete Khmer
// runs, prefer the longest spelling, and abstain when two names share a key.
#[derive(Default)]
struct Dictionary<'a>(HashMap<String, Option<&'a str>>);

impl<'a> Dictionary<'a> {
    fn new(entries: &'a [VocabularyEntry], formatting: bool) -> Self {
        let mut map = HashMap::new();
        for entry in entries {
            let term = entry.term.trim();
            if term.is_empty() {
                continue;
            }
            for alias in &entry.sounds_like {
                let spelling = key(&crate::khmer_spacing::normalize_khmer_unicode(alias));
                if spelling.chars().count() < 2
                    || !WORD.find(&spelling).is_some_and(|m| m.as_str() == spelling)
                {
                    continue;
                }
                map.entry(spelling)
                    .and_modify(|v| {
                        if *v != Some(term) {
                            *v = None;
                        }
                    })
                    .or_insert(Some(term));
            }
        }
        if formatting {
            for &(term, alias) in KHMER_TERMS {
                if !alias.is_empty() {
                    let preferred = entries
                        .iter()
                        .find(|e| e.term.eq_ignore_ascii_case(term))
                        .map_or(term, |e| e.term.as_str());
                    map.entry(key(alias)).or_insert(Some(preferred));
                }
            }
        }
        for entry in entries {
            map.insert(key(&entry.term), None);
        }
        Self(map)
    }

    /// Restoration always understands the built-in English loanwords even
    /// when the optional Khmer cleanup and formatting labs are off.
    fn new_restore(entries: &'a [VocabularyEntry]) -> Self {
        let mut dictionary = Self::new(entries, false);
        for &(term, alias) in KHMER_ENGLISH_TERMS {
            if alias.is_empty() {
                continue;
            }
            let preferred = entries
                .iter()
                .find(|e| e.term.eq_ignore_ascii_case(term))
                .map_or(term, |e| e.term.as_str());
            let spelling = key(&crate::khmer_spacing::normalize_khmer_unicode(alias));
            dictionary.0.entry(spelling).or_insert(Some(preferred));
        }
        dictionary
    }

    fn replace(&self, text: &str) -> String {
        if self.0.is_empty() {
            return text.to_owned();
        }
        let words: Vec<_> = WORD.find_iter(text).collect();
        let mut out = String::with_capacity(text.len());
        let (mut i, mut pos) = (0, 0);
        while i < words.len() {
            let first = words[i].start();
            let mut best = None;
            for j in i..words.len().min(i + 6) {
                if j > i
                    && !text[words[j - 1].end()..words[j].start()]
                        .chars()
                        .all(|c| matches!(c, ' ' | '\u{200b}'))
                {
                    break;
                }
                let phrase = &text[first..words[j].end()];
                if phrase.len() > 512 {
                    break;
                }
                if let Some(term) = self.0.get(&key(phrase)) {
                    best = Some((j, term.unwrap_or(phrase)));
                }
            }
            if let Some((j, term)) = best {
                out.push_str(&text[pos..first]);
                out.push_str(term);
                pos = words[j].end();
                i = j;
            }
            i += 1;
        }
        out.push_str(&text[pos..]);
        out
    }

    // Khmer words often run together without spaces. Match long aliases
    // inside a run while preferring the longest phrase at each position. A
    // protected personal term (None) keeps its whole matched span untouched.
    fn replace_embedded(&self, text: &str) -> String {
        if self.0.is_empty() || !text.chars().any(is_word_char) {
            return text.to_owned();
        }
        let max_chars = self
            .0
            .keys()
            .map(|key| key.chars().count())
            .max()
            .unwrap_or(0)
            .max(EMBEDDED_MIN_KEY_CHARS);
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut i = 0;
        while i < text.len() {
            let ch = text[i..].chars().next().unwrap();
            if !is_word_char(ch) {
                i += ch.len_utf8();
                continue;
            }
            let mut j = i;
            let mut candidate = String::new();
            let mut candidate_chars = 0;
            let mut best: Option<(usize, Option<&'a str>)> = None;
            while j < text.len() {
                let c = text[j..].chars().next().unwrap();
                if is_word_char(c) {
                    if candidate_chars >= max_chars {
                        break;
                    }
                    candidate.push(c);
                    candidate_chars += 1;
                    j += c.len_utf8();
                    if candidate_chars >= EMBEDDED_MIN_KEY_CHARS
                        && let Some(term) = self.0.get(&candidate)
                    {
                        best = Some((j, *term));
                    }
                } else if matches!(c, ' ' | '\u{200b}') {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            if let Some((end, term)) = best {
                if let Some(replacement) = term {
                    out.push_str(&text[copied..i]);
                    out.push_str(replacement);
                    copied = end;
                    i = end;
                } else {
                    i = end;
                }
                continue;
            }
            i += ch.len_utf8();
        }
        out.push_str(&text[copied..]);
        out
    }

    fn replace_restored(&self, text: &str) -> String {
        let replaced = self.replace(text);
        self.replace_embedded(&replaced)
    }
}

fn segment(input: &str, dictionary: &Dictionary<'_>, cleanup: bool, formatting: bool) -> String {
    let spaced = crate::khmer_spacing::normalize(input.to_owned());
    if !WORD.is_match(&spaced) {
        return spaced;
    }
    let replaced = dictionary.replace(&spaced);
    let text = if replaced == spaced {
        spaced
    } else {
        crate::khmer_spacing::normalize(replaced)
    };
    let text = if formatting {
        format::apply(&text)
    } else {
        text
    };
    if !cleanup {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    // Only remove isolated medial hesitations. Keep quoted speech, repeated
    // words, Khmer repetition marks and sentence fragments.
    let mut parts = text.split_inclusive([' ', '\n', '\r']).peekable();
    while let Some(part) = parts.next() {
        // Keep pauses at either end and personal spelling overrides.
        // A lowercase English hesitation needs a Khmer neighbor.
        let filler = part.trim_end_matches(' ').trim_end_matches(',');
        if part.ends_with(' ')
            && matches!(filler, "អឺ" | "អ៊ឺ" | "អឺម" | "អ៊ឺម" | "um" | "uh")
            && !dictionary.0.contains_key(filler)
            && let Some(left) = out.strip_suffix(' ')
            && let Some(&next) = parts.peek()
            && left.ends_with(|c: char| c.is_alphabetic() || matches!(c, '\u{17b6}'..='\u{17d3}'))
            && next.starts_with(char::is_alphabetic)
        {
            let previous = left.split_whitespace().next_back().unwrap_or_default();
            if !filler.is_ascii() || WORD.is_match(previous) || WORD.is_match(next) {
                // A repeated pronoun across a hesitation is a restart.
                // Uninterrupted repetition can be intentional.
                if matches!(previous, "ខ្ញុំ" | "យើង" | "គាត់" | "អ្នក" | "ពួកយើង" | "ពួកគេ")
                    && next.strip_suffix(' ') == Some(previous)
                {
                    parts.next();
                }
                continue;
            }
        }
        for c in part.chars() {
            if matches!(c, '។' | '៕' | '៖' | '?' | '!' | ',' | 'ៗ') && out.ends_with(' ') {
                out.pop();
            }
            if out.ends_with(['។', '៕', '៖'])
                && (c.is_ascii_alphanumeric() || matches!(c,'\u{1780}'..='\u{17b3}'|'០'..='៩'))
            {
                out.push(' ');
            }
            out.push(c);
        }
    }
    // A terminal model period after Khmer letters is a khan. Preserve
    // decimals, version numbers, English abbreviations and ellipses.
    if let Some(stem) = out.trim_end().strip_suffix('.')
        && stem.ends_with(|c: char| matches!(c, '\u{1780}'..='\u{17d3}'))
    {
        let end = stem.len();
        out.replace_range(end..end + 1, "។");
    }
    out
}

fn restore_segment(input: &str, dictionary: &Dictionary<'_>) -> String {
    let bleed = thai_bleed::repair(input);
    if bleed.repaired_runs > 0 || bleed.residual_thai_chars > 0 {
        tracing::debug!(
            repaired_runs = bleed.repaired_runs,
            cognate_chars_mapped = bleed.cognate_chars_mapped,
            residual_thai_chars = bleed.residual_thai_chars,
            "khmer Thai-bleed repair"
        );
    }
    let candidate = bleed.text.as_str();
    let spaced = crate::khmer_spacing::normalize(candidate.to_owned());
    if !spaced.chars().any(is_word_char) {
        return candidate.to_owned();
    }
    let replaced = dictionary.replace_restored(&spaced);
    if replaced == spaced {
        // Pure Khmer stays byte-for-byte as it was heard.
        candidate.to_owned()
    } else {
        crate::khmer_spacing::normalize(replaced)
    }
}

/// Conservatively restore English terms that a Khmer model wrote as Khmer
/// phonetic spellings. Pure Khmer text is left as it was.
pub(crate) fn restore_english(input: &str, entries: &[VocabularyEntry]) -> String {
    if !input.chars().any(thai_bleed::is_khmer) {
        return input.to_owned();
    }
    let dictionary = Dictionary::new_restore(entries);
    if dictionary.0.is_empty() {
        return crate::khmer_spacing::normalize(input.to_owned());
    }
    let mut result = String::with_capacity(input.len());
    let mut pos = 0;
    for literal in LITERAL.find_iter(input) {
        result.push_str(&restore_segment(&input[pos..literal.start()], &dictionary));
        result.push_str(literal.as_str());
        pos = literal.end();
    }
    result.push_str(&restore_segment(&input[pos..], &dictionary));
    result
}

#[cfg(test)]
pub(crate) fn clean(input: &str, entries: &[VocabularyEntry]) -> String {
    process(input, entries, true, false)
}

pub(crate) fn process(
    input: &str,
    entries: &[VocabularyEntry],
    cleanup: bool,
    formatting: bool,
) -> String {
    let dictionary = Dictionary::new(entries, formatting);
    let mut result = String::with_capacity(input.len());
    let mut pos = 0;
    for literal in LITERAL.find_iter(input) {
        result.push_str(&segment(
            &input[pos..literal.start()],
            &dictionary,
            cleanup,
            formatting,
        ));
        result.push_str(literal.as_str());
        pos = literal.end();
    }
    result.push_str(&segment(&input[pos..], &dictionary, cleanup, formatting));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(term: &str, alias: &str) -> VocabularyEntry {
        VocabularyEntry {
            term: term.into(),
            sounds_like: vec![alias.into()],
        }
    }

    #[test]
    fn split_and_joined_spellings_use_personal_vocabulary() {
        let entries = [entry("ABA", "អេប៊ីអេ"), entry("Bakong", "បា គង")];
        for spelling in ["អេ ប៊ី អេ", "អេ\u{200b}ប៊ីអេ", "អេប៊ីអេ"]
        {
            let text = format!("បង់តាម {spelling} និង បាគង។");
            assert_eq!(clean(&text, &entries), "បង់តាម ABA និង Bakong។");
        }
        assert_eq!(clean("អេ ប៊ី អេ", &[]), "អេ ប៊ី អេ");
        assert_eq!(clean("អេ\nប៊ី អេ", &entries), "អេ\nប៊ី អេ");
    }

    #[test]
    fn avoid_ambiguous_protected_and_embedded_names() {
        let a = entry("SOOR", "សួរ");
        let b = entry("Other", "សួ រ");
        assert_eq!(clean("សួរ", &[a.clone(), b]), "សួរ");
        assert_eq!(clean("សួរ", &[a.clone(), entry("សួរ", "")]), "សួរ");
        assert_eq!(clean("សួរស្តី", &[a]), "សួរស្តី");
    }

    #[test]
    fn longest_alias_wins() {
        let entries = [entry("ABA", "អេ ប៊ី អេ"), entry("AB", "អេ ប៊ី")];
        assert_eq!(clean("អេ ប៊ី អេ! អេ ប៊ី", &entries), "ABA! AB");
    }

    #[test]
    fn preserve_literals_values_and_repetition() {
        for s in [
            "ខ្មែរ https://example.org/ខ្មែរA?q=abc",
            "សាក `Helloខ្មែរ  test` និង a+b@example.org",
            "ខ្មែរ 12.30 USD ១២.៥០៛ 2026-12-18",
            "ល្អ ល្អ ណាស់ៗ។",
            "ខ្ញុំចង់ទៅ...",
            "អឺ",
            "វគ្គ 3 PM.",
        ] {
            assert_eq!(clean(s, &[]), s);
        }
    }

    #[test]
    fn khmer_conversation_respects_personal_spellings_and_gates() {
        let text = "បង អឺម ផ្ញើ";
        assert_eq!(process(text, &[], false, true), text);
        assert_eq!(clean(text, &[entry("អឺម", "")]), text);
        assert_eq!(clean(text, &[entry("Em", "អឺម")]), "បង Em ផ្ញើ");
        assert_eq!(clean("បង អឺម\nចាំ", &[]), "បង អឺម\nចាំ");
    }

    #[test]
    fn only_collapse_interrupted_subjects() {
        assert_eq!(clean("ខ្ញុំ អឺ ខ្ញុំ ចង់ទៅ។", &[]), "ខ្ញុំ ចង់ទៅ។");
        assert_eq!(clean("ខ្ញុំ ខ្ញុំ ចង់ទៅ។", &[]), "ខ្ញុំ ខ្ញុំ ចង់ទៅ។");
        assert_eq!(clean("គាត់ថា «ខ្ញុំ អឺ ចង់ទៅ»", &[]), "គាត់ថា «ខ្ញុំ អឺ ចង់ទៅ»");
    }

    #[test]
    fn punctuation_is_idempotent() {
        for (input, expected) in [
            ("សូមមើល ៖SOOR ។ចាស.", "សូមមើល៖ SOOR។ ចាស។"),
            ("ខ្មែរ , English !", "ខ្មែរ, English!"),
            ("ច្រើន ៗ ។\nខ្មែរ", "ច្រើនៗ។\nខ្មែរ"),
        ] {
            assert_eq!(clean(input, &[]), expected);
            assert_eq!(clean(expected, &[]), expected);
        }
    }

    #[test]
    fn khmer_formatting_is_independent_and_respects_personal_terms() {
        assert!(
            !crate::app_settings::AppSettings::default()
                .labs
                .khmer_formatting
        );
        let raw = "អេ ប៊ី អេ ប្រាំ ដុល្លារ។";
        assert_eq!(clean(raw, &[]), raw);
        assert_eq!(process(raw, &[], false, true), "ABA $5។");
        assert_eq!(
            process(raw, &[entry("Local", "អេប៊ីអេ")], true, true),
            "Local $5។"
        );
        assert_eq!(process(raw, &[entry("Aba", "")], true, true), "Aba $5។");
        for s in [
            "«ប្រាំ ដុល្លារ»",
            "https://example.org/ប្រាំដុល្លារ",
            "`ប្រាំ ដុល្លារ`",
            "សួរ",
            "បាគង",
        ] {
            assert_eq!(process(s, &[], true, true), s);
        }
    }

    #[test]
    fn cambodian_businesses_and_addresses_respect_personal_overrides() {
        let raw = "ផ្ទេរ អេ ស៊ី លី ដា ទៅ បឹងកេងកង ភ្នំពេញ តាម ផាសអាប់។";
        assert_eq!(
            process(raw, &[], true, true),
            "ផ្ទេរ ACLEDA ទៅ បឹងកេងកង ភ្នំពេញ តាម PassApp។"
        );
        assert_eq!(
            process(raw, &[entry("Acleda Bank", "អេស៊ីលីដា")], true, true),
            "ផ្ទេរ Acleda Bank ទៅ បឹងកេងកង ភ្នំពេញ តាម PassApp។"
        );
        assert_eq!(clean(raw, &[]), raw);
    }

    #[test]
    fn restore_english_terms_embedded_in_unspaced_khmer() {
        let text = "បងថាម៉ៃក្រូហ្វូននិងអាសេស៊ីប៊ីលីធីមានរួចរាល់ហើយ";
        assert_eq!(
            restore_english(text, &[]),
            "បងថា microphone និង accessibility មានរួចរាល់ហើយ"
        );
        let pure = "សួស្ដី ខ្ញុំចង់ទៅផ្សារ។";
        assert_eq!(restore_english(pure, &[]), pure);
    }

    #[test]
    fn restore_english_respects_personal_vocabulary_conflicts_and_literals() {
        let alias = "ម៉ៃក្រូហ្វូន";
        let text = "ថាម៉ៃក្រូហ្វូននិង";
        assert_eq!(restore_english(text, &[entry("Mic", alias)]), "ថា Mic និង");
        assert_eq!(restore_english(text, &[entry(alias, "")]), text);
        assert_eq!(
            restore_english(text, &[entry("Mic", alias), entry("Other", alias)]),
            text
        );
        let literal = "សាក `ម៉ៃក្រូហ្វូន` និង https://example.org/ម៉ៃក្រូហ្វូន";
        assert_eq!(restore_english(literal, &[]), literal);
    }

    #[test]
    fn restore_english_repairs_thai_bleed_and_preserves_literals() {
        let text = "សួស្ដីបង กำลัง រង់ចាំ microphone `ของ`";
        assert_eq!(restore_english(text, &[]), "សួស្ដីបង កំពុង រង់ចាំ microphone `ของ`");
    }

    #[test]
    fn khmer_cleanup_is_opt_in() {
        let mut settings = crate::app_settings::AppSettings::default();
        let feature = crate::labs::Feature::KhmerCleanup;
        assert!(!feature.on(&settings));
        feature.set(&mut settings, true);
        assert!(settings.labs.khmer_cleanup);
        assert_eq!(
            crate::labs::Feature::for_settings_key("labs.khmer_cleanup"),
            Some(feature)
        );
    }
}
