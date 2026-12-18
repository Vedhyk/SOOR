//! Offline-verifiable Ed25519 licensing + ABA PayWay / Bakong KHQR checkout client.
//!
//! License format: `SOOR-1.<base64url(json_claims)>.<base64url(ed25519_sig)>`
//! - Verification is 100% offline using `ed25519-dalek` so SOOR works air-gapped.
//! - Saved locally under `<app_support>/private/license.key` with owner-only permissions.

mod recovery;
pub(crate) use recovery::{backup_key, recover_key};

use std::fs;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

const TRIAL_DURATION_SECS: u64 = 7 * 86_400;
static LIVE_STATE: OnceLock<RwLock<LicenseState>> = OnceLock::new();

const DEFAULT_API_BASE: &str = "https://api.soor-kh.workers.dev/soor/api/license";
const HTTP_TIMEOUT: Duration = Duration::from_secs(12);

// Public Ed25519 verifying key paired with the private signing seed stored in Cloudflare Secrets.
// Public keys are safe to ship in the desktop binary; only the Worker can sign keys.
#[cfg(not(test))]
const PRODUCTION_PUBKEY_HEX: &str =
    "dcbe90cd8d1877f04b4b00b0c3ff3a13a571acc2a84e8ed50a72ccb1ff3a3dcf";

// Test-only fixture. Release builds always use the embedded public key.
#[cfg(test)]
const DEV_TEST_SEED: &[u8; 32] = b"SOOR-dev-license-seed-2026-khqr!";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseClaims {
    pub plan: String,
    pub order_id: String,
    pub issued_at: u64,
    pub expires_at: Option<u64>,
    pub holder: String,
}

impl LicenseClaims {
    pub fn plan_label(&self) -> &'static str {
        match self.plan.as_str() {
            "lifetime_kh" | "lifetime_global" => "SOOR Lifetime",
            "pro_monthly_kh" => "SOOR Pro · Monthly",
            "pro_yearly_kh" => "SOOR Pro · Yearly",
            "team" => "SOOR Team",
            _ => "SOOR Pro",
        }
    }

    pub fn is_expired(&self, now_secs: u64) -> bool {
        self.expires_at.is_some_and(|exp| now_secs >= exp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseState {
    Free,
    Trial { days_left: u8, ends_at: u64 },
    Active(LicenseClaims),
    Expired(LicenseClaims),
}

impl LicenseState {
    /// Return a new state only on an actual boundary, without re-reading private files.
    pub(crate) fn transition(&self, now: u64) -> Option<Self> {
        match self {
            Self::Active(claims) if claims.is_expired(now) => Some(Self::Expired(claims.clone())),
            Self::Trial { ends_at, .. } => {
                let next = trial_state_for(ends_at.saturating_sub(TRIAL_DURATION_SECS), now);
                (next != *self).then_some(next)
            }
            _ => None,
        }
    }
}

/// Live feature entitlements derived from `LicenseState` (updates instantly on payment, zero restart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entitlements {
    pub pro_unlocked: bool,
    pub voice_to_skill: bool,
    pub app_aware_cleanup: bool,
    pub full_skills_pack: bool,
}

impl Entitlements {
    pub(crate) fn for_state(state: &LicenseState, now: u64) -> Self {
        let pro = match state {
            LicenseState::Trial { ends_at, .. } => now < *ends_at,
            LicenseState::Active(claims) => !claims.is_expired(now),
            _ => false,
        };
        Self {
            pro_unlocked: pro,
            voice_to_skill: pro,
            app_aware_cleanup: pro,
            full_skills_pack: pro,
        }
    }
}

fn live_lock() -> &'static RwLock<LicenseState> {
    LIVE_STATE.get_or_init(|| RwLock::new(compute_saved_license_state()))
}

fn set_live_state(state: &LicenseState) {
    if let Ok(mut guard) = live_lock().write() {
        *guard = state.clone();
    }
}

