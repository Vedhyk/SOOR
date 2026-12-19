//! Perplexity-style floating quick-action trigger & vertical menu on macOS.
//!
//! Two-stage progressive disclosure:
//! 1. On completed text selection (drag or double-click), shows a compact
//!    20x20 circular Liquid Glass SOOR rice-grain trigger offset from the cursor.
//! 2. Clicking the trigger expands a compact vertical menu (`Improve Prompt`,
//!    `Write / Reply Email`, `Summarize`, `Rewrite`, `Translate`, `Hide`).
//!
//! Uses `OverlayPlacement::Rect` + `OverlayInput::All` so only the visible
//! pill/menu rectangle receives pointer events while everything outside passes
//! straight through to the underlying application.

/// Screen-space rectangle in points (x, y, width, height).
type ScreenBounds = (f32, f32, f32, f32);

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSEvent, NSWorkspace};
use rune::{
    Anim, Cursor, Cx, El, Icon, Key, KeyEvent, KeyPolicy, LoopSpec, OverlayHandle, OverlayInput,
    OverlayLevel, OverlayOptions, OverlayPlacement, OverlaySpec, ScrollSpec, Spring, SpringPair,
    TextEdit, Transition, Tx, col, el, row, text,
};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, TextInput};

use super::controls::{CAPSULE, METRICS, PushSize, soor::ANGKOR_MARK};
use super::glass;
use crate::continuation::InputActivity;
use crate::quick_actions::QuickAction;

const TRIGGER_SIZE: f32 = 24.0;
const MENU_W: f32 = 228.0;
const LOADING_W: f32 = 176.0;
const LOADING_H: f32 = CAPSULE.header_h;
const CARD_W: f32 = 356.0;
const CARD_MIN_H: f32 = 196.0;
const CARD_MAX_H: f32 = 384.0;
const ERROR_H: f32 = 148.0;
const SCREEN_PAD: f32 = 12.0;
const CURSOR_GAP: f32 = 14.0;
const MIN_SELECTION_CHARS: usize = 3;

const PILL_ENTER: Spring = Spring::new(0.24, 0.12);
const PILL_EXIT: Spring = Spring::new(0.16, 0.0);
const PILL_REDUCED: Spring = Spring::new(0.15, 0.0);

static ICON_RETRY: Icon = Icon {
    name: "soor-pill-retry",
    view: 16.0,
    body: "<path d=\"M13.5 8a5.5 5.5 0 1 1-1.4-3.65M13.5 2.5v2.5H11\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
};

static ICON_COPY: Icon = Icon {
    name: "soor-pill-copy",
    view: 16.0,
    body: "<rect x=\"5.5\" y=\"5.5\" width=\"7.5\" height=\"7.5\" rx=\"1.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\"/><path d=\"M10.5 5.5V4a1.5 1.5 0 0 0-1.5-1.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\"/>",
};

static ICON_BACK: Icon = Icon {
    name: "soor-pill-back",
    view: 16.0,
    body: "<path d=\"M10 3.5 5.5 8 10 12.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.4\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
};

static ICON_SPARKLE: Icon = Icon {
    name: "soor-pill-sparkle",
    view: 16.0,
    body: "<path d=\"M8 2l1.2 3.8L13 7l-3.8 1.2L8 12l-1.2-3.8L3 7l3.8-1.2Z\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" stroke-linejoin=\"round\"/>",
};

static ICON_MAIL: Icon = Icon {
    name: "soor-pill-mail",
    view: 16.0,
    body: "<rect x=\"2.2\" y=\"3.5\" width=\"11.6\" height=\"9\" rx=\"1.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\"/><path d=\"m2.8 4.5 5.2 4 5.2-4\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" stroke-linecap=\"round\"/>",
};

static ICON_SUMMARIZE: Icon = Icon {
    name: "soor-pill-summarize",
    view: 16.0,
    body: "<path d=\"M2.5 4h11M2.5 8h8.5M2.5 12h6\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.4\" stroke-linecap=\"round\"/>",
};

static ICON_TRANSLATE: Icon = Icon {
    name: "soor-pill-translate",
    view: 16.0,
    body: "<path d=\"M2.5 4.5h6.5M5.75 2.5v2M3.5 4.5c.4 2.3 1.7 4.2 3.5 5.5M7.5 4.5c-.5 2-1.8 4-3.8 5.5M9.5 13.5l2.2-6 2.3 6M10.2 11.5h3.1\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.25\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
};

static ICON_HIDE: Icon = Icon {
    name: "soor-pill-hide",
    view: 16.0,
    body: "<path d=\"M2 8s2.3-4 6-4 6 4 6 4-2.3 4-6 4-6-4-6-4Z\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\"/><path d=\"M3 13 13 3\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" stroke-linecap=\"round\"/>",
};

static ICON_MIC: Icon = Icon {
    name: "soor-pill-mic",
    view: 16.0,
    body: "<rect x=\"5.75\" y=\"2.25\" width=\"4.5\" height=\"7.5\" rx=\"2.25\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\"/><path d=\"M3.5 7.75a4.5 4.5 0 0 0 9 0M8 12.25v1.75M5.75 14h4.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.3\" stroke-linecap=\"round\"/>",
};

#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Hidden,
    Trigger,
    Menu,
    Skills,
    Listening,
    Loading { action: String },
    Result { title: String, text: String },
    Error { message: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum AppContext {
    #[default]
    General,
    Mail,
    Chat,
    CodeOrAi,
    Document,
}

impl AppContext {
    fn from_bundle_id(bundle: Option<&str>) -> Self {
        let Some(raw) = bundle else {
            return Self::General;
        };
        let b = raw.to_ascii_lowercase();
        if b.contains("mail")
            || b.contains("outlook")
            || b.contains("superhuman")
            || b.contains("mimestream")
            || b.contains("thunderbird")
        {
            Self::Mail
        } else if b.contains("telegram")
            || b.contains("slack")
            || b.contains("discord")
            || b.contains("whatsapp")
            || b.contains("messenger")
            || b.contains("facebook.archon")
            || b.contains("mobilesms")
            || b.contains("wechat")
        {
            Self::Chat
        } else if b.contains("vscode")
            || b.contains("230313mzl4w4u92") // Cursor
            || b.contains("zed")
            || b.contains("terminal")
            || b.contains("iterm")
            || b.contains("ghostty")
            || b.contains("warp")
            || b.contains("xcode")
            || b.contains("jetbrains")
            || b.contains("openai.chat")
            || b.contains("claude")
            || b.contains("antigravity")
        {
            Self::CodeOrAi
        } else if b.contains("word")
            || b.contains("pages")
            || b.contains("notion")
            || b.contains("obsidian")
            || b.contains("apple.notes")
            || b.contains("craft")
        {
            Self::Document
        } else {
            Self::General
        }
    }

    fn preferred_skill_ids(self) -> &'static [&'static str] {
        match self {
            Self::Mail => &["client-email", "formal-khmer"],
            Self::Chat => &["telegram-reply", "husband-to-wife"],
            Self::CodeOrAi => &["prompt-polisher", "khmer-proofread"],
            Self::Document => &["formal-khmer", "khmer-proofread", "summarize-khmer"],
            Self::General => &[],
        }
    }
}

