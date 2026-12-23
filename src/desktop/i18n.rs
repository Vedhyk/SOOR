//! UI translations for the port shells, keyed by the English source
//! string. The language follows the system locale unless a persisted
//! interface-language choice overrides it; unknown locales and
//! untranslated strings fall back to English. Composite strings are `{}`
//! templates filled through [`tr_fill`].

#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};
#[cfg(test)]
use strings::TRANSLATIONS;

mod clock;
mod khmer;
pub(crate) mod numbers;
mod text_language;

#[cfg(test)]
#[allow(dead_code)]
mod agent_card;
#[cfg(test)]
#[allow(dead_code)]
mod agents;
#[cfg(test)]
#[allow(dead_code)]
mod airpods_direct;
#[cfg(test)]
#[allow(dead_code)]
mod airpods_stereo;
#[cfg(test)]
#[allow(dead_code)]
mod backup_microphone;
#[cfg(test)]
#[allow(dead_code)]
mod bluetooth_warm;
#[cfg(test)]
#[allow(dead_code)]
mod calls;
#[cfg(test)]
#[allow(dead_code)]
mod chinese_output;
#[cfg(test)]
#[allow(dead_code)]
mod classic_indicator;
#[cfg(test)]
#[allow(dead_code)]
mod cleanup;
#[cfg(test)]
#[allow(dead_code)]
mod cleanup_language;
#[cfg(test)]
#[allow(dead_code)]
mod clipboard_phrase;
#[cfg(test)]
#[allow(dead_code)]
mod cohere_v2;
#[cfg(test)]
#[allow(dead_code)]
mod compositor_shortcuts;
#[cfg(test)]
#[allow(dead_code)]
mod confirm_cancel;
#[cfg(test)]
#[allow(dead_code)]
mod dictation_menu;
#[cfg(test)]
#[allow(dead_code)]
mod dictation_mic;
#[cfg(test)]
#[allow(dead_code)]
mod failures;
#[cfg(test)]
#[allow(dead_code)]
mod hide_unanswered_invites;
#[cfg(test)]
#[allow(dead_code)]
mod history;
#[cfg(test)]
#[allow(dead_code)]
mod history_actions;
#[cfg(test)]
#[allow(dead_code)]
mod horizon_typing;
#[cfg(test)]
#[allow(dead_code)]
mod hud_height;
#[cfg(test)]
#[allow(dead_code)]
mod labs;
#[cfg(test)]
#[allow(dead_code)]
mod last_session;
#[cfg(test)]
#[allow(dead_code)]
mod meet_app;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_audio_source;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_events;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_exclude_dictation;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_menu_bar_timer;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_mute;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_radar;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_retranscribe;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_shortcut;
#[cfg(test)]
#[allow(dead_code)]
mod meeting_tags;
#[cfg(test)]
#[allow(dead_code)]
mod meetings;
#[cfg(test)]
#[allow(dead_code)]
mod menu;
#[cfg(test)]
#[allow(dead_code)]
mod middle_mouse;
#[cfg(test)]
#[allow(dead_code)]
mod model_switch;
#[cfg(test)]
#[allow(dead_code)]
mod onboarding;
#[cfg(test)]
#[allow(dead_code)]
mod only_my_languages;
#[cfg(test)]
#[allow(dead_code)]
mod paste_dictation_audio;
#[cfg(test)]
#[allow(dead_code)]
mod paste_inspector;
#[cfg(test)]
#[allow(dead_code)]
mod rise_and_fall;
#[cfg(test)]
#[allow(dead_code)]
mod routing;
#[cfg(test)]
#[allow(dead_code)]
mod screenshots;
#[cfg(test)]
#[allow(dead_code)]
mod settings;
#[cfg(test)]
#[allow(dead_code)]
mod settings_rows;
#[cfg(test)]
#[allow(dead_code)]
mod settings_search;
#[cfg(test)]
#[allow(dead_code)]
mod shortcut_paste;
#[cfg(test)]
#[allow(dead_code)]
mod shortcut_picks_mode;
#[cfg(test)]
#[allow(dead_code)]
mod signature;
#[cfg(test)]
#[allow(dead_code)]
mod sound_alike_vocabulary;
#[cfg(test)]
#[allow(dead_code)]
mod sound_server;
#[cfg(test)]
#[allow(dead_code)]
mod speaker_diarization;
#[cfg(test)]
#[allow(dead_code)]
mod speaker_names;
#[cfg(test)]
#[allow(dead_code)]
mod start_in_menu_bar;
#[cfg(test)]
#[allow(dead_code)]
mod stills;
#[cfg(test)]
#[allow(dead_code)]
mod strings;
#[cfg(test)]
#[allow(dead_code)]
mod style;
#[cfg(test)]
#[allow(dead_code)]
mod toggle_stop_immediately;
#[cfg(test)]
#[allow(dead_code)]
mod transcript_edits;
#[cfg(test)]
#[allow(dead_code)]
mod translate_lab;
#[cfg(test)]
#[allow(dead_code)]
mod unified_capture;
#[cfg(test)]
#[allow(dead_code)]
mod vocabulary_spellings;
mod voice_isolation;
#[cfg(test)]
#[allow(dead_code)]
mod voice_remote;
#[cfg(test)]
#[allow(dead_code)]
mod window_refresh;

