use super::*;
use crate::api_key::Key;
use controls::button;
use rune::{TextEdit, edit_access};
use rune_kit::TextInput;

#[derive(Default)]
pub(in crate::rune_ui) struct BilingualPane {
    editing: Option<&'static str>,
    draft: TextEdit,
    notice: Option<&'static str>,
}

fn save(ui: &mut Ui) {
    let mut settings = ui.settings.smart_cleanup.clone();
    let value = ui.bilingual.draft.text.trim();
    let valid = match ui.bilingual.editing {
        Some("base") => {
            if settings.cloud {
                settings.cloud_base_url = value.into()
            } else {
                settings.base_url = value.into()
            }
            settings.endpoint().is_some()
        }
        Some("model") => {
            if settings.cloud {
                settings.cloud_model = value.into()
            } else {
                settings.model = value.into()
            }
            !value.is_empty()
        }
        Some("timeout") => {
            settings.timeout_ms = value.parse().unwrap_or(0);
            (1..=10000).contains(&settings.timeout_ms)
        }
        _ => false,
    };
    if valid {
        ui.update(|s| s.smart_cleanup = settings);
        ui.bilingual = Default::default();
    } else {
        ui.bilingual.notice = Some("Check the value and try again.");
    }
}

fn field(ui: &Ui, p: Paint, id: &'static str, label: &str, value: String) -> CardRow {
    let editing = ui.bilingual.editing == Some(id);
    let key = format!("bilingual-{id}");
    let control = if editing {
        row()
            .gap(8.)
            .child(
                TextInput::new(&ui.bilingual.draft)
                    .width(Some(200.))
                    .placeholder(label)
                    .on_edit(edit_access(|ui: &mut Ui| &mut ui.bilingual.draft))
                    .on_submit(|ui: &mut Ui, _| save(ui))
                    .build(p.k)
                    .key("bilingual-input"),
            )
            .child(button(
                p,
                "bilingual-save",
                tr("Save"),
                ButtonKind::Secondary,
                |ui, _| save(ui),
            ))
            .child(button(
                p,
                "bilingual-cancel",
                tr("Cancel"),
                ButtonKind::Secondary,
                |ui, _| ui.bilingual = Default::default(),
            ))
    } else {
        let current = value.clone();
        button(
            p,
            &format!("edit-{id}"),
            tr("Edit"),
            ButtonKind::Secondary,
            move |ui, _| {
                ui.bilingual = BilingualPane {
                    editing: Some(id),
                    draft: TextEdit::new(current.clone()),
                    notice: None,
                };
            },
        )
    };
    icon_row(
        p,
        &key,
        &LANGUAGES,
        tr(label),
        (!editing).then_some(value.as_str()),
        control,
    )
    .into()
}

fn key_row(p: Paint, key: Key, id: &str, label: &str, endpoint: String) -> CardRow {
    let controls = row()
        .gap(8.)
        .child(button(
            p,
            &format!("paste-{id}"),
            tr("Paste key"),
            ButtonKind::Secondary,
            move |_, tx| {
                let endpoint = endpoint.clone();
                tx.read_clipboard(move |ui: &mut Ui, content, _| {
                    ui.bilingual.notice = Some(if key.save(&endpoint, content.text()) {
                        "Key saved on this device."
                    } else {
                        "Could not save key."
                    });
                });
            },
        ))
        .child(button(
            p,
            &format!("clear-{id}"),
            tr("Remove"),
            ButtonKind::Secondary,
            move |ui, _| {
                ui.bilingual.notice = Some(if key.remove() {
                    "Key removed."
                } else {
                    "Could not remove key."
                });
            },
        ));
    icon_row(p, id, &LANGUAGES, tr(label), None, controls).into()
}

