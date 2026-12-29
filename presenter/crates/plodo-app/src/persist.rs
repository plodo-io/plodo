//! Saved preferences and session (plan 4.5): Rune's preferences file and credential store behind
//! plodo-core's pure persistence code.
//!
//! * The preferences go through `rune::prefs::Prefs` (app id `io.plodo.presenter`). plodo-core's
//!   `write_prefs` text is the one source of truth: its top-level members are stored one by one
//!   as Rune prefs keys, and read back into the same text for `parse_prefs`.
//! * The session token lives in the credential store ([`RuneStore`]), never in the file. Where
//!   the OS has no store, [`FallbackStore`] keeps it in memory and the session is not resumed
//!   after a restart (plan line 322).
//! * A session the presenter ended is kept (id in the file, token in the store) until the server
//!   has answered its DELETE, and is handed to the net thread again at the next start.
//! * Every write happens on a worker thread ([`Saver`]): the newest state wins, and a session
//!   write happens at most once a second. [`flush`] writes what is pending (the app calls it at quit).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use plodo_api::telemetry::InstallId;
use plodo_core::app::display::DisplayKey;
use plodo_core::app::{AppEffect, Intent, Recap, Restored, SavedInstallId, Share, State};
use plodo_core::jwt;
use plodo_core::layout::Layout;
use plodo_core::persist::{
    CredentialStore, Ending, Lost, MemoryStore, PendingEnd, Prefs, SavedTalk, StoreError,
    clear_session, ending_account, parse_prefs, restore_session, save_session, write_prefs,
};
use plodo_core::session::Session;
use plodo_core::throttle::Density;
use rune::credentials::{CredentialError, Credentials};
use rune::rune_json::{self, Value};

use crate::app::Install;
use crate::effects::{Group, register};
use crate::log;

/// The id of the preferences folder (and of the update and single-instance names).
pub const APP_ID: &str = "io.plodo.presenter";
/// The credential service name; the account is the session id.
const SERVICE: &str = "io.plodo.presenter.session";
/// The members of the preferences text that plodo-core knows.
const KEYS: [&str; 14] = [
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
    "talk",
    "window",
    "tour_seen",
];
/// The members this module writes, `install` last (see [`write_order`]), and `ending` before `session`, so that an end is on
/// disk before its session leaves it. `window` belongs to a later task and is left alone.
const OWNED: [&str; 13] = [
    "tour_seen",
    "celebrate",
    "density",
    "display",
    "glow",
    "layout",
    "pinned",
    "ending",
    "recap",
    "session",
    "share",
    "talk",
    "install",
];
/// At most one write of a session per this long.
const MIN_INTERVAL: Duration = Duration::from_secs(1);
/// `flush` gives up after this long, so that quitting never hangs.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(10);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------------------------
// The credential store

/// plodo-core's [`CredentialStore`] over Rune's credentials; the account name is the session id.
/// Calls block: use it off the UI thread only.
pub struct RuneStore {
    creds: Credentials,
}

impl RuneStore {
    /// The platform's store (Keychain, Credential Manager, Secret Service).
    #[must_use]
    pub fn system() -> Self {
        Self::over(Credentials::system())
    }

    /// Over a given Rune store (a test passes `Credentials::memory()`).
    #[must_use]
    pub fn over(creds: Credentials) -> Self {
        Self { creds }
    }
}

fn map_err(e: CredentialError) -> StoreError {
    match e {
        CredentialError::Unsupported | CredentialError::Denied => StoreError::Unavailable,
        other => StoreError::Failed(other.to_string()),
    }
}

impl CredentialStore for RuneStore {
    fn get(&self, id: &str) -> Result<Option<String>, StoreError> {
        match self.creds.read_account(SERVICE, id).map_err(map_err)? {
            Some(c) => Ok(String::from_utf8(c.secret().to_vec()).ok()),
            None => Ok(None),
        }
    }
    fn set(&self, id: &str, token: &str) -> Result<(), StoreError> {
        self.creds
            .write_account(SERVICE, id, token.as_bytes())
            .map_err(map_err)
    }
    fn delete(&self, id: &str) -> Result<(), StoreError> {
        self.creds
            .delete_account(SERVICE, id)
            .map(|_| ())
            .map_err(map_err)
    }
}

/// A durable store with memory behind it. When the durable store refuses a `set`, the token is
/// kept in memory for this run and `Err(Unavailable)` is returned, so plodo-core's
/// `save_session` keeps no session in the file (it could not be resumed). Nothing reaches the
/// user: the failure is logged once.
pub struct FallbackStore {
    primary: Box<dyn CredentialStore + Send + Sync>,
    memory: MemoryStore,
    warned: AtomicBool,
}

impl FallbackStore {
    /// Wraps `primary`.
    #[must_use]
    pub fn new(primary: Box<dyn CredentialStore + Send + Sync>) -> Self {
        Self {
            primary,
            memory: MemoryStore::new(),
            warned: AtomicBool::new(false),
        }
    }

    fn warn_once(&self, what: &str, why: &StoreError) {
        if !self.warned.swap(true, Ordering::Relaxed) {
            log::warn(&format!(
                "credential store not usable ({what}: {why}); the session will not be resumed after a restart"
            ));
        }
    }
}

