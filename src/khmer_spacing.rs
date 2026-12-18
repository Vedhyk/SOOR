//! Normalize Khmer Unicode clusters and script transitions without slicing
//! valid Khmer clusters or rewriting word breaks inside Khmer text.

fn khmer(c: char) -> bool {
    matches!(c,'\u{1780}'..='\u{17d3}'|'\u{17db}'..='\u{17ff}'|'\u{19e0}'..='\u{19ff}')
}

fn is_khmer_consonant(c: char) -> bool {
    matches!(c, '\u{1780}'..='\u{17a2}')
}

fn is_khmer_dependent_vowel_or_shifter(c: char) -> bool {
    matches!(c, '\u{17b6}'..='\u{17c5}' | '\u{17c9}'..='\u{17ca}')
}

fn is_khmer_dedup_mark(c: char) -> bool {
    matches!(c, '\u{17c6}' | '\u{17cb}'..='\u{17d1}' | '\u{17dd}')
}

/// Repairs common Khmer Unicode decoding/typing glitches before spacing:
/// - Strips deprecated invisible inherent vowels (`U+17B4`, `U+17B5`).
/// - Collapses accidental duplicate coeng (`\u{17D2}\u{17D2}`) and duplicate marks.
/// - Reorders `[vowel/shifter] + coeng + consonant` into `coeng + consonant + [vowel/shifter]`
///   so subscript consonants attach properly instead of rendering dotted circles.
/// - Removes stray spaces directly before Khmer `។` (`U+17D4`), `៕` (`U+17D5`), or `ៗ` (`U+17D7`)
///   when preceded by Khmer script.
pub(crate) fn normalize_khmer_unicode(input: &str) -> String {
    if input.is_ascii() {
        return input.to_string();
    }
    let raw: Vec<char> = input
        .chars()
        .filter(|&c| !matches!(c, '\u{17b4}' | '\u{17b5}'))
        .collect();
    let mut fixed: Vec<char> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let c = raw[i];
        // Collapse repeated coeng (`U+17D2`).
        if c == '\u{17d2}' && fixed.last() == Some(&'\u{17d2}') {
            i += 1;
            continue;
        }
        // Collapse repeated identical Khmer diacritics/signs.
        if is_khmer_dedup_mark(c) && fixed.last() == Some(&c) {
            i += 1;
            continue;
        }
        // Reorder inverted `[dependent vowel/shifter] + coeng + consonant`.
        if is_khmer_dependent_vowel_or_shifter(c)
            && i + 2 < raw.len()
            && raw[i + 1] == '\u{17d2}'
            && is_khmer_consonant(raw[i + 2])
        {
            fixed.push('\u{17d2}');
            fixed.push(raw[i + 2]);
            fixed.push(c);
            i += 3;
            continue;
        }
        // Drop stray ASCII spaces right before Khmer sentence/repetition marks (`។`, `៕`, `ៗ`)
        // when preceded by Khmer text.
        if matches!(c, '\u{17d4}' | '\u{17d5}' | '\u{17d7}') {
            let mut trimmed = fixed.len();
            while trimmed > 0 && fixed[trimmed - 1] == ' ' {
                trimmed -= 1;
            }
            if trimmed < fixed.len() && trimmed > 0 && khmer(fixed[trimmed - 1]) {
                fixed.truncate(trimmed);
            }
        }
        fixed.push(c);
        i += 1;
    }
    fixed.into_iter().collect()
}

pub(crate) fn normalize(input: String) -> String {
    if input.is_ascii() && !input.contains("  ") {
        return input;
    }
    let cleaned = normalize_khmer_unicode(&input);
    let mut out = String::with_capacity(cleaned.len());
    let mut previous = '\0';
    let mut gap = 0;
    for c in cleaned.chars() {
        if matches!(c, ' ' | '\u{200b}') {
            if c != ' ' || !out.ends_with(' ') {
                out.push(c);
            }
            continue;
        }
        if (khmer(previous) && c.is_ascii_alphanumeric())
            || (previous.is_ascii_alphanumeric()
                && khmer(c)
                && !matches!(c, '\u{17b4}'..='\u{17d3}' | '\u{17dd}'))
        {
            out.truncate(gap);
            out.push(' ');
        }
        out.push(c);
        previous = c;
        gap = out.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bilingual_sentence() {
        assert_eq!(normalize("ពេលនេះគាត់កំពុងសួររកភស្តុតាងWhere When Do I suppose to get yoursព្រោះគាត់អាចនឹងមិនបានឃើញ ឬមិនចាំថាបងបានសុំទោសកាលពីម្សិលមិញទេ។".into()),"ពេលនេះគាត់កំពុងសួររកភស្តុតាង Where When Do I suppose to get yours ព្រោះគាត់អាចនឹងមិនបានឃើញ ឬមិនចាំថាបងបានសុំទោសកាលពីម្សិលមិញទេ។");
    }
    #[test]
    fn clusters_and_breaks() {
        for (raw, want) in [
            ("ក្មេងv1.0.0ស្ត្រី100% ភស្តុតាងX", "ក្មេង v1.0.0 ស្ត្រី 100% ភស្តុតាង X"),
            (
                "(ខ្មែរ) [Aខ្មែរ] “ខ្មែរ”?! \"aក\"។ៗ៕៖",
                "(ខ្មែរ) [A ខ្មែរ] “ខ្មែរ”?! \"a ក\"។ៗ៕៖",
            ),
            ("បាទ។OK! ច្រើនៗYes?", "បាទ។OK! ច្រើនៗYes?"),
            (
                "ក\u{200b}ខ\u{200b}   A \u{200b}ក\n  B  C",
                "ក\u{200b}ខ A ក\n B C",
            ),
            ("១2កាំX\u{19e0}4", "១ 2 កាំ X \u{19e0} 4"),
            ("X\u{17d2}ក", "X\u{17d2}ក"),
        ] {
            assert_eq!(normalize(raw.into()), want);
            assert_eq!(normalize(want.into()), want);
        }
    }

    #[test]
    fn repairs_khmer_unicode_order_and_punctuation_spacing() {
        // Inverted vowel + coeng + consonant -> coeng + consonant + vowel
        assert_eq!(normalize("ស\u{17b6}\u{17d2}ត".into()), "ស\u{17d2}ត\u{17b6}");
        // Duplicate coeng & duplicate nikahit collapsed
        assert_eq!(
            normalize("ក\u{17d2}\u{17d2}រ\u{17c6}\u{17c6}".into()),
            "ក\u{17d2}រ\u{17c6}"
        );
        // Deprecated inherent vowels stripped
        assert_eq!(normalize("ខ្មែរ\u{17b4}\u{17b5}ល្អ".into()), "ខ្មែរល្អ");
        // Stray space before Khmer khan / lek too removed
        assert_eq!(normalize("សួស្ដី ។ ច្រើន ៗ".into()), "សួស្ដី។ ច្រើនៗ");
    }
}
