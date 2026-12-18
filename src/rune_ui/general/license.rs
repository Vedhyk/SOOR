//! In-app SOOR License & ABA KHQR Upgrade section inside General Settings.

use super::*;
use crate::license::{self, KhqrOrder, KhqrPollResult, LicenseState};
use controls::button;
use rune::{Color, Shape, TextEdit, canvas, edit_access};
use rune_kit::TextInput;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const AUTO_POLL_INTERVAL: Duration = Duration::from_secs(10);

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
    checkout: Checkout,
    notice: Option<String>,
    copy_reply: Option<Reply<&'static str>>,
}

impl Default for LicensePane {
    fn default() -> Self {
        Self {
            loaded: false,
            state: LicenseState::Free,
            selected_plan: "lifetime_kh",
            entering_key: false,
            key_draft: TextEdit::default(),
            checkout: Checkout::Idle,
            notice: None,
            copy_reply: None,
        }
    }
}

// A receiver lives only as long as its request. Cancel drops it, so a late
// response cannot activate an old order or replace a newer checkout.
type Reply<T> = Receiver<Result<T, String>>;

#[derive(Default)]
enum Checkout {
    #[default]
    Idle,
    Creating(Reply<KhqrOrder>),
    Recovering(Reply<String>),
    Review(KhqrOrder),
    Waiting {
        order: KhqrOrder,
        next: Instant,
    },
    Checking {
        order: KhqrOrder,
        reply: Reply<KhqrPollResult>,
    },
}

fn background<T: Send + 'static>(
    name: &str,
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<Reply<T>, std::io::Error> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = tx.send(task());
        })?;
    Ok(rx)
}

fn receive<T>(reply: &Reply<T>) -> Option<Result<T, String>> {
    match reply.try_recv() {
        Ok(result) => Some(result),
        Err(mpsc::TryRecvError::Empty) => None,
        Err(mpsc::TryRecvError::Disconnected) => Some(Err("Disconnected".into())),
    }
}

impl Checkout {
    fn idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    fn order(&self) -> Option<&KhqrOrder> {
        match self {
            Self::Review(order) | Self::Waiting { order, .. } | Self::Checking { order, .. } => {
                Some(order)
            }
            _ => None,
        }
    }

    fn waiting(order: KhqrOrder) -> Self {
        Self::Waiting {
            order,
            next: Instant::now() + AUTO_POLL_INTERVAL,
        }
    }
}

impl LicensePane {
    fn create(&mut self) {
        if !self.checkout.idle() || self.entering_key {
            return;
        }
        let plan = self.selected_plan;
        match background("soor-khqr-create", move || license::create_khqr_order(plan)) {
            Ok(reply) => {
                self.checkout = Checkout::Creating(reply);
                self.notice = Some(tr("Creating ABA KHQR checkout…").into());
            }
            Err(_) => self.notice = Some(tr("Could not create checkout. Try again.").into()),
        }
    }

    fn check(&mut self) {
        let Checkout::Waiting { order, next } = &mut self.checkout else {
            return;
        };
        let request = order.clone();
        match background("soor-khqr-poll", move || license::poll_khqr_order(&request)) {
            Ok(reply) => {
                self.checkout = Checkout::Checking {
                    order: order.clone(),
                    reply,
                };
                self.notice = Some(tr("Checking payment…").into());
            }
            Err(_) => {
                *next = Instant::now() + AUTO_POLL_INTERVAL;
                self.notice = Some(tr("Could not check payment. Retrying…").into());
            }
        }
    }

    fn finish(&mut self) {
        self.checkout = Checkout::Idle;
        self.copy_reply = None;
        license::forget_checkout();
    }

