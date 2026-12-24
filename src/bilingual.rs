//! The HUD follows the most recently accepted shortcut. Inference snapshots
//! the route at submission, before queueing work on the shared model thread.
use std::sync::atomic::{AtomicBool, Ordering};
static ENGLISH: AtomicBool = AtomicBool::new(false);
pub(crate) fn select(english: bool) {
    ENGLISH.store(english, Ordering::Release);
}
pub(crate) fn hud_language() -> f32 {
    if language() == "en" {
        return 1.0;
    }
    #[cfg(target_os = "macos")]
    if crate::antigravity::show_cloud() {
        return 2.0;
    }
    0.0
}
pub(crate) fn language() -> &'static str {
    if ENGLISH.load(Ordering::Acquire) {
        "en"
    } else {
        "km"
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) const GRACE: std::time::Duration = std::time::Duration::from_millis(90);

/// Hold the prefix, preserving its audio timestamp. A tap is replayed before
/// its release. A longer chord consumes the prefix altogether.
#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
pub(crate) struct Prefix<T>(Option<(T, std::time::Instant)>);

#[cfg(any(target_os = "macos", test))]
impl<T> Prefix<T> {
    pub(crate) fn new() -> Self {
        Self(None)
    }
    pub(crate) fn push(
        &mut self,
        event: T,
        prefix: bool,
        chord: bool,
        now: std::time::Instant,
    ) -> [Option<T>; 2] {
        let prior = self.0.take().and_then(|(value, start)| {
            (!chord || now.duration_since(start) >= GRACE).then_some(value)
        });
        if prefix {
            self.0 = Some((event, now));
            [prior, None]
        } else {
            [prior, Some(event)]
        }
    }
    pub(crate) fn due(&mut self, now: std::time::Instant) -> Option<T> {
        if now.duration_since(self.0.as_ref()?.1) >= GRACE {
            self.0.take().map(|(value, _)| value)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn khmer_chord_never_starts_the_prefix() {
        let mut gate = Prefix::new();
        let now = std::time::Instant::now();
        assert_eq!(gate.push(1, true, false, now), [None, None]);
        assert_eq!(gate.push(2, false, true, now + GRACE / 2), [None, Some(2)]);
        assert_eq!(gate.due(now + GRACE), None);
        assert_eq!(gate.push(1, true, false, now), [None, None]);
        assert_eq!(
            gate.push(0, false, false, now + GRACE / 2),
            [Some(1), Some(0)]
        );
        gate.push(1, true, false, now);
        assert_eq!(gate.due(now + GRACE / 2), None);
        assert_eq!(gate.due(now + GRACE), Some(1));
        assert_eq!(gate.due(now + GRACE), None);
    }
}

/// A verified export from scripts/prepare-khmer.py takes priority on a fresh
/// profile. Explicit saved model choices continue to win on subsequent runs.
pub(crate) fn default_model() -> crate::transcription::models::TranscriptionSelection {
    use crate::transcription::{custom_models, models};
    let imported = custom_models::imported();
    for preferred in ["SOOR ASR v2", "SOOR Khmer"] {
        for model in &imported {
            let definition = &model.definition;
            if model.architecture == "whisper"
                && definition.name.eq_ignore_ascii_case(preferred)
                && definition.supports_language("km")
                && definition.supports_language("en")
                && let models::TranscriptionModelId::Custom(id) = definition.id
                && custom_models::usable(id)
            {
                return models::TranscriptionSelection {
                    model: definition.id,
                    language: "km".into(),
                };
            }
        }
    }
    models::recommended_selection("km")
}

#[cfg(test)]
mod soor {
    #[test]
    fn khmer_first_run_is_local_and_bilingual() {
        let settings = crate::app_settings::AppSettings::default();
        assert!(!settings.cloud_mode);
        assert_eq!(settings.ui_language.as_deref(), Some("km"));
        assert_eq!(settings.transcription.language, "km");
        let model = crate::transcription::models::definition(settings.transcription.model);
        assert!(model.supports_language("km") && model.supports_language("en"));
        #[cfg(target_os = "macos")]
        {
            use crate::app_settings::*;
            assert!(settings.double_tap_lock && !settings.double_tap_only);
            let keys = settings.runtime_hotkeys();
            assert!(keys.dictation.exact_modifiers(OPTION_KEY_MASK));
            assert!(
                !keys
                    .dictation
                    .exact_modifiers(OPTION_KEY_MASK | COMMAND_KEY_MASK)
            );
            assert!(
                keys.second_dictation
                    .unwrap()
                    .exact_modifiers(OPTION_KEY_MASK | COMMAND_KEY_MASK)
            );
        }
    }

    #[test]
    fn khmer_interface_can_switch_without_changing_dictation() {
        use crate::desktop::i18n::{apply, tr, tr_named};
        apply(Some("km"));
        assert_eq!(tr("History"), "ប្រវត្តិ");
        assert!(tr_named("Hold {keys} to answer", &[("keys", "⌥")]).contains("⌥"));
        apply(Some("en"));
        assert_eq!(tr("History"), "History");
    }
}
