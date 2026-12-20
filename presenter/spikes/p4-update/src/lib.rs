//! P4 spike, library half: the product facts, the feed settings and the plain-data pieces of the
//! update flow. No Rune type appears in a public item, so all of it is unit-tested on Linux.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Display name (Start menu, Apps & features, window title).
pub const DISPLAY_NAME: &str = "plodo";
/// Application id (AppUserModelID, Uninstall key name, single-instance id).
pub const APP_ID: &str = "io.plodo.presenter";
/// Executable name in the install folder (Windows).
pub const EXE_NAME: &str = "plodo.exe";
/// Install folder under `%LOCALAPPDATA%\Programs`. Deliberately NOT "plodo": that is the Electron app's folder.
pub const INSTALL_FOLDER: &str = "plodo-presenter";
/// Publisher shown in Apps & features.
pub const PUBLISHER: &str = "Thinkability ApS";
/// URL scheme: EMPTY, so the installer registers no `plodo://` key (plan section 3: dropped).
pub const URL_SCHEME: &str = "";
/// Feed identity (`app` and `artifact` of the signed manifest).
pub const FEED_APP: &str = "plodo";
/// See [`FEED_APP`].
pub const FEED_ARTIFACT: &str = "plodo";
/// The running version: this crate's.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Name of the operator's report file.
pub const REPORT_FILE: &str = "p4-report.txt";
/// Placeholder used when `P4_REPO_OWNER` is not set at build time. Never a real account.
pub const PLACEHOLDER_OWNER: &str = "p4-scratch-owner";
/// Placeholder used when `P4_REPO_NAME` is not set at build time. Never the real plodo repository.
pub const PLACEHOLDER_REPO: &str = "p4-scratch-repo";

/// Release channel of a build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Stable releases.
    Stable,
    /// Beta releases.
    Beta,
}

impl Channel {
    /// `"beta"` gives Beta; anything else, including nothing, gives Stable.
    #[must_use]
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("beta") => Self::Beta,
            _ => Self::Stable,
        }
    }
    /// Name used in the manifest and in Rune's channel fields.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }
}

/// The product facts as plain data (R5-3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Display name.
    pub name: &'static str,
    /// Application id.
    pub app_id: &'static str,
    /// Exe name.
    pub exe: &'static str,
    /// Install folder name.
    pub folder: &'static str,
    /// Publisher.
    pub publisher: &'static str,
    /// URL scheme (empty).
    pub scheme: &'static str,
    /// Running version.
    pub version: &'static str,
    /// Channel of this build (`P4_CHANNEL` at build time).
    pub channel: Channel,
}

/// The facts of this build.
#[must_use]
pub fn facts() -> Facts {
    Facts {
        name: DISPLAY_NAME,
        app_id: APP_ID,
        exe: EXE_NAME,
        folder: INSTALL_FOLDER,
        publisher: PUBLISHER,
        scheme: URL_SCHEME,
        version: VERSION,
        channel: Channel::parse(option_env!("P4_CHANNEL")),
    }
}

/// Where and how the app looks for updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedSettings {
    /// Scratch repository owner.
    pub owner: String,
    /// Scratch repository name.
    pub repo: String,
    /// `latest.json` of the newest normal release.
    pub manifest_url: String,
    /// Expected `app` in the manifest.
    pub app: &'static str,
    /// Expected `artifact` in the manifest.
    pub artifact: &'static str,
    /// Expected channel in the manifest.
    pub channel: Channel,
    /// Ed25519 public key; `None` when `P4_UPDATE_PUBKEY` was missing or not 64 hex digits.
    pub public_key: Option<[u8; 32]>,
}

/// URL of the manifest on the newest normal (not draft, not pre-release) release.
#[must_use]
pub fn manifest_url(owner: &str, repo: &str) -> String {
    format!("https://github.com/{owner}/{repo}/releases/latest/download/latest.json")
}

/// Parses 64 hex digits into a 32-byte key.
#[must_use]
pub fn parse_pubkey_hex(raw: &str) -> Option<[u8; 32]> {
    let raw = raw.trim();
    if raw.len() != 64 || !raw.is_ascii() {
        return None;
    }
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(key)
}