#[derive(Clone, Debug)]
struct PillState {
    stage: Stage,
    selection: String,
    source_pid: i32,
    app_context: AppContext,
    /// Global top-left origin (logical points, Y grows downward from primary top).
    origin: (f32, f32),
    screen_bounds: ScreenBounds,
    revision: u64,
    ask_draft: TextEdit,
    followup_draft: TextEdit,
    followup_open: bool,
    last_action: Option<QuickAction>,
    copied: bool,
    skills: Vec<crate::skills::UserSkill>,
}

impl Default for PillState {
    fn default() -> Self {
        Self {
            stage: Stage::Hidden,
            selection: String::new(),
            source_pid: 0,
            app_context: AppContext::General,
            origin: (200.0, 200.0),
            screen_bounds: (0.0, 0.0, 1440.0, 900.0),
            revision: 0,
            ask_draft: TextEdit::default(),
            followup_draft: TextEdit::default(),
            followup_open: false,
            last_action: None,
            copied: false,
            skills: Vec::new(),
        }
    }
}

static HANDLE: OnceLock<OverlayHandle<PillState>> = OnceLock::new();
static VISIBLE: AtomicBool = AtomicBool::new(false);
static VOICE_COMMAND_ARMED: AtomicBool = AtomicBool::new(false);
static LAST_BOUNDS: OnceLock<Mutex<ScreenBounds>> = OnceLock::new();
static HIDDEN_PIDS: OnceLock<Mutex<HashSet<i32>>> = OnceLock::new();

fn is_app_hidden(pid: i32) -> bool {
    let lock = HIDDEN_PIDS.get_or_init(|| Mutex::new(HashSet::new()));
    lock.lock().is_ok_and(|set| set.contains(&pid))
}

fn hide_for_app(pid: i32) {
    if pid > 0 {
        let lock = HIDDEN_PIDS.get_or_init(|| Mutex::new(HashSet::new()));
        if let Ok(mut set) = lock.lock() {
            set.insert(pid);
        }
    }
    hide_pill();
}

fn update_bounds(x: f32, y: f32, w: f32, h: f32) {
    let lock = LAST_BOUNDS.get_or_init(|| Mutex::new((0.0, 0.0, 0.0, 0.0)));
    if let Ok(mut b) = lock.lock() {
        *b = (x, y, w, h);
    }
}

fn should_dismiss_on_release(down_in_pill: bool, up_in_pill: bool) -> bool {
    !down_in_pill && !up_in_pill
}

fn point_inside_pill(global_x: f32, global_y_top: f32) -> bool {
    let Some(lock) = LAST_BOUNDS.get() else {
        return false;
    };
    let Ok((x, y, w, h)) = lock.lock().map(|b| *b) else {
        return false;
    };
    w > 0.0
        && h > 0.0
        && global_x >= x - 6.0
        && global_x <= x + w + 6.0
        && global_y_top >= y - 6.0
        && global_y_top <= y + h + 6.0
}

fn result_card_height(body: &str, followup_open: bool) -> f32 {
    let has_khmer = body.chars().any(|c| matches!(c, '\u{1780}'..='\u{17ff}'));
    let per_line = if has_khmer { 23.0 } else { 18.0 };
    let chars_per_line = if has_khmer { 34 } else { 40 };
    let lines = body
        .lines()
        .map(|l| (l.chars().count() / chars_per_line).max(1))
        .sum::<usize>()
        .max(3);
    let extra = if followup_open { 38.0 } else { 0.0 };
    (116.0 + lines as f32 * per_line + extra).clamp(CARD_MIN_H, CARD_MAX_H)
}

fn built_in_menu_entries() -> Vec<(&'static Icon, &'static str, QuickAction)> {
    vec![
        (&ICON_SPARKLE, "Improve Prompt", QuickAction::ImprovePrompt),
        (&ICON_RETRY, "Proofread", QuickAction::Proofread),
        (&ICON_MAIL, "Write Email", QuickAction::WriteEmail),
        (&ICON_SUMMARIZE, "Summarize", QuickAction::Summarize),
        (&ICON_RETRY, "Rewrite", QuickAction::Rewrite),
        (&ICON_TRANSLATE, "Translate", QuickAction::Translate),
        (&ICON_SPARKLE, "Explain", QuickAction::Explain),
    ]
}

fn custom_action(skill: &crate::skills::UserSkill) -> QuickAction {
    QuickAction::Custom {
        id: skill.id.clone(),
        name: skill.name.clone(),
        prompt: skill.prompt.clone(),
        effort: skill.effort,
    }
}

