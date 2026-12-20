use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Host,
    Audience,
}

#[derive(Clone, Debug)]
pub struct Claims {
    pub session_id: String,
    pub audience_id: String,
    pub role: Role,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn mac(secret: &[u8], data: &str) -> HmacSha256 {
    let mut m = HmacSha256::new_from_slice(secret).expect("hmac accepts any key length");
    m.update(data.as_bytes());
    m
}

pub fn issue(
    secret: &[u8],
    lifetime_secs: u64,
    session_id: &str,
    audience_id: &str,
    role: Role,
) -> String {
    let now = now_secs();
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
    let claims = json!({
        "session_id": session_id,
        "audience_id": audience_id,
        "role": match role { Role::Host => "Host", Role::Audience => "Audience" },
        "iat": now,
        "nbf": now,
        "exp": now + lifetime_secs,
    });
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signing_input = format!("{header}.{payload}");
    let sig = URL_SAFE_NO_PAD.encode(mac(secret, &signing_input).finalize().into_bytes());
    format!("{signing_input}.{sig}")
}

/// Signature, `exp` and `nbf` are checked; issuer and audience are not (as on the real server).
pub fn verify(secret: &[u8], token: &str) -> Option<Claims> {
    let mut parts = token.split('.');
    let (h, p, s) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let sig = URL_SAFE_NO_PAD.decode(s).ok()?;
    mac(secret, &format!("{h}.{p}")).verify_slice(&sig).ok()?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p).ok()?).ok()?;
    let now = now_secs();
    if claims.get("exp")?.as_u64()? <= now || claims.get("nbf")?.as_u64()? > now {
        return None;
    }
    let role = match claims.get("role")?.as_str()? {
        "Host" => Role::Host,
        "Audience" => Role::Audience,
        _ => return None,
    };
    Some(Claims {
        session_id: claims.get("session_id")?.as_str()?.to_string(),
        audience_id: claims.get("audience_id")?.as_str()?.to_string(),
        role,
    })
}
