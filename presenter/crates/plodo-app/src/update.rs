//! Updates: the state as pure code, the signed-manifest check with `rune-update`, the fallback
//! through the plodo API, and the wiring to the tray (plan 11.5, bug B18).
//!
//! Layout: [`step`] is the whole decision logic and knows no clock, no Rune and no thread; time and
//! "is a session running" come in as arguments. Everything below it (`Flow`) only carries the
//! actions out: workers off the UI thread, results back through `AppHandle::update`.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use plodo_api::config::Endpoints;
use plodo_api::error::ApiError;
use plodo_api::latest::fetch_latest;
use plodo_api::rest::DEFAULT_TIMEOUT;
use plodo_core::app::{Intent, State, UpdateOffer, UpdateOutcome, UpdateStage, UpdateStep};
use plodo_core::channel::{Channel, build_channel};
use rune::{AppHandle, Tx};
use rune_update::config::UpdaterConfig;
use rune_update::engine::UpdateEngine;
use rune_update::feed::{Feed, StaticJsonFeed, compare_semver};
use rune_update::machine::Target;
use rune_update::model::BuildChannel;
use rune_update::platform::{Platform, StageStep};
use rune_update::store::{FileUpdateStore, UpdateStore};
use rune_update::transport::{Transport, UreqTransport};
use rune_update::trust::{SignatureMode, TrustPolicy};

use crate::app::{Install, set_tray_menu, set_tray_update_action, set_tray_update_icon};
use crate::effects::dispatch;
use crate::log;
use crate::tray::{self, UpdateMenuState};

/// The running version.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Application id (single instance, bundle id of the updater).
const APP_ID: &str = "io.plodo.presenter";
/// `app` of the signed manifest (xtask's default).
pub const FEED_APP: &str = "plodo";
/// `artifact` of the signed manifest (xtask's default `desktop`; the p4 spike used `plodo`).
pub const FEED_ARTIFACT: &str = "desktop";
/// Manifest of the stable channel (plan 11.5).
pub const STABLE_FEED_URL: &str =
    "https://github.com/plodo-io/plodo/releases/latest/download/latest.json";
/// Manifest of the beta channel (plan 11.3: the separate beta repository).
pub const BETA_FEED_URL: &str =
    "https://github.com/plodo-io/plodo-beta/releases/latest/download/latest.json";
/// The Ed25519 public key that release manifests are signed with: 64 hex digits.
// The release key. If it were empty every check would say so in the log and use the API fallback (it opens the download page).
// The matching private key is the GitHub secret `UPDATE_SIGNING_KEY` of the release workflow; see docs/presenter/RELEASING.md.
pub const PUBLIC_KEY_HEX: &str = "40dfd50b33e43f7bc43f87b57e2beb32c0257d2067f2174813c7dc100dbe5e13";
/// Debug builds only: replaces the manifest URL (an `https` URL or an `http` one on this machine), to try an update on this
/// machine against a local server. A release build ignores it.
pub const DEBUG_FEED_ENV: &str = "PLODO_UPDATE_FEED";
/// Debug builds only: replaces [`PUBLIC_KEY_HEX`] (64 hex digits). A release build ignores it.
pub const DEBUG_KEY_ENV: &str = "PLODO_UPDATE_PUBKEY";
/// The silent check runs once, this long after start.
pub const SILENT_CHECK_DELAY: Duration = Duration::from_secs(30);
/// Between two silent checks: the app stays in the tray for days.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
/// How often the timer looks. Short, because a sleeping computer stops the sleep but not the clock that counts.
const CHECK_POLL: Duration = Duration::from_secs(15 * 60);

/// Manifest URL of a channel.
#[must_use]
pub const fn feed_url(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => STABLE_FEED_URL,
        Channel::Beta => BETA_FEED_URL,
    }
}

/// Parses 64 hex digits into a 32-byte key.
#[must_use]
pub fn parse_key_hex(raw: &str) -> Option<[u8; 32]> {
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

/// The release key of this build, if there is one.
#[must_use]
pub fn public_key() -> Option<[u8; 32]> {
    if cfg!(debug_assertions)
        && let Some(key) = std::env::var(DEBUG_KEY_ENV)
            .ok()
            .as_deref()
            .and_then(parse_key_hex)
    {
        return Some(key);
    }
    parse_key_hex(PUBLIC_KEY_HEX)
}

/// The manifest URL in use: that of the channel, or in a debug build the one in [`DEBUG_FEED_ENV`].
fn manifest_url(channel: Channel) -> String {
    if cfg!(debug_assertions)
        && let Ok(url) = std::env::var(DEBUG_FEED_ENV)
        && !url.trim().is_empty()
    {
        return url.trim().to_owned();
    }
    feed_url(channel).to_owned()
}

// ---------------------------------------------------------------------------------------------
// The state, as pure code.
// ---------------------------------------------------------------------------------------------

/// What the updater is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateState {
    /// Nothing done yet.
    #[default]
    Idle,
    /// A check runs.
    Checking,
    /// The last check found nothing newer.
    UpToDate,
    /// A newer version exists (found, not yet taken).
    Available(String),
    /// The new version is being fetched.
    Downloading {
        /// Version being fetched.
        version: String,
        /// Bytes so far.
        done: u64,
        /// Bytes in all, 0 when unknown.
        total: u64,
    },
    /// The new version is staged; a restart installs it.
    ReadyToRestart(String),
    /// The last check, download or install failed, with a short reason.
    Failed(String),
}

/// The state and the few facts the rules need besides it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Model {
    /// What the updater is doing.
    pub state: UpdateState,
    /// When a silent check was last due, counted from the start.
    pub last_silent: Option<Duration>,
    /// When the found version is only offered as a download page: its URL.
    pub fallback_url: Option<String>,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The tray item was picked (`silent: false`) or the silent check fired (`true`).
    CheckRequested {
        /// Whether no dialog may show unless something new is found.
        silent: bool,
    },
    /// Time passed since the start of the app.
    Tick {
        /// Time since the start.
        since_start: Duration,
    },
    /// A check found a newer version.
    Found {
        /// The version.
        version: String,
        /// Set when it can only be offered as a download page.
        download_url: Option<String>,
        /// Whether the check was the silent one.
        silent: bool,
    },
    /// A check found nothing newer.
    NothingNew {
        /// Whether the check was the silent one.
        silent: bool,
    },
    /// A check failed.
    CheckFailed {
        /// Short reason.
        reason: String,
        /// Whether the check was the silent one.
        silent: bool,
    },
    /// The user answered "Found updates" (Sure or No).
    InstallAnswer {
        /// Whether the answer was Sure.
        accept: bool,
    },
    /// The download moved.
    Progress {
        /// Bytes so far.
        done: u64,
        /// Bytes in all, 0 when unknown.
        total: u64,
    },
    /// The download finished and the new version is staged.
    Staged,
    /// The download failed.
    DownloadFailed(String),
    /// The user answered "Restart to update".
    RestartAnswer {
        /// Whether the answer was to restart now.
        accept: bool,
    },
    /// Installing the staged version failed.
    RestartFailed(String),
}

/// What the caller has to do after a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Run a check off the UI thread.
    StartCheck {
        /// Whether it is the silent one.
        silent: bool,
    },
    /// Open the window, where the update line is.
    ShowWindow,
    /// Download and stage.
    StartDownload,
    /// Install the staged version and restart.
    Restart,
    /// Open this download page in the browser.
    OpenDownload(String),
    /// Tell the user something.
    Notice {
        /// Whether it is an error.
        error: bool,
        /// The text.
        text: String,
    },
}

