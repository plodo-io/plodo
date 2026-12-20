//! The update flow: build the feed and engine, check, download, verify, install. Runs on a worker
//! thread; reports through `emit`. Signature mode is REQUIRED (the key comes from the build).
// OPEN: the plan (11.5) routes "Restart to update" through UpdaterService and
// AppHandle::request_quit_then(QuitReason::Update); the spike drives Platform::{check, stage,
// install} directly and then calls Tx::relaunch / Tx::quit as update_demo.rs does after
// `take_handoff_quit`. The UpdaterService route (quit consent, tickets) is not tried here.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use p4_update::{Channel, FeedSettings, UpdateState, VERSION, data_dir, feed_settings};
use rune_update::config::UpdaterConfig;
use rune_update::engine::UpdateEngine;
use rune_update::feed::{Feed, StaticJsonFeed};
use rune_update::machine::Target;
use rune_update::model::BuildChannel;
use rune_update::platform::Platform;
use rune_update::store::{FileUpdateStore, UpdateStore};
use rune_update::transport::{Transport, UreqTransport};
use rune_update::trust::{SignatureMode, TrustPolicy};

/// What the worker reports.
pub enum Event {
    /// New state; `log` says whether it also goes into the report file.
    State(UpdateState, bool),
    /// The new version is staged and handed over: leave (relaunch or plain quit).
    Handoff { relaunch: bool },
}

fn updater_config(settings: &FeedSettings, key: [u8; 32]) -> UpdaterConfig {
    let build = match settings.channel {
        Channel::Stable => BuildChannel::Stable,
        Channel::Beta => BuildChannel::Beta,
    };
    let mut cfg = UpdaterConfig::new(p4_update::DISPLAY_NAME, VERSION)
        .with_channels(build, settings.channel.as_str())
        .with_trust(TrustPolicy {
            ed25519_public_keys: vec![key],
            signature_mode: SignatureMode::Required,
            enforce_monotonic_sequence: true,
            ..TrustPolicy::default()
        });
    cfg.bundle_id = p4_update::APP_ID.to_owned();
    cfg.auto_check = false;
    cfg
}

fn build_engine(settings: &FeedSettings, key: [u8; 32], dir: &Path) -> Arc<UpdateEngine> {
    let feed: Arc<dyn Feed> = Arc::new(
        StaticJsonFeed::new(settings.manifest_url.clone()).with_expected_identity(
            settings.app,
            settings.artifact,
            settings.channel.as_str(),
        ),
    );
    let transport: Arc<dyn Transport> = Arc::new(UreqTransport::new());
    let store: Arc<dyn UpdateStore> =
        Arc::new(FileUpdateStore::new(dir.join("updater-store.json")));
    Arc::new(UpdateEngine::new(
        updater_config(settings, key),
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

// OPEN: not compiled on this Linux box; written from macos/mod.rs:225 (`MacPlatform::with_engine`).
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

// Linux is tier 2 and not part of the 2.0.0 release (plan 11.2): no update backend in the spike.
#[cfg(not(any(windows, target_os = "macos")))]
fn make_platform(engine: Arc<UpdateEngine>, exe: &Path) -> Result<Arc<dyn Platform>, String> {
    let _ = (engine, exe);
    Err("self-update is not part of the spike on Linux".to_owned())
}

fn run_inner(emit: &dyn Fn(Event)) -> Result<(), String> {
    let settings = feed_settings();
    let key = settings.public_key.ok_or(
        "this build has no update key (set P4_UPDATE_PUBKEY, 64 hex digits, when building)",
    )?;
    let dir = data_dir().ok_or("no data folder (LOCALAPPDATA or HOME is not set)")?;
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let platform = make_platform(build_engine(&settings, key, &dir), &exe)?;
    match platform.check()? {
        None => emit(Event::State(UpdateState::UpToDate, true)),
        Some(Target::External { url, .. }) => {
            return Err(format!(
                "only a manual download is offered ({url}); the payload cannot be staged"
            ));
        }
        Some(Target::Installed(v) | Target::Restart(v)) => {
            emit(Event::State(UpdateState::Available(v.clone()), true));
            let last = Cell::new((None::<&'static str>, u64::MAX));
            platform.stage(&|step, done, total| {
                let name = step.as_str();
                let pct = done
                    .saturating_mul(100)
                    .checked_div(total)
                    .map_or(0, |p| p / 10);
                let (prev, prev_pct) = last.get();
                if prev != Some(name) || pct != prev_pct {
                    last.set((Some(name), pct));
                    emit(Event::State(
                        UpdateState::Downloading {
                            step: name,
                            done,
                            total,
                        },
                        true,
                    ));
                }
            })?;
            platform.install()?;
            emit(Event::State(UpdateState::Applying(v), true));
            emit(Event::Handoff {
                relaunch: platform.relaunches(),
            });
        }
    }
    Ok(())
}

/// Runs one full check-download-verify-apply cycle.
pub fn run(emit: impl Fn(Event)) {
    emit(Event::State(UpdateState::Checking, true));
    if let Err(why) = run_inner(&emit) {
        emit(Event::State(UpdateState::Failed(why), true));
    }
}
