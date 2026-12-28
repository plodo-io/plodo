//! Prefs and credentials persistence (plan 4.5, B13, F14, R11), framework-free.
//!
//! Data shapes, the credential-store trait with two fakes and the save/restore rules.
//! Reading and writing the real files is not done here.
//!
//! The session token never enters [`Prefs`]; it lives in a [`CredentialStore`] keyed by session id.

use crate::app::Recap;
use crate::app::display::DisplayKey;
use crate::app::telemetry::{SavedInstallId, Share};
use crate::layout::Layout;
use crate::session::Session;
use crate::throttle::Density;
use crate::timeline::Timeline;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The talk of the running session.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedTalk {
    /// The session it belongs to.
    pub session_id: String,
    /// Unix seconds at which it was saved.
    pub saved_at: i64,
    /// The reactions.
    pub timeline: Timeline,
}

/// Window placement.
// OPEN: the plan gives no fields for `window: placement`; position and size are the minimum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlacement {
    /// Top-left corner, physical pixels.
    pub position: (i32, i32),
    /// Size, physical pixels.
    pub size: (u32, u32),
}

/// A session the presenter ended, whose DELETE the server has not answered yet. The id and the expiry only: its token is in
/// the credential store, under [`ending_account`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ending {
    /// Server session id.
    pub id: String,
    /// When its token expires (Unix seconds): the server has closed the session by then.
    pub expires: Option<i64>,
}

/// The credential store account of an ended session's token. Not the session id, which is the running session's account.
pub fn ending_account(session_id: &str) -> String {
    format!("end:{session_id}")
}

/// An ended session with its token, on its way to being saved or deleted. `Debug` does not show the token.
#[derive(Clone, PartialEq, Eq)]
pub struct PendingEnd {
    /// Server session id.
    pub session_id: String,
    token: String,
}

impl PendingEnd {
    /// The session and its host token.
    pub fn new(session_id: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            token: token.into(),
        }
    }

    /// The raw token, for the credential store and the request only.
    pub fn token(&self) -> &str {
        &self.token
    }
}

impl std::fmt::Debug for PendingEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PendingEnd({}, <redacted>)", self.session_id)
    }
}

/// What is saved in the settings file. Keys: `celebrate`, `density`, `display`, `ending`, `glow`, `install`, `layout`, `pinned`, `recap`, `session`, `share`, `talk`, `tour_seen`, `window`.
// OPEN: the plan says session options are `{id, count}`; `Session` stores `{emoji, count}`, so
// that is what is written. No schema version, by design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Celebration on or off.
    pub celebrate: bool,
    /// Whether the main window stays on top.
    pub pinned: bool,
    /// The chosen display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<DisplayKey>,
    /// Where the reactions are shown (the original bottom-right look when missing).
    pub layout: Layout,
    /// The edge glow (on when missing; a file that says `false` keeps it off).
    pub glow: bool,
    /// How many reactions are drawn ("full" when missing).
    pub density: Density,
    /// The guide of a new installation has been shown.
    pub tour_seen: bool,
    /// The answer about usage data; nothing is written before there is one.
    #[serde(skip_serializing_if = "Share::is_unasked")]
    pub share: Share,
    /// The random ID of this installation, only beside a yes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install: Option<SavedInstallId>,
    /// Ended sessions the server has not been told about yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ending: Vec<Ending>,
    /// The talk that ended last, until it is closed or a new session starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recap: Option<Recap>,
    /// The running session (without its token).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<Session>,
    /// When the reactions of that session came.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talk: Option<SavedTalk>,
    /// Window placement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowPlacement>,
}

impl Default for Prefs {
    /// What a new installation starts with, and what a missing key means: the celebration and the edge glow are on, everything
    /// else off or unset.
    fn default() -> Self {
        Self {
            celebrate: true,
            pinned: false,
            display: None,
            layout: Layout::default(),
            glow: true,
            density: Density::default(),
            tour_seen: false,
            share: Share::Unasked,
            install: None,
            ending: Vec::new(),
            recap: None,
            session: None,
            talk: None,
            window: None,
        }
    }
}