/// The answer to a check that found nothing.
fn up_to_date() -> String {
    format!("You're up to date\n\nplodo {VERSION} is the newest version.")
}

fn info(text: impl Into<String>) -> Action {
    Action::Notice {
        error: false,
        text: text.into(),
    }
}

fn error(text: impl Into<String>) -> Action {
    Action::Notice {
        error: true,
        text: text.into(),
    }
}

/// What an event means in the state it meets: the tray's *Update to* and *Restart to update* are the presenter's yes.
#[must_use]
fn meant(model: &Model, event: Event, session: bool) -> Event {
    match (&model.state, &event) {
        (UpdateState::Available(_), Event::CheckRequested { silent: false }) if !session => {
            Event::InstallAnswer { accept: true }
        }
        (UpdateState::ReadyToRestart(_), Event::CheckRequested { silent: false }) if !session => {
            Event::RestartAnswer { accept: true }
        }
        _ => event,
    }
}

/// The presenter's answer to what the window offers, as the event of the state it is in.
#[must_use]
fn answered(state: &UpdateState, accept: bool) -> Event {
    if matches!(state, UpdateState::ReadyToRestart(_)) {
        Event::RestartAnswer { accept }
    } else {
        Event::InstallAnswer { accept }
    }
}

/// What the window is to offer in this state.
#[must_use]
pub fn offer(model: &Model) -> Option<UpdateOffer> {
    let (version, stage) = match &model.state {
        UpdateState::Available(v) if model.fallback_url.is_some() => (v, UpdateStage::Download),
        UpdateState::Available(v) => (v, UpdateStage::Ready),
        UpdateState::Downloading {
            version,
            done,
            total,
        } => {
            let percent = done.saturating_mul(100).checked_div(*total).unwrap_or(0);
            (version, UpdateStage::Downloading(percent.min(100) as u8))
        }
        UpdateState::ReadyToRestart(v) => (v, UpdateStage::Restart),
        _ => return None,
    };
    Some(UpdateOffer {
        version: version.clone(),
        stage,
    })
}

/// One step: the next model and what to do. Total: every state takes every event, an event that does
/// not fit (a late answer of an old check) changes nothing.
///
/// Rules: a check asked for while one runs is ignored; a failed check, a failed download and the
/// answer "No" leave the tray item pickable (B18). Nothing is asked in a dialog: what is found is offered in the window
/// (see [`offer`]), and one press downloads it and restarts in place. While a session exists nothing is downloaded or
/// installed. The silent check is due [`SILENT_CHECK_DELAY`] after the start and every [`CHECK_INTERVAL`] from then; it
/// says nothing when it finds nothing or fails.
#[must_use]
pub fn step(model: &Model, event: Event, session: bool) -> (Model, Vec<Action>) {
    let mut next = model.clone();
    let mut acts = Vec::new();
    if let Event::Tick { since_start } = event {
        let due = model
            .last_silent
            .map_or(SILENT_CHECK_DELAY, |t| t + CHECK_INTERVAL);
        if since_start < due {
            return (next, acts);
        }
        // Noted even when the check itself is skipped because another one runs.
        next.last_silent = Some(since_start);
        return step(&next, Event::CheckRequested { silent: true }, session);
    }
    match (&model.state, event) {
        (
            UpdateState::Idle | UpdateState::UpToDate | UpdateState::Failed(_),
            Event::CheckRequested { silent },
        ) => {
            next.state = UpdateState::Checking;
            acts.push(Action::StartCheck { silent });
        }
        (
            UpdateState::Checking,
            Event::Found {
                version,
                download_url,
                silent,
            },
        ) => {
            next.fallback_url = download_url;
            if !silent {
                acts.push(if session {
                    info(format!(
                        "Update available\n\nplodo {version} is out. You can update after your session."
                    ))
                } else {
                    Action::ShowWindow
                });
            }
            next.state = UpdateState::Available(version);
        }
        (UpdateState::Checking, Event::NothingNew { silent }) => {
            next.state = UpdateState::UpToDate;
            if !silent {
                acts.push(info(up_to_date()));
            }
        }
        (UpdateState::Checking, Event::CheckFailed { reason, silent }) => {
            if silent {
                // Said by nobody, so the tray item does not claim that something failed.
                next.state = UpdateState::Idle;
            } else {
                acts.push(error(format!("Could not check for updates\n\nCheck your internet connection and try again. ({reason})")));
                next.state = UpdateState::Failed(reason);
            }
        }
        (UpdateState::Available(v), Event::CheckRequested { silent: false }) if session => {
            acts.push(info(format!(
                "Update available\n\nplodo {v} is out. You can update after your session."
            )));
        }
        (UpdateState::Available(_), Event::InstallAnswer { accept: true }) if session => {
            acts.push(info(
                "Not during a session\n\nYou can update after your session.",
            ));
        }
        (UpdateState::Available(v), Event::InstallAnswer { accept: true }) => {
            if let Some(url) = model.fallback_url.clone() {
                next.state = UpdateState::Idle;
                next.fallback_url = None;
                acts.push(Action::OpenDownload(url));
            } else {
                next.state = UpdateState::Downloading {
                    version: v.clone(),
                    done: 0,
                    total: 0,
                };
                acts.push(Action::StartDownload);
            }
        }
        // "No" (InstallAnswer { accept: false }) falls through to the end: still Available, so
        // the tray item stays pickable (B18).
        (UpdateState::Downloading { version, .. }, Event::Progress { done, total }) => {
            next.state = UpdateState::Downloading {
                version: version.clone(),
                done,
                total,
            };
        }
        (UpdateState::Downloading { version, .. }, Event::Staged) => {
            next.state = UpdateState::ReadyToRestart(version.clone());
            // The presenter asked for it: on it goes, unless a talk has started since.
            if !session {
                acts.push(Action::Restart);
            }
        }
        (UpdateState::Downloading { .. }, Event::DownloadFailed(reason)) => {
            // Never a dialog over a talk: the tray item says it failed and takes another try.
            if !session {
                acts.push(error(format!(
                    "The update did not download\n\nPlease try again. ({reason})"
                )));
            }
            next.state = UpdateState::Failed(reason);
        }
        (UpdateState::ReadyToRestart(_), Event::CheckRequested { silent: false })
        | (UpdateState::ReadyToRestart(_), Event::RestartAnswer { accept: true })
            if session =>
        {
            acts.push(info(
                "Not during a session\n\nplodo restarts to update after your session.",
            ));
        }
        (UpdateState::ReadyToRestart(_), Event::RestartAnswer { accept: true }) => {
            acts.push(Action::Restart);
        }
        (UpdateState::ReadyToRestart(_), Event::RestartFailed(reason)) => {
            acts.push(error(format!(
                "The update did not install\n\nPlease try again, or download plodo from plodo.io. ({reason})"
            )));
            next.state = UpdateState::Failed(reason);
        }
        _ => {}
    }
    (next, acts)
}

