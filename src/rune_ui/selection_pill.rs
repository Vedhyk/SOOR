//! Perplexity-style floating quick-action pill on macOS.
//!
//! Watches for completed text selections (drag or double-click) in other apps
//! via `NSEvent` + `accessibility::text_around_caret`, then presents a
//! non-activating Liquid Glass pill near the release point (using drag-direction
//! positioning so the selected text stays visible).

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

const PILL_W: f32 = 430.0;
const PILL_H: f32 = 42.0;
const CARD_W: f32 = 440.0;
const CARD_H: f32 = 270.0;
const SCREEN_PAD: f32 = 12.0;
const CURSOR_GAP: f32 = 14.0;
const MIN_SELECTION_CHARS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Hidden,
    Actions,
    Loading { action: &'static str },
    Result { title: &'static str, text: String },
    Error { message: String },
}

#[derive(Clone, Debug)]
struct PillState {
    stage: Stage,
    selection: String,
    /// Top-left origin inside the full-screen overlay (logical points).
    origin: (f32, f32),
    revision: u64,
}

impl Default for PillState {
    fn default() -> Self {
        Self {
            stage: Stage::Hidden,
            selection: String::new(),
            origin: (200.0, 200.0),
            revision: 0,
        }
    }
}

static HANDLE: OnceLock<OverlayHandle<PillState>> = OnceLock::new();
static VISIBLE: AtomicBool = AtomicBool::new(false);
static LAST_BOUNDS: OnceLock<Mutex<(f32, f32, f32, f32)>> = OnceLock::new();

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
    let spec = OverlaySpec::new("SOOR Selection Pill", (PILL_W, PILL_H), view)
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

fn show_actions(selection: String, origin: (f32, f32)) {
    let Some(handle) = HANDLE.get() else { return };
    VISIBLE.store(true, Ordering::Relaxed);
    handle.show();
    handle.update(move |state, _| {
        state.revision = state.revision.wrapping_add(1);
        state.stage = Stage::Actions;
        state.selection = selection;
        state.origin = origin;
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

fn view(state: &PillState, cx: &mut Cx<PillState>) -> El {
    if matches!(state.stage, Stage::Hidden) {
        return row();
    }
    let p = glass::paint(cx.system_dark(), cx.env().scale);

    let (w, h) = match &state.stage {
        Stage::Actions => (PILL_W, PILL_H),
        Stage::Loading { .. } => (240.0, 44.0),
        Stage::Result { .. } | Stage::Error { .. } => (CARD_W, CARD_H),
        Stage::Hidden => (0.0, 0.0),
    };
    update_bounds(state.origin.0, state.origin.1, w, h);

    let dress_card = |inner: El, radius: f32, height: f32| -> El {
        let shell = inner.radius(radius);
        glass::dress(shell, glass::lift_for(height), |e| {
            e.fill(p.k.c.surface_raised).border(p.hair, p.k.c.border_base)
        })
    };

    let card = match &state.stage {
        Stage::Hidden => row(),
        Stage::Actions => {
            let content = row()
                .gap(2.0)
                .center_y()
                .px(8.0)
                .py(4.0)
                .child(
                    text("SOOR")
                        .font(p.k.ty.ui)
                        .color(p.accent())
                        .px(6.0),
                )
                .child(
                    Button::new("Prompt")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| run_action(s, QuickAction::ImprovePrompt))
                        .build_push(p.k),
                )
                .child(
                    Button::new("Email")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| run_action(s, QuickAction::WriteEmail))
                        .build_push(p.k),
                )
                .child(
                    Button::new("Summarize")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| run_action(s, QuickAction::Summarize))
                        .build_push(p.k),
                )
                .child(
                    Button::new("Rewrite")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| run_action(s, QuickAction::Rewrite))
                        .build_push(p.k),
                )
                .child(
                    Button::new("✕")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|_: &mut PillState| hide_pill())
                        .build_push(p.k),
                );
            dress_card(content, 20.0, PILL_H)
        }
        Stage::Loading { action } => {
            let content = row()
                .px(14.0)
                .py(10.0)
                .center_y()
                .child(text(format!("{action}…")).font(p.k.ty.ui).color(p.text()));
            dress_card(content, 16.0, 44.0)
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
                        .on_press(|s: &mut PillState| s.stage = Stage::Actions)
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
                .child(
                    text("SOOR Quick Action")
                        .font(p.k.ty.ui)
                        .color(p.text()),
                )
                .child(row().grow(1.0))
                .child(
                    Button::new("Back")
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut PillState| s.stage = Stage::Actions)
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
        .child(row().h(state.origin.1.max(0.0)))
        .child(
            row()
                .child(row().w(state.origin.0.max(0.0)))
                .child(card),
        )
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

    let x = (local_x - size.0 * 0.5).clamp(SCREEN_PAD, max_x);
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
                            && let Some(caret) = crate::accessibility::text_around_caret(pid)
                            && caret.selected.trim().chars().count() >= MIN_SELECTION_CHARS
                        {
                            let origin = place_near_release_point(
                                down_pt,
                                release_pt,
                                (PILL_W, PILL_H),
                                screen_origin,
                                screen_size,
                            );
                            show_actions(caret.selected, origin);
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
            (400.0, 40.0),
            (0.0, 0.0),
            (1440.0, 900.0),
        );
        assert_eq!(x_down, 300.0);
        assert_eq!(y_down, 350.0 + CURSOR_GAP);

        let (_, y_up) = place_near_release_point(
            (500.0, 550.0),
            (500.0, 550.0),
            (400.0, 40.0),
            (0.0, 0.0),
            (1440.0, 900.0),
        );
        assert_eq!(y_up, 350.0 - 40.0 - CURSOR_GAP);
    }
}