fn visible_menu_rows(state: &PillState) -> Vec<(Option<&'static Icon>, String, QuickAction)> {
    let query = state.ask_draft.text.trim();
    if let Some(filter) = query.strip_prefix('/') {
        let needle = filter.trim().to_ascii_lowercase();
        let mut items: Vec<(Option<&'static Icon>, String, QuickAction)> = state
            .skills
            .iter()
            .filter(|s| {
                needle.is_empty()
                    || s.name.to_ascii_lowercase().contains(&needle)
                    || s.id.to_ascii_lowercase().contains(&needle)
                    || s.description.to_ascii_lowercase().contains(&needle)
            })
            .map(|s| (Some(&ICON_SPARKLE), s.name.clone(), custom_action(s)))
            .collect();
        for (icon, label, action) in built_in_menu_entries() {
            if needle.is_empty() || label.to_ascii_lowercase().contains(&needle) {
                items.push((Some(icon), label.to_string(), action));
            }
        }
        return items.into_iter().take(8).collect();
    }

    let mut chosen_ids: Vec<&str> = Vec::with_capacity(3);
    let mut items: Vec<(Option<&'static Icon>, String, QuickAction)> = Vec::with_capacity(8);
    for pref_id in state.app_context.preferred_skill_ids() {
        if items.len() >= 2 {
            break;
        }
        if let Some(skill) = state.skills.iter().find(|s| s.id == *pref_id) {
            chosen_ids.push(skill.id.as_str());
            items.push((
                Some(&ICON_SPARKLE),
                skill.name.clone(),
                custom_action(skill),
            ));
        }
    }
    for skill in state.skills.iter().filter(|s| s.pinned) {
        if !chosen_ids.contains(&skill.id.as_str()) {
            chosen_ids.push(skill.id.as_str());
            items.push((
                Some(&ICON_SPARKLE),
                skill.name.clone(),
                custom_action(skill),
            ));
        }
    }
    for (icon, label, action) in [
        (&ICON_SPARKLE, "Improve Prompt", QuickAction::ImprovePrompt),
        (&ICON_RETRY, "Proofread", QuickAction::Proofread),
        (&ICON_MAIL, "Write Email", QuickAction::WriteEmail),
        (&ICON_SUMMARIZE, "Summarize", QuickAction::Summarize),
        (&ICON_TRANSLATE, "Translate", QuickAction::Translate),
    ] {
        items.push((Some(icon), label.to_string(), action));
    }
    items
}

fn menu_height(row_count: usize) -> f32 {
    // 6px top + 28px input + rows * (28px + 2px gap) + 1px divider + 28px footer + 6px bottom
    // + 12px breathing room so Khmer ascenders/descenders and TextInput chrome never clip the footer.
    (88.0 + row_count as f32 * (METRICS.row_h_compact + CAPSULE.row_gap)).clamp(148.0, 400.0)
}

fn stage_size(state: &PillState, stage: &Stage) -> (f32, f32) {
    match stage {
        Stage::Trigger => (TRIGGER_SIZE, TRIGGER_SIZE),
        Stage::Menu => (MENU_W, menu_height(visible_menu_rows(state).len())),
        Stage::Skills => {
            let count = (state.skills.len() + built_in_menu_entries().len()).min(10);
            (MENU_W, menu_height(count))
        }
        Stage::Listening => (228.0, LOADING_H),
        Stage::Loading { .. } => (LOADING_W, LOADING_H),
        Stage::Result { text, .. } => (CARD_W, result_card_height(text, state.followup_open)),
        Stage::Error { .. } => (CARD_W, ERROR_H),
        Stage::Hidden => (TRIGGER_SIZE, TRIGGER_SIZE),
    }
}

fn clamped_origin(origin: (f32, f32), size: (f32, f32), screen_bounds: ScreenBounds) -> (f32, f32) {
    let min_x = screen_bounds.0 + SCREEN_PAD;
    let min_y = screen_bounds.1 + SCREEN_PAD;
    let max_x = (screen_bounds.0 + screen_bounds.2 - size.0 - SCREEN_PAD).max(min_x);
    let max_y = (screen_bounds.1 + screen_bounds.3 - size.1 - SCREEN_PAD).max(min_y);
    (origin.0.clamp(min_x, max_x), origin.1.clamp(min_y, max_y))
}

fn sync_placement(origin: (f32, f32), size: (f32, f32), screen_bounds: ScreenBounds) {
    let (x, y) = clamped_origin(origin, size, screen_bounds);
    update_bounds(x, y, size.0, size.1);
    if let Some(handle) = HANDLE.get() {
        handle.set_placement(Some(OverlayPlacement::Rect {
            x,
            y,
            width: size.0,
            height: size.1,
        }));
    }
}

pub(crate) fn install<S: 'static>(app: &mut rune::App<S>) {
    let spec = OverlaySpec::new("SOOR Selection Pill", (TRIGGER_SIZE, TRIGGER_SIZE), view)
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::Rect {
                x: 200.0,
                y: 200.0,
                width: TRIGGER_SIZE,
                height: TRIGGER_SIZE,
            }),
            input: OverlayInput::All,
            keys: KeyPolicy::OnDemand,
            display: rune::DisplayTarget::UnderPointer,
            level: OverlayLevel::AboveOverlays,
            ..Default::default()
        })
        .on_key(|s: &mut PillState, e: &KeyEvent, _: &mut Tx| {
            if matches!(e.key, Key::Escape) {
                match s.stage {
                    Stage::Skills
                    | Stage::Listening
                    | Stage::Result { .. }
                    | Stage::Error { .. } => {
                        s.followup_open = false;
                        set_stage(s, Stage::Menu);
                    }
                    _ => hide_pill(),
                }
                true
            } else {
                false
            }
        })
        .release_gpu_when_hidden();
    let handle = app.overlay(spec, PillState::default());
    let _ = HANDLE.set(handle);
    spawn_selection_watcher();
}

fn show_trigger(
    selection: String,
    source_pid: i32,
    app_context: AppContext,
    origin: (f32, f32),
    screen_bounds: ScreenBounds,
) {
    let Some(handle) = HANDLE.get() else { return };
    VISIBLE.store(true, Ordering::Relaxed);
    sync_placement(origin, (TRIGGER_SIZE, TRIGGER_SIZE), screen_bounds);
    handle.show();
    handle.update(move |state, _| {
        state.revision = state.revision.wrapping_add(1);
        state.stage = Stage::Trigger;
        state.selection = selection;
        state.source_pid = source_pid;
        state.app_context = app_context;
        state.origin = origin;
        state.screen_bounds = screen_bounds;
        state.ask_draft = TextEdit::default();
        state.followup_draft = TextEdit::default();
        state.followup_open = false;
        state.copied = false;
        state.skills = crate::skills::load_skills();
    });
}

