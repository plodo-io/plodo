//! REST client: create and end a session, and send usage events.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::Endpoints;
use crate::error::{ApiError, ProblemDetails};
use crate::telemetry::{Body, Usage};

/// Default request timeout.
// 15 s: project decision 2026-12-20.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);

/// Waits before creating or ending is tried again after a failure that may pass. Longer than the 10 seconds Cloudflare blocks
/// an address for, so a presenter who shares one with many others gets through without doing anything.
pub const RETRY_WAITS: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(10)];

/// "Busy", or a fault between us and the server that tends to be gone a moment later.
fn is_passing(status: u16) -> bool {
    matches!(status, 429 | 502 | 503 | 504)
}

/// A bearer token. Its `Debug` output is redacted so that it cannot leak into logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// Wraps a token string.
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
    /// The raw token, for headers and the credential store only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(<redacted>)")
    }
}

/// Result of a successful create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedSession {
    /// Session id, as the audience types it.
    pub session_id: String,
    /// Host bearer token.
    pub token: Token,
}

/// Result of an end that did not fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndOutcome {
    /// 2xx: the server closed the session.
    Ended,
    /// 401, 403 or 404: the session is no longer ours or no longer exists. Reset locally, no notice (B11).
    Gone {
        /// The status that said so.
        status: u16,
        /// Problem body, when there was one (an empty body is normal for 401/403/404).
        problem: Option<ProblemDetails>,
    },
}

#[derive(Serialize)]
struct CreateBody<'a> {
    #[serde(rename = "votingOptions")]
    voting_options: &'a [String],
}

#[derive(Deserialize)]
struct CreateResponse {
    #[serde(rename = "sessionId")]
    session_id: String,
    #[serde(rename = "accessToken")]
    access_token: AccessToken,
}

#[derive(Deserialize)]
struct AccessToken {
    token: String,
}

/// Client for the session endpoints.
#[derive(Debug, Clone)]
pub struct RestClient {
    http: reqwest::Client,
    base: String,
    app_version: String,
    usage: Usage,
    retry_waits: Vec<Duration>,
}

impl RestClient {
    /// Builds a client. `endpoints.api` is the origin; `/v1` is appended here.
    pub fn new(
        endpoints: &Endpoints,
        app_version: impl Into<String>,
        timeout: Duration,
    ) -> Result<Self, ApiError> {
        // TLS certificate verification stays at its default (on) in every build.
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(ApiError::from_reqwest)?;
        Ok(Self {
            http,
            base: format!("{}/v1", endpoints.api.trim_end_matches('/')),
            app_version: app_version.into(),
            usage: Usage::default(),
            retry_waits: RETRY_WAITS.to_vec(),
        })
    }

    /// Other waits between tries than [`RETRY_WAITS`] (none: one try only).
    #[must_use]
    pub fn with_retry_waits(mut self, waits: Vec<Duration>) -> Self {
        self.retry_waits = waits;
        self
    }

    /// Sends, and sends again while the server is busy or could not be connected to. A request that timed out is not repeated:
    /// it may have been acted on, and the presenter has waited long enough.
    async fn send_patiently(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, ApiError> {
        for wait in &self.retry_waits {
            let Some(attempt) = request.try_clone() else {
                break;
            };
            match attempt.send().await {
                Ok(resp) if is_passing(resp.status().as_u16()) => {}
                Err(e) if e.is_connect() => {}
                done => return done.map_err(ApiError::from_reqwest),
            }
            tokio::time::sleep(*wait).await;
        }
        request.send().await.map_err(ApiError::from_reqwest)
    }

    /// Whether usage data is shared, and under which ID: the same for every clone, and it can change while they run.
    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    pub(crate) fn app_version(&self) -> &str {
        &self.app_version
    }

    /// `GET {api}/health`: true when the server answers.
    pub async fn health(&self) -> bool {
        let origin = self.base.trim_end_matches("/v1");
        self.http
            .get(format!("{origin}/health"))
            .send()
            .await
            .is_ok_and(|resp| resp.status().is_success())
    }

    /// `POST {api}/v1/app/events`. Any 2xx is success; the body of the answer is not read.
    pub(crate) async fn send_events(&self, body: &Body<'_>) -> Result<(), ApiError> {
        let resp = self
            .http
            .post(format!("{}/app/events", self.base))
            .header("X-App-Version", &self.app_version)
            .json(body)
            .send()
            .await
            .map_err(ApiError::from_reqwest)?;
        if resp.status().is_success() {
            Ok(())
        } else {
            Err(ApiError::Status {
                status: resp.status().as_u16(),
                problem: None,
            })
        }
    }

    /// `POST {api}/v1/sessions`. Any 2xx is success (M11); `expires` is ignored (M2).
    pub async fn create_session(&self, option_ids: &[String]) -> Result<CreatedSession, ApiError> {
        let mut request = self
            .http
            .post(format!("{}/sessions", self.base))
            .header("X-App-Version", &self.app_version);
        // Only while the presenter shares usage data: it links the session's statistics to the installation. A no while this is
        // under way does not stop it, that would fail the session: it was asked for under the yes, and the server puts the ID on
        // the event of the creation only and does not keep it. "Token" is in the name because Cloudflare's logs leave out the
        // value of such a header.
        if let Some(install) = self.usage.install() {
            request = request.header("X-Install-Token", install.expose());
        }
        let request = request.json(&CreateBody {
            voting_options: option_ids,
        });
        let resp = self.send_patiently(request).await?;
        let status = resp.status();
        let body = resp.bytes().await.map_err(ApiError::from_reqwest)?;
        if !status.is_success() {
            return Err(ApiError::Status {
                status: status.as_u16(),
                problem: ProblemDetails::parse(&body),
            });
        }
        let parsed: CreateResponse =
            serde_json::from_slice(&body).map_err(|e| ApiError::Unreadable(e.to_string()))?;
        Ok(CreatedSession {
            session_id: parsed.session_id,
            token: Token::new(parsed.access_token.token),
        })
    }

    /// `DELETE {api}/v1/sessions/{id}` with the host token.
    pub async fn end_session(
        &self,
        session_id: &str,
        token: &Token,
    ) -> Result<EndOutcome, ApiError> {
        let request = self
            .http
            .delete(format!(
                "{}/sessions/{}",
                self.base,
                encode_segment(session_id)
            ))
            .header("X-App-Version", &self.app_version)
            .bearer_auth(token.expose());
        let resp = self.send_patiently(request).await?;
        let status = resp.status();
        if status.is_success() {
            return Ok(EndOutcome::Ended);
        }
        let body = resp.bytes().await.map_err(ApiError::from_reqwest)?;
        let problem = ProblemDetails::parse(&body);
        match status.as_u16() {
            s @ (401 | 403 | 404) => Ok(EndOutcome::Gone { status: s, problem }),
            s => Err(ApiError::Status { status: s, problem }),
        }
    }
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_encoding() {
        assert_eq!(encode_segment("ABC-DEF"), "ABC-DEF");
        assert_eq!(encode_segment("a/b ?#é"), "a%2Fb%20%3F%23%C3%A9");
    }
}