/// Returns live entitlements in O(1) without restarting the app.
pub fn current_entitlements() -> Entitlements {
    let now = now_unix_secs();
    match live_lock().read() {
        Ok(state) => Entitlements::for_state(&state, now),
        Err(_) => Entitlements::for_state(&LicenseState::Free, now),
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KhqrOrder {
    pub order_id: String,
    pub plan_id: String,
    pub amount_usd: f64,
    pub amount_khr: u64,
    pub currency: String,
    pub khqr_payload: String,
    access_token: String,
    #[serde(default)]
    pub checkout_url: Option<String>,
    #[serde(default)]
    pub pay_link: Option<String>,
    pub status: String,
    pub expires_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KhqrPollResult {
    pub order_id: String,
    pub status: String,
    pub license_key: Option<String>,
}

pub(crate) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn verifying_key() -> VerifyingKey {
    #[cfg(not(test))]
    {
        let bytes = decode_hex_32(PRODUCTION_PUBKEY_HEX).expect("valid production pubkey hex");
        VerifyingKey::from_bytes(&bytes).expect("valid production Ed25519 pubkey")
    }
    #[cfg(test)]
    {
        ed25519_dalek::SigningKey::from_bytes(DEV_TEST_SEED).verifying_key()
    }
}

#[cfg(not(test))]
fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    let clean = hex.trim();
    if clean.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return Err("Invalid character in license key.".into()),
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Cryptographically verifies a `SOOR-1.<payload>.<sig>` offline license key.
pub fn verify_license_key(raw: &str) -> Result<LicenseClaims, String> {
    let trimmed = raw.trim();
    let mut parts = trimmed.split('.');
    let prefix = parts.next().unwrap_or_default();
    let payload_b64 = parts
        .next()
        .ok_or_else(|| "Invalid license key format (expected SOOR-1.…).".to_string())?;
    let sig_b64 = parts
        .next()
        .ok_or_else(|| "Invalid license key format (missing signature).".to_string())?;
    if prefix != "SOOR-1" || parts.next().is_some() {
        return Err("Unrecognized SOOR license version.".into());
    }

    let sig_bytes = base64url_decode(sig_b64)?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Invalid license signature length.".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);
    verifying_key()
        .verify(payload_b64.as_bytes(), &signature)
        .map_err(|_| "License key signature verification failed.".to_string())?;

    let payload_bytes = base64url_decode(payload_b64)?;
    serde_json::from_slice::<LicenseClaims>(&payload_bytes)
        .map_err(|_| "License key payload is corrupted.".to_string())
}

fn license_file_path() -> Option<PathBuf> {
    Some(
        crate::app_paths::support_dir()
            .ok()?
            .join("private")
            .join("license.key"),
    )
}

fn trial_file_path() -> Option<PathBuf> {
    Some(
        crate::app_paths::support_dir()
            .ok()?
            .join("private")
            .join("trial_started_at"),
    )
}

fn trial_state_for(started_at: u64, now_secs: u64) -> LicenseState {
    let ends_at = started_at.saturating_add(TRIAL_DURATION_SECS);
    if now_secs < ends_at {
        let secs_left = ends_at - now_secs;
        let days_left = secs_left.div_ceil(86_400).clamp(1, 7) as u8;
        LicenseState::Trial { days_left, ends_at }
    } else {
        LicenseState::Free
    }
}

fn load_or_start_trial(now_secs: u64) -> LicenseState {
    let Some(path) = trial_file_path() else {
        return LicenseState::Free;
    };
    if !path
        .parent()
        .is_some_and(|dir| crate::app_paths::create_private_dir(dir).is_ok())
    {
        return LicenseState::Free;
    }
    match fs::read_to_string(&path) {
        Ok(raw) => match raw.trim().parse::<u64>() {
            Ok(start) if start > 0 && start <= now_secs => trial_state_for(start, now_secs),
            _ => LicenseState::Free,
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if crate::durable::write_private(&path, now_secs.to_string().as_bytes()).is_ok() {
                trial_state_for(now_secs, now_secs)
            } else {
                LicenseState::Free
            }
        }
        Err(_) => LicenseState::Free,
    }
}

fn compute_saved_license_state() -> LicenseState {
    let now = now_unix_secs();
    if let Some(path) = license_file_path()
        && let Ok(raw) = fs::read_to_string(path)
    {
        return match verify_license_key(&raw) {
            Ok(claims) if claims.is_expired(now) => LicenseState::Expired(claims),
            Ok(claims) => LicenseState::Active(claims),
            Err(_) => load_or_start_trial(now),
        };
    }
    load_or_start_trial(now)
}

pub fn load_saved_license() -> LicenseState {
    let state = compute_saved_license_state();
    set_live_state(&state);
    state
}

pub fn activate_key(raw: &str) -> Result<LicenseClaims, String> {
    let claims = verify_license_key(raw)?;
    if claims.is_expired(now_unix_secs()) {
        return Err("This license key has expired.".into());
    }
    let path =
        license_file_path().ok_or_else(|| "Cannot resolve SOOR private directory.".to_string())?;
    crate::app_paths::create_private_dir(path.parent().ok_or("Missing license directory")?)
        .map_err(|e| e.to_string())?;
    crate::durable::write_private(&path, raw.trim().as_bytes())
        .map_err(|e| format!("Could not save license key: {e}"))?;
    set_live_state(&LicenseState::Active(claims.clone()));
    Ok(claims)
}

pub fn clear_saved_license() -> Result<(), String> {
    let path = license_file_path().ok_or("License directory unavailable")?;
    if let Err(error) = fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(format!("Could not remove license: {error}"));
    }
    let state = compute_saved_license_state();
    set_live_state(&state);
    Ok(())
}

/// Encodes a KHQR payload string into a square boolean matrix (`true` = dark module)
/// for crisp vector rendering inside the SOOR Settings window.
pub fn encode_qr_matrix(payload: &str) -> Option<(usize, Vec<bool>)> {
    let code =
        qrcode::QrCode::with_error_correction_level(payload.as_bytes(), qrcode::EcLevel::M).ok()?;
    let width = code.width();
    let modules = code
        .into_colors()
        .into_iter()
        .map(|c| matches!(c, qrcode::Color::Dark))
        .collect();
    Some((width, modules))
}

pub fn create_khqr_order(plan_id: &str) -> Result<KhqrOrder, String> {
    let url = format!("{DEFAULT_API_BASE}/khqr/create");
    let agent = crate::net::agent(&url, |c| {
        c.max_redirects(0).timeout_global(Some(HTTP_TIMEOUT))
    });
    let body = serde_json::json!({
        "planId": plan_id,
        "checkoutVersion": 2,
        "currency": "USD",
    })
    .to_string();
    let mut res = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .send(body.as_str())
        .map_err(|e| format!("Could not reach SOOR KHQR checkout: {e}"))?;
    let text = res
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .map_err(|e| format!("Invalid checkout response: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Checkout failed ({}): {text}", res.status()));
    }
    let order: KhqrOrder =
        serde_json::from_str(&text).map_err(|e| format!("Malformed KHQR order: {e}"))?;
    if order.plan_id != plan_id || !valid_checkout(&order) {
        return Err("Invalid checkout details".into());
    }
    // Persist the only retrieval credential before the user sees a payable QR.
    let path = pending_path().ok_or("Checkout directory unavailable")?;
    crate::app_paths::create_private_dir(path.parent().ok_or("Checkout directory unavailable")?)
        .map_err(|e| e.to_string())?;
    crate::durable::write_private(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(order)
}

fn pending_path() -> Option<PathBuf> {
    Some(license_file_path()?.with_file_name("pending-checkout.json"))
}

fn valid_checkout(order: &KhqrOrder) -> bool {
    let Some(id) = order.order_id.strip_prefix("SOOR-") else {
        return false;
    };
    id.len() == 20
        && id.bytes().all(|b| b.is_ascii_hexdigit())
        && order.access_token.len() == 64
        && order.access_token.bytes().all(|b| b.is_ascii_hexdigit())
        && order.checkout_url.as_deref()
            == Some(
                format!(
                    "https://api.soor-kh.workers.dev/soor/pay/{}",
                    order.order_id
                )
                .as_str(),
            )
        && matches!(
            order.plan_id.as_str(),
            "pro_monthly_kh" | "pro_yearly_kh" | "lifetime_kh"
        )
        && order.currency == "USD"
        && order.status == "pending"
}

pub fn resume_checkout() -> Option<KhqrOrder> {
    let raw = fs::read(pending_path()?).ok()?;
    let order: KhqrOrder = serde_json::from_slice(&raw).ok()?;
    if !valid_checkout(&order) || now_unix_secs() >= order.expires_at.saturating_add(86400) {
        forget_checkout();
        return None;
    }
    Some(order)
}

pub fn forget_checkout() {
    if let Some(path) = pending_path() {
        let _ = fs::remove_file(path);
    }
}

pub fn poll_khqr_order(order: &KhqrOrder) -> Result<KhqrPollResult, String> {
    let url = format!("{DEFAULT_API_BASE}/khqr/status?orderId={}", order.order_id);
    let agent = crate::net::agent(&url, |c| {
        c.max_redirects(0).timeout_global(Some(HTTP_TIMEOUT))
    });
    let mut res = agent
        .get(&url)
        .header("Authorization", format!("Bearer {}", order.access_token))
        .call()
        .map_err(|e| format!("Could not check payment status: {e}"))?;
    let text = res
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .map_err(|e| format!("Invalid status response: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Status check failed ({}): {text}", res.status()));
    }
    let result: KhqrPollResult =
        serde_json::from_str(&text).map_err(|e| format!("Malformed status: {e}"))?;
    validate_poll(order, &result)?;
    Ok(result)
}

fn validate_poll(order: &KhqrOrder, result: &KhqrPollResult) -> Result<(), String> {
    if order.order_id != result.order_id {
        return Err("Unexpected payment order".into());
    }
    if result.status == "paid" {
        let key = result.license_key.as_deref().ok_or("Missing license")?;
        let claims = verify_license_key(key)?;
        if claims.order_id != order.order_id || claims.plan != order.plan_id {
            return Err("License does not match purchase".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn base64url_encode(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b0 = u32::from(chunk[0]);
            let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
            let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            if chunk.len() > 1 {
                out.push(TABLE[((n >> 6) & 63) as usize] as char);
            }
            if chunk.len() > 2 {
                out.push(TABLE[(n & 63) as usize] as char);
            }
        }
        out
    }

    fn mint_test_key(claims: &LicenseClaims) -> String {
        let sk = SigningKey::from_bytes(DEV_TEST_SEED);
        let payload = base64url_encode(&serde_json::to_vec(claims).unwrap());
        let sig = sk.sign(payload.as_bytes());
        format!("SOOR-1.{payload}.{}", base64url_encode(&sig.to_bytes()))
    }

    #[test]
    fn verifies_valid_ed25519_key_and_rejects_tampering() {
        let claims = LicenseClaims {
            plan: "lifetime_kh".into(),
            order_id: "SOOR-TEST-01".into(),
            issued_at: 1_766_000_000,
            expires_at: None,
            holder: "Mengkhy".into(),
        };
        let key = mint_test_key(&claims);
        let verified = verify_license_key(&key).expect("valid key verifies");
        assert_eq!(verified, claims);
        assert_eq!(verified.plan_label(), "SOOR Lifetime");
        assert!(!verified.is_expired(2_000_000_000));

        // Tamper one character in payload
        let mut tampered = key.clone();
        tampered.replace_range(8..9, if &key[8..9] == "A" { "B" } else { "A" });
        assert!(verify_license_key(&tampered).is_err());
    }

    #[test]
    fn checkout_rejects_mismatched_signed_claims_and_unsafe_links() {
        let mut order = KhqrOrder {
            order_id: "SOOR-01234567890123456789".into(),
            plan_id: "lifetime_kh".into(),
            amount_usd: 9.99,
            amount_khr: 40000,
            currency: "USD".into(),
            khqr_payload: String::new(),
            access_token: "a".repeat(64),
            checkout_url: Some(
                "https://api.soor-kh.workers.dev/soor/pay/SOOR-01234567890123456789".into(),
            ),
            pay_link: None,
            status: "pending".into(),
            expires_at: 1234,
        };
        assert!(valid_checkout(&order));
        order.checkout_url = Some("file:///example".into());
        assert!(!valid_checkout(&order));
        let mut claims = LicenseClaims {
            plan: order.plan_id.clone(),
            order_id: order.order_id.clone(),
            issued_at: 1000,
            expires_at: None,
            holder: "Test".into(),
        };
        let validate = |claims: &LicenseClaims| {
            validate_poll(
                &order,
                &KhqrPollResult {
                    order_id: order.order_id.clone(),
                    status: "paid".into(),
                    license_key: Some(mint_test_key(claims)),
                },
            )
        };
        assert!(validate(&claims).is_ok());
        claims.plan = "pro_monthly_kh".into();
        assert!(validate(&claims).is_err());
        claims.plan = order.plan_id.clone();
        claims.order_id = "other".into();
        assert!(validate(&claims).is_err());
    }

    #[test]
    fn detects_expired_monthly_license() {
        let claims = LicenseClaims {
            plan: "pro_monthly_kh".into(),
            order_id: "SOOR-EXP-01".into(),
            issued_at: 1_700_000_000,
            expires_at: Some(1_700_000_100),
            holder: "User".into(),
        };
        let key = mint_test_key(&claims);
        let verified = verify_license_key(&key).expect("signature still valid");
        assert!(verified.is_expired(1_700_000_200));
        assert!(
            !Entitlements::for_state(&LicenseState::Active(verified), 1_700_000_100).pro_unlocked
        );
    }

    #[test]
    fn open_window_refreshes_at_day_and_expiry_boundaries() {
        let start = 1_700_000_000;
        let trial = trial_state_for(start, start);
        assert!(trial.transition(start + 86399).is_none());
        assert!(matches!(
            trial.transition(start + 86400),
            Some(LicenseState::Trial { days_left: 6, .. })
        ));
        assert_eq!(
            trial.transition(start + TRIAL_DURATION_SECS),
            Some(LicenseState::Free)
        );
        let active = LicenseState::Active(LicenseClaims {
            plan: "pro_monthly_kh".into(),
            issued_at: start,
            expires_at: Some(start + 100),
            holder: String::new(),
            order_id: "fixture".into(),
        });
        assert!(active.transition(start + 99).is_none());
        assert!(matches!(
            active.transition(start + 100),
            Some(LicenseState::Expired(_))
        ));
    }

    #[test]
    fn trial_and_entitlements_update_without_restart() {
        let active_trial = trial_state_for(1_700_000_000, 1_700_000_000 + 86_400);
        assert!(matches!(
            active_trial,
            LicenseState::Trial { days_left: 6, .. }
        ));
        assert!(Entitlements::for_state(&active_trial, 1_700_086_400).pro_unlocked);

        assert!(!Entitlements::for_state(&active_trial, 1_700_000_000 + 7 * 86_400).pro_unlocked);
        let expired_trial = trial_state_for(1_700_000_000, 1_700_000_000 + 8 * 86_400);
        assert_eq!(expired_trial, LicenseState::Free);
        assert!(!Entitlements::for_state(&expired_trial, 1_701_000_000).pro_unlocked);

        let yearly = LicenseClaims {
            plan: "pro_yearly_kh".into(),
            order_id: "SOOR-YR-01".into(),
            issued_at: 1_700_000_000,
            expires_at: Some(1_700_000_000 + 365 * 86_400),
            holder: "Mengkhy".into(),
        };
        assert_eq!(yearly.plan_label(), "SOOR Pro · Yearly");
        assert!(Entitlements::for_state(&LicenseState::Active(yearly), 1_700_000_001).pro_unlocked);
    }
}