/// What an event says about how updating goes, given the model it meets: a failure, or an answer of the presenter's. A late
/// event, which [`step`] ignores, says nothing.
#[must_use]
fn outcome_of(model: &Model, event: &Event) -> Option<UpdateOutcome> {
    let answered = |step, accept| UpdateOutcome::Answered { step, accept };
    match (&model.state, event) {
        (UpdateState::Checking, Event::CheckFailed { .. }) => Some(UpdateOutcome::CheckFailed),
        (UpdateState::Available(_), Event::InstallAnswer { accept }) => {
            Some(answered(UpdateStep::Install, *accept))
        }
        (UpdateState::Downloading { .. }, Event::DownloadFailed(_)) => {
            Some(UpdateOutcome::DownloadFailed)
        }
        (UpdateState::ReadyToRestart(_), Event::RestartAnswer { accept }) => {
            Some(answered(UpdateStep::Restart, *accept))
        }
        (UpdateState::ReadyToRestart(_), Event::RestartFailed(_)) => {
            Some(UpdateOutcome::RestartFailed)
        }
        _ => None,
    }
}

/// The tray menu's view of a state.
#[must_use]
pub fn menu_state(state: &UpdateState) -> UpdateMenuState {
    match state {
        UpdateState::Idle => UpdateMenuState::Idle,
        UpdateState::Checking => UpdateMenuState::Checking,
        UpdateState::UpToDate => UpdateMenuState::UpToDate,
        UpdateState::Available(v) => UpdateMenuState::Available(v.clone()),
        UpdateState::Downloading { done, total, .. } => UpdateMenuState::Downloading(
            (*total > 0).then(|| u8::try_from(done.saturating_mul(100) / total).unwrap_or(100)),
        ),
        UpdateState::ReadyToRestart(v) => UpdateMenuState::Ready(v.clone()),
        UpdateState::Failed(_) => UpdateMenuState::Failed,
    }
}

/// Whether `latest` is newer than `current` (semver order, a pre-release is older than its
/// release); `None` when either is no version.
#[must_use]
pub fn is_newer(latest: &str, current: &str) -> Option<bool> {
    compare_semver(latest, current).map(|o| o == Ordering::Greater)
}

/// Where a download page or installer may live. Neither the download list nor the URLs in the manifest are signed.
const RELEASE_PREFIXES: [&str; 2] = [
    "https://github.com/plodo-io/plodo/releases/",
    "https://github.com/plodo-io/plodo-beta/releases/",
];

/// Whether `url` is a download of the app's own releases. Dot segments are refused in any spelling: a browser resolves them.
fn is_release_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    RELEASE_PREFIXES.iter().any(|p| url.starts_with(p))
        && !lower.contains("..")
        && !lower.contains("%2e")
        && !url.contains('\\')
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

// ---------------------------------------------------------------------------------------------
// The check with rune-update (modelled on spikes/p4-update/src/updater.rs).
// ---------------------------------------------------------------------------------------------

fn build_channel_of(channel: Channel) -> BuildChannel {
    match channel {
        Channel::Stable => BuildChannel::Stable,
        Channel::Beta => BuildChannel::Beta,
    }
}

/// The trust rules: signatures required, the one release key, sequence numbers never go back.
fn trust_policy(key: [u8; 32]) -> TrustPolicy {
    TrustPolicy {
        ed25519_public_keys: vec![key],
        signature_mode: SignatureMode::Required,
        enforce_monotonic_sequence: true,
        ..TrustPolicy::default()
    }
}

fn updater_config(channel: Channel, key: [u8; 32]) -> UpdaterConfig {
    let mut cfg = UpdaterConfig::new("plodo", VERSION)
        .with_channels(build_channel_of(channel), channel.identity())
        .with_trust(trust_policy(key));
    cfg.bundle_id = APP_ID.to_owned();
    cfg.auto_check = false;
    cfg
}

/// The static JSON feed of a channel, with the identity a manifest must carry.
fn feed_for(channel: Channel) -> StaticJsonFeed {
    StaticJsonFeed::new(manifest_url(channel)).with_expected_identity(
        FEED_APP,
        FEED_ARTIFACT,
        channel.identity(),
    )
}

fn build_engine(channel: Channel, key: [u8; 32], dir: &Path) -> Arc<UpdateEngine> {
    let feed: Arc<dyn Feed> = Arc::new(feed_for(channel));
    let transport: Arc<dyn Transport> = Arc::new(UreqTransport::new());
    let store: Arc<dyn UpdateStore> =
        Arc::new(FileUpdateStore::new(dir.join("updater-store.json")));
    Arc::new(UpdateEngine::new(
        updater_config(channel, key),
        feed,
        transport,
        store,
    ))
}

#[cfg(windows)]
fn make_platform(engine: Arc<UpdateEngine>, exe: &Path) -> Result<Arc<dyn Platform>, String> {
    use rune_update::hooks::{DefaultHooks, UpdateHooks};
    let hooks: Arc<dyn UpdateHooks> = Arc::new(DefaultHooks);
    let opts = rune_update::windows::WindowsOptions {
        product: Some(crate::win::product_spec()),
        ..Default::default()
    };
    let p = rune_update::windows::WindowsPlatform::with_engine(exe, engine, Some(hooks), opts)
        .ok_or("this install is not updatable (not a plodo setup install, or updates disabled)")?;
    Ok(p)
}

// OPEN: not compiled on this Linux box; written from the p4 spike (`MacPlatform::with_engine`).
#[cfg(target_os = "macos")]
fn make_platform(engine: Arc<UpdateEngine>, exe: &Path) -> Result<Arc<dyn Platform>, String> {
    use rune_update::hooks::{DefaultHooks, UpdateHooks};
    let hooks: Arc<dyn UpdateHooks> = Arc::new(DefaultHooks);
    let config = engine.config().clone();
    let p = rune_update::macos::MacPlatform::with_engine(
        exe,
        config,
        rune_update::macos::MacUpdateConfig::default(),
        engine,
        hooks,
    )
    .ok_or("this install is not updatable (not running from an .app bundle)")?;
    Ok(Arc::new(p))
}

// Linux is tier 2 and not part of the 2.0.0 release (plan 11.2): no update backend, so the check
// ends in the API fallback.
#[cfg(not(any(windows, target_os = "macos")))]
fn make_platform(engine: Arc<UpdateEngine>, exe: &Path) -> Result<Arc<dyn Platform>, String> {
    let _ = (engine, exe);
    Err("self-update is not available on this OS".to_owned())
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Nothing,
    Newer {
        version: String,
        download_url: Option<String>,
    },
}

/// Why the signed manifest gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FeedError {
    /// This install cannot update itself at all: the only case in which the unsigned download list may be asked.
    Unsupported(String),
    /// The check ran and failed (network, missing or refused manifest, bad signature, older sequence). It is reported as a failure:
    /// asking the unsigned list instead would let whoever broke the signed one choose what is offered.
    Failed(String),
}

/// One check of the signed manifest.
fn check_platform(platform: &dyn Platform) -> Result<Found, FeedError> {
    let found = match platform.check().map_err(FeedError::Failed)? {
        None => Found::Nothing,
        Some(Target::External { version, url }) => Found::Newer {
            version,
            download_url: Some(url),
        },
        Some(Target::Installed(version) | Target::Restart(version)) => Found::Newer {
            version,
            download_url: None,
        },
    };
    Ok(found)
}