/// Opens the floating SOOR AI quick-action menu directly beside the cursor with
/// text recognized by Screenshot OCR, enabling instant Translate, Summarize,
/// Explain, and custom Skill Library actions on non-selectable screen regions.
pub(crate) fn show_menu_for_ocr(text: String) {
    if text.trim().chars().count() < MIN_SELECTION_CHARS {
        return;
    }
    let Some(handle) = HANDLE.get() else { return };
    let pt = NSEvent::mouseLocation();
    let cocoa_pt = (pt.x, pt.y);
    let (primary_h, screen_bounds) = screen_bounds_for_point(cocoa_pt);
    let front = NSWorkspace::sharedWorkspace().frontmostApplication();
    let source_pid = front
        .as_ref()
        .map(|app| app.processIdentifier())
        .unwrap_or(0);
    let app_context = AppContext::from_bundle_id(
        front
            .as_ref()
            .and_then(|app| app.bundleIdentifier())
            .map(|b| b.to_string())
            .as_deref(),
    );
    let skills = crate::skills::load_skills();
    let origin = place_near_release_point(
        cocoa_pt,
        cocoa_pt,
        (MENU_W, menu_height(skills.len().min(6))),
        primary_h,
        screen_bounds,
    );
    VISIBLE.store(true, Ordering::Relaxed);
    handle.show();
    handle.update(move |state, _| {
        state.revision = state.revision.wrapping_add(1);
        state.selection = text;
        state.source_pid = source_pid;
        state.app_context = app_context;
        state.origin = origin;
        state.screen_bounds = screen_bounds;
        state.ask_draft = TextEdit::default();
        state.followup_draft = TextEdit::default();
        state.followup_open = false;
        state.copied = false;
        state.skills = skills;
        set_stage(state, Stage::Menu);
    });
}

fn set_stage(state: &mut PillState, next: Stage) {
    let next = if matches!(next, Stage::Listening)
        && !crate::license::current_entitlements().voice_to_skill
    {
        Stage::Error {
            message: crate::desktop::i18n::tr("This action requires SOOR Pro.").into(),
        }
    } else {
        next
    };
    VOICE_COMMAND_ARMED.store(matches!(next, Stage::Listening), Ordering::Release);
    let size = stage_size(state, &next);
    state.stage = next;
    sync_placement(state.origin, size, state.screen_bounds);
}

/// If the Selection Pill is armed for a voice command, consumes `spoken` and
/// executes it as an AI instruction on the currently highlighted `<selection>`,
/// returning `true` so normal dictation does not overwrite the selection.
pub(crate) fn consume_voice_command(spoken: &str) -> bool {
    let command = spoken.trim();
    if command.is_empty() || !VOICE_COMMAND_ARMED.swap(false, Ordering::AcqRel) {
        return false;
    }
    let Some(handle) = HANDLE.get() else {
        return false;
    };
    let command = command.to_string();
    handle.update(move |state, _| {
        if matches!(state.stage, Stage::Listening) && !state.selection.trim().is_empty() {
            run_action(state, QuickAction::Voice(command));
        }
    });
    true
}

fn hide_pill() {
    VOICE_COMMAND_ARMED.store(false, Ordering::Release);
    if !VISIBLE.swap(false, Ordering::Relaxed) {
        return;
    }
    update_bounds(0.0, 0.0, 0.0, 0.0);
    if let Some(handle) = HANDLE.get() {
        handle.update(|state, _| {
            state.stage = Stage::Hidden;
        });
        handle.hide();
    }
}

fn run_action(state: &mut PillState, action: QuickAction) {
    let selection = state.selection.clone();
    let rev = state.revision;
    let label = action.label().to_string();
    state.last_action = Some(action.clone());
    state.copied = false;
    state.followup_open = false;
    set_stage(
        state,
        Stage::Loading {
            action: label.clone(),
        },
    );
    let _ = std::thread::Builder::new()
        .name("soor-quick-action".into())
        .spawn(move || {
            let result = crate::quick_actions::run(&action, &selection);
            let Some(handle) = HANDLE.get() else { return };
            handle.update(move |s, _| {
                if s.revision != rev || matches!(s.stage, Stage::Hidden) {
                    return;
                }
                let next = match result {
                    Ok(text) => Stage::Result {
                        title: label.clone(),
                        text,
                    },
                    Err(message) => Stage::Error { message },
                };
                set_stage(s, next);
            });
        });
}

fn trigger_transition(reduced: bool) -> Transition {
    if reduced {
        Transition::opacity().springs(SpringPair::new(PILL_REDUCED, PILL_REDUCED))
    } else {
        Transition::opacity()
            .combined(Transition::scale(0.84))
            .springs(SpringPair::new(PILL_ENTER, PILL_EXIT))
    }
}

fn panel_transition(reduced: bool) -> Transition {
    if reduced {
        Transition::opacity().springs(SpringPair::new(PILL_REDUCED, PILL_REDUCED))
    } else {
        Transition::opacity()
            .combined(Transition::scale(0.96))
            .combined(Transition::blur(2.0))
            .springs(SpringPair::new(PILL_ENTER, PILL_EXIT))
    }
}

