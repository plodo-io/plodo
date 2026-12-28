//! Usage data through the real app: the real screens and `dispatch`, the real net thread, and the stub on this machine as the
//! server. What reaches the server is read from the stub's request log.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use plodo_api::config::Endpoints;
use plodo_app::effects::{Group, dispatch, register};
use plodo_app::net::{self, NetHandle};
use plodo_app::persist::{Files, Saver};
use plodo_app::{CONTENT, build_app};
use plodo_core::app::{DisplayInfo, Intent, Link, Restored, Route, Share, State};
use plodo_core::layout::Layout;
use plodo_core::machine::{Event, Phase};
use plodo_core::persist::MemoryStore;
use plodo_mock::{LoggedRequest, MockHandle, RestFault, RestRoute};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::Value;

const ID: &str = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";
const WAIT: Duration = Duration::from_secs(10);
/// As at quit.
const QUIT: Duration = Duration::from_secs(2);

/// The app with its net thread, its saving into a folder of the test, and the server.
struct Rig {
    rt: Runtime<State>,
    net: NetHandle,
    saver: Rc<Saver>,
    file: PathBuf,
    mock: MockHandle,
    server: tokio::runtime::Runtime,
    events: std::sync::mpsc::Receiver<Event>,
}

impl Rig {
    fn new(name: &str) -> Self {
        let server = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let mock = server
            .block_on(plodo_mock::start(plodo_mock::Config::default()))
            .unwrap();
        let endpoints = Endpoints {
            api: mock.api_url(),
            stream: mock.stream_url(),
        };
        let (tx, events) = std::sync::mpsc::channel();
        let net = net::start(&endpoints, "2.0.0-test", move |e| {
            let _ = tx.send(e);
        })
        .unwrap();
        let dir = std::env::temp_dir().join(format!("plodo-usage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("prefs.json");
        let files = Files {
            prefs_file: Some(file.clone()),
        };
        let saver = Rc::new(Saver::new(
            files,
            Arc::new(MemoryStore::new()),
            Duration::ZERO,
        ));
        net.connect();
        register(Group::Overlay, Box::new(|_, _, _| {}));
        let saving = saver.clone();
        register(
            Group::Saving,
            Box::new(move |effect, state, _| saving.on_effect(effect, state)),
        );
        let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
        rt.frame(0.0);
        Self {
            rt,
            net,
            saver,
            file,
            mock,
            server,
            events,
        }
    }

    fn feed(&mut self, intent: Intent) {
        self.rt.update(|s, tx| dispatch(s, intent, tx));
        self.rt.frame(1.0 / 60.0);
        self.rt.settle_all();
    }

    fn click(&mut self, key: &str) {
        self.rt.click(key);
        self.rt.frame(1.0 / 60.0);
        self.rt.settle_all();
        self.rt.frame(1.0 / 60.0);
    }

    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        self.rt.frame(1.0 / 60.0);
    }

    fn start(&mut self, share: Share, new_installation: bool) {
        self.feed(Intent::Restore(Restored {
            share,
            install: (share == Share::Yes).then(|| ID.into()),
            new_installation,
            tour_seen: !new_installation,
            now: 1_798_000_000,
            ..Restored::default()
        }));
        self.feed(Intent::RevealTour);
        self.feed(Intent::DisplaysChanged(vec![DisplayInfo {
            name: "Primary".into(),
            title: None,
            position: (0, 0),
            size: (2560, 1440),
            scale: 1.0,
            primary: true,
        }]));
    }

    /// Passes the network's events on until `done`.
    fn pump(&mut self, what: &str, done: impl Fn(&State) -> bool) {
        let end = Instant::now() + WAIT;
        while !done(&self.rt.state) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            if let Ok(e) = self.events.recv_timeout(Duration::from_millis(10)) {
                self.feed(Intent::Session(e));
            }
        }
    }