/// Prefs text that could not be read.
#[derive(Debug, thiserror::Error)]
#[error("prefs not readable, defaults used: {0}")]
pub struct PrefsError(#[from] serde_json::Error);

/// Parses prefs text. Missing keys take defaults, unknown keys are ignored. Text that is not
/// valid prefs gives the defaults and the error for the caller to log.
pub fn parse_prefs(text: &str) -> (Prefs, Option<PrefsError>) {
    match serde_json::from_str::<Prefs>(text) {
        Ok(p) => (p, None),
        Err(e) => (Prefs::default(), Some(PrefsError(e))),
    }
}

/// Writes prefs as JSON text.
pub fn write_prefs(prefs: &Prefs) -> String {
    serde_json::to_string_pretty(prefs).unwrap_or_else(|_| "{}".to_string())
}

/// Credential store failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// There is no usable store (for example Linux without Secret Service).
    #[error("credential store unavailable")]
    Unavailable,
    /// The store failed for another reason.
    #[error("credential store failed: {0}")]
    Failed(String),
}

/// Keeps one token per session id.
pub trait CredentialStore {
    /// The token of a session, if stored.
    fn get(&self, session_id: &str) -> Result<Option<String>, StoreError>;
    /// Stores or replaces the token.
    fn set(&self, session_id: &str, token: &str) -> Result<(), StoreError>;
    /// Removes the token; removing a missing one is fine.
    fn delete(&self, session_id: &str) -> Result<(), StoreError>;
}

/// Tokens in memory only: the fallback where the OS has no store (R11). The session cannot be
/// resumed after a restart.
#[derive(Debug, Default)]
pub struct MemoryStore(Mutex<BTreeMap<String, String>>);

impl MemoryStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl CredentialStore for MemoryStore {
    fn get(&self, id: &str) -> Result<Option<String>, StoreError> {
        Ok(self.0.lock().unwrap().get(id).cloned())
    }
    fn set(&self, id: &str, token: &str) -> Result<(), StoreError> {
        self.0.lock().unwrap().insert(id.into(), token.into());
        Ok(())
    }
    fn delete(&self, id: &str) -> Result<(), StoreError> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

/// TEST FAKE, not a secure store: keeps the tokens as plain text in `credentials.json` inside a
/// folder given by the caller, so a test can simulate a restart with a second object.
#[derive(Debug)]
pub struct FileStoreFake {
    file: PathBuf,
}

impl FileStoreFake {
    /// A store whose file lies in `dir` (created on the first write).
    pub fn new(dir: &Path) -> Self {
        Self {
            file: dir.join("credentials.json"),
        }
    }

    fn load(&self) -> Result<BTreeMap<String, String>, StoreError> {
        match std::fs::read_to_string(&self.file) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| StoreError::Failed(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(_) => Err(StoreError::Unavailable),
        }
    }

    fn save(&self, map: &BTreeMap<String, String>) -> Result<(), StoreError> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir).map_err(|_| StoreError::Unavailable)?;
        }
        let text = serde_json::to_string(map).map_err(|e| StoreError::Failed(e.to_string()))?;
        std::fs::write(&self.file, text).map_err(|_| StoreError::Unavailable)
    }
}

impl CredentialStore for FileStoreFake {
    fn get(&self, id: &str) -> Result<Option<String>, StoreError> {
        Ok(self.load()?.get(id).cloned())
    }
    fn set(&self, id: &str, token: &str) -> Result<(), StoreError> {
        let mut map = self.load()?;
        map.insert(id.into(), token.into());
        self.save(&map)
    }
    fn delete(&self, id: &str) -> Result<(), StoreError> {
        let mut map = self.load()?;
        if map.remove(id).is_some() {
            self.save(&map)?;
        }
        Ok(())
    }
}

/// Saves the session into the prefs and its token into the store. If the store refuses, the
/// prefs keep no session (it could not be resumed) and the error is returned for logging.
pub fn save_session(
    prefs: &mut Prefs,
    store: &dyn CredentialStore,
    session: &Session,
    token: &str,
) -> Result<(), StoreError> {
    let old = prefs.session.take();
    if let Some(old) = old.filter(|o| o.id != session.id) {
        let _ = store.delete(&old.id);
    }
    store.set(&session.id, token)?;
    prefs.session = Some(session.clone());
    Ok(())
}

/// Forgets the saved session and its token. The prefs are cleared even if the store fails.
pub fn clear_session(prefs: &mut Prefs, store: &dyn CredentialStore) -> Result<(), StoreError> {
    match prefs.session.take() {
        Some(s) => store.delete(&s.id),
        None => Ok(()),
    }
}