fn view(state: &PillState, cx: &mut Cx<PillState>) -> El {
    if matches!(state.stage, Stage::Hidden) {
        return row();
    }
    let p = glass::paint(cx.system_dark(), cx.env().scale);
    let reduced = cx.is_reduced_motion();
    let row_radius = CAPSULE.inner(CAPSULE.row_inset);

    let dress_card = |inner: El, radius: f32, height: f32| -> El {
        let shell = inner
            .radius(radius)
            .hover_motion_within(Anim::INSTANT, Anim::INSTANT);
        glass::dress(shell, glass::lift_for(height), |e| {
            e.fill(p.k.c.bg_base).border(p.hair, p.k.c.border_base)
        })
    };

    let menu_item = |icon: Option<&'static Icon>, label: String, action: QuickAction| {
        let is_custom = matches!(action, QuickAction::Custom { .. });
        let glyph_color = if is_custom {
            p.accent()
        } else {
            p.k.c.icon_muted
        };
        row()
            .w_full()
            .h(METRICS.row_h_compact)
            .px(8.0)
            .gap(CAPSULE.icon_gap)
            .radius(row_radius)
            .center_y()
            .cursor(Cursor::Pointer)
            .hover(p.k.c.hover)
            .on_press(move |s: &mut PillState| run_action(s, action.clone()))
            .child(rune::icon(icon.unwrap_or(&ICON_SPARKLE), 14.0).color(glyph_color))
            .child(text(label).font(p.k.ty.ui).color(p.text()))
    };

    match &state.stage {
        Stage::Hidden => row(),
        Stage::Trigger => {
            let trigger = row()
                .key("pill-trigger")
                .role("button")
                .label("SOOR Quick Actions")
                .w(TRIGGER_SIZE)
                .h(TRIGGER_SIZE)
                .center()
                .cursor(Cursor::Pointer)
                .hover(p.k.c.hover)
                .on_press(|s: &mut PillState| {
                    s.skills = crate::skills::load_skills();
                    set_stage(s, Stage::Menu);
                })
                .child(rune::icon(&ANGKOR_MARK, 14.0).color(p.accent()));
            dress_card(trigger, TRIGGER_SIZE * 0.5, TRIGGER_SIZE)
                .transition(trigger_transition(reduced))
        }
        Stage::Menu => {
            let pid = state.source_pid;
            let rows = visible_menu_rows(state);
            let h = menu_height(rows.len());
            let ask_input = TextInput::new(&state.ask_draft)
                .placeholder("Edit or /skill…")
                .label("Edit or /skill")
                .width(None)
                .height(METRICS.row_h_compact)
                .on_edit(|s: &mut PillState| &mut s.ask_draft)
                .on_change(|s: &mut PillState, _| {
                    let size = stage_size(s, &Stage::Menu);
                    sync_placement(s.origin, size, s.screen_bounds);
                })
                .on_submit(|s: &mut PillState, _| {
                    let q = s.ask_draft.text.trim().to_owned();
                    if q.starts_with('/') {
                        if let Some((_, _, first)) = visible_menu_rows(s).into_iter().next() {
                            s.ask_draft = TextEdit::default();
                            run_action(s, first);
                        }
                    } else if !q.is_empty() {
                        s.ask_draft = TextEdit::default();
                        run_action(s, QuickAction::Ask(q));
                    }
                })
                .build(p.k)
                .key("pill-ask-input");
            let ask_row = row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(row().grow(1.0).min_w(0.0).child(ask_input))
                .child(
                    IconButton::new(&ICON_MIC)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Speak command (Option)")
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Listening))
                        .build(p.k),
                );
            let divider = row().w_full().h(p.hair).fill(p.k.c.border_weak);
            let mut list = col()
                .gap(CAPSULE.row_gap)
                .w_full()
                .grow(1.0)
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                });
            for (icon, label, action) in rows {
                list = list.child(menu_item(icon, label, action));
            }
            let footer = row()
                .w_full()
                .h(METRICS.row_h_compact)
                .gap(CAPSULE.row_gap)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .h(METRICS.row_h_compact)
                        .px(8.0)
                        .gap(6.0)
                        .radius(row_radius)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .hover(p.k.c.hover)
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Skills))
                        .child(text("All skills ›").font(p.k.ty.ui).color(p.muted())),
                )
                .child(
                    IconButton::new(&ICON_HIDE)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Hide in this app")
                        .on_press(move |_: &mut PillState| hide_for_app(pid))
                        .build(p.k),
                );
            let content = col()
                .key("pill-menu")
                .gap(CAPSULE.row_gap)
                .px(CAPSULE.row_inset)
                .py(CAPSULE.row_inset)
                .w(MENU_W)
                .h(h)
                .child(ask_row)
                .child(list)
                .child(divider)
                .child(footer);
            dress_card(content, CAPSULE.radius, h).transition(panel_transition(reduced))
        }
        Stage::Skills => {
            let built_ins = built_in_menu_entries();
            let count = (state.skills.len() + built_ins.len()).min(10);
            let h = menu_height(count);
            let header = row()
                .w_full()
                .h(METRICS.row_h_compact)
                .px(4.0)
                .gap(4.0)
                .center_y()
                .child(
                    IconButton::new(&ICON_BACK)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Back")
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                        .build(p.k),
                )
                .child(rune::icon(&ANGKOR_MARK, 13.0).color(p.accent()))
                .child(text("Skills").font(p.strong()).color(p.text()));
            let divider = row().w_full().h(p.hair).fill(p.k.c.border_weak);
            let mut list = col()
                .gap(CAPSULE.row_gap)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                });
            for skill in &state.skills {
                list = list.child(menu_item(
                    Some(&ICON_SPARKLE),
                    skill.name.clone(),
                    custom_action(skill),
                ));
            }
            for (icon, label, action) in built_ins {
                list = list.child(menu_item(Some(icon), label.to_string(), action));
            }
            let content = col()
                .key("pill-skills")
                .gap(4.0)
                .px(CAPSULE.row_inset)
                .py(CAPSULE.row_inset)
                .w(MENU_W)
                .h(h)
                .child(header)
                .child(divider)
                .child(list);
            dress_card(content, CAPSULE.radius, h).transition(panel_transition(reduced))
        }
        Stage::Listening => {
            let mut dots = row().gap(3.0).center_y();
            for i in 0..3 {
                let phase = i as f64 * 0.18;
                dots = dots.child(
                    el().w(4.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(p.accent())
                        .looping(LoopSpec::opacity(0.95, phase, 1.0, 0.25)),
                );
            }
            let content = row()
                .key("pill-listening")
                .w(228.0)
                .h(LOADING_H)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .child(dots)
                .child(
                    text("Hold Option & speak…")
                        .font(p.strong())
                        .color(p.text()),
                )
                .child(row().grow(1.0))
                .child(
                    IconButton::new(p.k.glyph.close)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Cancel voice command")
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                        .build(p.k),
                );
            dress_card(content, LOADING_H * 0.5, LOADING_H).transition(panel_transition(reduced))
        }
        Stage::Loading { action } => {
            let mut dots = row().gap(3.0).center_y();
            for i in 0..5 {
                let phase = i as f64 * 0.14;
                dots = dots.child(
                    el().w(4.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(p.accent())
                        .looping(LoopSpec::opacity(1.1, phase, 1.0, 0.22)),
                );
            }
            let content = row()
                .key("pill-loading")
                .w(LOADING_W)
                .h(LOADING_H)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .child(dots)
                .child(text(format!("{action}…")).font(p.strong()).color(p.text()));
            dress_card(content, LOADING_H * 0.5, LOADING_H).transition(panel_transition(reduced))
        }
        Stage::Result { title, text: body } => {
            let card_h = result_card_height(body, state.followup_open);
            let header = row()
                .gap(8.0)
                .center_y()
                .child(rune::icon(&ANGKOR_MARK, 15.0).color(p.accent()))
                .child(text(title.clone()).font(p.strong()).color(p.text()))
                .child(row().grow(1.0))
                .child(
                    IconButton::new(&ICON_BACK)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Back")
                        .on_press(|s: &mut PillState| {
                            s.followup_open = false;
                            set_stage(s, Stage::Menu);
                        })
                        .build(p.k),
                )
                .child(
                    IconButton::new(p.k.glyph.close)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Close")
                        .on_press(|_: &mut PillState| hide_pill())
                        .build(p.k),
                );
            let header_rule = row().w_full().h(p.hair).fill(p.k.c.border_weak);
            let body_scroll = col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    text(body.clone())
                        .font(p.k.ty.body)
                        .color(p.text())
                        .wrap()
                        .w_full()
                        .pb(4.0),
                );
            let followup_row = if state.followup_open {
                row().w_full().child(
                    TextInput::new(&state.followup_draft)
                        .placeholder("Ask a follow-up…")
                        .label("Ask a follow-up")
                        .width(None)
                        .height(28.0)
                        .on_edit(|s: &mut PillState| &mut s.followup_draft)
                        .on_submit(|s: &mut PillState, _| {
                            let q = s.followup_draft.text.trim().to_owned();
                            if !q.is_empty() {
                                s.followup_draft = TextEdit::default();
                                run_action(s, QuickAction::Ask(q));
                            }
                        })
                        .build(p.k)
                        .key("pill-followup-input"),
                )
            } else {
                row().w_full().child(row().grow(1.0)).child(
                    Button::new("Ask a follow-up")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut PillState| {
                            s.followup_open = true;
                            let size = stage_size(s, &s.stage);
                            sync_placement(s.origin, size, s.screen_bounds);
                        })
                        .build_push(p.k),
                )
            };
            let copied_badge = if state.copied {
                row()
                    .gap(4.0)
                    .center_y()
                    .child(rune::icon(p.k.glyph.check_small, 12.0).color(p.k.c.success.fg))
                    .child(text("Copied").font(p.meta()).color(p.k.c.success.fg))
            } else {
                row()
            };
            let footer = row()
                .gap(4.0)
                .center_y()
                .child(
                    IconButton::new(&ICON_RETRY)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Regenerate")
                        .on_press(|s: &mut PillState| {
                            if let Some(action) = s.last_action.clone() {
                                run_action(s, action);
                            }
                        })
                        .build(p.k),
                )
                .child(copied_badge)
                .child(row().grow(1.0))
                .child(
                    Button::new("Insert")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut PillState| {
                            if let Stage::Result { text, .. } = &s.stage {
                                let text = text.clone();
                                hide_pill();
                                std::thread::spawn(move || {
                                    let mut paster =
                                        crate::paste::Paster::new(InputActivity::default());
                                    let _ =
                                        paster.paste(&text, crate::paste::PasteMode::Standalone);
                                });
                            }
                        })
                        .build_push(p.k),
                )
                .child(
                    IconButton::new(&ICON_COPY)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Copy")
                        .on_press(|s: &mut PillState| {
                            if let Stage::Result { text, .. } = &s.stage {
                                let text = text.clone();
                                std::thread::spawn(move || {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(text);
                                    }
                                });
                                s.copied = true;
                            }
                        })
                        .build(p.k),
                );
            let content = col()
                .key("pill-result")
                .gap(8.0)
                .px(12.0)
                .py(10.0)
                .w(CARD_W)
                .h(card_h)
                .child(header)
                .child(header_rule)
                .child(body_scroll)
                .child(followup_row)
                .child(footer);
            dress_card(content, CAPSULE.radius, card_h).transition(panel_transition(reduced))
        }
        Stage::Error { message } => {
            let header = row()
                .gap(8.0)
                .center_y()
                .child(rune::icon(&ANGKOR_MARK, 15.0).color(p.accent()))
                .child(text("SOOR Quick Action").font(p.strong()).color(p.text()))
                .child(row().grow(1.0))
                .child(
                    IconButton::new(&ICON_BACK)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Back")
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                        .build(p.k),
                )
                .child(
                    IconButton::new(p.k.glyph.close)
                        .variant(IconButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .label("Close")
                        .on_press(|_: &mut PillState| hide_pill())
                        .build(p.k),
                );
            let content = col()
                .key("pill-error")
                .gap(8.0)
                .px(12.0)
                .py(10.0)
                .w(CARD_W)
                .h(ERROR_H)
                .child(header)
                .child(
                    col()
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .min_h(0.0)
                        .w_full()
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(
                            text(message.clone())
                                .font(p.k.ty.body)
                                .color(p.text())
                                .wrap()
                                .w_full(),
                        ),
                );
            dress_card(content, CAPSULE.radius, ERROR_H).transition(panel_transition(reduced))
        }
    }
}

