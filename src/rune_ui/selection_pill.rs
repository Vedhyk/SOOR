//! Perplexity-style floating quick-action trigger & vertical menu on macOS.
//!
//! Two-stage progressive disclosure:
//! 1. On completed text selection (drag or double-click), shows a quiet 32x32
//!    circular Liquid Glass SOOR trigger near the selection edge.
//! 2. Clicking the trigger expands a compact vertical menu (`Improve Prompt`,
//!    `Write / Reply Email`, `Summarize`, `Rewrite`, `Translate`, `Hide`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use objc2_app_kit::{NSEvent, NSWorkspace};
use rune::{
    Cx, El, OverlayHandle, OverlayInput, OverlayLevel, OverlayOptions, OverlayPlacement,
    OverlaySpec, col, row, text,
};
use rune_kit::{Button, ButtonVariant, ControlSize};

use super::controls::PushSize;
use super::glass;
use crate::continuation::InputActivity;
use crate::quick_actions::QuickAction;

const TRIGGER_SIZE: f32 = 32.0;
const MENU_W: f32 = 216.0;
const MENU_H: f32 = 252.0;
const CARD_W: f32 = 440.0;
const CARD_H: f32 = 270.0;
const SCREEN_PAD: f32 = 12.0;
const CURSOR_GAP: f32 = 12.0;
const MIN_SELECTION_CHARS: usize = 3;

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
    /// Top-left origin inside the full-screen overlay (logical points).
    origin: (f32, f32),
    screen_size: (f64, f64),
    revision: u64,
}

impl Default for PillState {
    fn default() -> Self {
        Self {
            stage: Stage::Hidden,
            selection: String::new(),
            source_pid: 0,
            origin: (200.0, 200.0),
            screen_size: (1440.0, 900.0),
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

fn point_inside_pill(top_left_x: f32, top_left_y: f32) -> bool {
    let Some(lock) = LAST_BOUNDS.get() else {
        return false;
    };
    let Ok((x, y, w, h)) = lock.lock().map(|b| *b) else {
        return false;
    };
    w > 0.0
        && h > 0.0
        && top_left_x >= x - 8.0
        && top_left_x <= x + w + 8.0
        && top_left_y >= y - 8.0
        && top_left_y <= y + h + 8.0
}

pub(crate) fn install<S: 'static>(app: &mut rune::App<S>) {
    let spec = OverlaySpec::new("SOOR Selection Pill", (TRIGGER_SIZE, TRIGGER_SIZE), view)
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen),
            input: OverlayInput::Regions,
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
    screen_size: (f64, f64),
) {
    let Some(handle) = HANDLE.get() else { return };
    VISIBLE.store(true, Ordering::Relaxed);
    handle.show();
    handle.update(move |state, _| {
        state.revision = state.revision.wrapping_add(1);
        state.stage = Stage::Trigger;
        state.selection = selection;
        state.source_pid = source_pid;
        state.origin = origin;
        state.screen_size = screen_size;
    });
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
    state.stage = Stage::Loading { action: label };
    let _ = std::thread::Builder::new()
        .name("soor-quick-action".into())
        .spawn(move || {
            let result = crate::quick_actions::run(&action, &selection);
            let Some(handle) = HANDLE.get() else { return };
            handle.update(move |s, _| {
                if s.revision != rev || matches!(s.stage, Stage::Hidden) {
                    return;
                }
                s.stage = match result {
                    Ok(text) => Stage::Result { title: label, text },
                    Err(message) => Stage::Error { message },
                };
            });
        });
}

fn clamped_origin(origin: (f32, f32), size: (f32, f32), screen_size: (f64, f64)) -> (f32, f32) {
    let max_x = (screen_size.0 as f32 - size.0 - SCREEN_PAD).max(SCREEN_PAD);
    let max_y = (screen_size.1 as f32 - size.1 - SCREEN_PAD).max(SCREEN_PAD);
    (
        origin.0.clamp(SCREEN_PAD, max_x),
        origin.1.clamp(SCREEN_PAD, max_y),
    )
}

fn view(state: &PillState, cx: &mut Cx<PillState>) -> El {
    if matches!(state.stage, Stage::Hidden) {
        return row();
    }
    let p = glass::paint(cx.system_dark(), cx.env().scale);

    let size = match &state.stage {
        Stage::Trigger => (TRIGGER_SIZE, TRIGGER_SIZE),
        Stage::Menu => (MENU_W, MENU_H),
        Stage::Loading { .. } => (220.0, 44.0),
        Stage::Result { .. } => (CARD_W, CARD_H),
        Stage::Error { .. } => (CARD_W, 150.0),
        Stage::Hidden => (0.0, 0.0),
    };
    let origin = clamped_origin(state.origin, size, state.screen_size);
    update_bounds(origin.0, origin.1, size.0, size.1);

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

    let card = match &state.stage {
        Stage::Hidden => row(),
        Stage::Trigger => {
            let content = row()
                .w(TRIGGER_SIZE)
                .h(TRIGGER_SIZE)
                .center()
                .child(
                    Button::new("S")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| s.stage = Stage::Menu)
                        .build_push(p.k),
                );
            dress_card(content, TRIGGER_SIZE * 0.5, TRIGGER_SIZE)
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
                .px(14.0)
                .py(10.0)
                .center_y()
                .child(text(format!("{action}…")).font(p.k.ty.ui).color(p.text()));
            dress_card(content, 14.0, 44.0)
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
                        .on_press(|s: &mut PillState| s.stage = Stage::Menu)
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
                        .on_press(|s: &mut PillState| s.stage = Stage::Menu)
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
                .h(150.0)
                .child(header)
                .child(text(message.clone()).font(p.k.ty.ui).color(p.text()).grow(1.0));
            dress_card(content, 16.0, 150.0)
        }
    };

