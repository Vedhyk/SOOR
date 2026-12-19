//! General's basics, then every other setting under its own section.
use super::*;
use crate::rune_ui::controls::section;
use crate::rune_ui::{platform_settings as os, settings_body};

pub(in crate::rune_ui) fn pane(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    if rows_v2(ui) {
        return super::page_v2::pane(ui, p, layer);
    }
    let permissions = os::permissions_section(ui, p);
    let needs_permissions = permissions.is_some();
    let mut content = controls::page(p, "content")
        .child(signature_hero(ui, p, needs_permissions))
        .children(permissions)
        .children(os::error_section(ui, p));
    if ui.platform.caps.listener_control {
        content = content.child(s::listener_card(ui, p).1);
    }
    if !ui.records_shortcuts() {
        content = content.child(s::desktop_commands(ui, p));
    }
    content = content
        .child(basics(ui, p, layer))
        .child(section(p, "license", tr("License"), license::rows(ui, p)))
        .child(section(
            p,
            "bilingual",
            tr("Speech engine"),
            bilingual::rows(ui, p),
        ));
    if std::env::var_os("SOOR_SHOW_AGENT_TOOLS").is_some() {
        content = content.child(crate::rune_ui::agent_card::section(ui, p));
    }
    for (key, title, rows) in [
        ("audio", tr("Audio"), audio(ui, p, layer)),
        ("more-dictation", tr("Dictation"), dictation(ui, p, layer)),
        ("output", tr("Pasting"), pasting(ui, p)),
    ] {
        if !rows.is_empty() {
            content = content.child(section(p, key, title, rows));
        }
    }
    content = content.child(history_section(ui, p, layer));
    let application = application(ui, p, layer);
    if !application.is_empty() {
        content = content.child(section(p, "application", tr("Application"), application));
    }
    settings_body(p, "general-scroll", content)
}

/// Architectural Khmer-first status hero anchoring the top of General:
/// Angkor Wat brass medallion, live pulsing status dot, active speech engine,
/// and a calm 3-bar brass heartbeat wave.
fn signature_hero(ui: &Ui, p: Paint, needs_permissions: bool) -> El {
    let status_title = if needs_permissions {
        tr("SOOR · Action needed")
    } else {
        tr("SOOR · Ready")
    };
    let subtitle = if ui.settings.labs.antigravity_dictation {
        tr("Active engine: SOOR Signature · Selection Pill on")
    } else if ui.settings.cloud_mode {
        tr("Active engine: Cloud Scribe · Selection Pill on")
    } else if ui.settings.smart_cleanup.hybrid_offline {
        tr("Active engine: Hybrid Offline · Selection Pill on")
    } else {
        tr("Active engine: Local Khmer · Selection Pill on")
    };
    let dot_color = if needs_permissions {
        p.k.c.danger.fg
    } else {
        p.accent()
    };
    let medallion = row()
        .key("hero-medallion")
        .w(36.0)
        .h(36.0)
        .radius(18.0)
        .center()
        .fill(p.k.c.bg_deep)
        .border(p.hair, p.k.c.border_muted)
        .child(rune::icon(&controls::soor::ANGKOR_MARK, 20.0).color(p.accent()));
    let copy = col()
        .key("hero-copy")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(p.branded(status_title).font(p.title()).color(p.text()))
                .child(controls::pulsing_dot(dot_color)),
        )
        .child(text(subtitle).font(p.description()).color(p.muted()).wrap());
    let wave = row()
        .key("hero-wave")
        .gap(3.0)
        .center_y()
        .child(
            el().w(3.0)
                .h(8.0)
                .radius(1.5)
                .fill(p.accent())
                .looping(rune::LoopSpec::opacity(1.8, 0.0, 0.9, 0.25)),
        )
        .child(
            el().w(3.0)
                .h(14.0)
                .radius(1.5)
                .fill(p.accent())
                .looping(rune::LoopSpec::opacity(1.8, 0.3, 1.0, 0.35)),
        )
        .child(
            el().w(3.0)
                .h(10.0)
                .radius(1.5)
                .fill(p.accent())
                .looping(rune::LoopSpec::opacity(1.8, 0.6, 0.9, 0.25)),
        );
    row()
        .key("soor-signature-hero")
        .px(controls::METRICS.row_px)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .radius(p.k.radius.lg)
        .fill(p.k.c.surface_base)
        .border_gradient(p.hair, p.accent(), p.k.c.border_muted)
        .child(medallion)
        .child(copy)
        .child(wave)
}

pub(in crate::rune_ui) fn shows_keep_audio() -> bool {
    let feature = crate::labs::Feature::KeepRecordings;
    feature.audience().reaches(crate::dev_build::is_dev_build()) && feature.managed().is_none()
}