/// Feed settings from explicit values (empty or missing falls back to the placeholders).
#[must_use]
pub fn build_feed_settings(
    owner: Option<&str>,
    repo: Option<&str>,
    pubkey_hex: Option<&str>,
    channel: Channel,
) -> FeedSettings {
    let pick = |v: Option<&str>, fallback: &str| {
        v.map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_owned()
    };
    let owner = pick(owner, PLACEHOLDER_OWNER);
    let repo = pick(repo, PLACEHOLDER_REPO);
    FeedSettings {
        manifest_url: manifest_url(&owner, &repo),
        owner,
        repo,
        app: FEED_APP,
        artifact: FEED_ARTIFACT,
        channel,
        public_key: pubkey_hex.and_then(parse_pubkey_hex),
    }
}

/// Feed settings of this build: `P4_REPO_OWNER`, `P4_REPO_NAME`, `P4_UPDATE_PUBKEY`, `P4_CHANNEL` at build time.
#[must_use]
pub fn feed_settings() -> FeedSettings {
    build_feed_settings(
        option_env!("P4_REPO_OWNER"),
        option_env!("P4_REPO_NAME"),
        option_env!("P4_UPDATE_PUBKEY"),
        facts().channel,
    )
}

/// Folder for the spike's own data (report file, update store, hand-over marker), from the
/// environment as `env` gives it: `LOCALAPPDATA` on Windows, `HOME`-based elsewhere.
#[must_use]
pub fn data_dir_with(windows: bool, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let leaf = format!("{INSTALL_FOLDER}-p4");
    if windows {
        env("LOCALAPPDATA").map(|d| PathBuf::from(d).join(leaf))
    } else {
        env("HOME").map(|d| PathBuf::from(d).join(".local/share").join(leaf))
    }
}

/// [`data_dir_with`] for the running machine.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    data_dir_with(cfg!(windows), |k| std::env::var_os(k))
}

/// Last update state, as one text line each.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum UpdateState {
    /// Nothing done yet.
    #[default]
    Idle,
    /// Asking the feed (the signature is checked here).
    Checking,
    /// Running the newest version.
    UpToDate,
    /// A newer version is offered.
    Available(String),
    /// Downloading a step of the payload.
    Downloading {
        /// Step name (`downloading`, `verifying`, `unpacking`).
        step: &'static str,
        /// Bytes done.
        done: u64,
        /// Bytes in all (0: unknown).
        total: u64,
    },
    /// Staged and verified; handing over to the new version.
    Applying(String),
    /// Updating is not possible; the reason.
    Failed(String),
}

impl UpdateState {
    /// The text line shown in the window and appended to the report.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Idle => "No update check yet".to_owned(),
            Self::Checking => "Checking for updates (manifest signature required)".to_owned(),
            Self::UpToDate => format!("Up to date (v{VERSION})"),
            Self::Available(v) => format!("Update v{v} found, signature verified"),
            Self::Downloading { step, done, total } if *total > 0 => {
                format!(
                    "{step}: {done} of {total} bytes ({}%)",
                    done.saturating_mul(100) / total
                )
            }
            Self::Downloading { step, done, .. } => format!("{step}: {done} bytes"),
            Self::Applying(v) => format!("Update v{v} verified; restarting into it"),
            Self::Failed(why) => format!("Update refused or failed: {why}"),
        }
    }
}

/// One report line: `<unix seconds> v<version> <text>`.
#[must_use]
pub fn report_line(unix_seconds: u64, text: &str) -> String {
    let mut s = String::new();
    let _ = write!(s, "{unix_seconds} v{VERSION} {text}");
    s
}