pub(super) fn rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let s = &ui.settings.smart_cleanup;
    let mut rows = Vec::new();
    #[cfg(target_os = "macos")]
    {
        let selected_engine = usize::from(!ui.settings.labs.antigravity_dictation);
        let engine_labels = [tr("SOOR Signature"), tr("Offline")];
        let engine_desc = if selected_engine == 0 {
            tr("Live streaming Khmer and English with automatic cleanup (default).")
        } else {
            tr("100% on-device SOOR ASR v2 for Khmer and English. Free and unlimited.")
        };
        let picker = controls::segmented(
            p,
            "soor-khmer-engine-picker",
            &engine_labels,
            selected_engine,
            |ui, idx| {
                ui.update(|s| {
                    s.cloud_mode = false;
                    let signature = idx == 0;
                    crate::labs::Feature::AntigravityDictation.set(s, signature);
                    s.smart_cleanup.hybrid_offline = false;
                });
            },
        );
        rows.push(
            icon_row(
                p,
                "soor-antigravity",
                &WAVE,
                tr("Khmer speech engine"),
                Some(engine_desc),
                picker,
            )
            .into(),
        );
    }
    #[cfg(not(target_os = "macos"))]
    {
        rows.push(
            icon_row(
                p,
                "soor-antigravity",
                &WAVE,
                tr("Khmer speech engine"),
                Some(tr(
                    "100% on-device SOOR ASR v2 for Khmer and English. Free and unlimited.",
                )),
                controls::segmented(
                    p,
                    "soor-khmer-engine-picker",
                    &[tr("Offline")],
                    0,
                    |_, _| {},
                ),
            )
            .into(),
        );
    }
    #[cfg(target_os = "macos")]
    if ui.settings.labs.antigravity_dictation {
        if let Some(action) = crate::antigravity::setup_action() {
            rows.push(
                icon_row(
                    p,
                    "signature-setup",
                    &WAVE,
                    tr("Finish setting up SOOR Signature"),
                    Some("Sign in with Google in your browser (password recovery is handled by Google)."),
                    button(
                        p,
                        "signature-connect",
                        tr(action),
                        ButtonKind::Secondary,
                        move |ui, _| {
                            let ok = crate::antigravity::sign_in();
                            ui.bilingual.notice = Some(if ok {
                                "Opened Google sign-in in your browser."
                            } else {
                                "Could not open Google sign-in. Local dictation is still available."
                            });
                        },
                    ),
                )
                .into(),
            );
        } else {
            rows.push(
                icon_row(
                    p,
                    "signature-account",
                    &WAVE,
                    tr("Google account"),
                    Some(tr(
                        "Signed in with Google. Password recovery is handled by Google.",
                    )),
                    button(
                        p,
                        "signature-signout",
                        tr("Sign out"),
                        ButtonKind::Secondary,
                        |ui, _| {
                            ui.bilingual.notice = Some(if crate::antigravity::sign_out() {
                                "Signed out of Google account."
                            } else {
                                "Could not sign out."
                            });
                        },
                    ),
                )
                .into(),
            );
        }
    }
    rows.push(
        icon_toggle_row(
            p,
            "bilingual-scribe",
            &WAVE,
            tr("Cloud bilingual speech"),
            tr("Send Khmer shortcut audio to ElevenLabs Scribe. If unavailable, use the local model."),
            ui.settings.cloud_mode,
            |ui| {
                ui.update(|s| {
                    s.cloud_mode = !s.cloud_mode;
                    if s.cloud_mode {
                        s.labs.antigravity_dictation = false;
                        s.smart_cleanup.hybrid_offline = false;
                    }
                });
            },
        ).into(),
    );
    if ui.settings.cloud_mode {
        rows.push(key_row(
            p,
            Key::Scribe,
            "bilingual-scribe-key",
            "ElevenLabs API key",
            String::new(),
        ));
    }
    rows.push(
        icon_toggle_row(
            p,
            "bilingual-cleanup",
            &LANGUAGES,
            tr("Smart Bilingual Cleanup"),
            tr("Polish Khmer and English after spacing. English shortcut dictation stays local."),
            s.enabled,
            |ui| {
                ui.update(|s| s.smart_cleanup.enabled = !s.smart_cleanup.enabled);
                ui.bilingual = Default::default();
            },
        )
        .into(),
    );
    if s.enabled {
        rows.push(
            icon_toggle_row(
                p,
                "bilingual-provider",
                &LANGUAGES,
                tr("Cloud API"),
                if s.cloud {
                    tr("Send transcript text to your HTTPS provider.")
                } else {
                    tr("Local OpenAI-compatible server on this device.")
                },
                s.cloud,
                |ui| {
                    ui.update(|s| {
                        let c = &mut s.smart_cleanup;
                        c.cloud = !c.cloud;
                    });
                    ui.bilingual = Default::default();
                },
            )
            .into(),
        );
        rows.push(field(ui, p, "base", "Base URL", s.base().into()));
        rows.push(field(
            ui,
            p,
            "model",
            "Cleanup model",
            s.model_name().into(),
        ));
        rows.push(field(
            ui,
            p,
            "timeout",
            "Timeout (1–10000 ms)",
            s.timeout_ms.to_string(),
        ));
        if let Some(endpoint) = s.endpoint() {
            rows.push(key_row(
                p,
                Key::Cleanup,
                "bilingual-cleanup-key",
                "Cleanup API key",
                endpoint,
            ));
        }
    }
    if let Some(msg) = ui.bilingual.notice {
        rows.push(note("bilingual-notice", tr(msg), p.muted()).into());
    }
    rows
}
