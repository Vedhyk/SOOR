use super::*;
use crate::desktop::file_dialog::{self, Dialog, Filter, Pending, Target};
use crate::rune_ui::settings_body;
use crate::skills::{self, SkillEffort, UserSkill};
use controls::button;
use rune::{TextEdit, edit_access};
use rune_kit::TextInput;
use std::sync::mpsc::{self, Receiver};

pub(in crate::rune_ui) struct SkillsPane {
    full_pack: Option<bool>,
    readonly: bool,
    items: Vec<UserSkill>,
    search: TextEdit,
    creating: bool,
    name_draft: TextEdit,
    prompt_draft: TextEdit,
    effort: SkillEffort,
    notice: Option<String>,
    chooser: Option<Pending>,
    worker: Option<Receiver<Result<UserSkill, String>>>,
}

impl SkillsPane {
    pub(in crate::rune_ui) fn missing_defaults(&self) -> bool {
        skills::missing_defaults(&self.items, self.full_pack.unwrap_or(false))
    }
}

impl Default for SkillsPane {
    fn default() -> Self {
        Self {
            full_pack: None,
            readonly: false,
            items: Vec::new(),
            search: TextEdit::default(),
            creating: false,
            name_draft: TextEdit::default(),
            prompt_draft: TextEdit::default(),
            effort: SkillEffort::Low,
            notice: None,
            chooser: None,
            worker: None,
        }
    }
}

fn refresh(ui: &mut Ui) {
    ui.skills.items = skills::load_skills();
    ui.skills.full_pack = Some(crate::license::current_entitlements().full_skills_pack);
}

/// Disables disk seeding and license file writes so read-only snapshot renders leave the data folder untouched.
pub(in crate::rune_ui) fn skip_disk_seed(ui: &mut Ui) {
    ui.skills.readonly = true;
}

pub(in crate::rune_ui) fn poll(ui: &mut Ui) -> bool {
    let mut changed = false;
    if ui.live()
        && !ui.skills.readonly
        && ui.skills.full_pack != Some(crate::license::current_entitlements().full_skills_pack)
    {
        refresh(ui);
        changed = true;
    }
    if let Some(choice) = ui.skills.chooser.as_ref().and_then(Pending::poll) {
        ui.skills.chooser = None;
        if let Ok(Some(path)) = choice {
            let (tx, rx) = mpsc::sync_channel(1);
            ui.skills.worker = Some(rx);
            ui.skills.notice = Some("Importing skill…".into());
            let _ = std::thread::Builder::new()
                .name("soor-skill-import".into())
                .spawn(move || {
                    let _ = tx.send(skills::import_markdown_file(&path));
                });
            changed = true;
        }
    }
    if let Some(rx) = &ui.skills.worker
        && let Ok(result) = rx.try_recv()
    {
        ui.skills.worker = None;
        match result {
            Ok(skill) => {
                ui.skills.notice = Some(format!("Saved skill \"{}\".", skill.name));
                refresh(ui);
            }
            Err(err) => {
                ui.skills.notice = Some(err);
            }
        }
        changed = true;
    }
    changed
}

fn choose_markdown(ui: &mut Ui) {
    if ui.skills.chooser.is_some() || ui.skills.worker.is_some() {
        return;
    }
    let waker = ui.modes.waker.clone();
    ui.skills.chooser = Some(file_dialog::open(
        Dialog {
            title: "Upload Skill (.md)".into(),
            target: Target::File(vec![Filter {
                label: "Markdown".into(),
                extensions: &["md", "txt"],
            }]),
            directory: skills::skills_dir(),
        },
        move || {
            if let Some(wake) = &waker {
                wake();
            }
        },
    ));
}

