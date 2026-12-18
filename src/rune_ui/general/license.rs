//! In-app SOOR License & ABA KHQR Upgrade section inside General Settings.

use super::*;
use crate::license::{self, KhqrOrder, KhqrPollResult, LicenseState};
use controls::button;
use rune::{Color, Shape, TextEdit, canvas, edit_access};
use rune_kit::TextInput;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const AUTO_POLL_INTERVAL: Duration = Duration::from_secs(5);

enum LicenseWork {
    Order(Result<KhqrOrder, String>),
    Poll(Result<KhqrPollResult, String>),
}

const PLAN_OPTIONS: &[(&str, &str, &str)] = &[
    ("pro_monthly_kh", "Monthly · $1.99", "ABA KHQR · $1.99"),
    ("pro_yearly_kh", "Yearly · $7.99", "ABA KHQR · $7.99"),
    ("lifetime_kh", "Lifetime · $9.99", "ABA KHQR · $9.99"),
];

pub(in crate::rune_ui) struct LicensePane {
    loaded: bool,
    state: LicenseState,
    selected_plan: &'static str,
    entering_key: bool,
    key_draft: TextEdit,
    pending_order: Option<KhqrOrder>,
    notice: Option<String>,
    worker: Option<Receiver<LicenseWork>>,
    last_auto_poll: Option<Instant>,
}

impl Default for LicensePane {
    fn default() -> Self {
        Self {
            loaded: false,
            state: LicenseState::Free,
            selected_plan: "lifetime_kh",
            entering_key: false,
            key_draft: TextEdit::default(),
            pending_order: None,
            notice: None,
            worker: None,
            last_auto_poll: None,
        }
    }
}

fn start_poll(ui: &mut Ui, order_id: String, quiet: bool) {
    if ui.license.worker.is_some() {
        return;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    ui.license.worker = Some(rx);
    ui.license.last_auto_poll = Some(Instant::now());
    if !quiet {
        ui.license.notice = Some("Checking ABA KHQR payment status…".into());
    }
    let _ = std::thread::Builder::new()
        .name("soor-khqr-poll".into())
        .spawn(move || {
            let _ = tx.send(LicenseWork::Poll(license::poll_khqr_order(&order_id)));
        });
}

pub(in crate::rune_ui) fn poll(ui: &mut Ui) -> bool {
    let mut changed = false;
    if !ui.license.loaded && ui.live() {
        ui.license.state = license::load_saved_license();
        ui.license.loaded = true;
        changed = true;
    }
    if let Some(rx) = &ui.license.worker
        && let Ok(work) = rx.try_recv()
    {
        ui.license.worker = None;
        match work {
            LicenseWork::Order(Ok(order)) => {
                ui.license.notice = None;
                ui.license.last_auto_poll = Some(Instant::now());
                ui.license.pending_order = Some(order);
            }
            LicenseWork::Order(Err(err)) => {
                ui.license.notice = Some(err);
            }
            LicenseWork::Poll(Ok(res)) => {
                if res.status == "paid"
                    && let Some(key) = res.license_key
                {
                    match license::activate_key(&key) {
                        Ok(claims) => {
                            ui.license.state = LicenseState::Active(claims);
                            ui.license.pending_order = None;
                            ui.license.entering_key = false;
                            ui.license.notice =
                                Some("Payment confirmed! SOOR Lifetime is now active.".into());
                        }
                        Err(err) => ui.license.notice = Some(err),
                    }
                } else if res.status == "expired" {
                    ui.license.pending_order = None;
                    ui.license.notice =
                        Some("KHQR order expired. Click Upgrade to generate a new QR.".into());
                } else {
                    ui.license.notice = Some("Waiting for ABA KHQR payment confirmation…".into());
                }
            }
            LicenseWork::Poll(Err(err)) => {
                ui.license.notice = Some(err);
            }
        }
        changed = true;
    }
    if ui.live()
        && ui.license.worker.is_none()
        && let Some(order) = &ui.license.pending_order
        && ui
            .license
            .last_auto_poll
            .is_none_or(|t| t.elapsed() >= AUTO_POLL_INTERVAL)
    {
        let id = order.order_id.clone();
        start_poll(ui, id, true);
    }
    changed
}

fn khqr_canvas(payload: &str) -> Option<El> {
    let (width, modules) = license::encode_qr_matrix(payload)?;
    let quiet = 2usize;
    let total = (width + quiet * 2) as f32;
    let mut shape = Shape::new().fill(
        vec![[0.0, 0.0], [total, 0.0], [total, total], [0.0, total]],
        Color::WHITE,
    );
    let ink = Color::srgb(0x141210);
    for row_idx in 0..width {
        let mut col_idx = 0usize;
        while col_idx < width {
            if !modules[row_idx * width + col_idx] {
                col_idx += 1;
                continue;
            }
            let start = col_idx;
            while col_idx < width && modules[row_idx * width + col_idx] {
                col_idx += 1;
            }
            let x0 = (start + quiet) as f32;
            let x1 = (col_idx + quiet) as f32;
            let y0 = (row_idx + quiet) as f32;
            let y1 = y0 + 1.0;
            shape = shape.fill(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], ink);
        }
    }
    Some(
        col()
            .key("license-khqr-frame")
            .fill(Color::WHITE)
            .radius(10.0)
            .px(8.0)
            .py(8.0)
            .child(
                canvas(shape.view_box(total, total))
                    .key("license-khqr-canvas")
                    .size(148.0, 148.0)
                    .label("ABA Bakong KHQR code"),
            ),
    )
}