    col()
        .w_full()
        .h_full()
        .child(row().h(origin.1))
        .child(row().child(row().w(origin.0)).child(card))
}

/// Computes top-left overlay coordinates from macOS bottom-up mouse points
/// using drag-direction awareness (OpenClip `PopupPositioner` pattern).
fn place_near_release_point(
    mouse_down: (f64, f64),
    release: (f64, f64),
    size: (f32, f32),
    screen_origin: (f64, f64),
    screen_size: (f64, f64),
) -> (f32, f32) {
    let local_x = (release.0 - screen_origin.0) as f32;
    let local_y_top = (screen_origin.1 + screen_size.1 - release.1) as f32;
    let max_x = (screen_size.0 as f32 - size.0 - SCREEN_PAD).max(SCREEN_PAD);
    let max_y = (screen_size.1 as f32 - size.1 - SCREEN_PAD).max(SCREEN_PAD);

    let x = (local_x + 8.0).clamp(SCREEN_PAD, max_x);
    let dragged_down = (release.1 - mouse_down.1) < -10.0;
    let below = local_y_top + CURSOR_GAP;
    let above = local_y_top - size.1 - CURSOR_GAP;
    let y = if dragged_down {
        if below <= max_y { below } else { above }
    } else if above >= SCREEN_PAD {
        above
    } else {
        below
    };
    (x, y.clamp(SCREEN_PAD, max_y))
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
                        if let Some((pid, screen_origin, screen_size)) =
                            active_foreign_app_and_screen(own_pid, release_pt)
                            && !is_app_hidden(pid)
                            && let Some(caret) = crate::accessibility::text_around_caret(pid)
                            && caret.selected.trim().chars().count() >= MIN_SELECTION_CHARS
                        {
                            let origin = place_near_release_point(
                                down_pt,
                                release_pt,
                                (TRIGGER_SIZE, TRIGGER_SIZE),
                                screen_origin,
                                screen_size,
                            );
                            show_trigger(caret.selected, pid, origin, screen_size);
                        }
                    } else if VISIBLE.load(Ordering::Relaxed)
                        && let Some((_, screen_origin, screen_size)) =
                            active_foreign_app_and_screen(own_pid, release_pt)
                    {
                        let local_x = (release_pt.0 - screen_origin.0) as f32;
                        let local_y = (screen_origin.1 + screen_size.1 - release_pt.1) as f32;
                        if !point_inside_pill(local_x, local_y) {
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
}

fn active_foreign_app_and_screen(
    own_pid: i32,
    _pt: (f64, f64),
) -> Option<(i32, (f64, f64), (f64, f64))> {
    let front = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = front.processIdentifier();
    if pid == own_pid || pid <= 0 {
        return None;
    }
    // SAFETY: CoreGraphics display queries are thread-safe.
    let frame = unsafe { CGDisplayBounds(CGMainDisplayID()) };
    Some((
        pid,
        (frame.origin.x, frame.origin.y),
        (frame.size.width, frame.size.height),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_below_on_downward_drag_and_above_otherwise() {
        let (x_down, y_down) = place_near_release_point(
            (500.0, 600.0),
            (500.0, 550.0),
            (TRIGGER_SIZE, TRIGGER_SIZE),
            (0.0, 0.0),
            (1440.0, 900.0),
        );
        assert_eq!(x_down, 508.0);
        assert_eq!(y_down, 350.0 + CURSOR_GAP);

        let (_, y_up) = place_near_release_point(
            (500.0, 550.0),
            (500.0, 550.0),
            (TRIGGER_SIZE, TRIGGER_SIZE),
            (0.0, 0.0),
            (1440.0, 900.0),
        );
        assert_eq!(y_up, 350.0 - TRIGGER_SIZE - CURSOR_GAP);
    }
}
