//! Only format quantities with explicit units or date/time markers. Keep the
//! original phrase on ambiguity, invalid dates and unsupported number forms.
use regex::{Captures, Regex};
use std::sync::LazyLock;

const MONTHS: [&str; 12] = [
    "មករា",
    "កុម្ភៈ",
    "មីនា",
    "មេសា",
    "ឧសភា",
    "មិថុនា",
    "កក្កដា",
    "សីហា",
    "កញ្ញា",
    "តុលា",
    "វិច្ឆិកា",
    "ធ្នូ",
];
const UNITS: [&str; 10] = [
    "សូន្យ",
    "មួយ",
    "ពីរ",
    "បី",
    "បួន",
    "ប្រាំ",
    "ប្រាំមួយ",
    "ប្រាំពីរ",
    "ប្រាំបី",
    "ប្រាំបួន",
];
const TENS: [&str; 9] = [
    "ដប់",
    "ម្ភៃ",
    "សាមសិប",
    "សែសិប",
    "ហាសិប",
    "ហុកសិប",
    "ចិតសិប",
    "ប៉ែតសិប",
    "កៅសិប",
];
const SCALES: [(&str, u32); 5] = [
    ("លាន", 1_000_000),
    ("សែន", 100_000),
    ("ម៉ឺន", 10_000),
    ("ពាន់", 1000),
    ("រយ", 100),
];

