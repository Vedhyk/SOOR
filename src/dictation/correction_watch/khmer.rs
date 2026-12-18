//! Only learn short variants of Khmer spellings the user already knows.
//! One observation lives in memory. A second independent paste can add a
//! normal, editable spelling to Vocabulary. Never retain the surrounding text.
use crate::dictation::{
    correction_terms::ConfusionCandidate as Pair,
    short_terms::edit_distance,
    vocabulary::{KHMER_TERMS, MAX_SOUNDS_LIKE, VocabularyEntry},
};
use std::sync::Mutex;

static PENDING: Mutex<Vec<(Pair, u64)>> = Mutex::new(Vec::new());

pub(super) fn reset() {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn letter(c: char) -> bool {
    matches!(c, '\u{1780}'..='\u{17b3}')
}

fn key(text: &str) -> String {
    crate::khmer_spacing::normalize_khmer_unicode(text).replace([' ', '\u{200b}'], "")
}

fn spelling(word: &str) -> bool {
    (4..=24).contains(&word.chars().count())
        && word.starts_with(letter)
        && !word.ends_with('\u{17d2}')
        && word.chars().filter(|&c| letter(c)).count() >= 2
        && word
            .chars()
            .all(|c| matches!(c, '\u{1780}'..='\u{17d3}' | '\u{17dd}'))
}

// An exact collision always vetoes learning. Require a unique owner even
// among close matches. Latin names need an existing Khmer pronunciation.
fn eligible(pair: &Pair, entries: &[VocabularyEntry]) -> bool {
    let heard = &pair.misheard;
    if !spelling(heard)
        || matches!(
            heard.as_str(),
            "បាគង" | "សួស្តី" | "ថ្ងៃនេះ" | "ខ្ញុំ" | "សូម" | "អរគុណ"
        )
        || crate::smart_cleanup::khmer::protected_quantity(heard)
        || KHMER_TERMS.iter().any(|(_, alias)| alias == heard)
    {
        return false;
    }
    let mut found = false;
    for entry in entries {
        for text in std::iter::once(&entry.term).chain(&entry.sounds_like) {
            if !text.contains(letter) {
                continue;
            }
            let anchor = key(text);
            if anchor == *heard {
                return false;
            }
            if spelling(&anchor) && edit_distance(&anchor, heard) == 1 {
                if entry.term != pair.term || entry.sounds_like.len() >= MAX_SOUNDS_LIKE {
                    return false;
                }
                found = true;
            }
        }
    }
    found
}

// Recheck the current settings, including vocabulary changes made during the watch.
pub(super) fn promote(settings: &mut crate::app_settings::AppSettings, pair: Pair) -> bool {
    use crate::dictation::vocabulary::{VocabularyBoost, add};
    settings.learn_from_corrections
        && settings.labs.khmer_cleanup
        && settings.vocabulary_boost != VocabularyBoost::Off
        && eligible(&pair, &settings.vocabulary)
        && matches!(
            add(&mut settings.vocabulary, &pair.term, &[pair.misheard]),
            Ok(true)
        )
}

fn boundary(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{200b}' | '។' | '៕' | '៖' | ',' | '!' | '?' | '\n' | '\t'
    )
}