pub(in crate::rune_ui) fn pane(ui: &Ui, p: Paint) -> El {
    let mut content = controls::page(p, "skills-content");
    let query = ui.skills.search.text.trim().to_ascii_lowercase();
    let search_bar = TextInput::new(&ui.skills.search)
        .leading_icon(p.k.glyph.search)
        .width(None)
        .placeholder("Search skills…")
        .on_edit(edit_access(|ui: &mut Ui| &mut ui.skills.search))
        .build(p.k)
        .key("skills-search");
    content = content.child(search_bar).child(controls::card(
        p,
        "skills-library",
        filtered_rows(ui, p, &query),
    ));
    settings_body(p, "skills-scroll", content)
}

fn filtered_rows(ui: &Ui, p: Paint, query: &str) -> Vec<CardRow> {
    let items: Vec<UserSkill> = if ui.skills.full_pack.is_some() {
        ui.skills.items.clone()
    } else if ui.live() {
        skills::load_skills()
    } else {
        Vec::new()
    }
    .into_iter()
    .filter(|s| {
        query.is_empty()
            || s.name.to_ascii_lowercase().contains(query)
            || s.description.to_ascii_lowercase().contains(query)
            || s.prompt.to_ascii_lowercase().contains(query)
    })
    .collect();

    let mut rows = Vec::new();
    let header_controls = row()
        .gap(8.0)
        .child(button(
            p,
            "skills-paste",
            "Paste skill",
            ButtonKind::Secondary,
            |ui, _| {
                if ui.skills.worker.is_some() {
                    return;
                }
                let clip = read_clipboard_text().unwrap_or_default();
                if clip.trim().is_empty() {
                    ui.skills.notice =
                        Some("Copy a shared SOOR skill first, then click Paste skill.".into());
                    return;
                }
                let (tx, rx) = mpsc::sync_channel(1);
                ui.skills.worker = Some(rx);
                ui.skills.notice = Some("Importing skill from clipboard…".into());
                let _ = std::thread::Builder::new()
                    .name("soor-skill-paste".into())
                    .spawn(move || {
                        let _ = tx.send(skills::import_from_markdown_text(&clip));
                    });
            },
        ))
        .child(button(
            p,
            "skills-upload",
            "Upload .md…",
            ButtonKind::Secondary,
            |ui, _| choose_markdown(ui),
        ))
        .child(button(
            p,
            "skills-new",
            if ui.skills.creating {
                "Close"
            } else {
                "+ New skill"
            },
            ButtonKind::Secondary,
            |ui, _| {
                ui.skills.creating = !ui.skills.creating;
                ui.skills.notice = None;
            },
        ));
    rows.push(
        icon_row(
            p,
            "skills-library",
            &LANGUAGES,
            "Selection skills",
            Some("Short prompts shown when you highlight text (stored in ~/.config/soor/skills). Imports stay local."),
            header_controls,
        )
        .into(),
    );

    if ui.skills.creating {
        let form = col()
            .gap(8.0)
            .w_full()
            .child(
                row()
                    .gap(8.0)
                    .child(
                        TextInput::new(&ui.skills.name_draft)
                            .width(Some(180.0))
                            .placeholder("Skill name (e.g. Husband → Wife)")
                            .on_edit(edit_access(|ui: &mut Ui| &mut ui.skills.name_draft))
                            .build(p.k)
                            .key("skills-name-input"),
                    )
                    .child(button(
                        p,
                        "skills-effort",
                        if ui.skills.effort == SkillEffort::Low {
                            "Effort: Low"
                        } else {
                            "Effort: Medium"
                        },
                        ButtonKind::Secondary,
                        |ui, _| {
                            ui.skills.effort = match ui.skills.effort {
                                SkillEffort::Low => SkillEffort::Medium,
                                SkillEffort::Medium => SkillEffort::Low,
                            };
                        },
                    )),
            )
            .child(
                TextInput::new(&ui.skills.prompt_draft)
                    .width(None)
                    .placeholder("Paste instructions or long skill prompt…")
                    .on_edit(edit_access(|ui: &mut Ui| &mut ui.skills.prompt_draft))
                    .build(p.k)
                    .key("skills-prompt-input"),
            )
            .child(
                row()
                    .gap(8.0)
                    .child(button(
                        p,
                        "skills-save",
                        "Save skill",
                        ButtonKind::Primary,
                        |ui, _| {
                            let name = ui.skills.name_draft.text.clone();
                            let raw = ui.skills.prompt_draft.text.clone();
                            let effort = ui.skills.effort;
                            let (tx, rx) = mpsc::sync_channel(1);
                            ui.skills.worker = Some(rx);
                            ui.skills.creating = false;
                            ui.skills.name_draft = TextEdit::default();
                            ui.skills.prompt_draft = TextEdit::default();
                            ui.skills.notice = Some("Saving skill…".into());
                            let _ = std::thread::Builder::new()
                                .name("soor-skill-save".into())
                                .spawn(move || {
                                    let _ = tx.send(skills::create_named_skill(
                                        &name, &raw, effort, true,
                                    ));
                                });
                        },
                    ))
                    .child(button(
                        p,
                        "skills-cancel",
                        tr("Cancel"),
                        ButtonKind::Secondary,
                        |ui, _| ui.skills.creating = false,
                    )),
            );
        rows.push(form.key("skills-create-form").px(16.0).py(12.0).into());
    }

    for skill in items {
        let id_pin = skill.id.clone();
        let id_del = skill.id.clone();
        let skill_md = skills::format_skill_markdown(&skill);
        let skill_name_copy = skill.name.clone();
        let key = format!("skill-row-{}", skill.id);
        let copy_key = format!("skill-copy-{}", skill.id);
        let pin_key = format!("skill-pin-{}", skill.id);
        let del_key = format!("skill-del-{}", skill.id);
        let desc = if !skill.description.is_empty() {
            format!("{} · {} effort", skill.description, skill.effort.as_str())
        } else {
            let preview: String = skill.prompt.chars().take(72).collect();
            format!("{preview}… ({})", skill.effort.as_str())
        };
        let controls = row()
            .gap(6.0)
            .child(button(
                p,
                &copy_key,
                "Copy",
                ButtonKind::Secondary,
                move |ui, _| {
                    let md = skill_md.clone();
                    std::thread::spawn(move || {
                        write_clipboard_text(md);
                    });
                    ui.skills.notice = Some(format!(
                        "Copied \"{skill_name_copy}\" — share in Telegram or Paste skill in SOOR."
                    ));
                },
            ))
            .child(button(
                p,
                &pin_key,
                if skill.pinned { "Pinned" } else { "Pin" },
                ButtonKind::Secondary,
                move |ui, _| {
                    let _ = skills::toggle_pin(&id_pin);
                    refresh(ui);
                },
            ))
            .child(button(
                p,
                &del_key,
                "Remove",
                ButtonKind::Secondary,
                move |ui, _| {
                    let _ = skills::delete_skill(&id_del);
                    refresh(ui);
                },
            ));
        rows.push(
            icon_row(
                p,
                &key,
                &LANGUAGES,
                &skill.name,
                Some(desc.as_str()),
                controls,
            )
            .into(),
        );
    }

    if query.is_empty()
        && skills::missing_defaults(&ui.skills.items, ui.skills.full_pack.unwrap_or(false))
    {
        rows.push(
            icon_row(
                p,
                "skills-restore-defaults",
                &LANGUAGES,
                "Khmer starter pack",
                Some("Restore any removed built-in Khmer & bilingual skills."),
                button(
                    p,
                    "skills-restore-btn",
                    "Restore defaults",
                    ButtonKind::Secondary,
                    |ui, _| {
                        let count = skills::restore_starter_pack();
                        refresh(ui);
                        ui.skills.notice = Some(if count > 0 {
                            format!("Restored {count} built-in skill(s).")
                        } else {
                            "All built-in Khmer skills are already installed.".into()
                        });
                    },
                ),
            )
            .into(),
        );
    }

    if let Some(msg) = &ui.skills.notice {
        rows.push(note("skills-notice", msg, p.muted()).into());
    }
    rows
}