/// Computes global top-left coordinates from macOS bottom-up mouse points
/// using drag-direction awareness (Notion / Perplexity / OpenClip pattern):
/// offsets diagonally away from the release point so selected text stays clear.
fn place_near_release_point(
    mouse_down: (f64, f64),
    release: (f64, f64),
    size: (f32, f32),
    primary_height: f64,
    screen_bounds: ScreenBounds,
) -> (f32, f32) {
    let global_x = release.0 as f32;
    let global_y_top = (primary_height - release.1) as f32;

    let min_x = screen_bounds.0 + SCREEN_PAD;
    let min_y = screen_bounds.1 + SCREEN_PAD;
    let max_x = (screen_bounds.0 + screen_bounds.2 - size.0 - SCREEN_PAD).max(min_x);
    let max_y = (screen_bounds.1 + screen_bounds.3 - size.1 - SCREEN_PAD).max(min_y);

    // Offset diagonally right by CURSOR_GAP so the trigger never covers the caret.
    let x = (global_x + CURSOR_GAP).clamp(min_x, max_x);
    let dragged_down = (release.1 - mouse_down.1) < -10.0;
    let below = global_y_top + CURSOR_GAP;
    let above = global_y_top - size.1 - CURSOR_GAP;
    let y = if dragged_down {
        if below <= max_y { below } else { above }
    } else if above >= min_y {
        above
    } else {
        below
    };
    (x, y.clamp(min_y, max_y))
}