/// The check with the signed manifest. The platform is kept for the download that may follow.
fn feed_check(
    channel: Channel,
    data_dir: Option<&Path>,
    keep: &Mutex<Option<Arc<dyn Platform>>>,
) -> Result<Found, FeedError> {
    let unsupported = FeedError::Unsupported;
    let key = public_key().ok_or_else(|| unsupported("this build has no update key".into()))?;
    let dir = data_dir.ok_or_else(|| unsupported("no data folder".into()))?;
    let exe = std::env::current_exe().map_err(|e| unsupported(format!("current exe: {e}")))?;
    let platform = make_platform(build_engine(channel, key, dir), &exe).map_err(unsupported)?;
    let found = check_platform(platform.as_ref())?;
    *keep.lock().unwrap_or_else(|e| e.into_inner()) = Some(platform);
    Ok(found)
}

/// The answer of a check: that of the signed manifest, or of `fallback`.
fn or_fallback(
    feed: Result<Found, FeedError>,
    fallback: impl FnOnce() -> Result<Found, String>,
) -> Result<Found, String> {
    match feed {
        Ok(found) => Ok(found),
        Err(FeedError::Unsupported(why)) => {
            log::info(&format!(
                "no signed update check on this install ({why}); asking the API"
            ));
            fallback()
        }
        Err(FeedError::Failed(why)) => Err(why),
    }
}

/// The fallback: ask the plodo API for the newest version (`os` and `arch` as `std::env::consts::OS` and `ARCH`).
fn fallback_check(
    endpoints: &Endpoints,
    current: &str,
    os: &str,
    arch: &str,
) -> Result<Found, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("no runtime: {e}"))?;
    let latest = match runtime.block_on(fetch_latest(endpoints, current, DEFAULT_TIMEOUT)) {
        Ok(latest) => latest,
        // The API answers 404 while no presenter release has been published: there is nothing newer, not a failure.
        Err(ApiError::Status { status: 404, .. }) => return Ok(Found::Nothing),
        Err(e) => return Err(e.user_message()),
    };
    match is_newer(&latest.version, current) {
        None => Err(format!(
            "the newest version is unreadable: {}",
            latest.version
        )),
        Some(false) => Ok(Found::Nothing),
        Some(true) => match latest.download_for(os, arch) {
            Some(url) => Ok(Found::Newer {
                version: latest.version.clone(),
                download_url: Some(url.to_owned()),
            }),
            None => Err(format!(
                "v{} is out, but there is no download for this OS",
                latest.version
            )),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Wiring.
// ---------------------------------------------------------------------------------------------

/// Everything the workers and the UI-thread steps share.
struct Flow {
    app: AppHandle<State>,
    channel: Channel,
    endpoints: Option<Endpoints>,
    data_dir: Option<PathBuf>,
    model: Mutex<Model>,
    platform: Mutex<Option<Arc<dyn Platform>>>,
}

static FLOW: OnceLock<Arc<Flow>> = OnceLock::new();

/// Runs one event on the UI thread: step, new tray menu, the report to the app model, then the actions.
fn apply(flow: &Arc<Flow>, event: Event, s: &mut State, tx: &mut Tx) {
    let session = s.session().is_some();
    let (next, actions, outcome) = {
        let mut model = flow.model.lock().unwrap_or_else(|e| e.into_inner());
        let event = meant(&model, event, session);
        let outcome = outcome_of(&model, &event);
        let (next, actions) = step(&model, event, session);
        model.clone_from(&next);
        (next, actions, outcome)
    };
    set_tray_menu(&tray::menu_items(Some(&menu_state(&next.state)), VERSION));
    let offer = offer(&next);
    set_tray_update_icon(offer.is_some());
    // No input of this window may have caused it.
    tx.animated();
    dispatch(s, Intent::UpdateOffered(offer), tx);
    if let Some(outcome) = outcome {
        dispatch(s, Intent::UpdateOutcome(outcome), tx);
    }
    for action in actions {
        run_action(flow, action, tx);
    }
}

/// Sends an event to the UI thread.
fn send(flow: &Arc<Flow>, event: Event) {
    let f = flow.clone();
    flow.app.update(move |s, tx| apply(&f, event, s, tx));
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = rune::task::spawn(name, f) {
        log::warn(&format!("could not start {name}: {e}"));
    }
}

/// Shows a dialog with a pinned window out of its way. Blocks until it is answered.
fn over_the_window<T>(flow: &Flow, dialog: impl FnOnce() -> T) -> T {
    /// Lets the window back up, also when the dialog panics.
    struct Held<'a>(&'a AppHandle<State>);
    impl Drop for Held<'_> {
        fn drop(&mut self) {
            self.0.update(|_, _| crate::pin::hold(false));
        }
    }
    flow.app.update(|_, _| crate::pin::hold(true));
    let _held = Held(&flow.app);
    dialog()
}

/// What a worker reports: that of `work`, or `failed` when it panicked, so that the state never waits for ever.
fn answer_of(work: impl FnOnce() -> Event, failed: Event) -> Event {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or(failed)
}