// An unchanged prefix and suffix must isolate a unique paste. Compare only
// whole words inside it, including the Khmer marks on the last character.
fn candidate(
    baseline: &str,
    inserted: &str,
    latest: &str,
    entries: &[VocabularyEntry],
) -> Option<Pair> {
    if inserted.is_empty()
        || inserted.len() > 8192
        || !inserted.contains(letter)
        || baseline == latest
        || entries.is_empty()
    {
        return None;
    }
    let (before, after) = baseline.split_once(inserted)?;
    if baseline.rfind(inserted)? != before.len()
        || (!before.is_empty() && !before.ends_with(boundary))
        || (!after.is_empty() && !after.starts_with(boundary))
    {
        return None;
    }
    let new = latest.strip_prefix(before)?.strip_suffix(after)?;
    if new.len() > 8192 || inserted.contains(['"', '“', '”', '«', '»', '\u{60}', '@', '/', '\\'])
    {
        return None;
    }
    let mut left = 0;
    for ((i, a), b) in inserted.char_indices().zip(new.chars()) {
        if a != b {
            break;
        }
        if boundary(a) {
            left = i + a.len_utf8();
        }
    }
    let (old, new) = (&inserted[left..], &new[left..]);
    let mut tail = 0;
    for ((i, a), b) in old.char_indices().rev().zip(new.chars().rev()) {
        if a != b {
            break;
        }
        if boundary(a) || (a == '.' && i + 1 == old.len()) {
            tail = old.len() - i;
        }
    }
    let heard = &old[..old.len() - tail];
    let term = &new[..new.len() - tail];
    if heard.len() > 96
        || heard.contains(['\t', '\n'])
        || heard.split([' ', '\u{200b}']).count() > 6
        || term.is_empty()
        || term.chars().count() > 32
        || !term.chars().all(|c| {
            c.is_ascii_alphabetic() || c == ' ' || matches!(c, '\u{1780}'..='\u{17d3}' | '\u{17dd}')
        })
        || !entries.iter().any(|e| e.term == term)
    {
        return None;
    }
    let pair = Pair {
        term: term.to_owned(),
        misheard: key(heard),
    };
    eligible(&pair, entries).then_some(pair)
}

fn observe(pending: &mut Vec<(Pair, u64)>, pair: Pair, generation: u64) -> Option<Pair> {
    if let Some(i) = pending
        .iter()
        .position(|(p, _)| p.misheard == pair.misheard)
    {
        let (previous, seen) = &pending[i];
        if *seen == generation {
            return None;
        }
        if previous.term == pair.term {
            return Some(pending.swap_remove(i).0);
        }
        pending.swap_remove(i);
    }
    if pending.len() >= 64 {
        pending.remove(0);
    }
    pending.push((pair, generation));
    None
}

