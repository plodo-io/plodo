//! Unverified JWT payload decode. The signature is never checked: the token is
//! only read for its lifetime and claims, the server remains the authority.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;

/// Claims the presenter cares about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Claims {
    /// Expiry, seconds since the Unix epoch.
    pub exp: Option<i64>,
    /// `session_id` claim.
    pub session_id: Option<String>,
    /// `role` claim; the first entry if it is an array.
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
    let role = obj.get("role").and_then(text);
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
    fn the_lifetime_comes_from_exp_and_the_claims_are_read() {
        let t = token(r#"{"exp":1700000000,"session_id":"abc","role":"Host"}"#);
        let c = decode(&t).unwrap();
        assert_eq!(c.exp, Some(1_700_000_000));
        assert_eq!(c.session_id.as_deref(), Some("abc"));
        assert_eq!(c.role.as_deref(), Some("Host"));
        assert!(!c.is_expired(1_699_999_999));
        assert!(c.is_expired(1_700_000_000), "at exp it is over");
        assert!(is_expired(&t, 1_800_000_000));
        let c = decode(&token(r#"{"role":["Presenter","x"]}"#)).unwrap();
        assert_eq!(c.role.as_deref(), Some("Presenter"));
    }

    #[test]
    fn an_exp_that_is_not_a_number_is_not_taken_for_a_lifetime() {
        // Only a number is a lifetime: a string, a bool or a null is ignored (the token then has no known expiry).
        for exp in [r#""1700000000""#, "true", "null", "[1700000000]"] {
            let c = decode(&token(&format!(r#"{{"exp":{exp}}}"#))).unwrap();
            assert_eq!(c.exp, None, "exp {exp}");
        }
        // A float is truncated, which is what a JSON number written as 1.7e9 means.
        assert_eq!(
            decode(&token(r#"{"exp":1.7e9}"#)).unwrap().exp,
            Some(1_700_000_000)
        );
    }

    #[test]
    fn padded_base64_is_accepted() {
        let padded = format!("e30.{}==.sig", URL_SAFE_NO_PAD.encode(r#"{"exp":5}"#));
        assert_eq!(decode(&padded).unwrap().exp, Some(5));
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
