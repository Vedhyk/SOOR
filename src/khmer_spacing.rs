//! Normalize script transitions without slicing a Khmer cluster or rewriting
//! word breaks inside Khmer text.
fn khmer(c: char) -> bool {
    matches!(c,'\u{1780}'..='\u{17d3}'|'\u{17db}'..='\u{17ff}'|'\u{19e0}'..='\u{19ff}')
}

pub(crate) fn normalize(input: String) -> String {
    if input.is_ascii() && !input.contains("  ") {
        return input;
    }
    let mut out = String::with_capacity(input.len());
    let mut previous = '\0';
    let mut gap = 0;
    for c in input.chars() {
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
}