pub(super) fn rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let mut out = Vec::new();
    match &ui.license.state {
        LicenseState::Active(claims) => {
            let desc = format!(
                "Active offline license · Order {} · {}",
                claims.order_id, claims.holder
            );
            out.push(
                icon_row(
                    p,
                    "license-status",
                    &controls::soor::ANGKOR_MARK,
                    claims.plan_label(),
                    Some(desc.as_str()),
                    button(
                        p,
                        "license-remove",
                        "Remove key",
                        ButtonKind::Secondary,
                        |ui, _| {
                            license::clear_saved_license();
                            ui.license.state = license::load_saved_license();
                            ui.license.notice = Some("License removed from this device.".into());
                        },
                    ),
                )
                .into(),
            );
        }
        LicenseState::Free | LicenseState::Trial { .. } | LicenseState::Expired(_) => {
            let (title, subtitle): (String, &str) = match &ui.license.state {
                LicenseState::Trial { days_left, .. } => (
                    format!("SOOR Free Trial · {days_left}d left"),
                    "All Pro features unlocked for 7 days. Upgrade anytime with ABA KHQR.",
                ),
                LicenseState::Expired(_) => (
                    "SOOR Pro · Expired".into(),
                    "Local Khmer & English stay free forever. Renew anytime with ABA KHQR.",
                ),
                _ => (
                    "SOOR Free · Unlimited local".into(),
                    "Local Khmer & English are free forever. Unlock Pro features with ABA KHQR.",
                ),
            };
            let selected = ui.license.selected_plan;
            let selected_idx = PLAN_OPTIONS
                .iter()
                .position(|(id, _, _)| *id == selected)
                .unwrap_or(2);
            let cta_label = PLAN_OPTIONS[selected_idx].2;
            let actions = row()
                .gap(8.0)
                .child(button(
                    p,
                    "license-khqr-upgrade",
                    cta_label,
                    ButtonKind::Primary,
                    move |ui, _| {
                        if ui.license.worker.is_some() {
                            return;
                        }
                        let plan_id = ui.license.selected_plan;
                        let (tx, rx) = mpsc::sync_channel(1);
                        ui.license.worker = Some(rx);
                        ui.license.notice = Some("Creating ABA KHQR checkout…".into());
                        let _ = std::thread::Builder::new()
                            .name("soor-khqr-create".into())
                            .spawn(move || {
                                let _ = tx
                                    .send(LicenseWork::Order(license::create_khqr_order(plan_id)));
                            });
                    },
                ))
                .child(button(
                    p,
                    "license-enter-key",
                    if ui.license.entering_key {
                        "Close"
                    } else {
                        "Enter key"
                    },
                    ButtonKind::Secondary,
                    |ui, _| {
                        ui.license.entering_key = !ui.license.entering_key;
                        ui.license.notice = None;
                    },
                ));
            out.push(
                icon_row(
                    p,
                    "license-status",
                    &controls::soor::ANGKOR_MARK,
                    title.as_str(),
                    Some(subtitle),
                    actions,
                )
                .into(),
            );
            let plan_labels: Vec<&str> = PLAN_OPTIONS.iter().map(|(_, label, _)| *label).collect();
            let picker = controls::segmented(
                p,
                "license-plan-picker",
                &plan_labels,
                selected_idx,
                |ui, idx| {
                    if let Some(&(plan_id, _, _)) = PLAN_OPTIONS.get(idx) {
                        ui.license.selected_plan = plan_id;
                        ui.license.pending_order = None;
                    }
                },
            );
            out.push(
                controls::setting_row(
                    p,
                    "license-plan-row",
                    "Plan",
                    Some("Early Bird Lifetime saves over Yearly"),
                    picker,
                )
                .into(),
            );
        }
    }

    if let Some(order) = &ui.license.pending_order {
        let khqr_copy = order.khqr_payload.clone();
        let order_id_poll = order.order_id.clone();
        let open_target = order
            .checkout_url
            .clone()
            .or_else(|| order.pay_link.clone());
        let mut qr_actions = row().gap(6.0);
        if let Some(url) = open_target {
            qr_actions = qr_actions.child(button(
                p,
                "license-open-qr",
                "Open page",
                ButtonKind::Secondary,
                move |_, _| {
                    let _ = crate::desktop::opencode_catalog::open_url(&url);
                },
            ));
        }
        qr_actions = qr_actions
            .child(button(
                p,
                "license-copy-khqr",
                "Copy KHQR",
                ButtonKind::Secondary,
                move |ui, _| {
                    let payload = khqr_copy.clone();
                    std::thread::spawn(move || {
                        if let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(payload);
                        }
                    });
                    ui.license.notice = Some("Copied KHQR string to clipboard.".into());
                },
            ))
            .child(button(
                p,
                "license-check-payment",
                "Check now",
                ButtonKind::Secondary,
                move |ui, _| start_poll(ui, order_id_poll.clone(), false),
            ))
            .child(button(
                p,
                "license-cancel-order",
                "Cancel",
                ButtonKind::Secondary,
                |ui, _| {
                    ui.license.pending_order = None;
                    ui.license.notice = None;
                },
            ));
        let mut qr_row = row()
            .key("license-khqr-preview")
            .px(16.0)
            .py(12.0)
            .gap(16.0)
            .center_y()
            .w_full();
        if let Some(qr_el) = khqr_canvas(&order.khqr_payload) {
            qr_row = qr_row.child(qr_el);
        }
        qr_row = qr_row.child(
            col()
                .gap(8.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    text("Scan with ABA Mobile or Bakong")
                        .font(rune::TextStyle::new(13.5, 600.0).lh(18.0))
                        .color(p.k.c.text_strong),
                )
                .child(
                    text(format!(
                        "${:.2} ({} KHR) · Order {}",
                        order.amount_usd, order.amount_khr, order.order_id
                    ))
                    .font(controls::DESCRIPTION)
                    .color(p.muted())
                    .wrap(),
                )
                .child(
                    text("Checking automatically every 5s. Unlocks live with no restart.")
                        .font(controls::DESCRIPTION)
                        .color(p.muted())
                        .wrap(),
                )
                .child(qr_actions),
        );
        out.push(qr_row.into());
    }

    if ui.license.entering_key {
        let activate = |ui: &mut Ui| {
            let raw = ui.license.key_draft.text.clone();
            match license::activate_key(&raw) {
                Ok(claims) => {
                    ui.license.state = LicenseState::Active(claims);
                    ui.license.entering_key = false;
                    ui.license.key_draft = TextEdit::default();
                    ui.license.pending_order = None;
                    ui.license.notice = Some("License activated offline.".into());
                }
                Err(err) => ui.license.notice = Some(err),
            }
        };
        let key_input = TextInput::new(&ui.license.key_draft)
            .width(None)
            .label("SOOR license key")
            .placeholder("Paste SOOR-1.… license key")
            .on_edit(edit_access(|ui: &mut Ui| &mut ui.license.key_draft))
            .on_submit(move |ui: &mut Ui, _| activate(ui))
            .build(p.k)
            .key("license-key-input");
        let form = row()
            .key("license-key-form")
            .gap(8.0)
            .px(16.0)
            .py(10.0)
            .w_full()
            .center_y()
            .child(key_input.grow(1.0).shrink().min_w(0.0))
            .child(button(
                p,
                "license-activate",
                "Activate",
                ButtonKind::Primary,
                move |ui, _| activate(ui),
            ));
        out.push(form.into());
    }

    if let Some(msg) = &ui.license.notice {
        out.push(note("license-notice", msg, p.muted()).into());
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::rune_ui::accessibility_tests::{node, runtime};

    #[test]
    fn activate_button_stays_inside_license_form_row() {
        let mut rt = runtime("mac-settings");
        rt.state.license.entering_key = true;
        rt.settle_all();
        rt.frame(0.0);

        let rect = |v: &serde_json::Value| -> (f64, f64) {
            let b = v["bounds"].as_array().expect("bounds array");
            let x = b[0].as_f64().unwrap();
            let w = b[2].as_f64().unwrap();
            (x, w)
        };
        let (input_x, input_w) = rect(&node(&rt, "license-key-input"));
        let (btn_x, btn_w) = rect(&node(&rt, "license-activate"));
        let (form_x, form_w) = rect(&node(&rt, "license-key-form"));

        // Before the fix, `TextInput::width(None)` took 100% of the form width and pushed
        // `license-activate` past the right edge of `license-key-form`.
        assert!(
            input_w > 200.0,
            "license input should fill available width, got w={input_w}"
        );
        assert!(
            btn_x >= input_x + input_w,
            "activate button (x={btn_x}) overlaps input (right={})",
            input_x + input_w
        );
        assert!(
            btn_x + btn_w <= form_x + form_w,
            "activate button (right={}) overflows license-key-form (right={})",
            btn_x + btn_w,
            form_x + form_w
        );
    }
}
