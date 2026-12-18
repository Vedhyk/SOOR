//! Recovery uses the existing order capability. No customer identity or lookup by holder.
use super::*;

impl KhqrOrder {
    pub(crate) fn recovery_code(&self) -> String {
        format!("SOOR-R1.{}.{}", self.order_id, self.access_token)
    }
}

fn parse_code(code: &str) -> Option<(&str, &str)> {
    let (id, token) = code.trim().strip_prefix("SOOR-R1.")?.split_once('.')?;
    let suffix = id.strip_prefix("SOOR-")?;
    if suffix.len() != 20
        || token.len() != 64
        || !suffix
            .bytes()
            .chain(token.bytes())
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    Some((id, token))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recovery {
    order_id: String,
    plan_id: String,
    status: String,
    license_key: String,
}

fn verify_response(id: &str, raw: &str) -> Result<String, String> {
    let response: Recovery = serde_json::from_str(raw).map_err(|_| "Invalid recovery response")?;
    let claims = verify_license_key(&response.license_key)?;
    if response.status != "paid"
        || response.order_id != id
        || claims.order_id != id
        || response.plan_id != claims.plan
    {
        return Err("Recovery does not match purchase".into());
    }
    Ok(response.license_key)
}

// Verify here, then activate on the UI thread only if the request is still current.
pub(crate) fn recover_key(code: &str) -> Result<String, String> {
    let (id, token) = parse_code(code).ok_or("Invalid recovery code")?;
    let url = format!("{DEFAULT_API_BASE}/recover");
    let agent = crate::net::agent(&url, |c| {
        c.max_redirects(0).timeout_global(Some(HTTP_TIMEOUT))
    });
    let body = serde_json::json!({"orderId": id}).to_string();
    let mut response = agent
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(body.as_str())
        .map_err(|_| "Recovery unavailable")?;
    if !response.status().is_success() {
        return Err("Recovery unavailable".into());
    }
    let raw = response
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .map_err(|_| "Invalid recovery response")?;
    verify_response(id, &raw)
}

pub(crate) fn backup_key(id: &str) -> Result<String, String> {
    let path = license_file_path().ok_or("License unavailable")?;
    let key = fs::read_to_string(path).map_err(|_| "License unavailable")?;
    let claims = verify_license_key(&key)?;
    if claims.order_id != id || claims.is_expired(now_unix_secs()) {
        return Err("License unavailable".into());
    }
    Ok(key.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_credential_is_strict_and_separate_from_order_id() {
        let id = "SOOR-01234567890123456789";
        let token = "a".repeat(64);
        let code = format!("SOOR-R1.{id}.{token}");
        assert_eq!(parse_code(&code), Some((id, token.as_str())));
        for invalid in [
            id,
            &token,
            &format!("{code}.extra"),
            &code.replace("aa", "\r\n"),
            &code.replace("R1", "R2"),
        ] {
            assert_eq!(parse_code(invalid), None);
        }
    }

    #[test]
    fn worker_contract_verifies_in_rust_and_rejects_mismatches() {
        let vector: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/soor-license-contract.json"
        ))
        .unwrap();
        let mut response = vector["response"].clone();
        let id = vector["claims"]["order_id"].as_str().unwrap();
        let key = verify_response(id, &response.to_string()).unwrap();
        assert_eq!(
            serde_json::to_value(verify_license_key(&key).unwrap()).unwrap(),
            vector["claims"]
        );
        assert!(verify_response("other", &response.to_string()).is_err());
        response["planId"] = "lifetime_kh".into();
        assert!(verify_response(id, &response.to_string()).is_err());
        response["planId"] = vector["claims"]["plan"].clone();
        response["status"] = "pending".into();
        assert!(verify_response(id, &response.to_string()).is_err());
    }
}
