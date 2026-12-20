//! One error type for the crate, and the problem+json shape of the backend.

use serde::Deserialize;

/// RFC 7807 fields the presenter shows. Missing fields stay `None`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ProblemDetails {
    /// Short human-readable summary; fixed per error class on the server.
    pub title: Option<String>,
    /// HTTP status echoed in the body.
    pub status: Option<u16>,
    /// Longer explanation (contains the session id).
    pub detail: Option<String>,
}

impl ProblemDetails {
    /// Parses a response body. Returns `None` for an empty body, a non-JSON body, or JSON without a `title`.
    pub fn parse(body: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Self>(body)
            .ok()
            .filter(|p| p.title.as_deref().is_some_and(|t| !t.trim().is_empty()))
    }
}

/// Everything that can go wrong in a call to the backend.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// No response: connection refused, DNS, TLS, reset.
    #[error("transport failure: {0}")]
    Transport(String),
    /// The request timeout elapsed.
    #[error("request timed out")]
    Timeout,
    /// The server answered with a non-success status.
    #[error("server answered HTTP {status}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// Parsed body, when the body was problem+json or JSON with a title.
        problem: Option<ProblemDetails>,
    },
    /// A 2xx response whose body is not what the contract promises.
    #[error("response could not be read: {0}")]
    Unreadable(String),
}

impl ApiError {
    /// Text for the user: the problem title when the server sent one, else a fixed text per kind.
    pub fn user_message(&self) -> String {
        match self {
            Self::Status {
                problem: Some(ProblemDetails { title: Some(t), .. }),
                ..
            } => t.clone(),
            Self::Status { .. } => "The server could not complete the request.".to_string(),
            Self::Transport(_) => "Could not reach the server.".to_string(),
            Self::Timeout => "The server did not answer in time.".to_string(),
            Self::Unreadable(_) => "The server's answer could not be read.".to_string(),
        }
    }

    /// HTTP status, for the `Status` kind.
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    pub(crate) fn from_reqwest(e: reqwest::Error) -> Self {
        // Drop the URL: it is of no use to the user and keeps messages free of anything but the cause.
        let e = e.without_url();
        if e.is_timeout() {
            Self::Timeout
        } else {
            Self::Transport(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_parse_tolerates_junk() {
        assert!(ProblemDetails::parse(b"").is_none());
        assert!(ProblemDetails::parse(b"not json").is_none());
        assert!(ProblemDetails::parse(b"{\"status\":500}").is_none());
        let p = ProblemDetails::parse(br#"{"title":"T","status":404,"type":null,"x":1}"#).unwrap();
        assert_eq!(p.title.as_deref(), Some("T"));
        assert_eq!(p.status, Some(404));
    }

    #[test]
    fn user_message_prefers_title() {
        let e = ApiError::Status {
            status: 500,
            problem: ProblemDetails::parse(br#"{"title":"Boom"}"#),
        };
        assert_eq!(e.user_message(), "Boom");
        let e = ApiError::Status {
            status: 500,
            problem: None,
        };
        assert!(!e.user_message().is_empty());
    }
}