    /// A session from its first press to its end, with something to count in every part.
    fn talk(&mut self) {
        self.feed(Intent::GoTab(Route::Setup));
        self.feed(Intent::SetLayout(Layout::AllSides));
        self.feed(Intent::SetLayout(Layout::FullWidth));
        self.feed(Intent::OpenLink(Link::Issue));
        self.feed(Intent::ChooseEmoji {
            slot: 0,
            id: plodo_core::emoji::PALETTE[0].id.to_string(),
        });
        self.feed(Intent::Start);
        self.pump("the session", |s| s.session().is_some());
        self.feed(Intent::CopySessionId);
        self.feed(Intent::EndSession { now: 0 });
        self.pump("its end", |s| s.machine.phase() == Phase::NoSession);
    }

    fn quit(&self) {
        self.saver.flush();
        self.net.usage().flush(QUIT);
    }

    fn log(&self) -> Vec<LoggedRequest> {
        self.mock.control().request_log()
    }

    fn sent(&self) -> Vec<Value> {
        self.log()
            .iter()
            .filter(|r| r.path == "/v1/app/events")
            .map(|r| serde_json::from_slice(&r.body).unwrap())
            .collect()
    }

    fn sent_names(&self) -> Vec<String> {
        self.sent()
            .iter()
            .flat_map(|b| b["events"].as_array().unwrap().clone())
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect()
    }

    /// The installation IDs that came with session creations.
    fn created_with(&self) -> Vec<Option<String>> {
        self.log()
            .iter()
            .filter(|r| r.method == "POST" && r.path == "/v1/sessions")
            .map(|r| r.header("x-install-token").map(str::to_string))
            .collect()
    }

    /// The requests that took the ID off a session: the path, and the token.
    fn unlinked(&self) -> Vec<(String, String)> {
        self.log()
            .iter()
            .filter(|r| r.method == "DELETE" && r.path.ends_with("/install"))
            .map(|r| {
                assert_eq!(r.header("x-install-token"), None);
                let token = r.header("authorization").unwrap().to_string();
                (r.path.clone(), token)
            })
            .collect()
    }

