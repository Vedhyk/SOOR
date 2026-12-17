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

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSEvent, NSWorkspace};
use rune::{
    Cx, El, Icon, OverlayHandle, OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement,
    OverlaySpec, col, row, text,
};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant};

use super::controls::PushSize;
use super::glass;
use crate::continuation::InputActivity;
use crate::quick_actions::QuickAction;

const TRIGGER_SIZE: f32 = 20.0;
const MENU_W: f32 = 216.0;
const MENU_H: f32 = 252.0;
const LOADING_W: f32 = 200.0;
const LOADING_H: f32 = 42.0;
const CARD_W: f32 = 440.0;
const CARD_H: f32 = 270.0;
const ERROR_H: f32 = 150.0;
const SCREEN_PAD: f32 = 12.0;
const CURSOR_GAP: f32 = 14.0;
const MIN_SELECTION_CHARS: usize = 3;

/// The SOOR rice-grain / temple mark (`resources/linux/tray-symbolic.svg`).
static SOOR_ICON: Icon = Icon {
    name: "soor-selection-mark",
    view: 36.0,
    body: "<path d=\"M2 25v-6l2-5 2 5v3h2V14l2-6 2 6v5h3V10l3-7 3 7v9h3v-5l2-6 2 6v8h2v-3l2-5 2 5v6H21v-3a3 3 0 0 0-6 0v3zM3 27h30v2H3zM7 31h22v2H7z\" fill=\"currentColor\"/>",
};

#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Hidden,
    Trigger,
    Menu,
    Loading { action: &'static str },
    Result { title: &'static str, text: String },
    Error { message: String },
}

#[derive(Clone, Debug)]
struct PillState {
    stage: Stage,
    selection: String,
    source_pid: i32,
    /// Global top-left origin (logical points, Y grows downward from primary top).
    origin: (f32, f32),
    screen_bounds: (f32, f32, f32, f32),
    revision: u64,
}

impl Default for PillState {
    fn default() -> Self {
        Self {
            stage: Stage::Hidden,
            selection: String::new(),
            source_pid: 0,
            origin: (200.0, 200.0),
            screen_bounds: (0.0, 0.0, 1440.0, 900.0),
            revision: 0,
        }
    }
}

static HANDLE: OnceLock<OverlayHandle<PillState>> = OnceLock::new();
static VISIBLE: AtomicBool = AtomicBool::new(false);
static LAST_BOUNDS: OnceLock<Mutex<(f32, f32, f32, f32)>> = OnceLock::new();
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

fn stage_size(stage: &Stage) -> (f32, f32) {
    match stage {
        Stage::Trigger => (TRIGGER_SIZE, TRIGGER_SIZE),
        Stage::Menu => (MENU_W, MENU_H),
        Stage::Loading { .. } => (LOADING_W, LOADING_H),
        Stage::Result { .. } => (CARD_W, CARD_H),
        Stage::Error { .. } => (CARD_W, ERROR_H),
        Stage::Hidden => (TRIGGER_SIZE, TRIGGER_SIZE),
    }
}

fn clamped_origin(
    origin: (f32, f32),
    size: (f32, f32),
    screen_bounds: (f32, f32, f32, f32),
) -> (f32, f32) {
    let min_x = screen_bounds.0 + SCREEN_PAD;
    let min_y = screen_bounds.1 + SCREEN_PAD;
    let max_x = (screen_bounds.0 + screen_bounds.2 - size.0 - SCREEN_PAD).max(min_x);
    let max_y = (screen_bounds.1 + screen_bounds.3 - size.1 - SCREEN_PAD).max(min_y);
    (origin.0.clamp(min_x, max_x), origin.1.clamp(min_y, max_y))
}

fn sync_placement(origin: (f32, f32), size: (f32, f32), screen_bounds: (f32, f32, f32, f32)) {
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
            keys: rune::KeyPolicy::None,
            display: rune::DisplayTarget::UnderPointer,
            level: OverlayLevel::AboveOverlays,
            ..Default::default()
        })
        .release_gpu_when_hidden();
    let handle = app.overlay(spec, PillState::default());
    let _ = HANDLE.set(handle);
    spawn_selection_watcher();
}