    fn advance(&mut self) -> bool {
        match &self.checkout {
            Checkout::Idle | Checkout::Review(_) => return false,
            Checkout::Recovering(reply) => {
                let Some(result) = receive(reply) else {
                    return false;
                };
                self.checkout = Checkout::Idle;
                match result.and_then(|key| license::activate_key(&key)) {
                    Ok(claims) => {
                        self.state = LicenseState::Active(claims);
                        self.notice = Some(tr("License restored.").into());
                    }
                    Err(_) => {
                        self.entering_key = true;
                        self.notice = Some(
                            tr("Could not recover. Check your code, payment and connection.")
                                .into(),
                        );
                    }
                }
            }
            Checkout::Creating(reply) => {
                let Some(result) = receive(reply) else {
                    return false;
                };
                match result {
                    Ok(order) => {
                        self.checkout = Checkout::waiting(order);
                        self.notice = None;
                    }
                    Err(_) => {
                        self.checkout = Checkout::Idle;
                        self.notice = Some(tr("Could not create checkout. Try again.").into());
                    }
                }
            }
            Checkout::Waiting { next, .. } => {
                if Instant::now() < *next {
                    return false;
                }
                self.check();
            }
            Checkout::Checking { order, reply } => {
                let Some(result) = receive(reply) else {
                    return false;
                };
                let id = order.order_id.clone();
                self.checkout = Checkout::waiting(order.clone());
                match result {
                    Ok(res) if res.order_id == id => match res.status.as_str() {
                        "paid" => {
                            let Some(key) = res.license_key else {
                                self.notice =
                                    Some(tr("Payment received. Retrying activation…").into());
                                return true;
                            };
                            match license::activate_key(&key) {
                                Ok(claims) => {
                                    self.notice = Some(tr_fill(
                                        "Payment confirmed. {} is active.",
                                        tr(claims.plan_label()),
                                    ));
                                    self.state = LicenseState::Active(claims);
                                    self.finish();
                                }
                                Err(_) => {
                                    self.notice =
                                        Some(tr("Payment received. Retrying activation…").into())
                                }
                            }
                        }
                        "review" => {
                            if let Checkout::Waiting { order, .. } =
                                std::mem::take(&mut self.checkout)
                            {
                                self.checkout = Checkout::Review(order);
                            }
                            self.notice = None;
                        }
                        "expired" => {
                            self.finish();
                            self.notice = Some(tr("Order expired. Create a new QR code.").into());
                        }
                        "pending" => self.notice = Some(tr("Waiting for payment…").into()),
                        _ => self.notice = Some(tr("Could not check payment. Retrying…").into()),
                    },
                    _ => self.notice = Some(tr("Could not check payment. Retrying…").into()),
                }
            }
        }
        true
    }
}

pub(in crate::rune_ui) fn poll(ui: &mut Ui) -> bool {
    if !ui.live() {
        return false;
    }
    let pane = &mut ui.license;
    let mut changed = false;
    if !pane.loaded {
        pane.state = license::load_saved_license();
        if !matches!(pane.state, LicenseState::Active(_))
            && let Some(order) = license::resume_checkout()
            && let Some(&(plan, _, _)) = PLAN_OPTIONS.iter().find(|(id, _, _)| *id == order.plan_id)
        {
            pane.selected_plan = plan;
            pane.checkout = Checkout::Waiting {
                order,
                next: Instant::now(),
            };
        }
        pane.loaded = true;
        changed = true;
    }
    if let Some(next) = pane.state.transition(license::now_unix_secs()) {
        pane.state = next;
        pane.notice = None;
        changed = true;
    }
    if let Some(result) = pane.copy_reply.as_ref().and_then(receive) {
        pane.copy_reply = None;
        pane.notice = Some(tr(result.unwrap_or("Could not copy to clipboard.")).into());
        changed = true;
    }
    pane.advance() || changed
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
                    .label(tr("ABA Bakong KHQR code")),
            ),
    )
}

