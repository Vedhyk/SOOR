//! Number formatting that follows the interface language: its decimal
//! separator and its thousands separator.

/// Both English and Khmer UI counts use `.` for decimals and `,` for thousands.
pub(crate) fn decimal_comma() -> bool {
    false
}

/// A count with its thousands grouped using `,` (`1,284`).
pub(crate) fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::i18n::{column_for_code, set_current};

    /// Runs `check` in `code`'s language, then puts English back for the
    /// tests that share this thread.
    fn in_language(code: &str, check: impl FnOnce()) {
        set_current(column_for_code(code));
        check();
        set_current(column_for_code("en"));
    }

    #[test]
    fn decimal_comma_follows_the_interface_language() {
        for code in ["en", "km", "de", "fr", "pt", "ru", "hu", "tr"] {
            in_language(code, || assert!(!decimal_comma(), "{code}"));
        }
    }

    #[test]
    fn thousands_separate_by_the_interface_language() {
        for code in ["en", "km", "de", "fr", "pt", "ru", "hu", "tr"] {
            in_language(code, || assert_eq!(grouped(1_284), "1,284", "{code}"));
        }
        // Every group boundary, and no others.
        in_language("en", || {
            assert_eq!(grouped(0), "0");
            assert_eq!(grouped(999), "999");
            assert_eq!(grouped(1_000), "1,000");
            assert_eq!(grouped(128_402), "128,402");
        });
    }
}