fn show_trigger(
    selection: String,
    source_pid: i32,
    origin: (f32, f32),
    screen_bounds: (f32, f32, f32, f32),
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
        state.origin = origin;
        state.screen_bounds = screen_bounds;
    });
}

fn set_stage(state: &mut PillState, next: Stage) {
    let size = stage_size(&next);
    state.stage = next;
    sync_placement(state.origin, size, state.screen_bounds);
}

fn hide_pill() {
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
    let label = action.label();
    set_stage(state, Stage::Loading { action: label });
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
                    Ok(text) => Stage::Result { title: label, text },
                    Err(message) => Stage::Error { message },
                };
                set_stage(s, next);
            });
        });
}

fn view(state: &PillState, cx: &mut Cx<PillState>) -> El {
    if matches!(state.stage, Stage::Hidden) {
        return row();
    }
    let p = glass::paint(cx.system_dark(), cx.env().scale);

    let dress_card = |inner: El, radius: f32, height: f32| -> El {
        let shell = inner.radius(radius);
        glass::dress(shell, glass::lift_for(height), |e| {
            e.fill(p.k.c.surface_raised).border(p.hair, p.k.c.border_base)
        })
    };

    let menu_item = |label: &'static str, action: QuickAction| {
        Button::new(label)
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Regular)
            .on_press(move |s: &mut PillState| run_action(s, action.clone()))
            .build_push(p.k)
            .w_full()
    };

    match &state.stage {
        Stage::Hidden => row(),
        Stage::Trigger => {
            let trigger = IconButton::new(&SOOR_ICON)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label("SOOR Quick Actions")
                .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                .build(p.k)
                .w(TRIGGER_SIZE)
                .h(TRIGGER_SIZE)
                .radius(TRIGGER_SIZE * 0.5);
            dress_card(trigger, TRIGGER_SIZE * 0.5, TRIGGER_SIZE)
        }
        Stage::Menu => {
            let pid = state.source_pid;
            let header = row()
                .center_y()
                .px(6.0)
                .child(text("SOOR").font(p.k.ty.ui).color(p.accent()))
                .child(row().grow(1.0))
                .child(
                    Button::new("✕")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|_: &mut PillState| hide_pill())
                        .build_push(p.k),
                );
            let divider = row().w_full().h(1.0).fill(p.k.c.border_base);
            let content = col()
                .gap(2.0)
                .px(8.0)
                .py(8.0)
                .w(MENU_W)
                .child(header)
                .child(menu_item("Improve Prompt", QuickAction::ImprovePrompt))
                .child(menu_item("Write / Reply Email", QuickAction::WriteEmail))
                .child(menu_item("Summarize", QuickAction::Summarize))
                .child(menu_item("Rewrite", QuickAction::Rewrite))
                .child(menu_item("Translate", QuickAction::Translate))
                .child(divider)
                .child(
                    Button::new("Hide in this app")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(move |_: &mut PillState| hide_for_app(pid))
                        .build_push(p.k)
                        .w_full(),
                );
            dress_card(content, 14.0, MENU_H)
        }
        Stage::Loading { action } => {
            let content = row()
                .w(LOADING_W)
                .h(LOADING_H)
                .px(14.0)
                .center_y()
                .child(text(format!("{action}…")).font(p.k.ty.ui).color(p.text()));
            dress_card(content, 14.0, LOADING_H)
        }
        Stage::Result { title, text: body } => {
            let preview: String = body.chars().take(1200).collect();
            let header = row()
                .center_y()
                .child(text(*title).font(p.k.ty.ui).color(p.text()))
                .child(row().grow(1.0))
                .child(
                    Button::new("Back")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                        .build_push(p.k),
                )
                .child(
                    Button::new("✕")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|_: &mut PillState| hide_pill())
                        .build_push(p.k),
                );
            let footer = row()
                .gap(6.0)
                .center_y()
                .child(row().grow(1.0))
                .child(
                    Button::new("Copy")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| {
                            if let Stage::Result { text, .. } = &s.stage {
                                let text = text.clone();
                                std::thread::spawn(move || {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        let _ = cb.set_text(text);
                                    }
                                });
                                hide_pill();
                            }
                        })
                        .build_push(p.k),
                )
                .child(
                    Button::new("Replace")
                        .variant(ButtonVariant::Contrast)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| {
                            if let Stage::Result { text, .. } = &s.stage {
                                let text = text.clone();
                                hide_pill();
                                std::thread::spawn(move || {
                                    let mut paster =
                                        crate::paste::Paster::new(InputActivity::default());
                                    let _ = paster.paste(&text, crate::paste::PasteMode::Standalone);
                                });
                            }
                        })
                        .build_push(p.k),
                );
            let content = col()
                .gap(8.0)
                .px(14.0)
                .py(12.0)
                .w(CARD_W)
                .h(CARD_H)
                .child(header)
                .child(text(preview).font(p.k.ty.ui).color(p.text()).grow(1.0))
                .child(footer);
            dress_card(content, 16.0, CARD_H)
        }
        Stage::Error { message } => {
            let header = row()
                .center_y()
                .child(text("SOOR Quick Action").font(p.k.ty.ui).color(p.text()))
                .child(row().grow(1.0))
                .child(
                    Button::new("Back")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| set_stage(s, Stage::Menu))
                        .build_push(p.k),
                )
                .child(
                    Button::new("✕")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|_: &mut PillState| hide_pill())
                        .build_push(p.k),
                );
            let content = col()
                .gap(8.0)
                .px(14.0)
                .py(12.0)
                .w(CARD_W)
                .h(ERROR_H)
                .child(header)
                .child(text(message.clone()).font(p.k.ty.ui).color(p.text()).grow(1.0));
            dress_card(content, 16.0, ERROR_H)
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
    screen_bounds: (f32, f32, f32, f32),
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
            let mut last_release_at: Option<Instant> = None;
            let mut last_release_pt = (0.0_f64, 0.0_f64);

            loop {
                std::thread::sleep(Duration::from_millis(45));
                let pressed = (NSEvent::pressedMouseButtons() & 1) != 0;
                if pressed && !prev_down {
                    let pt = NSEvent::mouseLocation();
                    down_pt = (pt.x, pt.y);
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

                    if dist > 8.0 || is_double_click {
                        std::thread::sleep(Duration::from_millis(75));
                        if let Some((pid, primary_h, screen_bounds)) =
                            active_foreign_app_and_screen(own_pid, release_pt)
                            && !is_app_hidden(pid)
                            && let Some(caret) = crate::accessibility::text_around_caret(pid)
                            && caret.selected.trim().chars().count() >= MIN_SELECTION_CHARS
                        {
                            let origin = place_near_release_point(
                                down_pt,
                                release_pt,
                                (TRIGGER_SIZE, TRIGGER_SIZE),
                                primary_h,
                                screen_bounds,
                            );
                            show_trigger(caret.selected, pid, origin, screen_bounds);
                        }
                    } else if VISIBLE.load(Ordering::Relaxed) {
                        let primary_h = unsafe { CGDisplayBounds(CGMainDisplayID()).size.height };
                        let global_x = release_pt.0 as f32;
                        let global_y_top = (primary_h - release_pt.1) as f32;
                        if !point_inside_pill(global_x, global_y_top) {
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

fn active_foreign_app_and_screen(
    own_pid: i32,
    cocoa_pt: (f64, f64),
) -> Option<(i32, f64, (f32, f32, f32, f32))> {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = front.processIdentifier();
    if pid == own_pid || pid <= 0 {
        return None;
    }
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
    Some((
        pid,
        primary_h,
        (
            bounds.origin.x as f32,
            bounds.origin.y as f32,
            bounds.size.width as f32,
            bounds.size.height as f32,
        ),
    ))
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
}