/// History's settings: how long dictations are kept, Labs › Keep recordings
/// where that lab shows, and Clear all, which asks before it clears.
fn history_section(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    section(p, "history", tr("History"), history_rows(ui, p, layer))
}

/// [`history_section`]'s rows, which Labs › New settings window places itself.
pub(super) fn history_rows(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> Vec<CardRow> {
    use crate::history::HistoryRetention;
    use crate::rune_ui::history;
    let v2 = rows_v2(ui);
    let saved = ui.settings.history_retention;
    let selected = HistoryRetention::ALL
        .iter()
        .position(|retention| *retention == saved)
        .unwrap_or(0);
    let mut rows: Vec<CardRow> = vec![
        icon_row(
            p,
            "history-retention-row",
            &CLOCK,
            v2_copy(v2, tr("Keep history for"), tr("Retention")),
            Some(if saved.is_off() {
                tr("Keeps no new dictations")
            } else {
                tr("Shortening this period immediately removes older dictations")
            }),
            pick_select(
                ui,
                p,
                "history-retention",
                tr("History retention"),
                HistoryRetention::ALL
                    .iter()
                    .map(|retention| tr(retention.label()))
                    .collect(),
                selected,
                |ui: &mut Ui, index| history::set_retention(ui, HistoryRetention::ALL[index]),
                layer,
            ),
        )
        .into(),
    ];
    if shows_keep_audio() {
        let keep_audio = crate::labs::Feature::KeepRecordings;
        let on = ui.settings.labs.keep_recordings;
        rows.push(
            controls::pressable_row(
                controls::icon_row_tagged(
                    p,
                    "history-keep-audio",
                    &crate::rune_ui::icons::SPEAKER,
                    tr("Keep recordings"),
                    Some(crate::rune_ui::lists::lab_tag(p)),
                    Some(v2_copy(
                        v2,
                        tr("Saves the audio so you can transcribe a dictation again"),
                        tr("Lets you transcribe a dictation again"),
                    )),
                    controls::row_switch(p, on),
                ),
                on,
            )
            .on_press(move |ui: &mut Ui| {
                ui.update(|settings| keep_audio.set(settings, !on));
            })
            .into(),
        );
    }
    let (title, confirm) = history::clear_labels(ui);
    let title = if v2 && !ui.history.clear_armed {
        tr("Delete all history")
    } else {
        title
    };
    let control = if ui.history.clear_armed {
        row()
            .key("history-clear-asking")
            .gap(8.0)
            .center_y()
            .child(row_button(
                p,
                "history-cancel-clear",
                tr("Cancel"),
                ButtonKind::Secondary,
                |ui: &mut Ui, tx| {
                    ui.history.cancel_clear(tx);
                },
            ))
            .child(row_button(
                p,
                "history-confirm-clear",
                confirm,
                ButtonKind::Danger,
                |ui: &mut Ui, _| history::clear(ui),
            ))
    } else {
        row_button(
            p,
            "history-clear",
            v2_copy(v2, tr("Delete…"), tr("Clear…")),
            ButtonKind::Secondary,
            |ui: &mut Ui, tx| {
                history::clear(ui);
                tx.focus("history-cancel-clear", tx.focus_visible());
            },
        )
    };
    rows.push(
        icon_row(
            p,
            "history-clear-row",
            &rune_theme_opencode::icons::TRASH,
            title,
            None,
            control,
        )
        .into(),
    );
    rows
}

/// A cancel shortcut. In Toggle it discards the recording; Labs › Cancel in
/// any mode makes it do the same in Hold and double-tap. A shortcuts portal
/// would hold its key from every app for as long as SOOR runs, so on Wayland
/// it says to bind `hex dictation cancel` in the desktop instead. Its
/// description comes back for search too.
pub(super) fn cancel_rows(ui: &Ui, p: Paint) -> (&'static str, Vec<CardRow>) {
    if matches!(
        ui.shortcuts(),
        Some(crate::desktop::host::DesktopShortcuts::Portal(_))
    ) {
        let description =
            tr("Bind soor dictation cancel to a key in your desktop's keyboard shortcuts");
        return (
            description,
            vec![
                icon_row(
                    p,
                    "cancel-shortcut",
                    &CIRCLE_X,
                    tr("Cancel"),
                    Some(description),
                    row().key("cancel-shortcut-control"),
                )
                .into(),
            ],
        );
    }
    let description = tr("Discards the recording");
    (
        description,
        shortcut_rows(
            ui,
            p,
            "cancel-shortcut",
            &CIRCLE_X,
            tr("Cancel"),
            ShortcutTarget::Cancel,
            Some(description),
        ),
    )
}
