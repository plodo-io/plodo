//! Unverified JWT payload decode (plan M2, M3). The signature is never checked: the token is
//! only read for its lifetime and claims, the server remains the authority.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;

/// Long Microsoft role claim URI.
pub const ROLE_CLAIM_URI: &str = "http://schemas.microsoft.com/ws/2008/06/identity/claims/role";

/// Claims the presenter cares about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Claims {
    /// Expiry, seconds since the Unix epoch.
    pub exp: Option<i64>,
    /// `session_id` claim.
    pub session_id: Option<String>,
    /// `role` claim (or the long URI); the first entry if it is an array.
    pub role: Option<String>,
}

/// Decode failures.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum JwtError {
    /// Not three dot-separated parts.
    #[error("token is not a JWT (expected three parts)")]
    Malformed,
    /// Payload is not valid base64url.
    #[error("payload is not valid base64url")]
    Base64,
    /// Payload is not a JSON object.
    #[error("payload is not a JSON object")]
    Json,
}

/// Decodes the payload without verifying anything.
pub fn decode(token: &str) -> Result<Claims, JwtError> {
    let mut parts = token.trim().split('.');
    let (Some(_), Some(payload), Some(_), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(JwtError::Malformed);
    };
    let bytes = URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .map_err(|_| JwtError::Base64)?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| JwtError::Json)?;
    let obj = v.as_object().ok_or(JwtError::Json)?;

    let exp = obj
        .get("exp")
        .and_then(|e| e.as_i64().or_else(|| e.as_f64().map(|f| f as i64)));
    let text = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => a.first().and_then(|x| x.as_str()).map(str::to_owned),
        _ => None,
    };
    let session_id = obj.get("session_id").and_then(text);
    let role = obj
        .get("role")
        .or_else(|| obj.get(ROLE_CLAIM_URI))
        .and_then(text);
    Ok(Claims {
        exp,
        session_id,
        role,
    })
}

impl Claims {
    /// True when `exp` is at or before `now` (Unix seconds). A token without `exp` never expires.
    pub fn is_expired(&self, now: i64) -> bool {
        self.exp.is_some_and(|e| e <= now)
    }
}

/// Convenience: decode and test expiry. A malformed token counts as expired.
pub fn is_expired(token: &str, now: i64) -> bool {
    decode(token).map_or(true, |c| c.is_expired(now))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(payload: &str) -> String {
        format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(payload))
    }

    #[test]
    fn m2_exp_from_jwt() {
        // Lifetime comes from exp, not accessToken.expires (plan M2, M3).
        let t = token(&format!(
            r#"{{"exp":1700000000,"session_id":"abc","{ROLE_CLAIM_URI}":"Host"}}"#
        ));
        let c = decode(&t).unwrap();
        assert_eq!(c.exp, Some(1_700_000_000));
        assert_eq!(c.session_id.as_deref(), Some("abc"));
        assert_eq!(c.role.as_deref(), Some("Host"));
        assert!(!c.is_expired(1_699_999_999));
        assert!(c.is_expired(1_700_000_000));
        assert!(is_expired(&t, 1_800_000_000));
        let c = decode(&token(r#"{"role":["Presenter","x"]}"#)).unwrap();
        assert_eq!(c.role.as_deref(), Some("Presenter"));
        assert!(!c.is_expired(i64::MAX));
    }

    #[test]
    fn malformed_jwt_is_an_error() {
        assert_eq!(decode(""), Err(JwtError::Malformed));
        assert_eq!(decode("a.b"), Err(JwtError::Malformed));
        assert_eq!(decode("a.b.c.d"), Err(JwtError::Malformed));
        assert_eq!(decode("a.!!!.c"), Err(JwtError::Base64));
        assert_eq!(decode(&token("[1]")), Err(JwtError::Json));
        assert_eq!(decode(&token("nope")), Err(JwtError::Json));
        assert!(is_expired("garbage", 0));
    }
}