pub(super) fn rows(ui: &Ui, p: Paint) -> Vec<CardRow> {
    let mut out = Vec::new();
    match &ui.license.state {
        LicenseState::Active(claims) => {
            let desc = tr_named(
                "Active offline license · Order {order} · {holder}",
                &[("order", &claims.order_id), ("holder", &claims.holder)],
            );
            out.push(
                icon_row(
                    p,
                    "license-status",
                    &controls::soor::ANGKOR_MARK,
                    tr(claims.plan_label()),
                    Some(desc.as_str()),
                    button(
                        p,
                        "license-remove",
                        tr("Remove key"),
                        ButtonKind::Secondary,
                        |ui, _| {
                            if license::clear_saved_license().is_err() {
                                ui.license.notice =
                                    Some(tr("Could not remove the license.").into());
                                return;
                            }
                            ui.license.state = license::load_saved_license();
                            ui.license.notice =
                                Some(tr("License removed from this device.").into());
                        },
                    ),
                )
                .into(),
            );
        }
        LicenseState::Free | LicenseState::Trial { .. } | LicenseState::Expired(_) => {
            let (title, subtitle): (String, &str) = match &ui.license.state {
                LicenseState::Trial { days_left, .. } => (
                    tr_fill("SOOR trial · {} days left", &days_left.to_string()),
                    "All Pro features unlocked for 7 days. Upgrade anytime with ABA KHQR.",
                ),
                LicenseState::Expired(_) => (
                    tr("SOOR Pro · Expired").into(),
                    "Local Khmer & English stay free forever. Renew anytime with ABA KHQR.",
                ),
                _ => (
                    tr("SOOR Free · Unlimited local").into(),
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
                .child(controls::button_enabled(
                    p,
                    "license-khqr-upgrade",
                    cta_label,
                    if ui.license.entering_key {
                        ButtonKind::Secondary
                    } else {
                        ButtonKind::Primary
                    },
                    ui.license.checkout.idle() && !ui.license.entering_key,
                    |ui, _| ui.license.create(),
                ))
                .child(controls::button_enabled(
                    p,
                    "license-enter-key",
                    if ui.license.entering_key {
                        tr("Close")
                    } else {
                        tr("Enter key")
                    },
                    ButtonKind::Secondary,
                    ui.license.checkout.idle(),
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
                    Some(tr(subtitle)),
                    actions,
                )
                .into(),
            );
            let plan_labels: Vec<&str> =
                PLAN_OPTIONS.iter().map(|(_, label, _)| tr(label)).collect();
            let picker = controls::segmented(
                p,
                "license-plan-picker",
                &plan_labels,
                selected_idx,
                |ui, idx| {
                    if !ui.license.checkout.idle() {
                        return;
                    }
                    if let Some(&(plan_id, _, _)) = PLAN_OPTIONS.get(idx) {
                        ui.license.selected_plan = plan_id;
                    }
                },
            );
            out.push(
                controls::setting_row(
                    p,
                    "license-plan-row",
                    tr("Plan"),
                    Some(tr("Choose a plan before creating a QR code.")),
                    picker,
                )
                .into(),
            );
        }
    }

    if let Some(order) = ui.license.checkout.order() {
        let review = matches!(ui.license.checkout, Checkout::Review(_));
        let payable = !review && order.expires_at > license::now_unix_secs();
        let khqr_copy = order.khqr_payload.clone();

        let open_target = order
            .checkout_url
            .clone()
            .or_else(|| order.pay_link.clone());
        let mut qr_actions = row().gap(6.0);
        if payable && let Some(url) = open_target {
            qr_actions = qr_actions.child(button(
                p,
                "license-open-qr",
                tr("Open page"),
                ButtonKind::Secondary,
                move |ui, _| {
                    if crate::desktop::opencode_catalog::open_url(&url).is_err() {
                        ui.license.notice = Some(tr("Could not open checkout.").into());
                    }
                },
            ));
        }
        qr_actions = qr_actions
            .child(controls::button_enabled(
                p,
                "license-copy-khqr",
                tr("Copy KHQR"),
                ButtonKind::Secondary,
                payable && ui.license.copy_reply.is_none(),
                move |ui, _| {
                    let payload = khqr_copy.clone();
                    match background("soor-copy-khqr", move || {
                        arboard::Clipboard::new()
                            .and_then(|mut cb| cb.set_text(payload))
                            .map(|_| "KHQR copied.")
                            .map_err(|e| e.to_string())
                    }) {
                        Ok(reply) => ui.license.copy_reply = Some(reply),
                        Err(_) => ui.license.notice = Some(tr("Could not copy KHQR.").into()),
                    }
                },
            ))
            .child(controls::button_enabled(
                p,
                "license-check-payment",
                tr("Check now"),
                ButtonKind::Secondary,
                matches!(ui.license.checkout, Checkout::Waiting { .. }),
                |ui, _| ui.license.check(),
            ))
            .child(button(
                p,
                "license-cancel-order",
                tr("Cancel"),
                ButtonKind::Secondary,
                |ui, _| {
                    ui.license.finish();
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
        if payable && let Some(qr_el) = khqr_canvas(&order.khqr_payload) {
            qr_row = qr_row.child(qr_el);
        }
        qr_row = qr_row.child(
            col()
                .gap(8.0)
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .child(
                    text(tr(if review {
                        "Payment under review"
                    } else if payable {
                        "Scan with ABA Mobile or Bakong"
                    } else {
                        "Checking payment…"
                    }))
                    .font(rune::TextStyle::new(13.5, 600.0).lh(18.0))
                    .color(p.k.c.text_strong),
                )
                .child(
                    text(tr_named(
                        "${usd} ({khr} KHR) · Order {order}",
                        &[
                            ("usd", &format!("{:.2}", order.amount_usd)),
                            ("khr", &order.amount_khr.to_string()),
                            ("order", &order.order_id),
                        ],
                    ))
                    .font(controls::DESCRIPTION)
                    .color(p.muted())
                    .wrap(),
                )
                .child(
                    text(tr(if review {
                        "Do not pay again. Keep your receipt and contact support."
                    } else {
                        "Payment is checked automatically."
                    }))
                    .font(controls::DESCRIPTION)
                    .color(p.muted())
                    .wrap(),
                )
                .child(qr_actions),
        );
        out.push(qr_row.into());
    }

    if matches!(ui.license.state, LicenseState::Active(_)) || ui.license.checkout.order().is_some()
    {
        let active = matches!(ui.license.state, LicenseState::Active(_));
        out.push(
            controls::setting_row(
                p,
                "license-backup",
                tr("License backup"),
                Some(tr(
                    "Save privately. Anyone with this code can use your license.",
                )),
                controls::button_enabled(
                    p,
                    "license-copy-backup",
                    tr(if active {
                        "Copy license key"
                    } else {
                        "Copy recovery code"
                    }),
                    ButtonKind::Secondary,
                    ui.license.copy_reply.is_none(),
                    |ui, _| {
                        let secret = match &ui.license.state {
                            LicenseState::Active(claims) => license::backup_key(&claims.order_id),
                            _ => ui
                                .license
                                .checkout
                                .order()
                                .map(KhqrOrder::recovery_code)
                                .ok_or_else(|| "No order".to_string()),
                        };
                        match background("soor-copy-backup", move || {
                            let code = secret?;
                            arboard::Clipboard::new()
                                .and_then(|mut cb| cb.set_text(code))
                                .map_err(|e| e.to_string())?;
                            Ok("Backup copied. Keep it private.")
                        }) {
                            Ok(reply) => ui.license.copy_reply = Some(reply),
                            Err(_) => {
                                ui.license.notice = Some(tr("Could not copy to clipboard.").into())
                            }
                        }
                    },
                ),
            )
            .into(),
        );
    }

    if ui.license.entering_key {
        let activate = |ui: &mut Ui| {
            if !ui.license.checkout.idle() {
                return;
            }
            let raw = ui.license.key_draft.text.clone();
            if raw.trim().starts_with("SOOR-R1.") {
                ui.license.key_draft = TextEdit::default();
                match background("soor-recover", move || license::recover_key(&raw)) {
                    Ok(reply) => {
                        ui.license.entering_key = false;
                        ui.license.checkout = Checkout::Recovering(reply);
                        ui.license.notice = Some(tr("Recovering license…").into());
                    }
                    Err(_) => {
                        ui.license.notice = Some(
                            tr("Could not recover. Check your code, payment and connection.")
                                .into(),
                        )
                    }
                }
                return;
            }
            match license::activate_key(&raw) {
                Ok(claims) => {
                    ui.license.state = LicenseState::Active(claims);
                    ui.license.entering_key = false;
                    ui.license.key_draft = TextEdit::default();
                    ui.license.finish();
                    ui.license.notice = Some(tr("License activated offline.").into());
                }
                Err(_) => {
                    ui.license.notice =
                        Some(tr("Could not activate. Check the key and its expiry.").into())
                }
            }
        };
        let key_input = TextInput::new(&ui.license.key_draft)
            .width(None)
            .label(tr("SOOR license key"))
            .placeholder(tr("Paste a license key or recovery code"))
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
                tr("Activate"),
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
    use super::*;

    fn order() -> KhqrOrder {
        serde_json::from_value(serde_json::json!({
            "orderId":"SOOR-01234567890123456789","planId":"pro_monthly_kh",
            "amountUsd":1.99,"amountKhr":8000,"currency":"USD","khqrPayload":"fixture",
            "accessToken":"a".repeat(64),"checkoutUrl":"https://example.test/pay","status":"pending","expiresAt":9999999999_u64
        }))
        .unwrap()
    }

    #[test]
    fn creation_failure_returns_to_idle_and_retry_can_succeed() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut pane = LicensePane {
            checkout: Checkout::Creating(rx),
            ..Default::default()
        };
        assert!(!pane.advance());
        drop(tx);
        assert!(pane.advance());
        assert!(pane.checkout.idle());
        assert!(pane.notice.is_some());
        let (tx, rx) = mpsc::sync_channel(1);
        pane.checkout = Checkout::Creating(rx);
        assert!(tx.send(Ok(order())).is_ok());
        assert!(pane.advance());
        assert!(matches!(pane.checkout, Checkout::Waiting { .. }));
        assert!(!pane.advance());
        assert!(pane.notice.is_none());
    }

    #[test]
    fn lost_or_mismatched_poll_keeps_order_and_schedules_retry() {
        let mut pane = LicensePane::default();
        for reply in [
            None,
            Some(Err("offline".to_string())),
            Some(Ok(KhqrPollResult {
                order_id: "wrong".into(),
                status: "expired".into(),
                license_key: None,
            })),
        ] {
            let (tx, rx) = mpsc::sync_channel(1);
            pane.checkout = Checkout::Checking {
                order: order(),
                reply: rx,
            };
            if let Some(result) = reply {
                tx.send(result).unwrap();
            }
            drop(tx);
            assert!(pane.advance());
            assert_eq!(pane.checkout.order().unwrap().order_id, order().order_id);
            assert!(!pane.advance());
            assert!(pane.notice.is_some());
        }
    }

    #[test]
    fn review_keeps_the_backup_and_stops_polling() {
        let (tx, rx) = mpsc::sync_channel(1);
        let order = order();
        let code = order.recovery_code();
        let id = order.order_id.clone();
        let mut pane = LicensePane {
            checkout: Checkout::Checking { order, reply: rx },
            ..Default::default()
        };
        tx.send(Ok(KhqrPollResult {
            order_id: id,
            status: "review".into(),
            license_key: None,
        }))
        .unwrap();
        assert!(pane.advance());
        assert!(matches!(pane.checkout, Checkout::Review(_)));
        assert!(!pane.advance());
        assert!(pane.checkout.order().unwrap().recovery_code() == code);
    }

    #[test]
    fn failed_recovery_reopens_the_input_without_activating() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut pane = LicensePane {
            checkout: Checkout::Recovering(rx),
            ..Default::default()
        };
        drop(tx);
        assert!(pane.advance());
        assert!(pane.entering_key && pane.checkout.idle());
        assert_eq!(pane.state, LicenseState::Free);
    }

    #[test]
    fn canceled_worker_cannot_deliver_a_late_response() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut pane = LicensePane {
            checkout: Checkout::Checking {
                order: order(),
                reply: rx,
            },
            ..Default::default()
        };
        pane.checkout = Checkout::Idle;
        assert!(tx.send(Err("late failure".into())).is_err());
        assert!(!pane.advance());
        assert!(pane.notice.is_none());
    }

    #[test]
    fn khmer_checkout_localizes_every_plan_and_retains_order_reference() {
        crate::desktop::i18n::khmer_setup(|| {
            for &(_, label, _) in PLAN_OPTIONS {
                assert_ne!(tr(label), label);
                assert!(tr(label).contains(label.split('$').next_back().unwrap()));
            }
            for key in [
                "License",
                "Activate",
                "Remove key",
                "Copy KHQR",
                "Check now",
                "Waiting for payment…",
                "SOOR Pro · Monthly",
                "SOOR Pro · Yearly",
                "SOOR Lifetime",
            ] {
                assert_ne!(tr(key), key);
            }
            let label = tr_named(
                "Active offline license · Order {order} · {holder}",
                &[("order", "ABC"), ("holder", "សូរ")],
            );
            assert!(label.contains("ABC") && label.contains("សូរ"));
        });
    }

    use crate::rune_ui::accessibility_tests::{node, runtime};

    #[test]
    fn khmer_payment_actions_fit_the_checkout_panel() {
        crate::desktop::i18n::khmer_setup(|| {
            let mut rt = runtime("mac-settings");
            rt.state.license.checkout = Checkout::waiting(order());
            rt.settle_all();
            rt.frame(0.0);
            let right = |key| {
                let value = node(&rt, key);
                let b = value["bounds"].as_array().unwrap();
                b[0].as_f64().unwrap() + b[2].as_f64().unwrap()
            };
            assert!(right("license-cancel-order") <= right("license-khqr-preview") + 1.0);
        });
    }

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