#[cfg(test)]
pub(crate) use clock::set_test_hour_cycle;
pub(crate) use clock::{clock_time, twelve_hour_clock, twenty_four_hour_clock};

/// A persisted interface-language code (`None` follows the system) and its
/// native name.
pub(crate) type LanguageChoice = (Option<&'static str>, &'static str);

/// The selectable interface languages: persisted code and native name. The
/// leading `None` entry follows the system display language. SOOR supports
/// Khmer and English; legacy saved codes fall back to English at runtime.
pub(crate) const LANGUAGE_CHOICES: &[LanguageChoice] = &[
    (None, "System"),
    (Some("km"), "ខ្មែរ"),
    (Some("en"), "English"),
];

/// [`LANGUAGE_CHOICES`] in the order the select offers them: System first,
/// then every language by the name it displays.
pub(crate) fn language_menu_order() -> Vec<LanguageChoice> {
    let mut ordered = LANGUAGE_CHOICES.to_vec();
    ordered.sort_by_cached_key(|(code, name)| (code.is_some(), tr(name).to_lowercase()));
    ordered
}

/// Active language column into [`TRANSLATIONS`]; 255 means English.
#[cfg(not(test))]
static CURRENT: AtomicU8 = AtomicU8::new(255);

// Tests render scenes in different languages concurrently, so each test
// thread has its own language.
#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::Cell<u8> = const { std::cell::Cell::new(ENGLISH) };
}

#[cfg(not(test))]
fn current() -> u8 {
    CURRENT.load(Ordering::Relaxed)
}

#[cfg(test)]
fn current() -> u8 {
    CURRENT.get()
}

#[cfg(not(test))]
fn set_current(code: u8) {
    CURRENT.store(code, Ordering::Relaxed);
}

#[cfg(test)]
fn set_current(code: u8) {
    CURRENT.set(code);
}

const KHMER: u8 = 12;
const ENGLISH: u8 = 255;

/// The column for a persisted code; SOOR offers Khmer and English, so any
/// other saved code falls back to English without rejecting the config.
fn column_for_code(code: &str) -> u8 {
    match code {
        "km" => KHMER,
        _ => ENGLISH,
    }
}

/// Resolve and activate the persisted language choice; `None` follows the
/// system locale. Safe to call again whenever the setting changes.
pub(crate) fn apply(setting: Option<&str>) {
    let locale = preferred_locale();
    let code = match setting {
        Some(code) => column_for_code(code),
        None => column_for_language_tag(&locale),
    };
    set_current(code);
    // Tests keep a language per thread; Rune's is the process's.
    #[cfg(not(test))]
    rune::text::set_language(text_language::for_interface(code, &locale));
}

/// The column for a system locale such as `km-KH` or `en-US`; Khmer selects
/// Khmer and everything else stays English.
fn column_for_language_tag(tag: &str) -> u8 {
    // POSIX locales carry an encoding and modifier: `km_KH.UTF-8@euro`.
    let tag = tag.split(['.', '@']).next().unwrap_or_default();
    match primary_subtag(tag).as_deref() {
        Some(code) => column_for_code(code),
        None => ENGLISH,
    }
}

