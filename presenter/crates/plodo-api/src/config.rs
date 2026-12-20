//! Endpoint configuration: defaults per build profile, overridable by `PLODO_API` and `PLODO_STREAM`.

/// Environment variable that overrides [`Endpoints::api`].
pub const ENV_API: &str = "PLODO_API";
/// Environment variable that overrides [`Endpoints::stream`].
pub const ENV_STREAM: &str = "PLODO_STREAM";

const QA_API: &str = "https://api-qa.plodo.io";
const QA_STREAM: &str = "https://qa-plodo.azurewebsites.net/session-stream";
const PROD_API: &str = "https://api.plodo.io";
const PROD_STREAM: &str = "https://prod-plodo-eus2.azurewebsites.net/session-stream";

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
        }
        if let Some(v) = lookup(ENV_STREAM) {
            e.stream = normalise(ENV_STREAM, &v)?;
        }
        Ok(e)
    }

    /// Resolution against the real process environment and the current build profile.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::resolve(cfg!(debug_assertions), |k| std::env::var(k).ok())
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
    fn f16_endpoints_default_and_env_override() {
        // defaults per build profile
        let qa = Endpoints::resolve(true, env(&[])).unwrap();
        assert_eq!(qa.api, "https://api-qa.plodo.io");
        assert_eq!(
            qa.stream,
            "https://qa-plodo.azurewebsites.net/session-stream"
        );
        let prod = Endpoints::resolve(false, env(&[])).unwrap();
        assert_eq!(prod.api, "https://api.plodo.io");
        assert_eq!(
            prod.stream,
            "https://prod-plodo-eus2.azurewebsites.net/session-stream"
        );
        // each variable alone
        let a = Endpoints::resolve(false, env(&[("PLODO_API", "http://127.0.0.1:1")])).unwrap();
        assert_eq!(a.api, "http://127.0.0.1:1");
        assert_eq!(a.stream, prod.stream);
        let s = Endpoints::resolve(false, env(&[("PLODO_STREAM", "http://h:2/x")])).unwrap();
        assert_eq!(s.api, prod.api);
        assert_eq!(s.stream, "http://h:2/x");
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