fn kept_platform(flow: &Flow) -> Option<Arc<dyn Platform>> {
    flow.platform
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn run_check(flow: &Flow) -> Result<Found, String> {
    let signed = feed_check(flow.channel, flow.data_dir.as_deref(), &flow.platform);
    or_fallback(signed, || {
        let endpoints = flow.endpoints.as_ref().ok_or("no network configuration")?;
        fallback_check(
            endpoints,
            VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH,
        )
    })
}

fn run_action(flow: &Arc<Flow>, action: Action, tx: &mut Tx) {
    let flow = flow.clone();
    match action {
        Action::StartCheck { silent } => spawn("plodo-update-check", move || {
            let check = || match run_check(&flow) {
                Ok(Found::Nothing) => Event::NothingNew { silent },
                Ok(Found::Newer {
                    version,
                    download_url,
                }) => Event::Found {
                    version,
                    download_url,
                    silent,
                },
                Err(reason) => {
                    log::warn(&format!("update check failed: {reason}"));
                    Event::CheckFailed { reason, silent }
                }
            };
            // A crash is nothing to put a dialog up for.
            let failed = Event::CheckFailed {
                reason: "the check stopped".into(),
                silent: true,
            };
            send(&flow, answer_of(check, failed));
        }),
        Action::ShowWindow => crate::app::show_window(),
        Action::StartDownload => spawn("plodo-update-download", move || {
            let download = || {
                let Some(platform) = kept_platform(&flow) else {
                    return Event::DownloadFailed("no update to download".into());
                };
                let last = std::cell::Cell::new(u64::MAX);
                let result = platform.stage(&|step, done, total| {
                    let Some(event) = progress_event(step, done, total) else {
                        return;
                    };
                    let pct = done.saturating_mul(100).checked_div(total).unwrap_or(0);
                    if pct != last.get() {
                        last.set(pct);
                        send(&flow, event);
                    }
                });
                match result {
                    Ok(()) => Event::Staged,
                    Err(why) => Event::DownloadFailed(why),
                }
            };
            let failed = Event::DownloadFailed("the download stopped".into());
            send(&flow, answer_of(download, failed));
        }),
        Action::Restart => spawn("plodo-update-install", move || {
            let Some(platform) = kept_platform(&flow) else {
                send(&flow, Event::RestartFailed("no staged update".into()));
                return;
            };
            match platform.install() {
                Ok(()) => {
                    let relaunch = platform.relaunches();
                    flow.app.update(move |_, tx| {
                        if relaunch {
                            tx.relaunch();
                        } else {
                            tx.quit();
                        }
                    });
                }
                Err(why) => send(&flow, Event::RestartFailed(why)),
            }
        }),
        Action::OpenDownload(url) => {
            if is_release_url(&url) {
                if let Err(err) = tx.open_url(&url) {
                    log::warn(&format!("could not open the download page: {err}"));
                }
            } else {
                log::warn("refused to open a download URL outside the plodo releases");
            }
        }
        Action::Notice { error, text } => spawn("plodo-update-notice", move || {
            over_the_window(&flow, || crate::dialog::alert(error, &text));
        }),
    }
}

/// The presenter pressed the line in the window, or put it away. Does nothing before [`install`] and in a headless run.
pub fn answer(accept: bool) {
    let Some(flow) = FLOW.get() else { return };
    let state = flow
        .model
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .state
        .clone();
    send(flow, answered(&state, accept));
}

/// Starts the update part: the tray item, the tray menu that follows the state, the silent check.
/// Nothing in a headless run.
pub fn install(ctx: &Install) {
    if ctx.headless {
        return;
    }
    if public_key().is_none() {
        log::info("this build has no update key; updates are looked up through the plodo API");
    }
    let flow = Arc::new(Flow {
        app: ctx.app.clone(),
        channel: build_channel(VERSION),
        endpoints: Endpoints::from_env().ok(),
        data_dir: ctx.data_dir.clone(),
        model: Mutex::new(Model::default()),
        platform: Mutex::new(None),
    });
    if FLOW.set(flow.clone()).is_err() {
        return;
    }
    let on_click = flow.clone();
    set_tray_update_action(Box::new(move || {
        send(&on_click, Event::CheckRequested { silent: false });
    }));
    spawn("plodo-update-timer", move || {
        let started = std::time::SystemTime::now();
        std::thread::sleep(SILENT_CHECK_DELAY);
        let mut since_start = SILENT_CHECK_DELAY;
        loop {
            send(&flow, Event::Tick { since_start });
            std::thread::sleep(CHECK_POLL);
            since_start = started.elapsed().unwrap_or(since_start).max(since_start);
        }
    });
}

/// What a staging report means for the window.
fn progress_event(step: StageStep, done: u64, total: u64) -> Option<Event> {
    (matches!(step, StageStep::Downloading { .. }) && total > 0)
        .then_some(Event::Progress { done, total })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use plodo_mock::{AppInfo, Config, MockHandle, start};
    use rune_update::feed::{CheckCtx, FeedOutcome};
    use rune_update::model::{InstallKind, TargetArch, TargetOs, TargetPlatform};
    use rune_update::transport::{HttpRequest, HttpResponse, TransportError};
    use rune_update::trust::TargetSigningMeta;

    use super::*;

    fn model(state: UpdateState) -> Model {
        Model {
            state,
            ..Model::default()
        }
    }

    fn found(version: &str, silent: bool) -> Event {
        Event::Found {
            version: version.into(),
            download_url: None,
            silent,
        }
    }

    fn ask() -> Event {
        Event::CheckRequested { silent: false }
    }

    fn downloading() -> UpdateState {
        UpdateState::Downloading {
            version: "2.1.0".into(),
            done: 1,
            total: 2,
        }
    }

    // ---- the transitions ------------------------------------------------------------------

    #[test]
    fn update_a_failed_download_during_a_session_shows_no_dialog() {
        let failed = || Event::DownloadFailed("x".into());
        let (m, a) = step(&model(downloading()), failed(), true);
        assert_eq!((m.state, a), (UpdateState::Failed("x".into()), vec![]));
        assert_eq!(step(&model(downloading()), failed(), false).1.len(), 1);
    }

    #[test]
    fn update_a_worker_that_panics_still_answers() {
        let got = answer_of(|| panic!("boom in a worker"), Event::Staged);
        assert_eq!(got, Event::Staged);
    }

    #[test]
    fn update_only_the_download_moves_the_percentage() {
        use rune_update::platform::StageStep;
        let downloading = StageStep::Downloading { delta: false };
        assert_eq!(
            progress_event(downloading, 50, 200),
            Some(Event::Progress {
                done: 50,
                total: 200
            })
        );
        // Unpacking and verifying report nothing to count: 0 of 0 would show as 0% until the restart.
        assert_eq!(progress_event(StageStep::Unpacking, 0, 0), None);
        assert_eq!(progress_event(StageStep::Verifying, 0, 0), None);
        assert_eq!(progress_event(downloading, 10, 0), None);
    }

    #[test]
    fn update_offer_follows_the_state_and_the_answer_goes_where_it_belongs() {
        let stage = |m: &Model| offer(m).map(|o| o.stage);
        assert_eq!(offer(&model(UpdateState::Idle)), None);
        assert_eq!(
            stage(&model(downloading())),
            Some(UpdateStage::Downloading(50))
        );
        let ready = UpdateState::ReadyToRestart("2.1.0".into());
        assert_eq!(stage(&model(ready.clone())), Some(UpdateStage::Restart));
        let mut external = model(UpdateState::Available("2.1.0".into()));
        external.fallback_url = Some("https://example.invalid/setup.exe".into());
        assert_eq!(stage(&external), Some(UpdateStage::Download));
        assert_eq!(
            answered(&ready, false),
            Event::RestartAnswer { accept: false }
        );
        assert_eq!(
            answered(&external.state, true),
            Event::InstallAnswer { accept: true }
        );
    }

    #[test]
    fn update_idle_check_starts_a_check() {
        for from in [
            UpdateState::Idle,
            UpdateState::UpToDate,
            UpdateState::Failed("x".into()),
        ] {
            let (m, a) = step(&model(from), ask(), false);
            assert_eq!(m.state, UpdateState::Checking);
            assert_eq!(a, [Action::StartCheck { silent: false }]);
        }
    }

    #[test]
    fn update_check_while_checking_or_downloading_is_ignored() {
        for from in [UpdateState::Checking, downloading()] {
            for silent in [false, true] {
                let before = model(from.clone());
                let (m, a) = step(&before, Event::CheckRequested { silent }, false);
                assert_eq!(m, before);
                assert!(a.is_empty());
            }
        }
    }

    #[test]
    fn update_found_by_hand_opens_the_window_with_the_offer() {
        let (m, a) = step(&model(UpdateState::Checking), found("2.1.0", false), false);
        assert_eq!(m.state, UpdateState::Available("2.1.0".into()));
        assert_eq!(a, [Action::ShowWindow]);
        assert_eq!(offer(&m).map(|o| o.stage), Some(UpdateStage::Ready));
        // A silent find is only offered: no window opens, no dialog shows.
        let (m, a) = step(&model(UpdateState::Checking), found("2.1.0", true), false);
        assert_eq!(a, []);
        assert!(offer(&m).is_some());
    }

    #[test]
    fn update_nothing_new_tells_only_a_manual_check() {
        let (m, a) = step(
            &model(UpdateState::Checking),
            Event::NothingNew { silent: false },
            false,
        );
        assert_eq!(m.state, UpdateState::UpToDate);
        assert_eq!(a, [info(up_to_date())]);
        let (m, a) = step(
            &model(UpdateState::Checking),
            Event::NothingNew { silent: true },
            false,
        );
        assert_eq!(m.state, UpdateState::UpToDate);
        assert!(a.is_empty(), "the silent check shows no dialog");
    }

    #[test]
    fn update_failed_check_leaves_the_item_pickable() {
        let (m, a) = step(
            &model(UpdateState::Checking),
            Event::CheckFailed {
                reason: "offline".into(),
                silent: false,
            },
            false,
        );
        assert_eq!(m.state, UpdateState::Failed("offline".into()));
        assert!(matches!(a.as_slice(), [Action::Notice { error: true, .. }]));
        assert_eq!(menu_state(&m.state), UpdateMenuState::Failed);
        // Picked again, it starts a new check.
        let (m, a) = step(&m, ask(), false);
        assert_eq!(m.state, UpdateState::Checking);
        assert_eq!(a, [Action::StartCheck { silent: false }]);
    }

    #[test]
    fn update_silent_failure_shows_nothing() {
        let (m, a) = step(
            &model(UpdateState::Checking),
            Event::CheckFailed {
                reason: "offline".into(),
                silent: true,
            },
            false,
        );
        assert_eq!(m.state, UpdateState::Idle);
        assert!(a.is_empty());
    }

    #[test]
    fn update_no_keeps_the_item_pickable() {
        let before = model(UpdateState::Available("2.1.0".into()));
        let (m, a) = step(&before, Event::InstallAnswer { accept: false }, false);
        assert_eq!(m, before);
        assert!(a.is_empty());
        assert_eq!(
            menu_state(&m.state),
            UpdateMenuState::Available("2.1.0".into())
        );
        // The tray item picked after that is the yes.
        assert_eq!(
            meant(&m, ask(), false),
            Event::InstallAnswer { accept: true }
        );
    }

    #[test]
    fn update_sure_downloads() {
        let (m, a) = step(
            &model(UpdateState::Available("2.1.0".into())),
            Event::InstallAnswer { accept: true },
            false,
        );
        assert_eq!(
            m.state,
            UpdateState::Downloading {
                version: "2.1.0".into(),
                done: 0,
                total: 0
            }
        );
        assert_eq!(a, [Action::StartDownload]);
    }

    #[test]
    fn update_progress_then_staged_restarts() {
        let (m, _) = step(
            &model(downloading()),
            Event::Progress {
                done: 50,
                total: 200,
            },
            false,
        );
        assert_eq!(menu_state(&m.state), UpdateMenuState::Downloading(Some(25)));
        let (m, a) = step(&m, Event::Staged, false);
        assert_eq!(m.state, UpdateState::ReadyToRestart("2.1.0".into()));
        assert_eq!(a, [Action::Restart]);
    }

    #[test]
    fn update_failed_download_leaves_the_item_pickable() {
        let (m, a) = step(
            &model(downloading()),
            Event::DownloadFailed("disk full".into()),
            false,
        );
        assert_eq!(m.state, UpdateState::Failed("disk full".into()));
        assert!(matches!(a.as_slice(), [Action::Notice { error: true, .. }]));
        assert_eq!(menu_state(&m.state), UpdateMenuState::Failed);
    }

    #[test]
    fn update_restart_answers() {
        let ready = model(UpdateState::ReadyToRestart("2.1.0".into()));
        let (_, a) = step(&ready, Event::RestartAnswer { accept: true }, false);
        assert_eq!(a, [Action::Restart]);
        let (m, a) = step(&ready, Event::RestartAnswer { accept: false }, false);
        assert_eq!(m, ready, "Later keeps the staged update");
        assert!(a.is_empty());
        assert_eq!(
            meant(&ready, ask(), false),
            Event::RestartAnswer { accept: true }
        );
        let (m, a) = step(&ready, Event::RestartFailed("busy".into()), false);
        assert_eq!(m.state, UpdateState::Failed("busy".into()));
        assert!(matches!(a.as_slice(), [Action::Notice { error: true, .. }]));
    }

    #[test]
    fn update_fallback_opens_the_download_page() {
        let (m, _) = step(
            &model(UpdateState::Checking),
            Event::Found {
                version: "2.1.0".into(),
                download_url: Some("https://example.invalid/setup.exe".into()),
                silent: false,
            },
            false,
        );
        let (m, a) = step(&m, Event::InstallAnswer { accept: true }, false);
        assert_eq!(
            a,
            [Action::OpenDownload(
                "https://example.invalid/setup.exe".into()
            )]
        );
        assert_eq!(m.state, UpdateState::Idle);
        assert_eq!(m.fallback_url, None);
    }

    #[test]
    fn update_late_events_change_nothing() {
        let idle = model(UpdateState::Idle);
        for ev in [
            found("2.1.0", false),
            Event::Staged,
            Event::Progress { done: 1, total: 2 },
            Event::InstallAnswer { accept: true },
            Event::RestartAnswer { accept: true },
            Event::NothingNew { silent: false },
        ] {
            let (m, a) = step(&idle, ev, false);
            assert_eq!(m, idle);
            assert!(a.is_empty());
        }
    }

    #[test]
    fn update_outcomes_are_reported_once_and_never_for_a_late_event() {
        let answered = |step, accept| Some(UpdateOutcome::Answered { step, accept });
        let failed_check = || Event::CheckFailed {
            reason: "offline".into(),
            silent: true,
        };
        let available = UpdateState::Available("2.1.0".into());
        let ready = UpdateState::ReadyToRestart("2.1.0".into());
        let cases = [
            (
                UpdateState::Checking,
                failed_check(),
                Some(UpdateOutcome::CheckFailed),
            ),
            (
                available.clone(),
                Event::InstallAnswer { accept: true },
                answered(UpdateStep::Install, true),
            ),
            (
                available,
                Event::InstallAnswer { accept: false },
                answered(UpdateStep::Install, false),
            ),
            (
                downloading(),
                Event::DownloadFailed("disk full".into()),
                Some(UpdateOutcome::DownloadFailed),
            ),
            (
                ready.clone(),
                Event::RestartAnswer { accept: false },
                answered(UpdateStep::Restart, false),
            ),
            (
                ready,
                Event::RestartFailed("busy".into()),
                Some(UpdateOutcome::RestartFailed),
            ),
            (UpdateState::Checking, found("2.1.0", false), None),
        ];
        for (state, event, want) in cases {
            assert_eq!(outcome_of(&model(state), &event), want, "{event:?}");
            assert_eq!(
                outcome_of(&model(UpdateState::Idle), &event),
                None,
                "late: {event:?}"
            );
        }
    }

    // ---- the session rules ---------------------------------------------------------------

    #[test]
    fn update_session_silent_find_is_only_remembered() {
        let (m, a) = step(&model(UpdateState::Checking), found("2.1.0", true), true);
        assert_eq!(m.state, UpdateState::Available("2.1.0".into()));
        assert!(a.is_empty(), "no dialog, nothing started during a session");
        assert_eq!(
            meant(&m, ask(), true),
            ask(),
            "and the tray item is no yes yet"
        );
    }

    #[test]
    fn update_session_blocks_download_and_install() {
        let (m, a) = step(
            &model(UpdateState::Available("2.1.0".into())),
            Event::InstallAnswer { accept: true },
            true,
        );
        assert_eq!(m.state, UpdateState::Available("2.1.0".into()));
        assert!(matches!(
            a.as_slice(),
            [Action::Notice { error: false, .. }]
        ));

        let ready = model(UpdateState::ReadyToRestart("2.1.0".into()));
        for ev in [Event::RestartAnswer { accept: true }, ask()] {
            let (m, a) = step(&ready, ev, true);
            assert_eq!(m, ready);
            assert!(matches!(
                a.as_slice(),
                [Action::Notice { error: false, .. }]
            ));
        }
    }

    #[test]
    fn update_session_staged_does_not_ask_to_restart() {
        let (m, a) = step(&model(downloading()), Event::Staged, true);
        assert_eq!(m.state, UpdateState::ReadyToRestart("2.1.0".into()));
        assert!(a.is_empty());
    }

    // ---- the 30 s rule ---------------------------------------------------------------------

    #[test]
    fn update_silent_check_is_due_after_30_seconds_and_then_every_six_hours() {
        let secs = |s| Event::Tick {
            since_start: Duration::from_secs(s),
        };
        let start = Model::default();
        let (m, a) = step(&start, secs(29), false);
        assert_eq!(m, start);
        assert!(a.is_empty());
        let (m, a) = step(&m, secs(30), false);
        assert_eq!(m.state, UpdateState::Checking);
        assert_eq!(a, [Action::StartCheck { silent: true }]);
        let (m, _) = step(&m, Event::NothingNew { silent: true }, false);
        let (m, a) = step(&m, secs(6 * 3600), false);
        assert!(a.is_empty(), "not yet six hours since the last");
        let (_, a) = step(&m, secs(30 + 6 * 3600), false);
        assert_eq!(a, [Action::StartCheck { silent: true }]);
    }

    #[test]
    fn update_silent_check_is_skipped_while_a_check_runs() {
        let (m, a) = step(
            &model(UpdateState::Checking),
            Event::Tick {
                since_start: SILENT_CHECK_DELAY,
            },
            false,
        );
        assert_eq!(m.state, UpdateState::Checking);
        assert!(m.last_silent.is_some(), "noted, even when skipped");
        assert!(a.is_empty());
    }

    // ---- versions, URLs, keys ----------------------------------------------------------------

    #[test]
    fn update_key_hex_parses_only_64_digits() {
        assert_eq!(parse_key_hex(&"ab".repeat(32)), Some([0xab; 32]));
        assert_eq!(parse_key_hex(""), None);
        assert_eq!(parse_key_hex(&"ab".repeat(31)), None);
        assert_eq!(parse_key_hex(&"zz".repeat(32)), None);
    }

    #[test]
    fn update_build_carries_the_release_key() {
        assert_eq!(PUBLIC_KEY_HEX.len(), 64);
        assert!(public_key().is_some(), "PUBLIC_KEY_HEX parses");
        // Without a data folder there is nowhere to keep the updater's state: the check says so instead of going to the network.
        let keep = Mutex::new(None);
        let err = feed_check(Channel::Stable, None, &keep).unwrap_err();
        assert_eq!(err, FeedError::Unsupported("no data folder".into()));
    }

    // ---- what may reach the unsigned download list -----------------------------------------

    /// A platform whose check answers as told.
    struct Checked(Result<Option<Target>, String>);

    impl Platform for Checked {
        fn version(&self) -> &str {
            "2.0.0"
        }
        fn check(&self) -> Result<Option<Target>, String> {
            self.0.clone()
        }
        fn stage(&self, _: rune_update::platform::Report<'_>) -> Result<(), String> {
            Err("not staged in this test".into())
        }
        fn install(&self) -> Result<(), String> {
            Err("not installed in this test".into())
        }
    }

    #[test]
    fn update_a_check_that_fails_is_a_failure() {
        let got = check_platform(&Checked(Err("signature verification failed".into())));
        assert_eq!(
            got,
            Err(FeedError::Failed("signature verification failed".into()))
        );
    }

    #[test]
    fn update_a_failed_signed_check_never_asks_the_unsigned_list() {
        let got = or_fallback(Err(FeedError::Failed("bad signature".into())), || {
            panic!("the unsigned list was asked")
        });
        assert_eq!(got, Err("bad signature".into()));
    }

    #[test]
    fn update_an_install_that_cannot_update_itself_asks_the_list() {
        let got = or_fallback(Err(FeedError::Unsupported("no key".into())), || {
            Ok(Found::Nothing)
        });
        assert_eq!(got, Ok(Found::Nothing));
    }

    #[test]
    fn update_only_downloads_of_our_releases_are_opened() {
        let ours = "https://github.com/plodo-io/plodo/releases/download/v2.0.1/a-setup.exe";
        assert!(is_release_url(ours));
        assert!(is_release_url(
            "https://github.com/plodo-io/plodo-beta/releases/download/v2.1.0-beta.1/a.dmg"
        ));
        for bad in [
            "https://example.invalid/setup.exe",
            "http://github.com/plodo-io/plodo/releases/download/v2.0.1/a.exe",
            "https://github.com/someone/else/releases/download/v1/a.exe",
            "https://github.com/plodo-io/plodo/releases/../../../someone/else",
            "https://github.com/plodo-io/plodo/releases/download/%2e%2e/%2E%2E/x",
            "file:///etc/passwd",
        ] {
            assert!(!is_release_url(bad), "{bad}");
        }
    }

    // ---- the manifests of the release signer through rune-update's verifier -----------------

    /// Public half of the throw-away TEST key of `tests/fixtures/update/README.md`. The fixtures are made by `rune-update-sign`, the tool
    /// `ci/make-release-files.sh` signs the real release with, so these tests fail if its output stops being what the app accepts.
    const TEST_PUBKEY_HEX: &str =
        "0f46148841fb831dbf4c231b731924752f5493b44c480ddefdfde9b7d59dadfe";
    const STABLE_MANIFEST: &str = include_str!("../tests/fixtures/update/latest-stable.json");
    const OLDER_SEQUENCE_MANIFEST: &str =
        include_str!("../tests/fixtures/update/latest-stable-older-sequence.json");
    const BETA_MANIFEST: &str = include_str!("../tests/fixtures/update/latest-beta.json");
    /// Built with `--from-bundle` from the receipt `rune bundle` wrote for the macOS build: the production path.
    const MACOS_BUNDLE_MANIFEST: &str =
        include_str!("../tests/fixtures/update/latest-from-bundle-macos.json");

    const WINDOWS: TargetPlatform = TargetPlatform {
        os: TargetOs::Windows,
        arch: TargetArch::X86_64,
        install: InstallKind::WindowsBundle,
    };
    const MACOS_ARM: TargetPlatform = TargetPlatform {
        os: TargetOs::Macos,
        arch: TargetArch::Aarch64,
        install: InstallKind::MacosApp,
    };

    /// Answers every request with one body; never touches a network.
    struct Fixture(String);

    impl Transport for Fixture {
        fn get(&self, _req: &HttpRequest) -> Result<HttpResponse, TransportError> {
            Ok(HttpResponse {
                status: 200,
                headers: vec![],
                body: Box::new(Cursor::new(self.0.clone().into_bytes())),
            })
        }
    }

    /// The feed and the trust check, as the engine runs them, on one manifest body: the offered version, or why it was refused.
    fn accept_with(
        channel: Channel,
        body: &str,
        key: [u8; 32],
        platform: TargetPlatform,
        current: &str,
    ) -> Result<String, String> {
        let feed = feed_for(channel);
        let transport = Fixture(body.to_owned());
        let ctx = CheckCtx {
            transport: &transport,
            platform,
            current_version: current,
            installed_sha256: None,
            build_channel: build_channel_of(channel),
            feed_channel: channel.identity(),
            rollout_bucket: 0,
            preferred_targets: &[],
            cache: None,
        };
        let FeedOutcome::Available(cand) = feed.check(&ctx).map_err(|e| e.to_string())? else {
            return Err("no candidate".into());
        };
        let payload = cand.offer.payload.as_ref().ok_or("no payload")?;
        trust_policy(key)
            .verify_target(
                TargetSigningMeta {
                    app: &cand.app,
                    artifact: &cand.artifact,
                    channel: &cand.channel,
                    sequence: cand.offer.sequence.ok_or("no sequence")?,
                    version: &cand.offer.version,
                    target_key: &cand.target_key,
                    size: payload.size,
                    checksum: payload.checksum,
                },
                payload.signature.as_deref(),
                None,
            )
            .map_err(|e| e.to_string())?;
        Ok(cand.offer.version)
    }

    fn accept(channel: Channel, body: &str) -> Result<String, String> {
        accept_with(
            channel,
            body,
            parse_key_hex(TEST_PUBKEY_HEX).unwrap(),
            WINDOWS,
            "2.0.0",
        )
    }

    #[test]
    fn update_manifests_of_the_release_signer_are_accepted() {
        assert_eq!(
            accept(Channel::Stable, STABLE_MANIFEST).as_deref(),
            Ok("2.1.0")
        );
        assert_eq!(
            accept(Channel::Beta, BETA_MANIFEST).as_deref(),
            Ok("2.1.0-beta.1")
        );
        // The macOS manifest the release job builds from a bundle receipt; the receipt's version is 2.0.0, so the app is on 1.9.0.
        let key = parse_key_hex(TEST_PUBKEY_HEX).unwrap();
        assert_eq!(
            accept_with(
                Channel::Stable,
                MACOS_BUNDLE_MANIFEST,
                key,
                MACOS_ARM,
                "1.9.0"
            )
            .as_deref(),
            Ok("2.0.0")
        );
    }

    #[test]
    fn update_manifest_is_refused_after_one_flipped_byte() {
        // One byte each in the digest, the signature and the version: each breaks the signature.
        for (needle, from, to) in [
            ("\"sha256\": \"", "", ""),
            ("\"signature\": \"", "", ""),
            ("\"version\": \"2.1.0\"", "2.1.0", "2.1.1"),
        ] {
            let mut body = STABLE_MANIFEST.to_owned();
            let at = body.find(needle).unwrap() + needle.len();
            if from.is_empty() {
                // the first character of the value, changed to a different valid one
                let old = body.as_bytes()[at] as char;
                let new = if old == 'A' { 'B' } else { 'A' };
                body.replace_range(at..at + 1, &new.to_string());
            } else {
                let at = at - from.len();
                body.replace_range(at..at + from.len(), to);
            }
            assert_ne!(body, STABLE_MANIFEST);
            assert!(accept(Channel::Stable, &body).is_err(), "{needle}");
        }
    }

    #[test]
    fn update_manifest_stable_build_refuses_a_beta_manifest() {
        assert!(accept(Channel::Stable, BETA_MANIFEST).is_err());
    }

    #[test]
    fn update_manifest_signed_by_another_key_is_refused() {
        assert!(accept_with(Channel::Stable, STABLE_MANIFEST, [9; 32], WINDOWS, "2.0.0").is_err());
    }

    /// One check through the whole engine, with a store file of its own.
    fn engine_check(dir: &Path, channel: Channel, body: &str) -> Result<String, String> {
        let feed: Arc<dyn Feed> = Arc::new(feed_for(channel));
        let transport: Arc<dyn Transport> = Arc::new(Fixture(body.to_owned()));
        let store: Arc<dyn UpdateStore> =
            Arc::new(FileUpdateStore::new(dir.join("updater-store.json")));
        let engine = UpdateEngine::new(
            updater_config(channel, parse_key_hex(TEST_PUBKEY_HEX).unwrap()),
            feed,
            transport,
            store,
        );
        match engine.check_feed(WINDOWS, &[]).map_err(|e| e.to_string())? {
            FeedOutcome::Available(c) => Ok(c.offer.version),
            other => Err(format!("not available: {other:?}")),
        }
    }

    #[test]
    fn update_check_refuses_a_manifest_whose_sequence_went_back() {
        let dir = std::env::temp_dir().join(format!("plodo-update-seq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The release with sequence 7 is seen and remembered ...
        assert_eq!(
            engine_check(&dir, Channel::Stable, STABLE_MANIFEST).as_deref(),
            Ok("2.1.0")
        );
        // ... and the same release carrying sequence 3 (a rollback, however well it is signed) is refused,
        let err = engine_check(&dir, Channel::Stable, OLDER_SEQUENCE_MANIFEST).unwrap_err();
        assert!(!err.is_empty());
        // while the release with sequence 7 is still fine.
        assert_eq!(
            engine_check(&dir, Channel::Stable, STABLE_MANIFEST).as_deref(),
            Ok("2.1.0")
        );
        // A fresh install has seen nothing, so it takes the older sequence: the refusal comes from the store, not from the manifest.
        let fresh = dir.join("fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        assert_eq!(
            engine_check(&fresh, Channel::Stable, OLDER_SEQUENCE_MANIFEST).as_deref(),
            Ok("2.1.0")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- the fallback against the stub -----------------------------------------------------

    fn stub(version: &str) -> (tokio::runtime::Runtime, MockHandle) {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let config = Config {
            app_info: AppInfo {
                version: version.into(),
                ..AppInfo::default()
            },
            ..Config::default()
        };
        let mock = rt.block_on(start(config)).unwrap();
        (rt, mock)
    }

    fn endpoints_of(mock: &MockHandle) -> Endpoints {
        Endpoints {
            api: mock.api_url(),
            stream: "http://unused.invalid/session-stream".into(),
        }
    }

    #[test]
    fn update_fallback_finds_a_newer_version_with_its_download() {
        let (_rt, mock) = stub("2.1.0");
        let got = fallback_check(&endpoints_of(&mock), "2.0.0", "windows", "aarch64").unwrap();
        assert!(matches!(
            got,
            Found::Newer { ref version, download_url: Some(ref u) }
                if version == "2.1.0" && u.ends_with("-setup.exe")
        ));
        let got = fallback_check(&endpoints_of(&mock), "2.0.0", "macos", "aarch64").unwrap();
        assert!(
            matches!(got, Found::Newer { download_url: Some(ref u), .. } if u.ends_with(".dmg"))
        );
    }

    #[test]
    fn update_fallback_older_equal_or_prerelease_is_nothing_new() {
        let (_rt, mock) = stub("2.0.0");
        let e = endpoints_of(&mock);
        assert_eq!(
            fallback_check(&e, "2.0.0", "windows", "aarch64"),
            Ok(Found::Nothing)
        );
        assert_eq!(
            fallback_check(&e, "2.1.0", "windows", "aarch64"),
            Ok(Found::Nothing)
        );
        // 2.0.0 is newer than the beta it follows.
        assert!(matches!(
            fallback_check(&e, "2.0.0-beta.3", "windows", "aarch64"),
            Ok(Found::Newer { .. })
        ));
    }

    #[test]
    fn update_fallback_with_no_release_yet_finds_nothing() {
        let (_rt, mock) = stub("2.1.0");
        mock.control().fail_rest(
            plodo_mock::RestRoute::App,
            1,
            plodo_mock::RestFault::problem(404),
        );
        let got = fallback_check(&endpoints_of(&mock), "2.0.0", "macos", "aarch64");
        assert_eq!(got, Ok(Found::Nothing));
    }

    #[test]
    fn update_fallback_without_a_download_for_this_os_fails() {
        let (_rt, mock) = stub("2.1.0");
        let err = fallback_check(&endpoints_of(&mock), "2.0.0", "linux", "aarch64").unwrap_err();
        assert!(err.contains("no download"), "{err}");
    }
}
