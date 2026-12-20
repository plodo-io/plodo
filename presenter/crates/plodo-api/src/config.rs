//! Endpoint configuration: defaults per build profile, overridable by `PLODO_API` and `PLODO_STREAM`.

/// Environment variable that overrides [`Endpoints::api`].
pub const ENV_API: &str = "PLODO_API";
/// Environment variable that overrides [`Endpoints::stream`].
pub const ENV_STREAM: &str = "PLODO_STREAM";

const QA_API: &str = "https://api-qa.plodo.io";
const QA_STREAM: &str = "https://api-qa.plodo.io/session-stream";
const QA_SITE: &str = "https://www-qa.plodo.io";
const PROD_SITE: &str = "https://www.plodo.io";
const PROD_API: &str = "https://api.plodo.io";
const PROD_STREAM: &str = "https://api.plodo.io/session-stream";

/// The two hosts of the backend. REST and stream live on different hosts and are set independently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    /// Origin of the REST API, without the version segment and without a trailing slash.
    pub api: String,
    /// Full URL of the event stream, without a trailing slash.
    pub stream: String,
}

/// A configuration value that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{var} must be an http or https URL, got {value:?}")]
pub struct ConfigError {
    /// Name of the offending variable.
    pub var: &'static str,
    /// The value as given.
    pub value: String,
}

impl Endpoints {
    /// Defaults of a build profile: QA for a debug build, production for a release build.
    pub fn defaults(debug_build: bool) -> Self {
        let (api, stream) = if debug_build {
            (QA_API, QA_STREAM)
        } else {
            (PROD_API, PROD_STREAM)
        };
        Self {
            api: api.to_string(),
            stream: stream.to_string(),
        }
    }

    /// Pure resolution: the profile default, then each override from `lookup` (variable name to value).
    pub fn resolve(
        debug_build: bool,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let mut e = Self::defaults(debug_build);
        if let Some(v) = lookup(ENV_API) {
            e.api = normalise(ENV_API, &v)?;
            require_tls(debug_build, ENV_API, &e.api)?;
        }
        if let Some(v) = lookup(ENV_STREAM) {
            e.stream = normalise(ENV_STREAM, &v)?;
            require_tls(debug_build, ENV_STREAM, &e.stream)?;
        }
        Ok(e)
    }

    /// Origin of the website that belongs to this backend: the page a session's join link opens.
    /// The two hosted backends have their own sites; any other origin (a local server) serves the site itself.
    pub fn site(&self) -> String {
        match self.api.as_str() {
            QA_API => QA_SITE.to_string(),
            PROD_API => PROD_SITE.to_string(),
            other => other.to_string(),
        }
    }

    /// Resolution against the real process environment and the current build profile.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve(cfg!(debug_assertions), |k| std::env::var(k).ok())
    }
}

/// A release build sends the bearer token only over TLS; plain http is accepted for a server on this machine (a local stub) and, in a
/// debug build, anywhere. An environment variable must not be able to move a release build's token onto an open network.
fn require_tls(debug_build: bool, var: &'static str, url: &str) -> Result<(), ConfigError> {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("http://") else {
        return Ok(());
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let name = host
        .strip_prefix('[')
        .and_then(|h| h.split_once(']').map(|(inner, _)| inner))
        .unwrap_or_else(|| host.split(':').next().unwrap_or(host));
    if debug_build || matches!(name, "localhost" | "127.0.0.1" | "::1") {
        Ok(())
    } else {
        Err(ConfigError {
            var,
            value: url.to_string(),
        })
    }
}

fn normalise(var: &'static str, value: &str) -> Result<String, ConfigError> {
    let bad = || ConfigError {
        var,
        value: value.to_string(),
    };
    let v = value.trim();
    let lower = v.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .ok_or_else(bad)?;
    let host_part = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host_part.is_empty() || v.chars().any(char::is_whitespace) {
        return Err(bad());
    }
    Ok(v.trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn release_builds_take_plain_http_only_for_this_machine() {
        let ok = |url: &str| Endpoints::resolve(false, env(&[(ENV_API, url)])).is_ok();
        assert!(ok("https://api.example.org"));
        assert!(ok("http://127.0.0.1:5173"));
        assert!(ok("http://localhost:8080/"));
        assert!(ok("http://[::1]:8080"));
        assert!(!ok("http://api.example.org"));
        assert!(!ok("http://127.0.0.1.evil.example"));
        assert!(!ok("http://localhost@evil.example"));
        assert!(Endpoints::resolve(true, env(&[(ENV_API, "http://192.168.1.5:80")])).is_ok());
        assert!(
            Endpoints::resolve(false, env(&[(ENV_STREAM, "http://api.example.org/s")])).is_err()
        );
    }

    #[test]
    fn site_follows_the_backend() {
        assert_eq!(Endpoints::defaults(true).site(), "https://www-qa.plodo.io");
        assert_eq!(Endpoints::defaults(false).site(), "https://www.plodo.io");
        let local = Endpoints::resolve(true, env(&[(ENV_API, "http://127.0.0.1:5173/")])).unwrap();
        assert_eq!(local.site(), "http://127.0.0.1:5173");
    }

    #[test]
    fn f16_endpoints_default_and_env_override() {
        // defaults per build profile
        let qa = Endpoints::resolve(true, env(&[])).unwrap();
        assert_eq!(qa.api, "https://api-qa.plodo.io");
        assert_eq!(qa.stream, "https://api-qa.plodo.io/session-stream");
        let prod = Endpoints::resolve(false, env(&[])).unwrap();
        assert_eq!(prod.api, "https://api.plodo.io");
        assert_eq!(prod.stream, "https://api.plodo.io/session-stream");
        // each variable alone
        let a = Endpoints::resolve(false, env(&[("PLODO_API", "http://127.0.0.1:1")])).unwrap();
        assert_eq!(a.api, "http://127.0.0.1:1");
        assert_eq!(a.stream, prod.stream);
        let s = Endpoints::resolve(false, env(&[("PLODO_STREAM", "https://h:2/x")])).unwrap();
        assert_eq!(s.api, prod.api);
        assert_eq!(s.stream, "https://h:2/x");
        // both, with trailing slashes tolerated
        let b = Endpoints::resolve(
            true,
            env(&[
                ("PLODO_API", "http://h:1/"),
                ("PLODO_STREAM", "https://h:2/s/"),
            ]),
        )
        .unwrap();
        assert_eq!(b.api, "http://h:1");
        assert_eq!(b.stream, "https://h:2/s");
        // bad values name the variable
        for bad in [
            "",
            "ftp://x",
            "localhost:80",
            "http://",
            "https:///p",
            "http://a b",
        ] {
            let e = Endpoints::resolve(false, env(&[("PLODO_STREAM", bad)])).unwrap_err();
            assert_eq!(e.var, "PLODO_STREAM", "{bad}");
            assert!(e.to_string().contains("PLODO_STREAM"));
            let e = Endpoints::resolve(false, env(&[("PLODO_API", bad)])).unwrap_err();
            assert_eq!(e.var, "PLODO_API", "{bad}");
        }
    }
}