pub(super) fn learn(
    baseline: &str,
    inserted: &str,
    latest: &str,
    entries: &[VocabularyEntry],
    generation: u64,
) -> Option<Pair> {
    let pair = candidate(baseline, inserted, latest, entries)?;
    observe(
        &mut PENDING.lock().unwrap_or_else(|e| e.into_inner()),
        pair,
        generation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictation::correction_terms;

    fn entry(term: &str, alias: &str) -> VocabularyEntry {
        VocabularyEntry {
            term: term.into(),
            sounds_like: (!alias.is_empty())
                .then(|| alias.to_owned())
                .into_iter()
                .collect(),
        }
    }

    #[test]
    fn learns_after_two_distinct_pastes_and_survives_settings_round_trip() {
        let mut entries = vec![entry("Sokha", "សុខា")];
        let mut pending = Vec::new();
        let first = candidate(
            "start ជួប សុខី។ end",
            "ជួប សុខី។",
            "start ជួប Sokha។ end",
            &entries,
        )
        .unwrap();
        assert!(observe(&mut pending, first.clone(), 1).is_none());
        assert!(observe(&mut pending, first, 1).is_none());
        let second = candidate("សុ ខី", "សុ ខី", "Sokha", &entries).unwrap();
        let pair = observe(&mut pending, second, 2).unwrap();
        assert!(pending.is_empty());
        assert!(eligible(&pair, &entries));
        let mut settings = crate::app_settings::AppSettings {
            vocabulary: entries,
            ..Default::default()
        };
        assert!(!promote(&mut settings, pair.clone()));
        settings.labs.khmer_cleanup = true;
        settings.learn_from_corrections = false;
        assert!(!promote(&mut settings, pair.clone()));
        settings.learn_from_corrections = true;
        settings.vocabulary_boost = crate::dictation::vocabulary::VocabularyBoost::Off;
        assert!(!promote(&mut settings, pair.clone()));
        settings.vocabulary_boost = crate::dictation::vocabulary::VocabularyBoost::Normal;
        assert!(promote(&mut settings, pair.clone()));
        assert!(!promote(&mut settings, pair));
        let json = serde_json::to_string(&settings.vocabulary).unwrap();
        entries = serde_json::from_str(&json).unwrap();
        assert_eq!(entries[0].sounds_like, ["សុខា", "សុខី"]);
        assert_eq!(
            crate::smart_cleanup::khmer::clean("ជួប សុ\u{200b}ខី។", &entries),
            "ជួប Sokha។"
        );
        assert!(candidate("សុខី", "សុខី", "Sokha", &entries).is_none());
        entries[0].sounds_like.pop();
        assert_eq!(crate::smart_cleanup::khmer::clean("សុខី", &entries), "សុខី");
    }

    #[test]
    fn khmer_name_keeps_final_vowel_and_rejects_conflicts() {
        let mut entries = vec![entry("សុខា", "")];
        let pair = candidate("សុខី", "សុខី", "សុខា", &entries).unwrap();
        assert_eq!(pair.misheard, "សុខី");
        entries.push(entry("សុខូ", ""));
        assert!(!eligible(&pair, &entries));
        entries[1] = entry("Sok", "សុ ខី");
        assert!(!eligible(&pair, &entries));
        entries.pop();
        entries[0].sounds_like = vec!["alias".into(); MAX_SOUNDS_LIKE];
        assert!(!eligible(&pair, &entries));
    }

    #[test]
    fn requires_one_safe_edit_and_a_known_spelling() {
        let entries = [entry("Sokha", "សុខា")];
        for (baseline, pasted, edited) in [
            ("សុខី សុខី", "សុខី", "សុខី Sokha"),
            ("other សុខី", "សុខី", "change Sokha"),
            ("កសុខី", "សុខី", "កSokha"),
            ("សុខី", "សុខី", "Unknown"),
            ("សុខី", "សុខី", ""),
            ("សុខី", "សុខី", "Sokha hello"),
            ("សុខី", "សុខី", "សុខី"),
            ("សុខី.example", "សុខី.example", "Sokha.example"),
            ("សុខី@mail", "សុខី@mail", "Sokha@mail"),
            ("«សុខី»", "«សុខី»", "«Sokha»"),
            ("សុខ១", "សុខ១", "Sokha"),
            ("សុ\nខី", "សុ\nខី", "Sokha"),
            ("សុខ្", "សុខ្", "Sokha"),
            ("បាគង", "បាគង", "Sokha"),
            ("សួស្តី", "សួស្តី", "Sokha"),
        ] {
            assert!(candidate(baseline, pasted, edited, &entries).is_none());
        }
        assert!(candidate("សុខី", "សុខី", "Sokha", &[entry("Sokha", "")]).is_none());
    }

    #[test]
    fn spoken_quantities_never_become_personal_spellings() {
        for word in ["ប្រាំ", "ម្ភៃ", "ដុល្លារ", "ប្រាំរៀល", "មករា"]
        {
            let entries = [entry("Name", &format!("{word}ក"))];
            assert!(candidate(word, word, "Name", &entries).is_none());
        }
    }

    #[test]
    fn generic_learner_cannot_bypass_khmer_guards() {
        assert!(correction_terms::learned_terms("សុខី", "សុខី", "SOOR", &[]).is_empty());
        assert!(correction_terms::learned_confusion_pairs("សុខី", "សុខី", "SOOR", &[]).is_empty());
        assert!(correction_terms::learned_terms("ok", "ok", "សុខី12", &[]).is_empty());
    }

    #[test]
    fn bounded_observations_never_promote_a_conflicting_target() {
        let mut pending = vec![];
        for i in 0..70 {
            assert!(
                observe(
                    &mut pending,
                    Pair {
                        term: "first".into(),
                        misheard: i.to_string()
                    },
                    i
                )
                .is_none()
            );
        }
        assert_eq!(pending.len(), 64);
        assert!(
            observe(
                &mut pending,
                Pair {
                    term: "second".into(),
                    misheard: "69".into()
                },
                70
            )
            .is_none()
        );
        assert_eq!(pending.len(), 64);
    }
}