fn parse(s: &str, scales: &[(&str, u32)]) -> Option<u32> {
    for (i, &(name, scale)) in scales.iter().enumerate() {
        if let Some((high, low)) = s.split_once(name) {
            let smaller = &scales[i + 1..];
            let n = parse(high, smaller)?;
            let tail = if low.is_empty() {
                0
            } else {
                parse(low, smaller)?
            };
            if n == 0 || tail >= scale || (!low.is_empty() && tail == 0) {
                return None;
            }
            return n.checked_mul(scale)?.checked_add(tail);
        }
    }
    if let Some(n) = UNITS.iter().position(|&word| word == s) {
        return Some(n as u32);
    }
    for (i, prefix) in TENS.iter().enumerate() {
        if let Some(rest) = s.strip_prefix(prefix) {
            let unit = if rest.is_empty() {
                0
            } else {
                UNITS.iter().position(|&u| u == rest && u != "សូន្យ")?
            };
            return Some(((i + 1) * 10 + unit) as u32);
        }
    }
    None
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn protected(word: &str) -> bool {
    number(word).is_some()
        || MONTHS.contains(&word)
        || PHRASES.is_match(word)
        || matches!(
            word,
            "ដុល្លារ"
                | "រៀល"
                | "ភាគរយ"
                | "សេន"
                | "ម៉ោង"
                | "នាទី"
                | "ថ្ងៃទី"
        )
}

fn number(raw: &str) -> Option<u32> {
    if raw.len() > 384 {
        return None;
    }
    let s: String = raw
        .chars()
        .filter(|c| !matches!(c, ' ' | '\u{200b}'))
        .collect();
    parse(&s, &SCALES).filter(|&v| v <= 999_999_999)
}

static PHRASES: LazyLock<Regex> = LazyLock::new(|| {
    let words = UNITS
        .iter()
        .chain(TENS.iter())
        .copied()
        .chain(SCALES.iter().map(|v| v.0))
        .collect::<Vec<_>>()
        .join("|");
    let gap = r"[ \x{200b}]*";
    let n = format!("(?:(?:{words}){gap})+");
    let months = MONTHS.join("|");
    Regex::new(&format!(
        r"(?P<amount>{n})(?P<unit>ដុល្លារ|រៀល|ភាគរយ)(?:{gap}(?:និង{gap})?(?P<cents>{n})សេន)?|ថ្ងៃទី{gap}(?P<day>{n})ខែ{gap}(?P<month>{months})(?:{gap}ឆ្នាំ{gap}(?P<year>{n}))?|ម៉ោង{gap}(?P<hour>{n})(?P<minutes>កន្លះ|(?:និង{gap})?(?P<minute>{n})នាទី)?(?P<period>{gap}(?:ព្រឹក|រសៀល|ល្ងាច|យប់))?"
    )).unwrap()
});

fn render(c: &Captures<'_>) -> Option<String> {
    if let Some(amount) = c.name("amount") {
        let value = number(amount.as_str())?;
        let cents = c.name("cents");
        return match (&c["unit"], cents) {
            ("ដុល្លារ", Some(part)) => {
                let sub = number(part.as_str())?;
                (sub < 100).then(|| format!("${value}.{sub:02}"))
            }
            ("ដុល្លារ", None) => Some(format!("${value}")),
            ("រៀល", None) => Some(format!("{value} ៛")),
            ("ភាគរយ", None) => Some(format!("{value}%")),
            _ => None,
        };
    }
    if let Some(day) = c.name("day") {
        let day = number(day.as_str())?;
        let month = MONTHS.iter().position(|&m| m == &c["month"])? + 1;
        let year = if let Some(y) = c.name("year") {
            let y = number(y.as_str())?;
            if !(1000..=9999).contains(&y) {
                return None;
            }
            Some(y)
        } else {
            None
        };
        let days = match month {
            2 if year.is_some_and(|y| y % 4 != 0 || (y % 100 == 0 && y % 400 != 0)) => 28,
            2 => 29,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        if !(1..=days).contains(&day) {
            return None;
        }
        let suffix = year.map(|y| format!(" ឆ្នាំ {y}")).unwrap_or_default();
        return Some(format!("ថ្ងៃទី {day} ខែ{}{suffix}", &c["month"]));
    }
    let hour = number(&c["hour"])?;
    let period = c
        .name("period")
        .map(|v| v.as_str().trim_start_matches([' ', '\u{200b}']));
    let minutes = match c.name("minutes").map(|v| v.as_str()) {
        Some("កន្លះ") => 30,
        Some(_) => number(&c["minute"])?,
        None if period.is_some() => 0,
        None => return None,
    };
    if minutes >= 60 || hour >= 24 || (period.is_some() && !(1..=12).contains(&hour)) {
        return None;
    }
    let suffix = period.map(|p| format!(" {p}")).unwrap_or_default();
    Some(format!("ម៉ោង {hour}:{minutes:02}{suffix}"))
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\u{1780}'..='\u{17d3}')
}

pub(super) fn apply(text: &str) -> String {
    PHRASES
        .replace_all(text, |c: &Captures<'_>| {
            let m = c.get(0).unwrap();
            let before = &text[..m.start()];
            let phrase = m.as_str().trim_end_matches([' ', '\u{200b}']);
            let trailing = &m.as_str()[phrase.len()..];
            let after = &text[m.end()..];
            // Never rewrite the tail of a malformed number, negative or decimal.
            let previous = before.trim_end_matches([' ', '\u{200b}']);
            if before.ends_with(word)
                || (trailing.is_empty() && after.starts_with(word))
                || previous.ends_with(['-', '−', '$', '៛'])
                || previous.ends_with(char::is_numeric)
                || previous.ends_with("ចុច")
                || previous.ends_with("ក្បៀស")
                || (c.name("day").is_some() && after.trim_start().starts_with("ឆ្នាំ"))
            {
                return m.as_str().to_owned();
            }
            match render(c) {
                Some(mut value) => {
                    value.push_str(trailing);
                    value
                }
                None => m.as_str().to_owned(),
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn khmer_number_grammar() {
        for (input, want) in [
            ("ម្ភៃប្រាំពីរ", 27),
            ("ដប់ប្រាំ", 15),
            ("ប្រាំមួយពាន់ បីរយ សែសិប ពីរ", 6342),
            ("មួយលានពីរសែនបីម៉ឺន", 1230000),
            ("ពីរ\u{200b}ពាន់", 2000),
        ] {
            assert_eq!(number(input), Some(want));
        }
        for input in ["មួយពីរ", "សូន្យមួយ", "រយ", "មួយពាន់ពាន់", "មួយលានមួយលាន", "ដប់ដប់"]
        {
            assert_eq!(number(input), None);
        }
    }
    #[test]
    fn khmer_phrases_keep_following_words_and_conjunctions() {
        assert_eq!(
            apply("ថ្ងៃទីមួយខែមករាឆ្នាំពីរពាន់ម្ភៃប្រាំមួយ នៅភ្នំពេញ"),
            "ថ្ងៃទី 1 ខែមករា ឆ្នាំ 2026 នៅភ្នំពេញ"
        );
        assert_eq!(apply("បីដុល្លារ និង ប្រាំសេន"), "$3.05");
    }
    #[test]
    fn khmer_invalid_or_unmarked_values_stay_verbatim() {
        for input in [
            "លេខ មួយ ពីរ បី",
            "មួយ ពីរ ដុល្លារ",
            "មួយចុចប្រាំដុល្លារ",
            "មួយ ចុច ប្រាំ ដុល្លារ",
            "ម៉ោង បី",
            "ម៉ោង ម្ភៃប្រាំ កន្លះ",
            "ម៉ោង បី និង ហុកសិប នាទី",
            "ថ្ងៃទី សាមសិប ខែកុម្ភៈ",
            "ថ្ងៃទីម្ភៃប្រាំបួនខែកុម្ភៈឆ្នាំពីរពាន់ម្ភៃប្រាំ",
            "មួយដុល្លារមួយរយសេន",
            "មួយដុល្លារខ្មែរ",
            "-ប្រាំរៀល",
            "ដប់\nដុល្លារ",
            "ដប់ប្រាំនាក់",
            "12.50 USD",
        ] {
            assert_eq!(apply(input), input);
        }
    }
}