    /// Waits for `n` of them, and a little longer for one too many.
    fn wait_unlinked(&mut self, n: usize) -> Vec<(String, String)> {
        let end = Instant::now() + WAIT;
        while self.unlinked().len() < n {
            assert!(Instant::now() < end, "{} of {n}", self.unlinked().len());
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        while let Ok(e) = self.events.try_recv() {
            self.feed(Intent::Session(e));
        }
        assert_eq!(self.unlinked().len(), n);
        self.unlinked()
    }

    fn begin(&mut self) {
        self.feed(Intent::ChooseEmoji {
            slot: 0,
            id: plodo_core::emoji::PALETTE[0].id.to_string(),
        });
        self.feed(Intent::Start);
    }

    /// The path and the token that belong to the running session.
    fn own(&self) -> (String, String) {
        let m = &self.rt.state.machine;
        (
            format!("/v1/sessions/{}/install", m.session().unwrap().id),
            format!("Bearer {}", m.token().unwrap()),
        )
    }

    fn undisturbed(&self) {
        assert_eq!(self.rt.state.machine.phase(), Phase::Active);
        assert!(self.rt.state.notice().is_none());
    }

    fn file(&self) -> Value {
        self.saver.flush();
        let text = std::fs::read_to_string(&self.file).unwrap_or_else(|_| "{}".into());
        serde_json::from_str(&text).unwrap()
    }

    fn end(self) {
        self.net.shutdown();
        self.server.block_on(self.mock.shutdown());
        let _ = std::fs::remove_dir_all(self.file.parent().unwrap());
    }
}

#[test]
fn no_request_without_a_yes() {
    // Not answered (the guide closed before the question), a saved no, and a no to the question.
    for (name, share, by_question) in [
        ("unasked", Share::Unasked, false),
        ("no", Share::No, false),
        ("said-no", Share::Unasked, true),
    ] {
        let mut r = Rig::new(name);
        r.start(share, share == Share::Unasked);
        if by_question {
            r.click("tour-skip");
            assert!(r.rt.state.asking());
            r.click("question-no");
            assert_eq!(r.rt.state.share, Share::No);
        } else {
            r.feed(Intent::EndTour);
        }
        r.talk();
        r.quit();
        assert_eq!(r.sent(), [] as [Value; 0], "{name}");
        assert_eq!(r.created_with(), [None], "{name}");
        assert_eq!(r.rt.state.install_id(), None);
        assert_eq!(r.file().get("install"), None, "{name}: nor kept");
        for request in r.log() {
            assert_eq!(request.header("x-install-token"), None);
        }
        r.end();
    }
}

#[test]
fn a_yes_shares_from_there_on_and_a_no_ends_it() {
    let mut r = Rig::new("yes");
    r.start(Share::Unasked, true);
    r.click("tour-skip");
    r.click("question-yes");
    let id =
        r.rt.state
            .install_id()
            .expect("made at the yes")
            .to_string();
    let file = r.file();
    assert_eq!(
        (&file["share"], &file["install"]),
        (&"yes".into(), &id.clone().into())
    );
    r.talk();
    r.quit();
    let names = r.sent_names();
    for name in [
        "app_opened",
        "tour_done",
        "setting_changed",
        "link_opened",
        "invite_used",
    ] {
        assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
    }
    let sent = r.sent();
    for body in &sent {
        assert_eq!(body["install"], id);
        assert_eq!(body["app_version"], "2.0.0-test");
        let os = if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(windows) {
            "windows"
        } else {
            "linux"
        };
        assert_eq!(body["os"], os);
        let channel = if cfg!(feature = "self-update") {
            "direct"
        } else {
            "store"
        };
        assert_eq!(body["channel"], channel);
        let version = body["os_version"].as_str().unwrap();
        let (major, minor) = version.split_once('.').unwrap();
        assert!(major.parse::<u32>().unwrap() > 0, "{version}");
        minor.parse::<u32>().unwrap();
        for event in body["events"].as_array().unwrap() {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            assert!(now - event["at"].as_u64().unwrap() < 60, "{event}");
        }
    }
    assert_eq!(r.created_with(), [Some(id.clone())]);

    // Off again: the header and the ID on disk go with it. (The sender has ended with `quit`; the test below is about it.)
    r.feed(Intent::SetShare(false));
    r.talk();
    assert_eq!(r.created_with().last(), Some(&None));
    let file = r.file();
    assert_eq!((&file["share"], file.get("install")), (&"no".into(), None));

    // And on: another ID.
    r.feed(Intent::SetShare(true));
    let next = r.rt.state.install_id().unwrap().to_string();
    assert_ne!(next, id);
    assert_eq!(r.file()["install"], next);
    r.end();
}

/// Events wait for their turn when the answer changes: they are never sent, nor is anything after them, by a sender that is still
/// at work.
#[test]
fn nothing_is_sent_after_a_no() {
    let mut r = Rig::new("yes-then-no");
    r.start(Share::Yes, false);
    let end = Instant::now() + WAIT;
    while r.sent().is_empty() {
        assert!(Instant::now() < end, "the first event goes at once");
        std::thread::sleep(Duration::from_millis(5));
    }
    r.feed(Intent::SetGlow(false));
    r.feed(Intent::SetShare(false));
    r.talk();
    r.quit();
    assert_eq!(r.sent_names(), ["app_opened"]);
    // It was alive all the time: a new yes is told, under a new ID, and only what came after it.
    r.feed(Intent::SetShare(true));
    r.quit();
    assert_eq!(r.sent_names(), ["app_opened", "app_opened"]);
    assert_ne!(r.sent()[1]["install"], ID);
    r.end();
}

#[test]
fn a_saved_yes_shares_from_the_start() {
    let mut r = Rig::new("saved-yes");
    r.start(Share::Yes, false);
    r.talk();
    r.quit();
    assert_eq!(r.created_with(), [Some(ID.to_string())]);
    assert_eq!(r.sent()[0]["install"], ID);
    assert_eq!(r.sent_names()[0], "app_opened");
    r.end();
}

/// The server refuses every event: the talk goes as it does without them, and the presenter sees nothing of it.
#[test]
fn a_failing_events_endpoint_changes_nothing() {
    for status in [500, 429] {
        let mut r = Rig::new(&format!("failing-{status}"));
        r.mock
            .control()
            .fail_rest(RestRoute::Events, 100, RestFault::problem(status));
        r.start(Share::Yes, false);
        r.talk();
        assert!(r.rt.state.notice().is_none());
        r.quit();
        assert!(!r.sent().is_empty());
        assert_eq!(r.rt.state.machine.phase(), Phase::NoSession);
        r.end();
    }
}

/// `Copy` in Settings puts the ID on the clipboard and nowhere else.
#[test]
fn the_id_can_be_copied_from_the_settings() {
    let mut r = Rig::new("copy");
    r.start(Share::Yes, false);
    r.feed(Intent::GoTab(Route::Settings));
    // It is below the fold: by keyboard, which scrolls it in.
    for _ in 0..40 {
        let focused = r.rt.elements().into_iter().find(|e| e.focused);
        if focused.and_then(|e| e.key).as_deref() == Some("settings-install-copy") {
            break;
        }
        r.press(Key::Tab);
    }
    r.press(Key::Enter);
    assert_eq!(r.rt.take_copy_request().as_deref(), Some(ID));
    r.quit();
    assert_eq!(r.sent_names(), ["app_opened"], "not an event");
    r.end();
}

/// The server is told, whatever it answers first, and the session does not notice.
#[test]
fn a_no_during_a_session_takes_the_id_off_it() {
    let mut r = Rig::new("unlink");
    r.mock
        .control()
        .fail_rest(RestRoute::Install, 1, RestFault::problem(500));
    r.start(Share::Yes, false);
    r.begin();
    r.pump("the session", |s| s.session().is_some());
    assert_eq!(r.unlinked(), []);
    r.feed(Intent::SetShare(false));
    r.wait_unlinked(1);
    r.undisturbed();
    let own = r.own();
    assert_eq!(r.wait_unlinked(2), [own.clone(), own], "tried again");
    r.undisturbed();
    r.end();
}

#[test]
fn a_no_while_the_session_is_being_created_takes_the_id_off_it() {
    let mut r = Rig::new("unlink-creating");
    r.mock.control().fail_rest(
        RestRoute::Create,
        1,
        RestFault::delay(Duration::from_millis(300)),
    );
    r.start(Share::Yes, false);
    r.begin();
    let end = Instant::now() + WAIT;
    while r.created_with().is_empty() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(r.created_with(), [Some(ID.to_string())]);
    r.feed(Intent::SetShare(false));
    assert!(r.rt.state.session().is_none(), "still under way");
    r.pump("the session", |s| s.session().is_some());
    let own = r.own();
    assert_eq!(r.wait_unlinked(1), [own]);
    r.undisturbed();
    r.end();
}

/// The app quit before the server had heard of the no.
#[test]
fn a_restored_session_is_told_of_the_no() {
    let mut r = Rig::new("unlink-restored");
    let endpoints = Endpoints {
        api: r.mock.api_url(),
        stream: r.mock.stream_url(),
    };
    let created = r.server.block_on(async {
        let rest = plodo_api::rest::RestClient::new(&endpoints, "2.0.0-test", WAIT).unwrap();
        rest.create_session(&["\u{1F44D}".to_string()]).await
    });
    let created = created.unwrap();
    let session = plodo_core::session::Session {
        id: created.session_id,
        options: vec![],
    };
    r.feed(Intent::Restore(Restored {
        share: Share::No,
        new_installation: false,
        tour_seen: true,
        session: Some((session, created.token.expose().to_string())),
        ..Restored::default()
    }));
    let own = r.own();
    assert_eq!(r.wait_unlinked(1), [own]);
    r.undisturbed();
    r.end();
}