fn spawn_selection_watcher() {
    let _ = std::thread::Builder::new()
        .name("soor-selection-watcher".into())
        .spawn(|| {
            let own_pid = std::process::id() as i32;
            let mut prev_down = false;
            let mut down_pt = (0.0_f64, 0.0_f64);
            let mut down_in_pill = false;
            let mut last_release_at: Option<Instant> = None;
            let mut last_release_pt = (0.0_f64, 0.0_f64);

            loop {
                std::thread::sleep(Duration::from_millis(45));
                let pressed = (NSEvent::pressedMouseButtons() & 1) != 0;
                if pressed && !prev_down {
                    let pt = NSEvent::mouseLocation();
                    down_pt = (pt.x, pt.y);
                    down_in_pill = if VISIBLE.load(Ordering::Relaxed) {
                        let primary_h = unsafe { CGDisplayBounds(CGMainDisplayID()).size.height };
                        point_inside_pill(pt.x as f32, (primary_h - pt.y) as f32)
                    } else {
                        false
                    };
                } else if !pressed && prev_down {
                    let pt = NSEvent::mouseLocation();
                    let release_pt = (pt.x, pt.y);
                    let dist = ((release_pt.0 - down_pt.0).powi(2)
                        + (release_pt.1 - down_pt.1).powi(2))
                    .sqrt();
                    let is_double_click = last_release_at
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(420))
                        && ((release_pt.0 - last_release_pt.0).powi(2)
                            + (release_pt.1 - last_release_pt.1).powi(2))
                        .sqrt()
                            < 16.0;
                    last_release_at = Some(Instant::now());
                    last_release_pt = release_pt;

                    if down_in_pill {
                        // Click started inside the pill/menu: never dismiss on release
                        // (the click handler itself may have just shrunk LAST_BOUNDS
                        // from Menu to Loading) and never re-trigger selection polling.
                        down_in_pill = false;
                    } else if dist > 8.0 || is_double_click {
                        std::thread::sleep(Duration::from_millis(75));
                        if let Some((pid, app_context, primary_h, screen_bounds)) =
                            active_foreign_app_and_screen(own_pid, release_pt)
                            && !is_app_hidden(pid)
                        {
                            let hit = (release_pt.0 as f32, (primary_h - release_pt.1) as f32);
                            let picked = crate::accessibility::selected_text(pid, Some(hit))
                                .or_else(|| {
                                    std::thread::sleep(Duration::from_millis(70));
                                    crate::accessibility::selected_text(pid, Some(hit))
                                });
                            if let Some(selected) = picked
                                && selected.trim().chars().count() >= MIN_SELECTION_CHARS
                            {
                                let origin = place_near_release_point(
                                    down_pt,
                                    release_pt,
                                    (TRIGGER_SIZE, TRIGGER_SIZE),
                                    primary_h,
                                    screen_bounds,
                                );
                                show_trigger(selected, pid, app_context, origin, screen_bounds);
                            }
                        }
                    } else if VISIBLE.load(Ordering::Relaxed) {
                        let primary_h = unsafe { CGDisplayBounds(CGMainDisplayID()).size.height };
                        let global_x = release_pt.0 as f32;
                        let global_y_top = (primary_h - release_pt.1) as f32;
                        if should_dismiss_on_release(
                            down_in_pill,
                            point_inside_pill(global_x, global_y_top),
                        ) {
                            hide_pill();
                        }
                    }
                }
                prev_down = pressed;
            }
        });
}

unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> objc2_core_foundation::CGRect;
    fn CGGetDisplaysWithPoint(
        point: objc2_core_foundation::CGPoint,
        max_displays: u32,
        displays: *mut u32,
        matching_display_count: *mut u32,
    ) -> i32;
}

fn screen_bounds_for_point(cocoa_pt: (f64, f64)) -> (f64, ScreenBounds) {
    // SAFETY: CoreGraphics display queries are thread-safe.
    let main_bounds = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    let primary_h = main_bounds.size.height;
    let cg_pt = objc2_core_foundation::CGPoint {
        x: cocoa_pt.0,
        y: primary_h - cocoa_pt.1,
    };
    let mut display_id: u32 = 0;
    let mut count: u32 = 0;
    let err = unsafe { CGGetDisplaysWithPoint(cg_pt, 1, &mut display_id, &mut count) };
    let bounds = if err == 0 && count > 0 {
        unsafe { CGDisplayBounds(display_id) }
    } else {
        main_bounds
    };
    (
        primary_h,
        (
            bounds.origin.x as f32,
            bounds.origin.y as f32,
            bounds.size.width as f32,
            bounds.size.height as f32,
        ),
    )
}

