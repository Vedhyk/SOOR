//! Offline-verifiable Ed25519 licensing + ABA PayWay / Bakong KHQR checkout client.
//!
//! License format: `SOOR-1.<base64url(json_claims)>.<base64url(ed25519_sig)>`
//! - Verification is 100% offline using `ed25519-dalek` so SOOR works air-gapped.
//! - Saved locally under `<app_support>/private/license.key` with owner-only permissions.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

const DEFAULT_API_BASE: &str = "https://anoma.ly/hex/api/license";
const HTTP_TIMEOUT: Duration = Duration::from_secs(12);

// Non-secret Ed25519 dev/test seed matching `site/src/license.ts` (`DEV_TEST_SEED_HEX`).
// Production releases override `SOOR_LICENSE_PUBKEY_HEX` at build/runtime.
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
            "pro_monthly_kh" => "SOOR Pro",
            "team" => "SOOR Team",
            _ => "SOOR Pro",
        }
    }

    pub fn is_expired(&self, now_secs: u64) -> bool {
        self.expires_at.is_some_and(|exp| now_secs > exp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseState {
    Free,
    Active(LicenseClaims),
    Expired(LicenseClaims),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KhqrOrder {
    pub order_id: String,
    pub plan_id: String,
    pub amount_usd: f64,
    pub amount_khr: u64,
    pub currency: String,
    pub khqr_payload: String,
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

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn api_base() -> String {
    std::env::var("SOOR_LICENSE_API")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_API_BASE.to_string())
}

fn verifying_key() -> VerifyingKey {
    if let Ok(hex) = std::env::var("SOOR_LICENSE_PUBKEY_HEX")
        && let Some(bytes) = decode_hex_32(&hex)
        && let Ok(vk) = VerifyingKey::from_bytes(&bytes)
    {
        return vk;
    }
    ed25519_dalek::SigningKey::from_bytes(DEV_TEST_SEED).verifying_key()
}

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

pub fn load_saved_license() -> LicenseState {
    let Some(path) = license_file_path() else {
        return LicenseState::Free;
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return LicenseState::Free;
    };
    match verify_license_key(&raw) {
        Ok(claims) if claims.is_expired(now_unix_secs()) => LicenseState::Expired(claims),
        Ok(claims) => LicenseState::Active(claims),
        Err(_) => LicenseState::Free,
    }
}

pub fn activate_key(raw: &str) -> Result<LicenseClaims, String> {
    let claims = verify_license_key(raw)?;
    if claims.is_expired(now_unix_secs()) {
        return Err("This license key has expired.".into());
    }
    let path =
        license_file_path().ok_or_else(|| "Cannot resolve SOOR private directory.".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create license directory: {e}"))?;
    }
    fs::write(&path, format!("{}\n", raw.trim()))
        .map_err(|e| format!("Could not save license key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(claims)
}

pub fn clear_saved_license() {
    if let Some(path) = license_file_path() {
        let _ = fs::remove_file(path);
    }
}

pub fn create_khqr_order(plan_id: &str) -> Result<KhqrOrder, String> {
    let url = format!("{}/khqr/create", api_base());
    let agent = crate::net::agent(&url, |c| c.timeout_global(Some(HTTP_TIMEOUT)));
    let body = serde_json::json!({
        "planId": plan_id,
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
        .read_to_string()
        .map_err(|e| format!("Invalid checkout response: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Checkout failed ({}): {text}", res.status()));
    }
    serde_json::from_str::<KhqrOrder>(&text).map_err(|e| format!("Malformed KHQR order: {e}"))
}

pub fn poll_khqr_order(order_id: &str) -> Result<KhqrPollResult, String> {
    let url = format!("{}/khqr/status?orderId={}", api_base(), order_id.trim());
    let agent = crate::net::agent(&url, |c| c.timeout_global(Some(HTTP_TIMEOUT)));
    let mut res = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Could not check payment status: {e}"))?;
    let text = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Invalid status response: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("Status check failed ({}): {text}", res.status()));
    }
    serde_json::from_str::<KhqrPollResult>(&text).map_err(|e| format!("Malformed status: {e}"))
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
    }
}
