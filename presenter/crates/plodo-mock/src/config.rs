use std::time::Duration;

/// Values served by `GET /v1/app/latest`.
#[derive(Clone, Debug)]
pub struct AppInfo {
    pub version: String,
    pub windows_path: String,
    pub macos_path: String,
    pub release_date: String,
}

impl Default for AppInfo {
    fn default() -> Self {
        Self {
            version: "1.4.2".into(),
            windows_path:
                "https://github.com/plodo-io/plodo/releases/latest/download/plodo-1.4.2-setup.exe"
                    .into(),
            macos_path:
                "https://github.com/plodo-io/plodo/releases/latest/download/plodo-1.4.2.dmg".into(),
            release_date: "2026-11-30T10:12:00+00:00".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    /// `None` binds a free port.
    pub port: Option<u16>,
    /// Lifetime of issued tokens in seconds, also the `expires` value of the responses. Default 3600 minutes, as the server.
    pub token_lifetime_secs: u64,
    /// HMAC secret; random per start when `None`.
    pub signing_secret: Option<Vec<u8>>,
    pub app_info: AppInfo,
    /// `Some(n)` serves `/session-stream` only on a second listener (`Some(0)` = free port) and
    /// answers 404 for it on the REST listener, as the real two-host deployment. `None`: one port.
    pub stream_port: Option<u16>,
    /// Random `vote` events per second per live session, from the session's own options.
    pub demo_votes: Option<f64>,
    /// Interval of keep-alive comments on new streams. `None` (default): none, as the real
    /// server in a container.
    pub keepalive: Option<Duration>,
    /// Text of the keep-alive comment (a comment line `: <text>`).
    pub keepalive_text: String,
}

/// INFERRED: the real keep-alive bytes are not known (03-api-contract.md 4.6 lists none); a
/// plain SSE comment line is the usual form.
pub const DEFAULT_KEEPALIVE_TEXT: &str = "keep-alive";

impl Default for Config {
    fn default() -> Self {
        Self {
            port: None,
            token_lifetime_secs: 3600 * 60,
            signing_secret: None,
            app_info: AppInfo::default(),
            stream_port: None,
            demo_votes: None,
            keepalive: None,
            keepalive_text: DEFAULT_KEEPALIVE_TEXT.into(),
        }
    }
}