fn active_foreign_app_and_screen(
    own_pid: i32,
    cocoa_pt: (f64, f64),
) -> Option<(i32, AppContext, f64, ScreenBounds)> {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = front.processIdentifier();
    if pid == own_pid || pid <= 0 {
        return None;
    }
    let app_context =
        AppContext::from_bundle_id(front.bundleIdentifier().map(|b| b.to_string()).as_deref());
    let (primary_h, screen_bounds) = screen_bounds_for_point(cocoa_pt);
    Some((pid, app_context, primary_h, screen_bounds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_below_on_downward_drag_and_above_otherwise() {
        let screen = (0.0, 0.0, 1440.0, 900.0);
        let (x_down, y_down) = place_near_release_point(
            (500.0, 600.0),
            (500.0, 550.0),
            (TRIGGER_SIZE, TRIGGER_SIZE),
            900.0,
            screen,
        );
        assert_eq!(x_down, 500.0 + CURSOR_GAP);
        assert_eq!(y_down, 350.0 + CURSOR_GAP);

        let (_, y_up) = place_near_release_point(
            (500.0, 550.0),
            (500.0, 550.0),
            (TRIGGER_SIZE, TRIGGER_SIZE),
            900.0,
            screen,
        );
        assert_eq!(y_up, 350.0 - TRIGGER_SIZE - CURSOR_GAP);
    }

    #[test]
    fn ocr_menu_ignores_short_text_and_uninstalled_handle() {
        show_menu_for_ocr("hi".into());
        show_menu_for_ocr("Screenshot OCR text ready for SOOR AI".into());
        assert!(!VISIBLE.load(Ordering::Relaxed));
    }

    #[test]
    fn app_context_bubbles_relevant_skill_to_top() {
        assert_eq!(
            AppContext::from_bundle_id(Some("ru.keepcoder.Telegram")),
            AppContext::Chat
        );
        assert_eq!(
            AppContext::from_bundle_id(Some("com.apple.mail")),
            AppContext::Mail
        );
        assert_eq!(
            AppContext::from_bundle_id(Some("com.microsoft.VSCode")),
            AppContext::CodeOrAi
        );
        assert_eq!(
            AppContext::from_bundle_id(Some("notion.id")),
            AppContext::Document
        );

        let mut state = PillState {
            app_context: AppContext::CodeOrAi,
            skills: vec![
                crate::skills::UserSkill {
                    id: "telegram-reply".into(),
                    name: "Telegram Quick Reply".into(),
                    description: "Warm chat reply".into(),
                    prompt: "Reply warmly".into(),
                    effort: crate::skills::SkillEffort::Low,
                    pinned: true,
                },
                crate::skills::UserSkill {
                    id: "prompt-polisher".into(),
                    name: "Prompt Polisher".into(),
                    description: "Structured English prompt".into(),
                    prompt: "Polish prompt".into(),
                    effort: crate::skills::SkillEffort::Medium,
                    pinned: false,
                },
            ],
            ..Default::default()
        };
        let rows = visible_menu_rows(&state);
        assert_eq!(rows[0].1, "Prompt Polisher");
        assert_eq!(rows[1].1, "Telegram Quick Reply");

        // Slash filter searches description as well as name
        state.ask_draft.text = "/structured".into();
        let filtered = visible_menu_rows(&state);
        assert_eq!(filtered[0].1, "Prompt Polisher");
    }

    #[test]
    fn voice_command_is_inert_when_not_armed_or_empty() {
        VOICE_COMMAND_ARMED.store(false, Ordering::Release);
        assert!(!consume_voice_command("translate to English"));
        VOICE_COMMAND_ARMED.store(true, Ordering::Release);
        assert!(!consume_voice_command("   "));
        VOICE_COMMAND_ARMED.store(false, Ordering::Release);
    }

    #[test]
    fn click_started_inside_pill_never_dismisses_on_release() {
        // When a row click transitions Menu -> Loading, LAST_BOUNDS shrinks before
        // mouse-up polling runs, so up_in_pill is false even though the user clicked inside.
        assert!(!should_dismiss_on_release(true, false));
        assert!(!should_dismiss_on_release(true, true));
        assert!(!should_dismiss_on_release(false, true));
        assert!(should_dismiss_on_release(false, false));
    }

    #[test]
    fn code_or_ai_keeps_all_pinned_skills_visible() {
        let mk = |id: &str, name: &str, pinned: bool| crate::skills::UserSkill {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            prompt: "test".into(),
            effort: crate::skills::SkillEffort::Low,
            pinned,
        };
        let state = PillState {
            app_context: AppContext::CodeOrAi,
            skills: vec![
                mk("husband-to-wife", "Husband → Wife", true),
                mk("prompt-polisher", "Prompt Polisher", true),
                mk("telegram-reply", "Telegram Quick Reply", true),
                mk("formal-khmer", "ភាសាផ្លូវការ · Formal Khmer", true),
                mk("khmer-proofread", "កែអក្ខរាវិរុទ្ធ · Khmer Fix", false),
            ],
            ..Default::default()
        };
        let labels: Vec<String> = visible_menu_rows(&state)
            .into_iter()
            .map(|(_, label, _)| label)
            .collect();
        assert_eq!(labels[0], "Prompt Polisher");
        assert_eq!(labels[1], "កែអក្ខរាវិរុទ្ធ · Khmer Fix");
        for expected in [
            "Husband → Wife",
            "Telegram Quick Reply",
            "ភាសាផ្លូវការ · Formal Khmer",
            "Improve Prompt",
            "Proofread",
            "Write Email",
            "Summarize",
            "Translate",
        ] {
            assert!(
                labels.iter().any(|l| l == expected),
                "missing {expected} in {labels:?}"
            );
        }
        assert!(menu_height(8) >= 313.0 + 12.0);
        assert_eq!(
            stage_size(&state, &Stage::Skills).1,
            menu_height((state.skills.len() + built_in_menu_entries().len()).min(10))
        );
    }

    #[test]
    #[ignore = "renders headless pill snapshots to SOOR_PILL_SNAP_DIR"]
    fn render_pill_snapshots() {
        let out_dir = std::env::var("SOOR_PILL_SNAP_DIR").unwrap_or_else(|_| "/tmp".into());
        static FONTS: std::sync::OnceLock<Vec<&'static [u8]>> = std::sync::OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let mut f = rune_theme_opencode::FONTS.to_vec();
            f.push(include_bytes!("../../resources/fonts/NotoSansKhmer.ttf"));
            f
        });
        type PillScene = (&'static str, fn(&mut PillState));
        let scenes: &[PillScene] = &[
            ("menu", |s| {
                s.stage = Stage::Menu;
            }),
            ("result", |s| {
                let sample = "គោលបំណង៖ ជួយត្រួតពិនិត្យ និងពន្យល់ពីមូលហេតុដែល Google account នៅក្នុង Antigravity ផ្លាស់ប្តូរ។\n\nបរិបទ៖\n- តាមការយល់ដឹង App SOOR គួរតែដំណើរការផ្ដាច់ចេញពី Antigravity ដោយឡែកពីគ្នា។\n- ប៉ុន្តែជាក់ស្តែង នៅពេល log in Google នៅក្នុង SOOR កម្មវិធី Antigravity ដែលកំពុងប្រើប្រាស់ក៏ប្តូរទៅ account នោះដែរ។";
                s.stage = Stage::Result {
                    title: "Improve Prompt".into(),
                    text: sample.into(),
                };
            }),
        ];
        for (name, size) in [
            ("menu", (MENU_W, menu_height(5))),
            ("result", (CARD_W, 276.0)),
        ] {
            let out = format!("{out_dir}/pill_{name}.png");
            let spec = rune::AppSpec {
                title: "SOOR Pill Snap",
                size,
                min_size: None,
                init: PillState::default,
                view,
                scenes,
                fonts,
                families: ("Noto Sans Khmer", rune_theme_opencode::FAMILIES.1),
                setup: None,
                poll: None,
                on_key: None,
            };
            rune::App::new(spec)
                .args(vec![
                    "--snap".into(),
                    out,
                    "--scene".into(),
                    name.into(),
                    "--theme".into(),
                    "dark".into(),
                ])
                .run();
        }
    }
}
