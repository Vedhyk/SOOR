//! In-app SOOR License & ABA KHQR Upgrade section inside General Settings.

use super::*;
use crate::license::{self, KhqrOrder, KhqrPollResult, LicenseState};
use controls::button;
use rune::{TextEdit, edit_access};
use rune_kit::TextInput;
use std::sync::mpsc::{self, Receiver};

enum LicenseWork {
    Order(Result<KhqrOrder, String>),
    Poll(Result<KhqrPollResult, String>),
}

pub(in crate::rune_ui) struct LicensePane {
    loaded: bool,
    state: LicenseState,
    entering_key: bool,
    key_draft: TextEdit,
    pending_order: Option<KhqrOrder>,
    notice: Option<String>,
    worker: Option<Receiver<LicenseWork>>,
}

impl Default for LicensePane {
    fn default() -> Self {
        Self {
            loaded: false,
            state: LicenseState::Free,
            entering_key: false,
            key_draft: TextEdit::default(),
            pending_order: None,
            notice: None,
            worker: None,
        }
    }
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
                ui.license.notice = Some(format!(
                    "KHQR ready for {} (${:.2} · {} KHR). Scan with ABA/Bakong, then click Check payment.",
                    order.order_id, order.amount_usd, order.amount_khr
                ));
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
    changed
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
                            ui.license.state = LicenseState::Free;
                            ui.license.notice = Some("License removed from this device.".into());
                        },
                    ),
                )
                .into(),
            );
        }
        LicenseState::Free | LicenseState::Expired(_) => {
            let title = if matches!(ui.license.state, LicenseState::Expired(_)) {
                "SOOR Pro · Expired"
            } else {
                "SOOR Free · Unlimited local"
            };
            let actions = row()
                .gap(8.0)
                .child(button(
                    p,
                    "license-khqr-upgrade",
                    "ABA KHQR · $9.99",
                    ButtonKind::Primary,
                    |ui, _| {
                        if ui.license.worker.is_some() {
                            return;
                        }
                        let (tx, rx) = mpsc::sync_channel(1);
                        ui.license.worker = Some(rx);
                        ui.license.notice = Some("Creating ABA KHQR checkout…".into());
                        let _ = std::thread::Builder::new()
                            .name("soor-khqr-create".into())
                            .spawn(move || {
                                let _ = tx.send(LicenseWork::Order(license::create_khqr_order(
                                    "lifetime_kh",
                                )));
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
                    title,
                    Some("Offline Khmer & English are free forever. Unlock SOOR Lifetime ($9.99 Cambodia Early Bird via ABA KHQR)."),
                    actions,
                )
                .into(),
            );
        }
    }

    if let Some(order) = &ui.license.pending_order {
        let khqr_copy = order.khqr_payload.clone();
        let order_id_poll = order.order_id.clone();
        let summary = format!(
            "Order {} · ${:.2} ({} KHR) · Bakong / ABA KHQR",
            order.order_id, order.amount_usd, order.amount_khr
        );
        let controls = row()
            .gap(6.0)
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
                    ui.license.notice =
                        Some("Copied KHQR string — scan or import in ABA Mobile / Bakong.".into());
                },
            ))
            .child(button(
                p,
                "license-check-payment",
                "Check payment",
                ButtonKind::Primary,
                move |ui, _| {
                    if ui.license.worker.is_some() {
                        return;
                    }
                    let id = order_id_poll.clone();
                    let (tx, rx) = mpsc::sync_channel(1);
                    ui.license.worker = Some(rx);
                    ui.license.notice = Some("Checking ABA KHQR payment status…".into());
                    let _ = std::thread::Builder::new()
                        .name("soor-khqr-poll".into())
                        .spawn(move || {
                            let _ = tx.send(LicenseWork::Poll(license::poll_khqr_order(&id)));
                        });
                },
            ));
        out.push(
            icon_row(
                p,
                "license-khqr-pending",
                &controls::soor::ANGKOR_MARK,
                "Pending ABA KHQR payment",
                Some(summary.as_str()),
                controls,
            )
            .into(),
        );
    }

    if ui.license.entering_key {
        let form = row()
            .key("license-key-form")
            .gap(8.0)
            .px(16.0)
            .py(10.0)
            .w_full()
            .center_y()
            .child(
                TextInput::new(&ui.license.key_draft)
                    .width(None)
                    .label("SOOR license key")
                    .placeholder("Paste SOOR-1.… license key")
                    .on_edit(edit_access(|ui: &mut Ui| &mut ui.license.key_draft))
                    .build(p.k)
                    .key("license-key-input"),
            )
            .child(button(
                p,
                "license-activate",
                "Activate",
                ButtonKind::Primary,
                |ui, _| {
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
                },
            ));
        out.push(form.into());
    }

    if let Some(msg) = &ui.license.notice {
        out.push(note("license-notice", msg, p.muted()).into());
    }
    out
}
