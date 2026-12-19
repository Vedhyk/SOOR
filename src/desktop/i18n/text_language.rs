//! The language Rune shapes text in (`rune::text::set_language`), which
//! picks the fonts Han characters fall back to and their locale forms.

use super::primary_subtag;

/// The language Rune shapes text in, which picks the fonts Han characters
/// fall back to (#1382): Khmer when Khmer is selected, otherwise a Chinese,
/// Japanese, or Korean system locale, so text in it keeps its own forms.
pub(super) fn for_interface(column: u8, locale: &str) -> Option<&'static str> {
    if column == super::KHMER {
        return Some("km");
    }
    let tag = locale.split(['.', '@']).next().unwrap_or_default();
    let chinese = |traditional: bool| match traditional {
        true if hong_kong(tag) => "zh-HK",
        true => "zh-Hant",
        false => "zh-Hans",
    };
    match primary_subtag(tag)?.as_str() {
        "ja" => Some("ja"),
        "ko" => Some("ko"),
        "zh" => Some(chinese(is_traditional_chinese(tag))),
        _ => None,
    }
}

/// Whether a Chinese locale's script or region asks for Traditional
/// characters. An explicit script wins over the region (`zh-Hans-HK`).
fn is_traditional_chinese(tag: &str) -> bool {
    for subtag in tag.split(['-', '_']).skip(1) {
        match subtag.trim().to_ascii_lowercase().as_str() {
            "hant" | "tw" | "hk" | "mo" => return true,
            "hans" => return false,
            _ => {}
        }
    }
    false
}

/// Whether a Chinese locale is Hong Kong's or Macau's, which draw some
/// characters unlike Taiwan.
fn hong_kong(tag: &str) -> bool {
    tag.split(['-', '_'])
        .skip(1)
        .any(|subtag| matches!(subtag.trim().to_ascii_lowercase().as_str(), "hk" | "mo"))
}

#[cfg(test)]
mod tests {
    use super::super::ENGLISH;
    use super::*;

    /// Khmer uses `km`; English falls back to a CJK system locale when present.
    #[test]
    fn text_language_follows_the_interface_language() {
        assert_eq!(for_interface(super::super::KHMER, "en-US"), Some("km"));
        assert_eq!(for_interface(ENGLISH, "ko-KR"), Some("ko"));
        assert_eq!(for_interface(ENGLISH, "ja_JP.UTF-8"), Some("ja"));
        assert_eq!(for_interface(ENGLISH, "zh-Hant-TW"), Some("zh-Hant"));
        assert_eq!(for_interface(ENGLISH, "zh_HK.UTF-8"), Some("zh-HK"));
        assert_eq!(for_interface(ENGLISH, "de-DE"), None);
    }
}