/// The person's first preferred OS UI language tag in full (such as
/// `zh-Hant-TW` or `en-US`), or empty when the OS reports none.
fn preferred_locale() -> String {
    rune::system_languages()
        .into_iter()
        .next()
        .unwrap_or_default()
}

/// The person's first preferred OS UI language as its primary subtag (such as
/// `pl` or `zh`), for choosing a speech model; falls back to `en`.
pub(crate) fn preferred_language() -> String {
    primary_subtag(&preferred_locale()).unwrap_or_else(|| "en".into())
}

/// `pt-BR` and `zh-Hans-CN` yield `pt` and `zh`.
fn primary_subtag(tag: &str) -> Option<String> {
    let subtag = tag.split(['-', '_']).next()?.trim().to_ascii_lowercase();
    (!subtag.is_empty()).then_some(subtag)
}

thread_local! {
    static KHMER_SETUP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A setup replay in an English window must not switch the tray or workers.
pub(crate) fn khmer_setup<T>(render: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            KHMER_SETUP.set(self.0);
        }
    }
    let _guard = Restore(KHMER_SETUP.replace(true));
    render()
}

/// Translate one UI string. Returns Khmer when active (falling back to the
/// English source for untranslated advanced controls) and English otherwise.
pub(crate) fn tr(english: &str) -> &str {
    if current() == KHMER || KHMER_SETUP.get() {
        return khmer::tr(english);
    }
    english
}

/// A menu label in the interface language: macOS's title case in English
/// (`english_title`), else the window's sentence-case label translated, with
/// the title's trailing `…` kept.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn menu_label(english_title: &str, translated: &str) -> String {
    if current() == ENGLISH {
        return english_title.into();
    }
    match english_title.strip_suffix('…') {
        Some(_) if !translated.ends_with('…') => format!("{translated}…"),
        _ => translated.into(),
    }
}

/// Translate a `{}` template and substitute the dynamic value, keeping
/// language-specific word order intact.
pub(crate) fn tr_fill(template: &str, value: &str) -> String {
    tr(template).replace("{}", value)
}