/// Why a saved session cannot be taken up again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// The store has no token for it: it is gone for good.
    Gone,
    /// The store could not be read; another launch may manage.
    Unreadable,
}

/// The saved session with its token, or `Ok(None)` when none is saved. If the prefs have a session but the store has
/// no token for it (or is unavailable), it is taken out of `prefs` and the reason returned. Expiry is not checked
/// here: the state machine does that at `Event::AppStart`.
pub fn restore_session(
    prefs: &mut Prefs,
    store: &dyn CredentialStore,
) -> Result<Option<(Session, String)>, Lost> {
    let Some(session) = prefs.session.clone() else {
        return Ok(None);
    };
    let lost = match store.get(&session.id) {
        Ok(Some(token)) => return Ok(Some((session, token))),
        Ok(None) => Lost::Gone,
        Err(_) => Lost::Unreadable,
    };
    prefs.session = None;
    Err(lost)
}

#[cfg(test)]
mod persist_tests {
    use super::*;
    use crate::machine::{Event, SessionMachine, step};
    use crate::session::VoteOption;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use serde_json::Value;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = std::env::temp_dir()
                .join(format!("plodo-persist-{tag}-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct Unavailable;
    impl CredentialStore for Unavailable {
        fn get(&self, _: &str) -> Result<Option<String>, StoreError> {
            Err(StoreError::Unavailable)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), StoreError> {
            Err(StoreError::Unavailable)
        }
        fn delete(&self, _: &str) -> Result<(), StoreError> {
            Err(StoreError::Unavailable)
        }
    }

    fn jwt(exp: i64) -> String {
        format!(
            "e30.{}.sig",
            URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#))
        )
    }

    fn session() -> Session {
        Session {
            id: "sess-1".into(),
            options: vec![
                VoteOption {
                    emoji: "\u{1F44D}".into(),
                    count: 3,
                },
                VoteOption {
                    emoji: "\u{2764}\u{FE0F}".into(),
                    count: 0,
                },
            ],
        }
    }

    #[test]
    fn persist_defaults_and_bad_input() {
        let want = Prefs::default();
        assert!(want.celebrate, "a new installation celebrates");
        let (off, _) = parse_prefs(r#"{"celebrate": false}"#);
        assert!(!off.celebrate, "switched off stays off");
        for t in ["{}", r#"{"unknown": [1,2], "celebrate": true}"#] {
            let (p, e) = parse_prefs(t);
            assert_eq!(p, want);
            assert!(e.is_none());
        }
        let (p, e) = parse_prefs(r#"{"celebrate": true}"#);
        assert!(p.session.is_none() && e.is_none());
        for t in [
            "",
            "not json",
            "[1]",
            r#"{"celebrate": "yes"}"#,
            r#"{"session": 5}"#,
        ] {
            let (p, e) = parse_prefs(t);
            assert_eq!(p, want, "{t}");
            assert!(e.is_some(), "{t}");
        }
    }

    #[test]
    fn prefs_of_an_older_version_keep_the_original_layout_and_get_the_glow() {
        let (p, e) = parse_prefs(r#"{"celebrate": true}"#);
        assert!(e.is_none());
        assert_eq!((p.layout, p.glow), (Layout::BottomRight, true));
        // The glow is on unless the file says otherwise: someone who switched it off keeps it off.
        assert!(Prefs::default().glow);
        assert_eq!(
            p.density,
            crate::throttle::Density::Full,
            "an older file shows everything"
        );
        let (p, e) = parse_prefs(r#"{"glow": false}"#);
        assert!(e.is_none());
        assert!(!p.glow);
        // A layout name this version does not know falls back to the defaults, with the error to log.
        let (p, e) = parse_prefs(r#"{"layout": "diagonal"}"#);
        assert_eq!(p, Prefs::default());
        assert!(e.is_some());
    }

    #[test]
    fn persist_keys_and_display_round_trip() {
        let prefs = Prefs {
            tour_seen: true,
            share: Share::Yes,
            install: Some("0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10".into()),
            celebrate: true,
            pinned: false,
            display: Some(DisplayKey {
                name: "DP-1".into(),
                position: (-1920, 0),
                size: (1920, 1080),
            }),
            layout: Layout::AllSides,
            glow: true,
            density: crate::throttle::Density::Calm,
            ending: vec![Ending {
                id: "OLD-ONE".into(),
                expires: Some(5),
            }],
            recap: Some(Recap::default()),
            session: Some(session()),
            talk: None,
            window: Some(WindowPlacement {
                position: (10, 20),
                size: (300, 200),
            }),
        };
        let text = write_prefs(&prefs);
        let v: Value = serde_json::from_str(&text).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "celebrate",
                "density",
                "display",
                "ending",
                "glow",
                "install",
                "layout",
                "pinned",
                "recap",
                "session",
                "share",
                "tour_seen",
                "window"
            ]
        );
        assert_eq!(v["layout"], "all-sides");
        assert_eq!(v["share"], "yes");
        assert!(
            !write_prefs(&Prefs::default()).contains("share"),
            "nothing before the question"
        );
        assert!(!write_prefs(&Prefs::default()).contains("install"));
        assert_eq!(v["display"]["name"], "DP-1");
        assert_eq!(v["session"]["id"], "sess-1");
        let (back, e) = parse_prefs(&text);
        assert!(e.is_none());
        assert_eq!(back, prefs);
    }

    #[test]
    fn b13_token_not_in_prefs() {
        let token = jwt(2_000_000_000);
        let store = MemoryStore::new();
        let mut prefs = Prefs::default();
        save_session(&mut prefs, &store, &session(), &token).unwrap();
        assert!(prefs.session.is_some());
        let text = write_prefs(&prefs);
        assert!(!text.contains(&token));
        assert!(!text.contains("sig"));
        assert_eq!(
            store.get("sess-1").unwrap().as_deref(),
            Some(token.as_str())
        );
    }

    #[test]
    fn f14_session_round_trip_file_store() {
        let dir = TempDir::new("f14");
        let token = jwt(2_000_000_000);
        let mut prefs = Prefs::default();
        save_session(&mut prefs, &FileStoreFake::new(&dir.0), &session(), &token).unwrap();
        let (mut prefs, _) = parse_prefs(&write_prefs(&prefs));
        let (s, t) = restore_session(&mut prefs, &FileStoreFake::new(&dir.0))
            .unwrap()
            .unwrap();
        assert_eq!(s, session());
        assert_eq!(s.options[0].count, 3);
        assert_eq!(t, token);
        // clearing removes both halves
        let store = FileStoreFake::new(&dir.0);
        clear_session(&mut prefs, &store).unwrap();
        assert!(prefs.session.is_none());
        assert_eq!(store.get("sess-1").unwrap(), None);
        assert_eq!(restore_session(&mut prefs, &store), Ok(None));
    }

    #[test]
    fn f14_expired_token_dropped_at_app_start() {
        let dir = TempDir::new("f14x");
        let now = 1_700_000_000;
        let store = FileStoreFake::new(&dir.0);
        let mut prefs = Prefs::default();
        save_session(&mut prefs, &store, &session(), &jwt(now - 1)).unwrap();
        let (session, token) = restore_session(&mut prefs, &store).unwrap().unwrap();
        let mut m = SessionMachine::new();
        step(
            &mut m,
            Event::AppStart {
                session,
                token,
                now,
            },
        );
        assert!(m.session().is_none());
        assert!(m.notice().is_some());
    }

    #[test]
    fn r11_memory_store_does_not_survive_restart() {
        let mut prefs = Prefs::default();
        save_session(
            &mut prefs,
            &MemoryStore::new(),
            &session(),
            &jwt(2_000_000_000),
        )
        .unwrap();
        let (mut prefs, _) = parse_prefs(&write_prefs(&prefs));
        assert!(prefs.session.is_some());
        let gone = restore_session(&mut prefs, &MemoryStore::new());
        assert_eq!(gone, Err(Lost::Gone));
        assert!(prefs.session.is_none(), "stale saved session is cleared");
    }

    #[test]
    fn persist_unavailable_store() {
        let mut prefs = Prefs::default();
        let r = save_session(&mut prefs, &Unavailable, &session(), "t");
        assert_eq!(r, Err(StoreError::Unavailable));
        assert!(prefs.session.is_none());
        prefs.session = Some(session());
        let lost = restore_session(&mut prefs, &Unavailable);
        assert_eq!(lost, Err(Lost::Unreadable));
        assert!(prefs.session.is_none());
        let none = restore_session(&mut Prefs::default(), &MemoryStore::new());
        assert_eq!(none, Ok(None));
    }
}