impl CredentialStore for FallbackStore {
    fn get(&self, id: &str) -> Result<Option<String>, StoreError> {
        match self.primary.get(id) {
            Ok(Some(t)) => Ok(Some(t)),
            Ok(None) => self.memory.get(id),
            Err(e) => {
                self.warn_once("read", &e);
                self.memory.get(id)
            }
        }
    }
    fn set(&self, id: &str, token: &str) -> Result<(), StoreError> {
        match self.primary.set(id, token) {
            Ok(()) => self.memory.delete(id),
            Err(e) => {
                self.warn_once("write", &e);
                self.memory.set(id, token)?;
                Err(StoreError::Unavailable)
            }
        }
    }
    fn delete(&self, id: &str) -> Result<(), StoreError> {
        let _ = self.memory.delete(id);
        match self.primary.delete(id) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.warn_once("delete", &e);
                Ok(())
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The preferences file

/// Where the preferences file is.
#[derive(Debug, Clone, Default)]
pub struct Files {
    /// A fixed file (tests); `None`: Rune's place for `APP_ID` (`RUNE_PREFS_DIR` redirects it).
    pub prefs_file: Option<PathBuf>,
}

impl Files {
    fn open(&self) -> rune::prefs::Prefs {
        match &self.prefs_file {
            Some(p) => rune::prefs::Prefs::at(p.clone()),
            None => rune::prefs::Prefs::open(APP_ID),
        }
    }
}

/// The saved preferences as plodo-core's type, and whether they could be read. A file that does not parse gives the defaults and
/// one log line; the answer about usage data and its ID are then read by themselves, so that another value does not lose them.
fn read_prefs(rp: &rune::prefs::Prefs) -> (Prefs, bool) {
    let members: Vec<(String, Value)> = KEYS
        .iter()
        .filter_map(|k| rp.get::<Value>(k).map(|v| ((*k).to_owned(), v)))
        .collect();
    let text =
        rune_json::to_string(&Value::Object(members.clone())).unwrap_or_else(|_| "{}".into());
    let (mut prefs, err) = parse_prefs(&text);
    let ok = err.is_none();
    if let Some(e) = err {
        log::warn(&e.to_string());
        let alone = |key: &str| {
            let member = members.iter().filter(|(k, _)| k == key).cloned().collect();
            let text = rune_json::to_string(&Value::Object(member)).unwrap_or_else(|_| "{}".into());
            parse_prefs(&text).0
        };
        prefs.share = alone("share").share;
        prefs.install = alone("install").install;
        prefs.ending = alone("ending").ending;
    }
    (prefs, ok)
}

/// The order of writing. Each member is a write of its own, and a crash can come between two: an ID is written before its yes and
/// removed after the no, so that no yes is ever without its ID, and an ID without a yes is removed at the next start.
fn write_order(share: Share) -> Vec<&'static str> {
    let mut keys = OWNED.to_vec();
    if share == Share::Yes {
        keys.rotate_right(1);
    }
    keys
}

/// Writes the owned members that differ between `old` and `new`; the others are not touched.
/// With no `old` (the file did not parse) every owned member is written or removed, which also
/// replaces a member of the wrong type.
fn write_changes(rp: &mut rune::prefs::Prefs, old: Option<&Prefs>, new: &Prefs) {
    let members = |p: &Prefs| -> Vec<(String, Value)> {
        let text = write_prefs(&Prefs {
            window: None,
            ..p.clone()
        });
        match rune_json::parse_owned(&text) {
            Ok(v) => v.as_object().map(<[_]>::to_vec).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    };
    let new_share = new.share;
    let (old, new) = (old.map(members), members(new));
    for key in write_order(new_share) {
        let a = old
            .as_ref()
            .map(|o| o.iter().find(|(k, _)| k == key).map(|(_, v)| v));
        let b = new.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        if a == Some(b) {
            continue;
        }
        let res = match b {
            Some(v) => rp.set(key, v),
            None => rp.remove(key),
        };
        if let Err(e) = res {
            log::warn(&format!("could not save the preference {key}: {e}"));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The writer thread

/// The preferences `SavePrefs` saves.
#[derive(Clone)]
struct PrefsJob {
    celebrate: bool,
    pinned: bool,
    display: Option<DisplayKey>,
    layout: Layout,
    glow: bool,
    density: Density,
    tour_seen: bool,
    share: Share,
    install: Option<SavedInstallId>,
}

/// A session with its token, or none.
type SessionWithToken = Option<(Session, String)>;

/// What `SaveSession` saves: the session with its token and its talk, or the recap of the one that ended.
struct SessionJob {
    session: SessionWithToken,
    talk: Option<SavedTalk>,
    recap: Option<Recap>,
}

#[derive(Default)]
struct Pending {
    /// Set by `SavePrefs`.
    prefs: Option<PrefsJob>,
    /// Set by `SaveSession`: `Some(None)` clears the saved session.
    session: Option<SessionJob>,
    /// Set by `RememberEnd`.
    ends: Vec<PendingEnd>,
    /// The recap that came with an end: on disk in the same round as the record, before the session leaves it.
    ended_recap: Option<Recap>,
    /// Ended sessions that need no more tries.
    settled: Vec<String>,
}

impl Pending {
    fn any(&self) -> bool {
        self.prefs.is_some()
            || self.session.is_some()
            || !self.ends.is_empty()
            || !self.settled.is_empty()
    }
}

#[derive(Default)]
struct Inner {
    pending: Pending,
    /// A `SavePrefs` is waiting: no throttle.
    urgent: bool,
    flushing: u32,
    busy: bool,
    writes: usize,
    stop: bool,
    last: Option<Instant>,
}

type Shared = (Mutex<Inner>, Condvar);

/// Hands saves to a worker thread. The newest pending state wins.
pub struct Saver {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Saver {
    /// Starts the worker. `min_interval` is the least time between two writes of a session.
    ///
    /// Without a thread from the OS nothing is saved; the app runs all the same.
    #[must_use]
    pub fn new(
        files: Files,
        store: Arc<dyn CredentialStore + Send + Sync>,
        min_interval: Duration,
    ) -> Self {
        let shared: Arc<Shared> = Arc::default();
        let worker = {
            let shared = shared.clone();
            std::thread::Builder::new()
                .name("plodo-persist".into())
                .spawn(move || worker_loop(&shared, &files, store.as_ref(), min_interval))
                .map_err(|e| log::warn(&format!("nothing will be saved: no thread: {e}")))
                .ok()
        };
        Self { shared, worker }
    }

    /// Takes what an effect needs from the state, at once, and hands it to the worker.
    pub fn on_effect(&self, effect: &AppEffect, state: &State) {
        match effect {
            AppEffect::SavePrefs => {
                self.submit_prefs(PrefsJob {
                    celebrate: state.celebrate,
                    pinned: state.pinned,
                    display: state.preferred_display().cloned(),
                    layout: state.layout,
                    glow: state.glow,
                    density: state.density,
                    tour_seen: state.tour_seen,
                    // Quitting on the question is a no: that is what is on disk while it is up.
                    share: state.share_to_save(),
                    install: state.install_id().map(SavedInstallId::from),
                });
            }
            AppEffect::SaveSession => {
                let m = &state.machine;
                let with_token = m.session().cloned().zip(m.token().map(str::to_owned));
                let talk = with_token.as_ref().map(|(s, _)| SavedTalk {
                    session_id: s.id.clone(),
                    saved_at: unix_now(),
                    timeline: state.timeline.clone(),
                });
                self.submit_talk(with_token, talk, state.recap.clone());
            }
            AppEffect::RememberEnd(end) => self.submit_end(end.clone(), state.recap.clone()),
            _ => {}
        }
    }

    /// Queues the preferences.
    fn submit_prefs(&self, job: PrefsJob) {
        let (m, cv) = &*self.shared;
        let mut g = lock(m);
        g.pending.prefs = Some(job);
        g.urgent = true;
        cv.notify_all();
    }

    /// Queues the session and its token, or the clearing of both.
    pub fn submit_session(&self, session: SessionWithToken) {
        self.submit_talk(session, None, None);
    }

    fn submit_talk(
        &self,
        session: SessionWithToken,
        talk: Option<SavedTalk>,
        recap: Option<Recap>,
    ) {
        let (m, cv) = &*self.shared;
        lock(m).pending.session = Some(SessionJob {
            session,
            talk,
            recap,
        });
        cv.notify_all();
    }

    /// Queues the record of an ended session, without delay.
    fn submit_end(&self, end: PendingEnd, recap: Option<Recap>) {
        let (m, cv) = &*self.shared;
        let mut g = lock(m);
        // A save of this session that still waits would take the end for a new session with the same code.
        if let Some(job) = &mut g.pending.session
            && job
                .session
                .as_ref()
                .is_some_and(|(s, _)| s.id == end.session_id)
        {
            job.session = None;
            job.talk = None;
            // It is written after the end's, so it must not take it away again.
            job.recap.clone_from(&recap);
        }
        g.pending.ended_recap = recap;
        g.pending.ends.push(end);
        g.urgent = true;
        cv.notify_all();
    }

    /// The server has answered for this ended session, or it has expired: its record and token go.
    pub fn settle_end(&self, session_id: &str) {
        let (m, cv) = &*self.shared;
        let mut g = lock(m);
        g.pending.settled.push(session_id.to_owned());
        g.urgent = true;
        cv.notify_all();
    }

    /// Writes what is pending now and returns when it is on disk (at most `FLUSH_TIMEOUT`).
    pub fn flush(&self) {
        if self.worker.is_none() {
            return;
        }
        let (m, cv) = &*self.shared;
        let mut g = lock(m);
        g.flushing += 1;
        cv.notify_all();
        let end = Instant::now() + FLUSH_TIMEOUT;
        while g.pending.any() || g.busy {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            g = cv
                .wait_timeout(g, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        g.flushing -= 1;
    }

    /// How many write rounds the worker has done.
    #[must_use]
    pub fn writes(&self) -> usize {
        lock(&self.shared.0).writes
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        {
            let (m, cv) = &*self.shared;
            lock(m).stop = true;
            cv.notify_all();
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn worker_loop(
    shared: &Shared,
    files: &Files,
    store: &dyn CredentialStore,
    min_interval: Duration,
) {
    let (m, cv) = shared;
    let mut g = lock(m);
    loop {
        while !g.pending.any() {
            if g.stop {
                return;
            }
            g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        if !g.urgent
            && g.flushing == 0
            && !g.stop
            && let Some(last) = g.last
            && last.elapsed() < min_interval
        {
            let left = min_interval - last.elapsed().min(min_interval);
            g = cv
                .wait_timeout(g, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
            continue;
        }
        let job = std::mem::take(&mut g.pending);
        g.urgent = false;
        g.busy = true;
        drop(g);
        // A panic while writing must not end the saving: once more, then on to what comes next.
        for _ in 0..2 {
            if catch_unwind(AssertUnwindSafe(|| write_job(files, store, &job))).is_ok() {
                break;
            }
        }
        g = lock(m);
        g.busy = false;
        g.writes += 1;
        g.last = Some(Instant::now());
        cv.notify_all();
    }
}

fn write_job(files: &Files, store: &dyn CredentialStore, job: &Pending) {
    let mut rp = files.open();
    let (old, parsed) = read_prefs(&rp);
    let mut new = old.clone();
    if let Some(p) = &job.prefs {
        new.celebrate = p.celebrate;
        new.pinned = p.pinned;
        new.display = p.display.clone();
        new.layout = p.layout;
        new.glow = p.glow;
        new.density = p.density;
        new.tour_seen = p.tour_seen;
        // An answer is never taken back: "not answered" only means that it was not known yet.
        if !p.share.is_unasked() {
            new.share = p.share;
            new.install = p.install.clone();
        }
    }
    // Without a yes no ID stays on disk, whatever was there.
    if new.share != Share::Yes {
        new.install = None;
    }
    if job.ended_recap.is_some() {
        new.recap = job.ended_recap.clone();
    }
    // Newer than that: a recap closed, or a new session begun, since the end.
    if let Some(j) = &job.session {
        new.talk = j.talk.clone();
        new.recap = j.recap.clone();
    }
    for end in &job.ends {
        // Without a store for the token, this run's tries are all there will be.
        let account = ending_account(&end.session_id);
        if let Err(e) = store.set(&account, end.token()) {
            log::warn(&format!("the end of the session is not saved: {e}"));
        } else {
            new.ending.retain(|x| x.id != end.session_id);
            new.ending.push(Ending {
                id: end.session_id.clone(),
                expires: jwt::decode(end.token()).ok().and_then(|c| c.exp),
            });
        }
    }
    // The records go to disk before any token is removed: a crash between the two would lose the end.
    let mut on_disk = parsed.then(|| old.clone());
    if !job.ends.is_empty() {
        write_changes(&mut rp, on_disk.as_ref(), &new);
        on_disk = Some(new.clone());
    }
    for end in &job.ends {
        forget_session(&mut new, store, &end.session_id);
    }
    for id in &job.settled {
        // Without a record, a session with this code is a new one: the server gave the code out again.
        if new.ending.iter().any(|x| x.id == *id) {
            forget_session(&mut new, store, id);
        }
        forget_end(&mut new, store, id);
    }
    match job.session.as_ref().map(|j| &j.session) {
        Some(Some((session, token))) => {
            // The server gave the code out again: the old session with it is gone.
            if new.ending.iter().any(|x| x.id == session.id) {
                forget_end(&mut new, store, &session.id);
            }
            if let Err(e) = save_session(&mut new, store, session, token) {
                log::warn(&format!("session not saved: {e}"));
            }
        }
        Some(None) => {
            if let Err(e) = clear_session(&mut new, store) {
                log::warn(&format!("saved session token not removed: {e}"));
            }
        }
        None => {}
    }
    write_changes(&mut rp, on_disk.as_ref(), &new);
}

/// Takes the saved session out, if it is this one.
fn forget_session(prefs: &mut Prefs, store: &dyn CredentialStore, id: &str) {
    if prefs.session.as_ref().is_some_and(|s| s.id == id) {
        if let Err(e) = clear_session(prefs, store) {
            log::warn(&format!("saved session token not removed: {e}"));
        }
        prefs.talk = None;
    }
}

/// Removes the record of an ended session and its token.
fn forget_end(prefs: &mut Prefs, store: &dyn CredentialStore, id: &str) {
    prefs.ending.retain(|x| x.id != id);
    if let Err(e) = store.delete(&ending_account(id)) {
        log::warn(&format!("token of an ended session not removed: {e}"));
    }
}

/// The ended sessions to tell the server about again, and those whose tokens have expired (the server has closed them by
/// itself). One whose token cannot be read now is in neither: another start may manage.
fn read_ends(
    files: &Files,
    store: &dyn CredentialStore,
    now: i64,
) -> (Vec<PendingEnd>, Vec<String>) {
    let (prefs, _) = read_prefs(&files.open());
    let (mut retry, mut expired) = (Vec::new(), Vec::new());
    for end in prefs.ending {
        if end.expires.is_some_and(|at| at <= now) {
            expired.push(end.id);
        } else if let Ok(Some(token)) = store.get(&ending_account(&end.id)) {
            retry.push(PendingEnd::new(end.id, token));
        }
    }
    (retry, expired)
}

/// The server has answered for an ended session. Does nothing before `install`.
pub fn settle_end(session_id: &str) {
    if let Some(s) = SAVER.get() {
        s.settle_end(session_id);
    }
}

// ---------------------------------------------------------------------------------------------
// Start-up

static SAVER: OnceLock<Saver> = OnceLock::new();

/// Where `install` reads from, for `restore`: the same files and the same credential store as the saving.
static SOURCE: OnceLock<(Files, Arc<dyn CredentialStore + Send + Sync>)> = OnceLock::new();

/// Writes what is pending, for the app to call at quit. Does nothing before `install` or in a
/// headless run.
pub fn flush() {
    if let Some(s) = SAVER.get() {
        s.flush();
    }
}

pub(crate) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// What is saved, as one `Restored`; `None` when nothing is saved. An expired token is not
/// judged here: plodo-core's machine drops it and asks for the clearing.
///
/// A new installation is restored like any other: the overlay shows nothing until the restore tells it to.
fn read_restored(files: &Files, store: &dyn CredentialStore, now: i64) -> Restored {
    let rp = files.open();
    // No file at all. A file that cannot be read is somebody's, not a new installation's: Rune has by now moved it aside, to
    // `<name>.bad`.
    let (missing, aside) = rp.path().map_or((false, false), |p| {
        let mut aside = p.as_os_str().to_owned();
        aside.push(".bad");
        (!p.exists(), std::path::Path::new(&aside).exists())
    });
    let new_installation = missing && !aside;
    let (mut prefs, parsed) = read_prefs(&rp);
    let mut recap = prefs.recap.take();
    // An ended session never comes back, whatever a crash left in the file.
    if let Some(s) = &prefs.session
        && prefs.ending.iter().any(|x| x.id == s.id)
    {
        prefs.session = None;
    }
    let saved = prefs.session.clone();
    let (session, session_lost) = match restore_session(&mut prefs, store) {
        Ok(session) => (session, None),
        Err(lost) => (None, Some(lost)),
    };
    // Gone for good: what was counted is still worth showing.
    if session_lost == Some(Lost::Gone)
        && let (Some(s), Some(talk)) = (&saved, &prefs.talk)
        && talk.session_id == s.id
    {
        recap = Recap::of(&s.options, talk.timeline.clone());
    }
    Restored {
        celebrate: prefs.celebrate,
        pinned: prefs.pinned,
        layout: prefs.layout,
        glow: prefs.glow,
        density: prefs.density,
        display: prefs.display,
        session,
        talk: prefs.talk,
        recap: recap.map(Box::new),
        session_lost,
        now,
        // Not a finite number: the clock of the app model is left as it is.
        t: f64::NAN,
        tour_seen: prefs.tour_seen,
        share: prefs.share,
        // Anything else than an ID counts as none.
        install: prefs
            .install
            .filter(|id| InstallId::parse(id.expose()).is_some()),
        new_installation,
        unreadable: !parsed || (missing && aside),
    }
}

/// [`read_restored`], or what lets the app open when that panics: the defaults, and the files left as they are (nothing
/// is asked or saved on their account).
fn read_or_default(files: &Files, store: &dyn CredentialStore, now: i64) -> Restored {
    catch_unwind(AssertUnwindSafe(|| read_restored(files, store, now))).unwrap_or_else(|_| {
        log::warn("what was saved could not be read; starting with the defaults");
        Restored {
            now,
            new_installation: false,
            unreadable: true,
            ..Restored::default()
        }
    })
}

/// Starts saving. A headless tooling run reads and writes nothing.
pub fn install(ctx: &Install) {
    if ctx.headless {
        return;
    }
    let store: Arc<dyn CredentialStore + Send + Sync> =
        Arc::new(FallbackStore::new(Box::new(RuneStore::system())));
    let files = Files::default();
    SAVER.get_or_init(|| Saver::new(files.clone(), store.clone(), MIN_INTERVAL));
    SOURCE.get_or_init(|| (files, store));
    // The handler is registered on the UI thread (the registry is thread-local).
    ctx.app.update(|_, _| {
        register(
            Group::Saving,
            Box::new(|effect, state, _| {
                if let Some(s) = SAVER.get() {
                    s.on_effect(effect, state);
                }
            }),
        );
    });
}

/// Reads what was saved and brings it to the app model. It runs after every installer that registers a handler: `update` runs
/// on the UI thread in call order, so those handlers are in place when the effects of the restore arrive.
pub fn restore(ctx: &Install) {
    let Some((files, store)) = SOURCE.get() else {
        return;
    };
    let (files, store) = (files.clone(), Arc::clone(store));
    let app = ctx.app.clone();
    let started = rune::task::spawn("plodo-restore", move || {
        // Reading blocks (file, credential store): not on the UI thread.
        let now = unix_now();
        let restored = read_or_default(&files, store.as_ref(), now);
        let (retry, expired) = read_ends(&files, store.as_ref(), now);
        for id in expired {
            settle_end(&id);
        }
        crate::net::retry_ends(retry);
        app.update(move |s, tx| crate::effects::dispatch(s, Intent::Restore(restored), tx));
    });
    if let Err(e) = started {
        log::warn(&format!("could not start the restore: {e}"));
    }
}

/// Saves these settings, with the question not asked.
#[cfg(test)]
fn save(
    saver: &Saver,
    celebrate: bool,
    pinned: bool,
    display: Option<DisplayKey>,
    layout: Layout,
    glow: bool,
    tour_seen: bool,
) {
    saver.submit_prefs(PrefsJob {
        celebrate,
        pinned,
        display,
        layout,
        glow,
        density: Density::default(),
        tour_seen,
        share: Share::Unasked,
        install: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use plodo_core::persist::FileStoreFake;
    use plodo_core::session::VoteOption;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
            let n = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let p = base.join(format!(
                "plodo-app-persist-{tag}-{}-{n}",
                std::process::id()
            ));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn files(&self) -> Files {
            Files {
                prefs_file: Some(self.0.join("prefs.json")),
            }
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn b64url(s: &str) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in s.as_bytes().chunks(3) {
            let n =
                chunk.iter().fold(0u32, |a, b| (a << 8) | u32::from(*b)) << (8 * (3 - chunk.len()));
            for i in 0..=chunk.len() {
                out.push(char::from(A[((n >> (18 - 6 * i)) & 63) as usize]));
            }
        }
        out
    }

    fn jwt(exp: i64) -> String {
        format!("e30.{}.sigsecret", b64url(&format!(r#"{{"exp":{exp}}}"#)))
    }

    fn session(count: u64) -> Session {
        Session {
            id: "sess-1".into(),
            options: vec![VoteOption {
                emoji: "\u{1F44D}".into(),
                count,
            }],
        }
    }

    fn display() -> DisplayKey {
        DisplayKey {
            name: "DP-1".into(),
            position: (-1920, 0),
            size: (1920, 1080),
        }
    }

    fn saver(
        dir: &TempDir,
        store: Arc<dyn CredentialStore + Send + Sync>,
        every: Duration,
    ) -> Saver {
        Saver::new(dir.files(), store, every)
    }

    fn file_text(dir: &TempDir) -> String {
        std::fs::read_to_string(dir.0.join("prefs.json")).unwrap_or_default()
    }

    #[test]
    fn the_talk_is_saved_and_read_back_with_the_other_settings() {
        let dir = TempDir::new("talk");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let mut timeline = plodo_core::timeline::Timeline::default();
        timeline.advance(95);
        timeline.record(0, 1);
        let talk = SavedTalk {
            session_id: "sess-1".into(),
            saved_at: 7,
            timeline,
        };
        {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            save(
                &s,
                true,
                false,
                Some(display()),
                Layout::default(),
                true,
                false,
            );
            s.submit_talk(
                Some((session(1), jwt(4_102_444_800))),
                Some(talk.clone()),
                None,
            );
            s.flush();
        }
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert!(got.celebrate, "the settings survive beside it");
        assert_eq!(got.talk, Some(talk));
        assert!(got.session.is_some());
    }

    #[test]
    fn a_new_installation_is_restored_too_so_that_the_celebration_is_shown() {
        let dir = TempDir::new("fresh");
        let store = MemoryStore::new();
        let got = read_restored(&dir.files(), &store, 0);
        assert!(got.celebrate && got.session.is_none());
        let mut state = plodo_core::app::State::default();
        let effects = plodo_core::app::apply(&mut state, plodo_core::app::Intent::Restore(got));
        assert!(
            effects.contains(&AppEffect::Overlay(plodo_core::app::OverlayCmd::Show)),
            "{effects:?}"
        );
    }

    #[test]
    fn f8_celebrate_and_display_round_trip() {
        let dir = TempDir::new("f8");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            save(
                &s,
                true,
                false,
                Some(display()),
                Layout::default(),
                true,
                false,
            );
            s.flush();
        }
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert!(got.celebrate);
        assert_eq!(got.display, Some(display()));
        assert!(got.session.is_none());
        // and off, display forgotten: the choice is kept although a new installation starts with it on
        let s = saver(&dir, store.clone(), Duration::ZERO);
        save(&s, false, false, None, Layout::default(), true, false);
        s.flush();
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert!(!got.celebrate, "switched off stays off");
        assert_eq!(got.display, None);
    }

    /// A setting that is not in the lists works until the app is closed, and nothing else notices.
    #[test]
    fn every_member_of_the_preferences_is_read_and_written() {
        // A field added to `Prefs` does not compile here until it is named, and then has to be in the lists.
        macro_rules! members {
            ($($field:ident),*) => {{
                let Prefs { $($field: _),* } = Prefs::default();
                [$(stringify!($field)),*]
            }};
        }
        for key in members!(
            celebrate, pinned, display, layout, glow, density, tour_seen, share, install, session,
            talk, window, ending, recap
        ) {
            assert!(KEYS.contains(&key), "{key} is not read");
            // `window` belongs to a later task.
            assert!(
                key == "window" || OWNED.contains(&key),
                "{key} is not written"
            );
        }
    }

    /// Waits until `what` is true: the net thread and the saver work on their own.
    fn until(what: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !what() {
            assert!(Instant::now() < end, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A net thread against `api`, whose answers to DELETEs go to the saver.
    fn net_for(api: &str, saver: &Arc<Saver>) -> crate::net::NetHandle {
        let endpoints = plodo_api::config::Endpoints {
            api: api.to_owned(),
            stream: api.to_owned(),
        };
        let saver = saver.clone();
        crate::net::start_keeping(
            &endpoints,
            "0.0.0-test",
            |_| {},
            move |id| saver.settle_end(id),
        )
        .expect("net thread")
    }

    #[test]
    fn an_end_given_offline_survives_quitting_and_is_sent_at_the_next_start() {
        use plodo_core::machine::Event;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let mock = runtime.block_on(plodo_mock::start(Default::default()));
        let mock = mock.expect("mock");
        let created = runtime
            .block_on(async {
                let endpoints = plodo_api::config::Endpoints {
                    api: mock.api_url(),
                    stream: mock.stream_url(),
                };
                let rest =
                    plodo_api::rest::RestClient::new(&endpoints, "0.0.0-test", FLUSH_TIMEOUT)?;
                rest.create_session(&[plodo_core::emoji::PALETTE[0].id.to_owned()])
                    .await
            })
            .expect("session");
        let (id, token) = (created.session_id, created.token.expose().to_owned());

        let dir = TempDir::new("end");
        let creds = TempDir::new("endc");
        let store =
            || -> Arc<dyn CredentialStore + Send + Sync> { Arc::new(FileStoreFake::new(&creds.0)) };
        {
            // Offline: nothing listens here.
            let saver = Arc::new(saver(&dir, store(), Duration::from_secs(60)));
            let mut state = State::new();
            plodo_core::app::apply(
                &mut state,
                Intent::ChooseEmoji {
                    slot: 0,
                    id: plodo_core::emoji::PALETTE[0].id.to_string(),
                },
            );
            plodo_core::app::apply(&mut state, Intent::Start);
            let ok = Event::CreateOk {
                session_id: id.clone(),
                token: token.clone(),
            };
            for effect in plodo_core::app::apply(&mut state, Intent::Session(ok)) {
                saver.on_effect(&effect, &state);
            }
            saver.flush();
            // A save of the session that still waits must not undo the end.
            saver.on_effect(&AppEffect::SaveSession, &state);
            saver.on_effect(&AppEffect::SaveSession, &state);
            for effect in plodo_core::app::apply(&mut state, Intent::EndSession { now: 0 }) {
                saver.on_effect(&effect, &state);
            }
            saver.flush();
        }
        let text = file_text(&dir);
        assert!(text.contains("\"ending\"") && text.contains(&id), "{text}");
        assert!(
            !text.contains(&token) && !text.contains("\"session\""),
            "{text}"
        );
        assert_eq!(store().get(&id).unwrap(), None);
        assert_eq!(
            store().get(&ending_account(&id)).unwrap(),
            Some(token.clone())
        );

        // The next start: nothing is brought back, and the server is told.
        assert_eq!(
            read_restored(&dir.files(), store().as_ref(), 0).session,
            None
        );
        let (retry, expired) = read_ends(&dir.files(), store().as_ref(), unix_now());
        assert_eq!((retry.len(), expired.len()), (1, 0));
        let saver = Arc::new(saver(&dir, store(), Duration::ZERO));
        let net = net_for(&mock.api_url(), &saver);
        net.retry_ends(retry);
        until(|| !file_text(&dir).contains("\"ending\""));
        net.finish(Duration::from_secs(2));
        assert_eq!(store().get(&ending_account(&id)).unwrap(), None);
        // It was that DELETE which the server answered.
        assert!(mock.control().request_log().iter().any(|r| {
            r.method == "DELETE" && r.path.ends_with(&id) && r.header("authorization").is_some()
        }));
    }

    #[test]
    fn ends_wait_side_by_side_until_answered_or_expired_and_leave_a_new_session_alone() {
        let dir = TempDir::new("ends");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let s = saver(&dir, store.clone(), Duration::ZERO);
        s.on_effect(
            &AppEffect::RememberEnd(PendingEnd::new("old-1", jwt(100))),
            &State::new(),
        );
        s.on_effect(
            &AppEffect::RememberEnd(PendingEnd::new("old-2", jwt(2_000_000_000))),
            &State::new(),
        );
        s.submit_session(Some((session(1), jwt(2_000_000_000))));
        s.flush();
        let (retry, expired) = read_ends(&dir.files(), store.as_ref(), 200);
        assert_eq!(retry, [PendingEnd::new("old-2", jwt(2_000_000_000))]);
        assert_eq!(expired, ["old-1"]);
        s.settle_end("old-1");
        s.settle_end("old-2");
        s.flush();
        assert!(!file_text(&dir).contains("old-"), "{}", file_text(&dir));
        assert_eq!(store.get(&ending_account("old-1")).unwrap(), None);
        assert_eq!(store.get(&ending_account("old-2")).unwrap(), None);
        let got = read_restored(&dir.files(), store.as_ref(), 200);
        assert_eq!(got.session.map(|(s, _)| s.id).as_deref(), Some("sess-1"));
    }

    #[test]
    fn a_late_answer_for_an_old_end_leaves_a_new_session_with_the_same_code() {
        let dir = TempDir::new("reuse");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let s = saver(&dir, store.clone(), Duration::ZERO);
        let old = PendingEnd::new("sess-1", jwt(2_000_000_000));
        s.on_effect(&AppEffect::RememberEnd(old), &State::new());
        s.submit_session(Some((session(1), jwt(2_000_000_001))));
        s.flush();
        s.settle_end("sess-1");
        s.flush();
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!(got.session.map(|(_, t)| t), Some(jwt(2_000_000_001)));
    }

    /// Fails the test when a token is removed before the end is on disk.
    struct WrittenFirst(MemoryStore, PathBuf, AtomicBool);

    impl CredentialStore for WrittenFirst {
        fn get(&self, id: &str) -> Result<Option<String>, StoreError> {
            self.0.get(id)
        }
        fn set(&self, id: &str, token: &str) -> Result<(), StoreError> {
            self.0.set(id, token)
        }
        fn delete(&self, id: &str) -> Result<(), StoreError> {
            let text = std::fs::read_to_string(&self.1).unwrap_or_default();
            if id == "sess-1" && !text.contains("\"ending\"") {
                self.2.store(true, Ordering::Relaxed);
            }
            self.0.delete(id)
        }
    }

    #[test]
    fn the_end_is_on_disk_before_the_token_of_its_session_is_removed() {
        let dir = TempDir::new("order");
        let store = Arc::new(WrittenFirst(
            MemoryStore::new(),
            dir.0.join("prefs.json"),
            AtomicBool::new(false),
        ));
        let s = saver(&dir, store.clone(), Duration::ZERO);
        s.submit_session(Some((session(1), jwt(2_000_000_000))));
        s.flush();
        let end = PendingEnd::new("sess-1", jwt(2_000_000_000));
        s.on_effect(&AppEffect::RememberEnd(end), &State::new());
        s.flush();
        assert_eq!(store.get("sess-1").unwrap(), None, "removed");
        assert!(!store.2.load(Ordering::Relaxed), "removed too early");
    }

    #[test]
    fn the_number_of_reactions_on_screen_survives_a_restart() {
        let dir = TempDir::new("density");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            let mut state = State::new();
            state.density = Density::Calm;
            s.on_effect(&AppEffect::SavePrefs, &state);
            s.flush();
        }
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!(got.density, Density::Calm);
    }

    #[test]
    fn the_recap_survives_a_restart_until_it_is_closed_and_is_made_when_the_token_is_gone() {
        let dir = TempDir::new("recap");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let recap = Recap {
            options: vec![("\u{1F44D}".into(), 3)],
            timeline: Default::default(),
        };
        let mut state = State::new();
        state.recap = Some(recap.clone());
        let save = |state: &State| {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            s.on_effect(&AppEffect::SaveSession, state);
            s.flush();
        };
        save(&state);
        assert_eq!(
            read_restored(&dir.files(), store.as_ref(), 0).recap,
            Some(Box::new(recap.clone()))
        );
        let fx = plodo_core::app::apply(&mut state, Intent::CloseRecap);
        assert_eq!(fx, [AppEffect::SaveSession]);
        save(&state);
        assert_eq!(read_restored(&dir.files(), store.as_ref(), 0).recap, None);

        // A running session whose token the store no longer has.
        {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            let talk = SavedTalk {
                session_id: "sess-1".into(),
                saved_at: 0,
                timeline: Default::default(),
            };
            s.submit_talk(Some((session(3), jwt(2_000_000_000))), Some(talk), None);
            s.flush();
        }
        store.delete("sess-1").unwrap();
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!(got.session_lost, Some(Lost::Gone));
        assert_eq!(got.recap.map(|r| r.options[0].1), Some(3));
    }

    #[test]
    fn the_recap_is_written_with_the_end_that_made_it() {
        let dir = TempDir::new("recap-end");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let mut state = State::new();
        state.recap = Some(Recap {
            options: vec![("\u{1F44D}".into(), 1)],
            timeline: Default::default(),
        });
        let s = saver(&dir, store.clone(), Duration::ZERO);
        // As if the app crashed before the `SaveSession` that follows was written.
        let end = PendingEnd::new("sess-1", jwt(2_000_000_000));
        s.on_effect(&AppEffect::RememberEnd(end), &state);
        s.flush();
        assert_eq!(
            read_restored(&dir.files(), store.as_ref(), 0).recap,
            state.recap.map(Box::new)
        );
    }

    #[test]
    fn a_save_still_waiting_does_not_take_the_recap_of_an_end_away() {
        let dir = TempDir::new("recap-waiting");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let s = saver(&dir, store.clone(), Duration::from_secs(60));
        let token = jwt(2_000_000_000);
        let session = session(1);
        let session = Session {
            id: "sess-1".into(),
            ..session
        };
        s.submit_talk(Some((session, token.clone())), None, None);
        let recap = Recap {
            options: vec![("\u{1F44D}".into(), 1)],
            timeline: Default::default(),
        };
        s.submit_end(PendingEnd::new("sess-1", token), Some(recap.clone()));
        s.flush();
        assert_eq!(
            read_restored(&dir.files(), store.as_ref(), 0).recap,
            Some(Box::new(recap))
        );
    }

    #[test]
    fn layout_and_glow_survive_a_restart() {
        let dir = TempDir::new("look");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        {
            let s = saver(&dir, store.clone(), Duration::ZERO);
            // The glow switched off: it is on by default, so this is the choice that has to be kept.
            save(&s, false, false, None, Layout::FullWidth, false, false);
            s.flush();
        }
        assert!(
            file_text(&dir).contains("\"layout\": \"full-width\""),
            "{}",
            file_text(&dir)
        );
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!((got.layout, got.glow), (Layout::FullWidth, false));
        // And back to the default look.
        let s = saver(&dir, store.clone(), Duration::ZERO);
        save(&s, false, false, None, Layout::default(), true, false);
        s.flush();
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!((got.layout, got.glow), (Layout::default(), true));
    }

    #[test]
    fn f14_session_with_token_survives_a_restart_and_an_expired_one_is_dropped() {
        let dir = TempDir::new("f14");
        let creds = TempDir::new("f14c");
        let live = jwt(2_000_000_000);
        {
            let store: Arc<dyn CredentialStore + Send + Sync> =
                Arc::new(FileStoreFake::new(&creds.0));
            let s = saver(&dir, store, Duration::ZERO);
            s.submit_session(Some((session(3), live.clone())));
            s.flush();
        }
        // "restart": new objects over the same folders
        let store = FileStoreFake::new(&creds.0);
        let got = read_restored(&dir.files(), &store, 1_700_000_000);
        assert_eq!(got.session, Some((session(3), live)));

        // The app model drops an expired token and asks for the clearing.
        let mut state = State::new();
        let mut r = read_restored(&dir.files(), &store, 1_700_000_000);
        r.session = Some((session(3), jwt(1_000)));
        let fx = plodo_core::app::apply(&mut state, Intent::Restore(r));
        assert!(state.session().is_none());
        assert!(fx.contains(&AppEffect::SaveSession));
        // the clearing removes the file part and the token
        let s = saver(&dir, Arc::new(FileStoreFake::new(&creds.0)), Duration::ZERO);
        s.on_effect(&AppEffect::SaveSession, &state);
        s.flush();
        assert!(read_restored(&dir.files(), &store, 0).session.is_none());
        assert_eq!(store.get("sess-1").unwrap(), None);
    }

    #[test]
    fn a_session_whose_token_is_gone_is_told_once() {
        let dir = TempDir::new("gone");
        let creds = TempDir::new("gonec");
        let store = FileStoreFake::new(&creds.0);
        let s = saver(&dir, Arc::new(FileStoreFake::new(&creds.0)), Duration::ZERO);
        s.submit_session(Some((session(3), jwt(2_000_000_000))));
        s.flush();
        store.delete("sess-1").unwrap();
        let r = read_restored(&dir.files(), &store, 0);
        assert_eq!(r.session_lost, Some(plodo_core::persist::Lost::Gone));

        let mut state = State::new();
        for effect in plodo_core::app::apply(&mut state, Intent::Restore(r)) {
            s.on_effect(&effect, &state);
        }
        s.flush();
        assert_eq!(read_restored(&dir.files(), &store, 0).session_lost, None);
    }

    #[test]
    fn b13_token_is_not_in_the_preferences_file() {
        let dir = TempDir::new("b13");
        let creds = TempDir::new("b13c");
        let token = jwt(2_000_000_000);
        let s = saver(&dir, Arc::new(FileStoreFake::new(&creds.0)), Duration::ZERO);
        save(
            &s,
            true,
            false,
            Some(display()),
            Layout::default(),
            false,
            false,
        );
        s.submit_session(Some((session(1), token.clone())));
        s.flush();
        let text = file_text(&dir);
        assert!(
            text.contains("sess-1"),
            "the session itself is saved: {text}"
        );
        assert!(
            !text.contains(&token) && !text.contains("sigsecret"),
            "{text}"
        );
        assert!(!text.to_lowercase().contains("token"), "{text}");
    }

    /// Panics on the first call, then works as a store that keeps nothing.
    #[derive(Default)]
    struct Crashing(AtomicBool);
    impl Crashing {
        fn crash_once(&self) {
            assert!(self.0.swap(true, Ordering::SeqCst), "boom in the store");
        }
    }
    impl CredentialStore for Crashing {
        fn get(&self, _: &str) -> Result<Option<String>, StoreError> {
            self.crash_once();
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), StoreError> {
            self.crash_once();
            Ok(())
        }
        fn delete(&self, _: &str) -> Result<(), StoreError> {
            self.crash_once();
            Ok(())
        }
    }

    #[test]
    fn persist_a_panic_while_writing_does_not_end_the_saving() {
        let dir = TempDir::new("crash");
        let saver = Saver::new(dir.files(), Arc::new(Crashing::default()), Duration::ZERO);
        saver.submit_session(Some((session(1), jwt(i64::MAX / 2))));
        saver.flush();
        saver.submit_session(Some((session(2), jwt(i64::MAX / 2))));
        saver.flush();
        assert_eq!(saver.writes(), 2, "both rounds ended");
    }

    #[test]
    fn persist_a_panic_while_reading_still_lets_the_app_open() {
        let dir = TempDir::new("crash-read");
        let saver = Saver::new(
            dir.files(),
            Arc::new(MemoryStore::default()),
            Duration::ZERO,
        );
        saver.submit_session(Some((session(1), jwt(i64::MAX / 2))));
        saver.flush();
        let got = read_or_default(&dir.files(), &Crashing::default(), 7);
        assert!(got.unreadable && !got.new_installation && got.session.is_none());
        assert_eq!(got.now, 7);
    }

    #[test]
    fn persist_corrupt_file_gives_defaults() {
        let dir = TempDir::new("bad");
        std::fs::write(dir.0.join("prefs.json"), "{ this is not json").unwrap();
        let store = MemoryStore::new();
        assert!(read_restored(&dir.files(), &store, 0).celebrate);
        // a wrong type in a key is defaults too, not an error
        std::fs::write(
            dir.0.join("prefs.json"),
            r#"{"celebrate":"yes","session":5}"#,
        )
        .unwrap();
        let got = read_restored(&dir.files(), &store, 0);
        assert!(got.celebrate && got.session.is_none());
        // and saving afterwards works
        let s = saver(&dir, Arc::new(MemoryStore::new()), Duration::ZERO);
        save(&s, false, false, None, Layout::default(), false, false);
        s.flush();
        assert!(!read_restored(&dir.files(), &store, 0).celebrate);
    }

    #[test]
    fn persist_window_key_is_left_alone() {
        let dir = TempDir::new("win");
        std::fs::write(
            dir.0.join("prefs.json"),
            r#"{"window":{"position":[1,2],"size":[3,4]}}"#,
        )
        .unwrap();
        let s = saver(&dir, Arc::new(MemoryStore::new()), Duration::ZERO);
        save(&s, true, false, None, Layout::default(), false, false);
        s.flush();
        assert!(file_text(&dir).contains("window"));
    }

    #[test]
    fn persist_ten_quick_session_saves_give_one_or_two_writes() {
        let dir = TempDir::new("burst");
        let creds = TempDir::new("burstc");
        let store = Arc::new(FileStoreFake::new(&creds.0));
        let s = saver(&dir, store.clone(), Duration::from_millis(400));
        let token = jwt(2_000_000_000);
        for n in 0..10 {
            s.submit_session(Some((session(n), token.clone())));
        }
        s.flush();
        assert!(s.writes() <= 2, "writes: {}", s.writes());
        let got = read_restored(&dir.files(), store.as_ref(), 0);
        assert_eq!(got.session.unwrap().0, session(9), "the newest state wins");
    }

    #[test]
    fn persist_save_effects_take_the_state_at_once() {
        let dir = TempDir::new("fx");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(MemoryStore::new());
        let s = saver(&dir, store.clone(), Duration::ZERO);
        let mut state = State::new();
        let _ = plodo_core::app::apply(&mut state, Intent::SetCelebrate(false));
        s.on_effect(&AppEffect::SavePrefs, &state);
        s.flush();
        assert!(!read_restored(&dir.files(), store.as_ref(), 0).celebrate);
    }

    struct Down;
    impl CredentialStore for Down {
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

    #[test]
    fn persist_unavailable_store_falls_back_to_memory_and_keeps_no_session_in_the_file() {
        let dir = TempDir::new("down");
        let store = Arc::new(FallbackStore::new(Box::new(Down)));
        let s = saver(&dir, store.clone(), Duration::ZERO);
        save(&s, true, false, None, Layout::default(), false, false);
        s.submit_session(Some((session(2), jwt(2_000_000_000))));
        s.flush();
        // this run still has the token in memory
        assert!(store.get("sess-1").unwrap().is_some());
        // but the file holds no session: after a restart there is nothing stale to clear
        let text = file_text(&dir);
        assert!(!text.contains("sess-1"), "{text}");
        let fresh = FallbackStore::new(Box::new(Down));
        let got = read_restored(&dir.files(), &fresh, 0);
        assert!(got.celebrate && got.session.is_none());
    }

    #[test]
    fn persist_rune_store_round_trip_over_a_memory_credential_store() {
        let store = RuneStore::over(Credentials::memory());
        assert_eq!(store.get("a").unwrap(), None);
        store.set("a", "tok").unwrap();
        assert_eq!(store.get("a").unwrap().as_deref(), Some("tok"));
        store.delete("a").unwrap();
        store.delete("a").unwrap();
        assert_eq!(store.get("a").unwrap(), None);
    }
}

#[cfg(test)]
mod tour_tests {
    use super::*;
    use plodo_core::persist::FileStoreFake;

    const INSTALL: &str = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";

    fn files(name: &str) -> Files {
        let dir = std::env::temp_dir().join(format!("plodo-tour-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Files {
            prefs_file: Some(dir.join("prefs.json")),
        }
    }

    #[test]
    fn only_a_missing_file_is_a_new_installation() {
        let fresh = files("fresh");
        let store = FileStoreFake::new(fresh.prefs_file.as_ref().unwrap().parent().unwrap());
        assert!(read_restored(&fresh, &store, 0).new_installation);
        for (name, text) in [("old", "{}"), ("broken", "not json")] {
            let f = files(name);
            std::fs::write(f.prefs_file.as_ref().unwrap(), text).unwrap();
            assert!(!read_restored(&f, &store, 0).new_installation, "{name}");
        }
    }

    #[test]
    fn the_seen_tour_is_saved_and_kept() {
        let dir = files("seen");
        let store: Arc<dyn CredentialStore + Send + Sync> = Arc::new(FileStoreFake::new(
            dir.prefs_file.as_ref().unwrap().parent().unwrap(),
        ));
        let saver = Saver::new(dir.clone(), store.clone(), MIN_INTERVAL);
        save(&saver, true, false, None, Layout::default(), true, true);
        saver.flush();
        let got = read_restored(&dir, store.as_ref(), 0);
        assert!(got.tour_seen && !got.new_installation);
    }

    /// Starts over from what is on disk.
    fn restart(files: &Files) -> (State, Vec<AppEffect>) {
        let mut s = State::new();
        let store = MemoryStore::new();
        let fx = plodo_core::app::apply(
            &mut s,
            Intent::Restore(read_restored(files, &store, 1_000_000)),
        );
        (s, fx)
    }

    /// Carries out the saving of `fx`, as the handler does.
    fn carry_out(saver: &Saver, s: &State, fx: &[AppEffect]) {
        for e in fx {
            saver.on_effect(e, s);
        }
        saver.flush();
    }

    #[test]
    fn quitting_on_the_question_is_not_asked_again() {
        let f = files("quit-on-question");
        let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
        let (mut s, fx) = restart(&f);
        carry_out(&saver, &s, &fx);
        let text = || std::fs::read_to_string(f.prefs_file.as_ref().unwrap()).unwrap();
        assert!(!text().contains("share"), "nothing before the question");
        let fx = plodo_core::app::apply(&mut s, Intent::SkipTour);
        carry_out(&saver, &s, &fx);
        assert!(s.asking() && s.share == Share::Unasked);

        let (s, fx) = restart(&f);
        assert_eq!((s.share, s.tour), (Share::No, None));
        assert!(!fx.contains(&AppEffect::ShowTourWindow), "{fx:?}");
    }

    #[test]
    fn the_answer_is_saved_and_kept() {
        let f = files("answer");
        let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
        let (mut s, _) = restart(&f);
        for (on, share) in [(true, Share::Yes), (false, Share::No), (true, Share::Yes)] {
            let fx = plodo_core::app::apply(&mut s, Intent::SetShare(on));
            // As `dispatch` does before it carries the effects out.
            plodo_core::app::apply(&mut s, Intent::InstallId(Some(INSTALL.into())));
            carry_out(&saver, &s, &fx);
            let (again, fx) = restart(&f);
            assert_eq!(again.share, share);
            assert_eq!(again.install_id(), on.then_some(INSTALL));
            assert!(!fx.contains(&AppEffect::SavePrefs), "nothing to put right");
            let text = std::fs::read_to_string(f.prefs_file.as_ref().unwrap()).unwrap();
            assert_eq!(text.contains(INSTALL), on, "{text}");
        }
        // Another setting saved later does not touch it.
        let fx = plodo_core::app::apply(&mut s, Intent::SetGlow(false));
        carry_out(&saver, &s, &fx);
        let again = restart(&f).0;
        assert_eq!(
            (again.share, again.install_id()),
            (Share::Yes, Some(INSTALL))
        );
    }

    /// The answer and the ID are written one after the other. Whatever a crash in between leaves, nothing is shared after it, and
    /// no ID stays behind.
    #[test]
    fn half_an_answer_on_disk_is_a_no() {
        for (name, text, share) in [
            ("yes-alone", r#"{"share":"yes"}"#.to_string(), Share::No),
            (
                "yes-and-junk",
                r#"{"share":"yes","install":"Lars's Mac"}"#.to_string(),
                Share::No,
            ),
            (
                "no-with-id",
                format!(r#"{{"share":"no","install":"{INSTALL}"}}"#),
                Share::No,
            ),
        ] {
            let f = files(name);
            let path = f.prefs_file.as_ref().unwrap();
            std::fs::write(path, text).unwrap();
            let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
            let (s, fx) = restart(&f);
            assert_eq!((s.share, s.install_id()), (share, None), "{name}");
            carry_out(&saver, &s, &fx);
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains("install"), "{name}: {text}");
            assert!(text.contains(r#""share": "no""#), "{name}: {text}");
        }
    }

    /// Never an ID on disk whose answer is not a yes for longer than it takes to write the next value.
    #[test]
    fn a_yes_is_written_after_its_id_and_a_no_before_it_goes() {
        assert_eq!(write_order(Share::Yes)[0], "install");
        for share in [Share::No, Share::Unasked] {
            assert_eq!(write_order(share).last(), Some(&"install"));
        }
        for share in [Share::No, Share::Yes] {
            let mut all = write_order(share);
            all.sort_unstable();
            let mut owned = OWNED.to_vec();
            owned.sort_unstable();
            assert_eq!(all, owned);
        }
    }

    #[test]
    fn closing_the_guide_before_the_question_asks_at_the_next_start() {
        let f = files("closed-early");
        let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
        let (mut s, fx) = restart(&f);
        carry_out(&saver, &s, &fx);
        let fx = plodo_core::app::apply(&mut s, Intent::EndTour);
        carry_out(&saver, &s, &fx);
        assert_eq!(s.tour, None);
        let (s, fx) = restart(&f);
        assert!(s.asking());
        assert!(fx.contains(&AppEffect::ShowTourWindow));
    }

    /// One value this version does not know (a downgrade, a hand edit) makes the whole file unreadable to the app.
    #[test]
    fn an_unreadable_settings_file_is_not_asked_about_nor_written_at_start() {
        let yes = format!(r#""share":"yes","install":"{INSTALL}","#);
        for (name, share, want) in [
            ("bad-no", r#""share":"no","#, Share::No),
            ("bad-yes", yes.as_str(), Share::Yes),
            ("bad-id", r#""share":"yes","install":5,"#, Share::No),
            ("bad-unasked", "", Share::Unasked),
            ("bad-share", r#""share":"maybe","#, Share::Unasked),
        ] {
            let f = files(name);
            let path = f.prefs_file.as_ref().unwrap();
            let text = format!(
                r#"{{"celebrate":false,"glow":false,"pinned":true,"layout":"diagonal",{share}"tour_seen":true,"session":{{"id":"sess-1","options":[]}}}}"#
            );
            std::fs::write(path, &text).unwrap();
            let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
            let (mut s, fx) = restart(&f);
            carry_out(&saver, &s, &fx);
            assert_eq!((s.share, s.tour), (want, None), "{name}");
            assert_eq!(std::fs::read_to_string(path).unwrap(), text, "{name}");
            // A setting changed later replaces the file, and keeps the answer.
            let fx = plodo_core::app::apply(&mut s, Intent::SetGlow(false));
            carry_out(&saver, &s, &fx);
            assert_eq!(read_restored(&f, &MemoryStore::new(), 0).share, want);
        }
    }

    #[test]
    fn a_file_moved_aside_is_not_asked_about() {
        let f = files("aside");
        std::fs::write(f.prefs_file.as_ref().unwrap(), "not json").unwrap();
        let (s, fx) = restart(&f);
        assert_eq!(s.tour, None);
        assert!(!fx.contains(&AppEffect::SavePrefs));
    }

    #[test]
    fn a_setting_saved_before_the_restore_keeps_the_saved_answer() {
        let f = files("early-save");
        let yes = format!(r#"{{"share":"yes","install":"{INSTALL}"}}"#);
        for (text, share) in [(r#"{"share":"no"}"#, Share::No), (&yes, Share::Yes)] {
            std::fs::write(f.prefs_file.as_ref().unwrap(), text).unwrap();
            let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
            let mut s = State::new();
            let fx = plodo_core::app::apply(&mut s, Intent::SetGlow(false));
            carry_out(&saver, &s, &fx);
            assert_eq!(restart(&f).0.share, share);
        }
        // An ID left behind beside a no goes with the first write, whatever that is for.
        let left = format!(r#"{{"share":"no","install":"{INSTALL}"}}"#);
        std::fs::write(f.prefs_file.as_ref().unwrap(), left).unwrap();
        let saver = Saver::new(f.clone(), Arc::new(MemoryStore::new()), MIN_INTERVAL);
        let mut s = State::new();
        let fx = plodo_core::app::apply(&mut s, Intent::SetGlow(false));
        carry_out(&saver, &s, &fx);
        let text = std::fs::read_to_string(f.prefs_file.as_ref().unwrap()).unwrap();
        assert!(!text.contains(INSTALL), "{text}");
    }
}
