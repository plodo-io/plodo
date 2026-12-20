//! The newest released app version: `GET {api}/v1/app/latest` (the fallback updater, plan 11.5).

use std::time::Duration;

use serde::Deserialize;

use crate::config::Endpoints;
use crate::error::{ApiError, ProblemDetails};

#[derive(Deserialize)]
struct Platform {
    path: String,
}

#[derive(Deserialize)]
struct Body {
    version: String,
    windows: Option<Platform>,
    #[serde(rename = "macOS")]
    macos: Option<Platform>,
}

/// What the API says about the newest release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Latest {
    /// Version of the newest release, as the API writes it (`1.4.2`).
    pub version: String,
    /// Download URL of the Windows installer.
    pub windows_path: Option<String>,
    /// Download URL of the macOS disk image.
    pub macos_path: Option<String>,
}

impl Latest {
    /// The download URL for an OS name as `std::env::consts::OS` spells it (`windows`, `macos`);
    /// `None` for any other.
    #[must_use]
    pub fn download_for(&self, os: &str) -> Option<&str> {
        match os {
            "windows" => self.windows_path.as_deref(),
            "macos" => self.macos_path.as_deref(),
            _ => None,
        }
    }
}

/// `GET {api}/v1/app/latest`. Any 2xx with a readable body is success.
pub async fn fetch_latest(
    endpoints: &Endpoints,
    app_version: &str,
    timeout: Duration,
) -> Result<Latest, ApiError> {
    // TLS certificate verification stays at its default (on) in every build.
    let http = reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(ApiError::from_reqwest)?;
    let resp = http
        .get(format!(
            "{}/v1/app/latest",
            endpoints.api.trim_end_matches('/')
        ))
        .header("X-App-Version", app_version)
        .send()
        .await
        .map_err(ApiError::from_reqwest)?;
    let status = resp.status();
    let body = resp.bytes().await.map_err(ApiError::from_reqwest)?;
    if !status.is_success() {
        return Err(ApiError::Status {
            status: status.as_u16(),
            problem: ProblemDetails::parse(&body),
        });
    }
    parse(&body)
}

fn parse(body: &[u8]) -> Result<Latest, ApiError> {
    let b: Body = serde_json::from_slice(body).map_err(|e| ApiError::Unreadable(e.to_string()))?;
    if b.version.trim().is_empty() {
        return Err(ApiError::Unreadable("empty version".into()));
    }
    Ok(Latest {
        version: b.version,
        windows_path: b.windows.map(|p| p.path),
        macos_path: b.macos.map(|p| p.path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use plodo_mock::{AppInfo, Config, start};

    const TIMEOUT: Duration = Duration::from_secs(5);

    fn endpoints(api: String) -> Endpoints {
        Endpoints {
            api,
            stream: "http://unused.invalid/session-stream".into(),
        }
    }

    #[tokio::test]
    async fn latest_reads_the_stub_answer() {
        let m = start(Config::default()).await.unwrap();
        let got = fetch_latest(&endpoints(m.api_url()), "2.0.0-test", TIMEOUT)
            .await
            .unwrap();
        assert_eq!(got.version, "1.4.2");
        assert!(got.download_for("windows").unwrap().ends_with("-setup.exe"));
        assert!(got.download_for("macos").unwrap().ends_with(".dmg"));
        assert_eq!(got.download_for("linux"), None);
    }

    #[tokio::test]
    async fn latest_follows_the_configured_version() {
        let config = Config {
            app_info: AppInfo {
                version: "3.1.0".into(),
                ..AppInfo::default()
            },
            ..Config::default()
        };
        let m = start(config).await.unwrap();
        let got = fetch_latest(&endpoints(m.api_url()), "2.0.0-test", TIMEOUT)
            .await
            .unwrap();
        assert_eq!(got.version, "3.1.0");
    }

    #[test]
    fn latest_refuses_a_body_without_a_version() {
        assert!(matches!(
            parse(br#"{"windows":{"path":"https://x"}}"#),
            Err(ApiError::Unreadable(_))
        ));
        assert!(matches!(parse(b"nope"), Err(ApiError::Unreadable(_))));
        assert!(matches!(
            parse(br#"{"version":" "}"#),
            Err(ApiError::Unreadable(_))
        ));
    }

    #[tokio::test]
    async fn latest_reports_a_refused_connection() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let api = format!("http://{}", l.local_addr().unwrap());
        drop(l);
        let err = fetch_latest(&endpoints(api), "2.0.0-test", TIMEOUT)
            .await
            .unwrap_err();
        assert!(matches!(err, ApiError::Transport(_) | ApiError::Timeout));
    }
}