/// Appends `line` and a newline to `<dir>/p4-report.txt` (the folder is created).
///
/// # Errors
/// The folder or the file could not be written.
pub fn append_report(dir: &Path, line: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(REPORT_FILE))?;
    writeln!(f, "{line}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_is_not_the_electron_one() {
        assert_ne!(facts().folder, "plodo");
        assert_eq!(facts().folder, "plodo-presenter");
    }

    #[test]
    fn scheme_is_empty_so_no_plodo_key_is_registered() {
        assert!(facts().scheme.is_empty());
    }

    #[test]
    fn publisher_is_set_and_is_not_the_product_name() {
        let f = facts();
        assert!(!f.publisher.is_empty());
        assert_ne!(f.publisher, f.name);
    }

    #[test]
    fn version_is_the_crates() {
        assert_eq!(facts().version, env!("CARGO_PKG_VERSION"));
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert_ne!(
            VERSION, "0.0.0",
            "own version, not the workspace's placeholder"
        );
    }

    #[test]
    fn channel_follows_the_build_and_defaults_to_stable() {
        assert_eq!(Channel::parse(None), Channel::Stable);
        assert_eq!(Channel::parse(Some("beta")), Channel::Beta);
        assert_eq!(Channel::parse(Some("whatever")), Channel::Stable);
        assert_eq!(Channel::Beta.as_str(), "beta");
        assert_eq!(Channel::Stable.as_str(), "stable");
    }

    #[test]
    fn feed_defaults_are_placeholders_and_never_the_real_repo() {
        let s = build_feed_settings(None, Some("  "), None, Channel::Stable);
        assert_eq!(s.owner, PLACEHOLDER_OWNER);
        assert_eq!(s.repo, PLACEHOLDER_REPO);
        assert!(!s.manifest_url.contains("larsbaunwall"));
        assert!(
            s.manifest_url
                .ends_with("/releases/latest/download/latest.json")
        );
        assert_eq!(s.public_key, None);
    }

    #[test]
    fn feed_takes_owner_name_and_key() {
        let hex = "00ff".repeat(16);
        let s = build_feed_settings(Some("acme"), Some("scratch"), Some(&hex), Channel::Beta);
        assert_eq!(
            s.manifest_url,
            "https://github.com/acme/scratch/releases/latest/download/latest.json"
        );
        assert_eq!(s.channel, Channel::Beta);
        let key = s.public_key.expect("key");
        assert_eq!(&key[..2], &[0x00, 0xff]);
        assert_eq!(s.app, "plodo");
    }

    #[test]
    fn pubkey_must_be_64_hex_digits() {
        assert!(parse_pubkey_hex(&"ab".repeat(32)).is_some());
        assert!(parse_pubkey_hex(&"ab".repeat(31)).is_none());
        assert!(parse_pubkey_hex(&"zz".repeat(32)).is_none());
        assert!(parse_pubkey_hex("é").is_none());
    }

    #[test]
    fn data_dir_per_os() {
        let env = |k: &str| match k {
            "LOCALAPPDATA" => Some(OsString::from("/l")),
            "HOME" => Some(OsString::from("/h")),
            _ => None,
        };
        assert_eq!(
            data_dir_with(true, env),
            Some(PathBuf::from("/l/plodo-presenter-p4"))
        );
        assert_eq!(
            data_dir_with(false, env),
            Some(PathBuf::from("/h/.local/share/plodo-presenter-p4"))
        );
        assert_eq!(data_dir_with(true, |_| None), None);
    }

    #[test]
    fn state_lines_are_text() {
        assert!(
            UpdateState::Available("0.2.0".into())
                .line()
                .contains("0.2.0")
        );
        let d = UpdateState::Downloading {
            step: "downloading",
            done: 50,
            total: 200,
        };
        assert!(d.line().contains("25%"));
        assert!(
            UpdateState::Failed("bad signature".into())
                .line()
                .contains("bad signature")
        );
        assert!(!UpdateState::Idle.line().is_empty());
    }

    #[test]
    fn report_is_appended_not_replaced() {
        let dir = std::env::temp_dir().join(format!("p4-update-test-{}", std::process::id()));
        append_report(&dir, &report_line(1, "first")).unwrap();
        append_report(&dir, &report_line(2, "second")).unwrap();
        let text = std::fs::read_to_string(dir.join(REPORT_FILE)).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with("1 v"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