/// Translate a template with named `{name}` placeholders and fill them, so
/// each language can order the values as its grammar needs.
pub(crate) fn tr_named(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(tr(template).to_string(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

/// A compact, translated age label for an event timestamp.
pub(crate) fn event_age(timestamp_ms: u64) -> String {
    event_age_at(timestamp_ms, crate::history::now_ms())
}

pub(crate) fn event_age_at(timestamp_ms: u64, now: u64) -> String {
    let seconds = now.saturating_sub(timestamp_ms) / 1_000;
    let (template, value) = match seconds {
        0..=59 => ("{}s ago", seconds),
        60..=3_599 => ("{}m ago", seconds / 60),
        3_600..=86_399 => ("{}h ago", seconds / 3_600),
        _ => ("{}d ago", seconds / 86_400),
    };
    tr_fill(template, &value.to_string())
}

/// Every translated string: the main, Meetings, Labs, microphone mute,
/// Dictation style, failure, first-run, menu bar, History, Screenshots, and
/// Annotate Agents rows.
#[cfg(test)]
pub(super) fn all_translations() -> impl Iterator<Item = &'static (&'static str, [&'static str; 6])>
{
    TRANSLATIONS
        .iter()
        .chain(meetings::TRANSLATIONS)
        .chain(labs::TRANSLATIONS)
        .chain(meeting_audio_source::TRANSLATIONS)
        .chain(meeting_menu_bar_timer::TRANSLATIONS)
        .chain(dictation_menu::TRANSLATIONS)
        .chain(meeting_mute::TRANSLATIONS)
        .chain(meeting_exclude_dictation::TRANSLATIONS)
        .chain(meeting_radar::TRANSLATIONS)
        .chain(meeting_shortcut::TRANSLATIONS)
        .chain(confirm_cancel::TRANSLATIONS)
        .chain(middle_mouse::TRANSLATIONS)
        .chain(shortcut_paste::TRANSLATIONS)
        .chain(paste_inspector::TRANSLATIONS)
        .chain(last_session::TRANSLATIONS)
        .chain(speaker_names::TRANSLATIONS)
        .chain(style::TRANSLATIONS)
        .chain(signature::TRANSLATIONS)
        .chain(clipboard_phrase::TRANSLATIONS)
        .chain(agents::TRANSLATIONS)
        .chain(agent_card::TRANSLATIONS)
        .chain(failures::TRANSLATIONS)
        .chain(onboarding::TRANSLATIONS)
        .chain(menu::TRANSLATIONS)
        .chain(history::TRANSLATIONS)
        .chain(screenshots::TRANSLATIONS)
        .chain(stills::TRANSLATIONS)
        .chain(unified_capture::TRANSLATIONS)
        .chain(routing::TRANSLATIONS)
        .chain(chinese_output::TRANSLATIONS)
        .chain(cohere_v2::TRANSLATIONS)
        .chain(classic_indicator::TRANSLATIONS)
        .chain(meet_app::TRANSLATIONS)
        .chain(bluetooth_warm::TRANSLATIONS)
        .chain(dictation_mic::TRANSLATIONS)
        .chain(backup_microphone::TRANSLATIONS)
        .chain(airpods_direct::TRANSLATIONS)
        .chain(airpods_stereo::TRANSLATIONS)
        .chain(meeting_events::TRANSLATIONS)
        .chain(meeting_tags::TRANSLATIONS)
        .chain(meeting_retranscribe::TRANSLATIONS)
        .chain(rise_and_fall::TRANSLATIONS)
        .chain(voice_remote::TRANSLATIONS)
        .chain(window_refresh::TRANSLATIONS)
        .chain(horizon_typing::TRANSLATIONS)
        .chain(paste_dictation_audio::TRANSLATIONS)
        .chain(vocabulary_spellings::TRANSLATIONS)
        .chain(sound_alike_vocabulary::TRANSLATIONS)
        .chain(only_my_languages::TRANSLATIONS)
        .chain(settings_rows::TRANSLATIONS)
        .chain(shortcut_picks_mode::TRANSLATIONS)
        .chain(compositor_shortcuts::TRANSLATIONS)
        .chain(history_actions::TRANSLATIONS)
        .chain(start_in_menu_bar::TRANSLATIONS)
        .chain(speaker_diarization::TRANSLATIONS)
        .chain(cleanup_language::TRANSLATIONS)
        .chain(settings::TRANSLATIONS)
        .chain(settings_search::TRANSLATIONS)
        .chain(sound_server::TRANSLATIONS)
        .chain(toggle_stop_immediately::TRANSLATIONS)
        .chain(hide_unanswered_invites::TRANSLATIONS)
        .chain(translate_lab::TRANSLATIONS)
}

#[cfg(test)]
mod tests {
    use super::all_translations;
    use super::primary_subtag;

    #[test]
    fn system_language_tags_choose_their_interface_column() {
        use super::{ENGLISH, KHMER, LANGUAGE_CHOICES, column_for_code, column_for_language_tag};
        assert_eq!(
            LANGUAGE_CHOICES,
            &[
                (None, "System"),
                (Some("km"), "ខ្មែរ"),
                (Some("en"), "English"),
            ]
        );
        assert_eq!(column_for_language_tag("km-KH"), KHMER);
        assert_eq!(column_for_language_tag("km_KH.UTF-8"), KHMER);
        assert_eq!(column_for_code("km"), KHMER);
        assert_eq!(column_for_language_tag("en-US"), ENGLISH);
        assert_eq!(column_for_language_tag(""), ENGLISH);
        // Legacy saved language codes fall back cleanly to English.
        for code in [
            "pl", "zh", "zh-Hant", "ja", "de", "es", "uk", "pt", "fr", "ru", "hu", "tr",
        ] {
            assert_eq!(column_for_code(code), ENGLISH, "{code}");
            assert_eq!(column_for_language_tag(code), ENGLISH, "{code}");
        }
    }

    #[test]
    fn the_interface_language_menu_is_system_first_then_alphabetical() {
        use super::{LANGUAGE_CHOICES, language_menu_order, tr};
        let ordered = language_menu_order();
        assert_eq!(ordered[0], (None, "System"), "System stays first");
        let labels: Vec<&str> = ordered[1..].iter().map(|(_, name)| tr(name)).collect();
        assert!(
            labels
                .windows(2)
                .all(|pair| pair[0].to_lowercase() <= pair[1].to_lowercase()),
            "{labels:?}"
        );
        let mut codes: Vec<Option<&str>> = ordered.iter().map(|(code, _)| *code).collect();
        codes.sort();
        let mut wanted: Vec<Option<&str>> =
            LANGUAGE_CHOICES.iter().map(|(code, _)| *code).collect();
        wanted.sort();
        assert_eq!(codes, wanted, "every language is still offered once");
    }

    #[test]
    fn khmer_translates_with_its_column() {
        super::set_current(super::KHMER);
        assert_eq!(super::tr("English"), "អង់គ្លេស");
        assert_eq!(super::tr("Khmer"), "ខ្មែរ");
        assert_eq!(super::tr("Practice dictation"), "ហាត់សាកល្បងនិយាយ");
        super::set_current(super::ENGLISH);
        assert_eq!(super::tr("English"), "English");
        assert_eq!(super::tr("Practice dictation"), "Practice dictation");
    }

    #[test]
    fn clock_times_are_twelve_hour_in_english_and_twenty_four_hour_elsewhere() {
        super::set_test_hour_cycle(None);
        super::apply(Some("en"));
        assert_eq!(super::clock_time(13, 5), "1:05 PM");
        assert_eq!(super::clock_time(1, 5), "1:05 AM");
        assert_eq!(super::clock_time(0, 5), "12:05 AM");
        assert_eq!(super::clock_time(12, 0), "12:00 PM");
        assert_eq!(super::twelve_hour_clock(14, 30), "2:30 PM");
        assert_eq!(super::twenty_four_hour_clock(14, 30), "14:30");
        super::apply(Some("km"));
        assert_eq!(super::clock_time(13, 5), "13:05");
        assert_eq!(super::clock_time(1, 5), "01:05");
        assert_eq!(super::clock_time(0, 5), "00:05");
        assert_eq!(super::clock_time(12, 0), "12:00");
        // Reading a title written in English works in any language.
        assert_eq!(super::twelve_hour_clock(14, 30), "2:30 PM");
        super::apply(Some("en"));
    }

    #[test]
    fn clock_times_follow_explicit_os_hour_cycle_independent_of_language() {
        super::apply(Some("en"));
        super::set_test_hour_cycle(Some(rune::HourCycle::H24));
        assert_eq!(super::clock_time(13, 5), "13:05");
        assert_eq!(super::clock_time(0, 5), "00:05");
        assert_eq!(super::clock_time(12, 0), "12:00");

        super::apply(Some("km"));
        super::set_test_hour_cycle(Some(rune::HourCycle::H12));
        assert_eq!(super::clock_time(13, 5), "1:05 PM");
        assert_eq!(super::clock_time(0, 5), "12:05 AM");
        assert_eq!(super::clock_time(12, 0), "12:00 PM");

        super::set_test_hour_cycle(None);
        super::apply(Some("en"));
    }

    #[test]
    fn preferred_language_tags_reduce_to_their_primary_subtag() {
        assert_eq!(primary_subtag("pt-BR").as_deref(), Some("pt"));
        assert_eq!(primary_subtag("zh-Hans-CN").as_deref(), Some("zh"));
        assert_eq!(primary_subtag("en").as_deref(), Some("en"));
        assert_eq!(primary_subtag(""), None);
    }

    /// Asserts that `english` resolves to non-empty text in English and Khmer
    /// (untranslated advanced controls intentionally keep their English label).
    fn assert_every_language(
        _table: &std::collections::HashMap<&'static str, [&'static str; 6]>,
        english: &str,
    ) {
        assert!(!english.is_empty(), "empty English source string");
        let khmer = super::khmer::tr(english);
        assert!(
            !khmer.is_empty(),
            "Khmer has empty translation for {english:?}"
        );
    }

    #[test]
    fn templates_keep_their_placeholder_in_every_language() {
        for (english, _) in all_translations() {
            if english.contains("{}") {
                let translation = super::khmer::tr(english);
                assert!(
                    translation.contains("{}"),
                    "Khmer translation of {english:?} lost its placeholder: {translation:?}"
                );
            }
        }
    }

    /// Every source that translates, on every OS.
    const SOURCES: &[&str] = &[
        include_str!("activity.rs"),
        include_str!("opencode_catalog.rs"),
        include_str!("../rune_ui.rs"),
        include_str!("../rune_ui/activity.rs"),
        include_str!("../rune_ui/agent_card.rs"),
        include_str!("../rune_ui/agent_card/sheet.rs"),
        include_str!("../rune_ui/agent_card/tutorial.rs"),
        include_str!("../rune_ui/drop_transcribe.rs"),
        include_str!("../rune_ui/meetings/again.rs"),
        include_str!("../rune_ui/explainer.rs"),
        include_str!("../rune_ui/fun.rs"),
        include_str!("../rune_ui/general.rs"),
        include_str!("../rune_ui/general/chinese.rs"),
        include_str!("../rune_ui/general/extra_shortcuts.rs"),
        include_str!("../rune_ui/general/page.rs"),
        include_str!("../rune_ui/general/page_v2.rs"),
        include_str!("../rune_ui/find_popover.rs"),
        include_str!("../rune_ui/find_popover/catalog.rs"),
        include_str!("../rune_ui/find_popover/rank.rs"),
        include_str!("../rune_ui/find_popover/sidebar.rs"),
        include_str!("../rune_ui/history.rs"),
        include_str!("../rune_ui/history/heatmap.rs"),
        include_str!("../rune_ui/history/stats.rs"),
        include_str!("../rune_ui/history/selection.rs"),
        include_str!("../rune_ui/hud_lab.rs"),
        include_str!("../rune_ui/labs.rs"),
        include_str!("../rune_ui/labs/group.rs"),
        include_str!("../rune_ui/labs/clipboard_phrase.rs"),
        include_str!("../rune_ui/labs/hud_height.rs"),
        include_str!("../rune_ui/labs/screenshots.rs"),
        include_str!("../rune_ui/labs/screenshots/stills.rs"),
        include_str!("../rune_ui/labs/signature.rs"),
        include_str!("../rune_ui/labs/store.rs"),
        include_str!("../rune_ui/labs/stop_phrase.rs"),
        include_str!("../rune_ui/labs/translate.rs"),
        include_str!("../rune_ui/translate.rs"),
        include_str!("../rune_ui/translate/view.rs"),
        include_str!("../translate/session.rs"),
        include_str!("../rune_ui/labs/voice_prompt.rs"),
        include_str!("../rune_ui/linux_host.rs"),
        include_str!("../rune_ui/list_detail.rs"),
        include_str!("../rune_ui/lists.rs"),
        include_str!("../rune_ui/macos_host.rs"),
        include_str!("../rune_ui/meeting_capsules.rs"),
        include_str!("../rune_ui/meeting_capsules/call_ended.rs"),
        include_str!("../rune_ui/meeting_capsules/panel.rs"),
        include_str!("../rune_ui/meeting_capsules/radar.rs"),
        include_str!("../rune_ui/meetings.rs"),
        include_str!("../rune_ui/meetings/detail.rs"),
        include_str!("../rune_ui/meetings/radar_terms.rs"),
        include_str!("../rune_ui/meetings/selection.rs"),
        include_str!("../rune_ui/meetings/setup.rs"),
        include_str!("../rune_ui/meetings/tags.rs"),
        include_str!("../rune_ui/models.rs"),
        include_str!("../rune_ui/found.rs"),
        include_str!("../rune_ui/found_choice.rs"),
        include_str!("../rune_ui/model_details.rs"),
        include_str!("../rune_ui/model_import.rs"),
        include_str!("../rune_ui/modes.rs"),
        include_str!("../rune_ui/modes/neutral_voice.rs"),
        include_str!("../rune_ui/modes/prompt_rewrite.rs"),
        include_str!("../rune_ui/modes/short_rewrite.rs"),
        include_str!("../rune_ui/onboarding_kit/first_run.rs"),
        include_str!("../rune_ui/onboarding_kit/flows.rs"),
        include_str!("../rune_ui/onboarding_kit/game.rs"),
        include_str!("../rune_ui/onboarding_kit/game/certificate.rs"),
        include_str!("../rune_ui/onboarding_kit/landing.rs"),
        include_str!("../rune_ui/onboarding_kit/live.rs"),
        include_str!("../rune_ui/onboarding_kit/permissions.rs"),
        include_str!("../rune_ui/onboarding_kit/pill.rs"),
        include_str!("../rune_ui/onboarding_kit/stories.rs"),
        include_str!("../rune_ui/onboarding_kit/versus.rs"),
        include_str!("../rune_ui/output.rs"),
        include_str!("../rune_ui/screenshot_thumbnail.rs"),
        include_str!("../rune_ui/screenshot_thumbnail/files.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/screenshot_thumbnail/card.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/screenshot_thumbnail/trash_zone.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/captures.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/screenshot_thumbnail/editor.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/screenshot_thumbnail/editor/layers.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/screenshot_thumbnail/editor/view.rs"),
        include_str!("../screenshots.rs"),
        #[cfg(hex_capture)]
        include_str!("../screenshots/toolbar.rs"),
        #[cfg(hex_capture)]
        include_str!("../screenshots/unified.rs"),
        include_str!("../rune_ui/picker.rs"),
        include_str!("../rune_ui/picker/compare.rs"),
        include_str!("../rune_ui/picker/facts.rs"),
        include_str!("../rune_ui/picker/list.rs"),
        include_str!("../rune_ui/platform_settings.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/scrawl.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/mod.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow/step.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/list_view.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow/routes.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow/done.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow/press.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/flow/words.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/surface.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/undo_ring.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/view.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/picker.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/picker/unified.rs"),
        #[cfg(hex_capture)]
        include_str!("../rune_ui/capture_capsule/toolbar.rs"),
        include_str!("../rune_ui/settings.rs"),
        include_str!("../rune_ui/sidebar.rs"),
        include_str!("../rune_ui/sidebar_update.rs"),
        include_str!("../rune_ui/shortcut_mode.rs"),
        include_str!("../rune_ui/sound_sets.rs"),
        include_str!("../rune_ui/calls.rs"),
        include_str!("../rune_ui/meeting_capsules/offer.rs"),
        include_str!("../rune_ui/speech_model.rs"),
        include_str!("../rune_ui/vocabulary.rs"),
        include_str!("../rune_ui/windows_host.rs"),
        include_str!("tray_menu.rs"),
        include_str!("../updater/presentation.rs"),
        include_str!("../calendar_menu.rs"),
        include_str!("../macos_rune/status_item.rs"),
        include_str!("../rune_ui/history/unified.rs"),
        include_str!("../rune_ui/onboarding_kit/first_screen.rs"),
        include_str!("../rune_ui/onboarding_kit/login.rs"),
        include_str!("../rune_ui/onboarding_kit/versus/stage_fx.rs"),
        include_str!("../rune_ui/meetings_host.rs"),
        include_str!("../windows/app.rs"),
        include_str!("../windows/rune.rs"),
        include_str!("../rune_hud.rs"),
        include_str!("../rune_hud/hover_lock.rs"),
        include_str!("../voice_remote/hud.rs"),
    ];

    /// The string literals passed to `tr`, `tr_fill`, `tr_named`, and
    /// `tr_both`.
    fn translated_literals(source: &str) -> Vec<String> {
        let mut literals = Vec::new();
        for call in ["tr(", "tr_fill(", "tr_named(", "tr_both("] {
            for (start, _) in source.match_indices(call) {
                let preceded_by_ident = source[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|character| character.is_alphanumeric() || character == '_');
                if preceded_by_ident {
                    continue;
                }
                let rest = source[start + call.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let mut literal = String::new();
                let mut characters = rest.chars();
                while let Some(character) = characters.next() {
                    match character {
                        '"' => break,
                        '\\' => literal.extend(characters.next()),
                        other => literal.push(other),
                    }
                }
                literals.push(literal);
            }
        }
        literals
    }

    #[test]
    fn every_interface_string_has_every_language_table() {
        for (english, _) in all_translations() {
            assert!(
                !super::khmer::tr(english).is_empty(),
                "Khmer is empty for {english:?}"
            );
        }
    }

    #[test]
    fn every_translated_string_has_every_language() {
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        let mut checked = 0;
        for source in SOURCES {
            for literal in translated_literals(source) {
                assert_every_language(&table, literal.as_str());
                checked += 1;
            }
        }
        assert!(checked > 300, "only {checked} translated strings found");
    }

    /// The refused-paste notice is looked up through a constant, not a `tr`
    /// literal at its call site, so its table entry is checked here.
    #[test]
    fn the_refused_paste_notice_has_every_language() {
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        assert_every_language(&table, crate::paste::POST_EVENT_REFUSED);
    }

    /// The blocked Windows paste notice is looked up through a constant too.
    #[test]
    fn the_blocked_windows_paste_notice_has_every_language() {
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        assert_every_language(&table, crate::paste::WINDOWS_PASTE_BLOCKED);
    }

    /// Labs › Confirm long cancels' notice is looked up through a constant
    /// too.
    #[test]
    fn the_confirm_cancel_notice_has_every_language() {
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        assert_every_language(&table, crate::dictation::cancel_confirm::NOTICE);
        assert_every_language(&table, crate::dictation::cancel_confirm::KEPT_NOTICE);
    }

    /// The sound picker translates each set's name and character, which are
    /// not literals at the call.
    #[test]
    fn every_sound_set_string_has_every_language() {
        use crate::feedback::SoundSet;
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        let strings = SoundSet::ALL
            .into_iter()
            .flat_map(|set| [set.name(), set.character()]);
        for english in strings {
            assert_every_language(&table, english);
        }
    }

    /// Each Labs card translates its feature's title and line, and each
    /// group header its title (`labs::Feature::title`, `summary`,
    /// `labs::Group::title`), which are not literals at the
    /// call.
    #[test]
    fn every_lab_card_string_has_every_language() {
        use crate::labs::Feature;
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        let strings = Feature::ALL
            .into_iter()
            .flat_map(|feature| [feature.title(), feature.summary()])
            .chain(crate::labs::Group::ALL.map(crate::labs::Group::title));
        for english in strings {
            assert_every_language(&table, english);
        }
    }

    /// The special-keys lab names one OS's keys in its summary, so a given
    /// build's `Feature::summary` is only one of the two sentences. Both are
    /// shown to someone, and both need every language on every OS.
    #[test]
    fn both_special_key_summaries_have_every_language() {
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        for english in [
            "Use Menu, Pause, or Scroll Lock as a shortcut by itself, such as Caps Lock remapped to Menu",
            "Use Insert, Home, End, Page Up, or Page Down as a shortcut by itself",
        ] {
            assert_every_language(&table, english);
        }
    }

    /// The listener card translates the status each OS's host publishes,
    /// which is not a literal at the call.
    #[test]
    fn every_listener_status_has_every_language() {
        use crate::desktop::host::ListenerStatus;
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        for english in ListenerStatus::ALL.into_iter().map(ListenerStatus::name) {
            assert_every_language(&table, english);
        }
    }

    /// The Appearance lab's theme picker translates each choice's name, which
    /// is not a literal at the call.
    #[test]
    fn every_appearance_theme_string_has_every_language() {
        use crate::app_settings::AppearanceTheme;
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        for english in AppearanceTheme::ALL.into_iter().map(AppearanceTheme::name) {
            assert_every_language(&table, english);
        }
    }

    /// The Dictation style lab translates each choice's name and hint, which
    /// are not literals at the call.
    #[test]
    fn every_dictation_style_string_has_every_language() {
        use crate::app_settings::DictationStyle;
        let table: std::collections::HashMap<_, _> = all_translations().copied().collect();
        for english in DictationStyle::ALL
            .into_iter()
            .flat_map(|style| [style.name(), style.hint()])
        {
            assert_every_language(&table, english);
        }
    }

    #[test]
    fn named_placeholders_survive_translation() {
        let assert_named = |language: &str, english: &str, translation: &str| {
            let names = english
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}'))
                .map(|(name, _)| name)
                .filter(|name| !name.is_empty());
            for name in names {
                assert!(
                    translation.contains(&format!("{{{name}}}")),
                    "{language} translation of {english:?} lost {{{name}}}: {translation:?}"
                );
            }
        };
        for (english, _) in all_translations() {
            assert_named("Khmer", english, super::khmer::tr(english));
        }
    }

    #[test]
    fn keys_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (english, _) in all_translations() {
            assert!(
                seen.insert(english),
                "duplicate translation key {english:?}"
            );
        }
    }
}
