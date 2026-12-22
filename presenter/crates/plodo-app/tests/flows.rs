//! Headless flow tests: a user's path through the real app (real view, real `dispatch`), driven by pointer and key
//! events in Rune's headless runtime. Where a step says "fake net", a recording `Group::Network` handler stands in
//! for the net thread and the test answers its commands as the network would. No test changes product code.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use plodo_api::config::Endpoints;
use plodo_app::effects::{Group, dispatch, register};
use plodo_app::net;
use plodo_app::{CONTENT, build_app};
use plodo_core::app::{AppEffect, DisplayInfo, Intent, OverlayCmd, Route, State};
use plodo_core::emoji::PALETTE;
use plodo_core::layout::Layout;
use plodo_core::machine::{Event, NOTICE_END_FAILED, NetCmd, Phase, Pill};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

/// A host token whose `exp` is year 2100 (as in `plodo-app/src/scenes.rs`).
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig";
const WAIT: Duration = Duration::from_secs(10);

type Log = Rc<RefCell<Vec<AppEffect>>>;

/// What the fake handlers saw, per group.
struct Fakes {
    net: Log,
    overlay: Log,
    saving: Log,
}

fn recorder(log: &Log) -> plodo_app::effects::Handler {
    let log = log.clone();
    Box::new(move |e, _, _| log.borrow_mut().push(e.clone()))
}

/// The app on a headless runtime, with a recording handler for every group (the registry is per thread, and every
/// test runs on its own thread).
fn app() -> (Runtime<State>, Fakes) {
    plodo_app::effects::clear_unhandled();
    let fakes = Fakes {
        net: Log::default(),
        overlay: Log::default(),
        saving: Log::default(),
    };
    register(Group::Network, recorder(&fakes.net));
    register(Group::Overlay, recorder(&fakes.overlay));
    register(Group::Saving, recorder(&fakes.saving));
    (runtime(), fakes)
}

fn runtime() -> Runtime<State> {
    let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt
}

fn info(rt: &Runtime<State>, key: &str) -> Option<rune::ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn has(rt: &Runtime<State>, key: &str) -> bool {
    info(rt, key).is_some()
}

fn text_of(rt: &Runtime<State>, key: &str) -> Option<String> {
    info(rt, key).and_then(|e| e.text)
}

/// Every text on screen.
fn texts(rt: &Runtime<State>) -> Vec<String> {
    rt.elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.text)
        .collect()
}

fn shows(rt: &Runtime<State>, t: &str) -> bool {
    texts(rt).iter().any(|x| x == t)
}

fn click(rt: &mut Runtime<State>, key: &str) {
    rt.click(key);
    rt.frame(1.0 / 60.0);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
}

fn space() -> Key {
    Key::Text(" ".into())
}

fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

/// Presses Tab until the element `key` has focus.
fn tab_to(rt: &mut Runtime<State>, key: &str) {
    for _ in 0..40 {
        if focused(rt).as_deref() == Some(key) {
            return;
        }
        press(rt, Key::Tab);
    }
    panic!("Tab never reached {key}; focus is on {:?}", focused(rt));
}

/// An intent that does not come from the user's hands: the network, the OS, the overlay.
fn feed(rt: &mut Runtime<State>, intent: Intent) {
    rt.update(|s, tx| dispatch(s, intent, tx));
    rt.frame(1.0 / 60.0);
}

fn answer(rt: &mut Runtime<State>, event: Event) {
    feed(rt, Intent::Session(event));
}

fn displays() -> Vec<DisplayInfo> {
    let d = |name: &str, x: i32, primary: bool| DisplayInfo {
        name: name.into(),
        position: (x, 0),
        size: (1920, 1080),
        scale: 1.0,
        primary,
    };
    vec![d("DP-1", 0, true), d("DP-2", 1920, false)]
}

/// Opens slot `slot` and picks palette entry `row` of the remaining ones, with the pointer.
fn pick(rt: &mut Runtime<State>, slot: usize, row: usize) {
    click(rt, &format!("setup-slot{slot}"));
    assert!(has(rt, "setup-menu"), "the dropdown of slot {slot} opens");
    click(rt, &format!("setup-menu-row{row}"));
}

fn chosen(rt: &Runtime<State>) -> usize {
    rt.state.setup.chosen_count()
}

fn slot_name(rt: &Runtime<State>, i: usize) -> String {
    info(rt, &format!("setup-slot{i}"))
        .and_then(|e| e.accessible_name)
        .unwrap_or_default()
}

fn net_cmds(f: &Fakes) -> Vec<NetCmd> {
    f.net
        .borrow()
        .iter()
        .filter_map(|e| match e {
            AppEffect::Net(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

fn overlay_cmds(f: &Fakes) -> Vec<OverlayCmd> {
    f.overlay
        .borrow()
        .iter()
        .filter_map(|e| match e {
            AppEffect::Overlay(c) => Some(c.clone()),
            _ => None,
        })
        .collect()
}

/// Start with `n` emoji picked by pointer, create answered ok, stream open: the Session screen.
fn live_session(rt: &mut Runtime<State>, n: usize) {
    for slot in 0..n {
        pick(rt, slot, 0);
    }
    click(rt, "setup-start");
    answer(
        rt,
        Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        },
    );
    answer(rt, Event::StreamOpened);
    assert_eq!(rt.state.route, Route::Session);
}

fn vote(rt: &mut Runtime<State>, option: usize) {
    let emoji = rt.state.session().unwrap().options[option].emoji.clone();
    answer(rt, Event::Vote { emoji });
}

fn count_label(rt: &Runtime<State>, card: usize) -> String {
    info(rt, &format!("session-card{card}"))
        .and_then(|e| e.accessible_name)
        .unwrap_or_default()
}

#[test]
fn flow_setup() {
    let (mut rt, _fakes) = app();
    assert!(!rt.state.can_start(), "Start is disabled with none chosen");
    assert!(info(&rt, "setup-start").unwrap().disabled);
    assert!(!has(&rt, "setup-reset"), "nothing to reset yet");
    // Three emoji through the dropdowns.
    pick(&mut rt, 0, 0);
    assert_eq!(chosen(&rt), 1);
    assert!(
        !info(&rt, "setup-start").unwrap().disabled,
        "Start is enabled with one"
    );
    pick(&mut rt, 1, 0);
    pick(&mut rt, 2, 0);
    assert_eq!(chosen(&rt), 3);
    let ids = rt.state.setup.chosen_ids();
    assert_eq!(ids.len(), 3);
    assert!(
        ids.iter().all(|id| PALETTE.iter().any(|e| e.id == id)),
        "{ids:?}"
    );
    // A fourth cannot be picked: every slot is a chosen one, the dropdown stays shut.
    for i in 0..3 {
        assert!(slot_name(&rt, i).starts_with("Remove "), "slot {i}");
    }
    assert_eq!(rt.state.setup.open_slot(), None);
    assert!(!has(&rt, "setup-menu"));
    // Pressing a chosen slot empties it again.
    let removed = slot_name(&rt, 1);
    click(&mut rt, "setup-slot1");
    assert_eq!(chosen(&rt), 2);
    assert_eq!(slot_name(&rt, 1), "Choose reaction 2", "was {removed}");
    assert!(
        !has(&rt, "setup-menu"),
        "pressing a chosen slot opens nothing"
    );
    // Reset clears all.
    assert!(has(&rt, "setup-reset"));
    click(&mut rt, "setup-reset");
    assert_eq!(chosen(&rt), 0);
    for i in 0..3 {
        assert_eq!(slot_name(&rt, i), format!("Choose reaction {}", i + 1));
    }
    assert!(
        !has(&rt, "setup-reset"),
        "no reset button over an empty draft"
    );
    assert!(
        info(&rt, "setup-start").unwrap().disabled,
        "Start is disabled again"
    );
    assert!(!rt.state.can_start());
    // Pressing the disabled Start does nothing.
    click(&mut rt, "setup-start");
    assert!(plodo_app::effects::unhandled().is_empty());
}

#[test]
fn flow_session_with_fake_net() {
    let (mut rt, fakes) = app();
    feed(&mut rt, Intent::DisplaysChanged(displays()));
    fakes.overlay.borrow_mut().clear(); // the list itself moved the overlay to the primary one
    pick(&mut rt, 0, 0);
    pick(&mut rt, 1, 1);
    let ids = rt.state.setup.chosen_ids();
    click(&mut rt, "setup-start");
    // Busy: a create is in flight and Start cannot be pressed again.
    assert!(rt.state.machine.is_busy());
    assert_eq!(rt.state.route, Route::Setup);
    assert!(
        info(&rt, "setup-start").unwrap().disabled,
        "Start shows its busy state"
    );
    click(&mut rt, "setup-start");
    assert_eq!(net_cmds(&fakes), vec![NetCmd::CreateSession(ids.clone())]);
    // The answer leads to the Session screen with the id in the tab.
    answer(
        &mut rt,
        Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        },
    );
    assert_eq!(rt.state.route, Route::Session);
    assert!(has(&rt, "session"));
    assert!(has(&rt, "tabs-id"));
    assert!(
        shows(&rt, "ZIT-JH7"),
        "the id is in the tab: {:?}",
        texts(&rt)
    );
    assert!(net_cmds(&fakes).contains(&NetCmd::Connect));
    assert!(fakes.saving.borrow().contains(&AppEffect::SaveSession));
    answer(&mut rt, Event::StreamOpened);
    assert!(shows(&rt, "Connected"));
    // Votes raise the counters.
    assert!(
        count_label(&rt, 0).ends_with("total 0"),
        "{}",
        count_label(&rt, 0)
    );
    vote(&mut rt, 0);
    vote(&mut rt, 0);
    vote(&mut rt, 1);
    let s = rt.state.session().unwrap();
    assert_eq!((s.options[0].count, s.options[1].count), (2, 1));
    assert!(
        count_label(&rt, 0).ends_with("total 2"),
        "{}",
        count_label(&rt, 0)
    );
    assert!(
        count_label(&rt, 1).ends_with("total 1"),
        "{}",
        count_label(&rt, 1)
    );
    // Copy and open ask the runtime for the clipboard and the join URL.
    rt.click("session-group-copy");
    assert_eq!(rt.take_copy_request().as_deref(), Some("ZIT-JH7"));
    // The QR code goes to the clipboard as a picture of the join link; the test takes it from the thread's sink.
    let pictures = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = pictures.clone();
    plodo_app::qr::set_sink(Some(Box::new(move |p| {
        sink.borrow_mut().push((p.width, p.height));
    })));
    rt.click("session-group-qr");
    plodo_app::qr::set_sink(None);
    assert_eq!(pictures.borrow().len(), 1, "one click, one picture");
    assert!(rt.take_copy_request().is_none(), "no text copied");
    rt.click("session-group-open");
    // The join link opens the site of the backend this build talks to (QA for a debug build).
    let site = plodo_api::config::Endpoints::from_env().unwrap().site();
    assert_eq!(rt.take_url_requests(), [format!("{site}/#/start/ZIT-JH7")]);
    // The celebration switch: Show, then Hide, each with a save.
    let saves = |f: &Fakes| {
        f.saving
            .borrow()
            .iter()
            .filter(|e| **e == AppEffect::SavePrefs)
            .count()
    };
    assert!(!rt.state.celebrate);
    click(&mut rt, "session-switch");
    assert!(rt.state.celebrate);
    assert_eq!(overlay_cmds(&fakes), vec![OverlayCmd::Show]);
    assert_eq!(saves(&fakes), 1);
    vote(&mut rt, 0); // a vote while celebrating spawns a particle
    assert!(
        matches!(overlay_cmds(&fakes).last(), Some(OverlayCmd::Spawn(_))),
        "{:?}",
        overlay_cmds(&fakes)
    );
    click(&mut rt, "session-switch");
    assert!(!rt.state.celebrate);
    assert_eq!(overlay_cmds(&fakes).last(), Some(&OverlayCmd::Hide));
    assert_eq!(saves(&fakes), 2);
    // Choosing a display gives a move and a save.
    click(&mut rt, "session-select-trigger");
    assert!(has(&rt, "session-select-list"));
    click(&mut rt, "session-select-opt1");
    let second = rt.state.displays()[1].key();
    assert_eq!(rt.state.chosen_display(), Some(&second));
    assert_eq!(
        overlay_cmds(&fakes).last(),
        Some(&OverlayCmd::MoveTo(second))
    );
    assert_eq!(saves(&fakes), 3);
    assert!(!has(&rt, "session-select-list"), "choosing closes the list");
    // End with an ok answer leads to Setup with empty slots.
    click(&mut rt, "session-end");
    assert_eq!(net_cmds(&fakes).last(), Some(&NetCmd::EndSession));
    assert_eq!(rt.state.machine.phase(), Phase::Ending);
    answer(&mut rt, Event::EndOk);
    assert_eq!(rt.state.route, Route::Setup);
    assert!(has(&rt, "setup"));
    assert_eq!(chosen(&rt), 0);
    for i in 0..3 {
        assert_eq!(slot_name(&rt, i), format!("Choose reaction {}", i + 1));
    }
    assert_eq!(rt.state.pill(), Pill::Ready);
    assert!(plodo_app::effects::unhandled().is_empty());
}

#[test]
fn flow_end_outcomes() {
    // End fails: the session stays and a notice shows that Dismiss removes.
    let (mut rt, fakes) = app();
    live_session(&mut rt, 1);
    assert!(!has(&rt, "notice-text"));
    click(&mut rt, "session-end");
    assert_eq!(net_cmds(&fakes).last(), Some(&NetCmd::EndSession));
    answer(&mut rt, Event::EndFailed { status: Some(500) });
    assert_eq!(rt.state.route, Route::Session);
    assert!(rt.state.session().is_some(), "the session stays");
    assert_eq!(
        text_of(&rt, "notice-text").as_deref(),
        Some(NOTICE_END_FAILED)
    );
    click(&mut rt, "notice-dismiss");
    assert!(!has(&rt, "notice-text"));
    assert!(rt.state.notice().is_none());
    // End answered 401: the session is gone, back to Setup, no notice.
    click(&mut rt, "session-end");
    answer(&mut rt, Event::EndFailed { status: Some(401) });
    assert_eq!(rt.state.route, Route::Setup);
    assert!(rt.state.session().is_none());
    assert!(has(&rt, "setup"));
    assert!(!has(&rt, "notice-text"));
    assert_eq!(rt.state.pill(), Pill::Ready);
}

#[test]
fn flow_reconnect() {
    let (mut rt, fakes) = app();
    live_session(&mut rt, 1);
    let connects = |f: &Fakes| {
        net_cmds(f)
            .iter()
            .filter(|c| **c == NetCmd::Connect)
            .count()
    };
    // Connected: the button is there (a session exists) and a press reconnects (plan line 110, decision B9).
    assert_eq!(rt.state.pill(), Pill::Connected);
    assert!(has(&rt, "pill-reconnect"), "connected: the button is there");
    let before = connects(&fakes);
    click(&mut rt, "pill-reconnect");
    assert_eq!(
        connects(&fakes),
        before + 1,
        "pressing while connected records a connect"
    );
    // The stream drops: the pill counts down and the button is still there.
    answer(&mut rt, Event::StreamEnded { jitter: 0.5 });
    assert!(matches!(rt.state.pill(), Pill::Reconnecting { .. }));
    assert!(
        texts(&rt).iter().any(|t| t.starts_with("Reconnecting")),
        "{:?}",
        texts(&rt)
    );
    assert!(has(&rt, "pill-reconnect"), "the Reconnect button is there");
    let before = connects(&fakes);
    click(&mut rt, "pill-reconnect");
    assert_eq!(connects(&fakes), before + 1, "pressing records a connect");
    answer(&mut rt, Event::StreamOpened);
    assert_eq!(rt.state.pill(), Pill::Connected);
    assert!(
        has(&rt, "pill-reconnect"),
        "connected again: the button stays"
    );
}

#[test]
fn flow_create_error() {
    let (mut rt, fakes) = app();
    pick(&mut rt, 0, 0);
    click(&mut rt, "setup-start");
    assert_eq!(net_cmds(&fakes).len(), 1);
    answer(
        &mut rt,
        Event::CreateFailed {
            title: Some("Too many sessions".into()),
            status: Some(429),
        },
    );
    assert_eq!(rt.state.route, Route::Setup);
    assert!(has(&rt, "setup"));
    assert_eq!(
        text_of(&rt, "notice-text").as_deref(),
        Some("Too many sessions")
    );
    assert!(rt.state.session().is_none());
    assert!(rt.state.machine.phase() == Phase::NoSession);
    // The draft is kept and Start works again.
    assert_eq!(chosen(&rt), 1);
    assert!(!info(&rt, "setup-start").unwrap().disabled);
    click(&mut rt, "notice-dismiss");
    assert!(!has(&rt, "notice-text"));
}

#[test]
fn flow_keyboard_only() {
    let (mut rt, fakes) = app();
    feed(&mut rt, Intent::DisplaysChanged(displays()));
    fakes.overlay.borrow_mut().clear(); // the list itself moved the overlay to the primary one
    // Setup: Tab to a slot, Enter, arrows and Enter in the dropdown.
    tab_to(&mut rt, "setup-slot0");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.setup.open_slot(), Some(0));
    assert_eq!(focused(&rt).as_deref(), Some("setup-menu-row0"));
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("setup-menu-row1"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.setup.chosen_ids(), vec![PALETTE[1].id.to_string()]);
    // Tab to Start, Enter.
    tab_to(&mut rt, "setup-start");
    press(&mut rt, Key::Enter);
    assert_eq!(
        net_cmds(&fakes),
        vec![NetCmd::CreateSession(vec![PALETTE[1].id.to_string()])]
    );
    answer(
        &mut rt,
        Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        },
    );
    answer(&mut rt, Event::StreamOpened);
    assert_eq!(rt.state.route, Route::Session);
    // Session: Tab to the switch, Space.
    tab_to(&mut rt, "session-switch");
    press(&mut rt, space());
    assert!(rt.state.celebrate, "Space turns the celebration on");
    assert_eq!(overlay_cmds(&fakes), vec![OverlayCmd::Show]);
    // The select: arrows and Enter.
    tab_to(&mut rt, "session-select-trigger");
    press(&mut rt, Key::Down);
    assert!(has(&rt, "session-select-list"), "Down opens the list");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    let second = rt.state.displays()[1].key();
    assert_eq!(rt.state.chosen_display(), Some(&second));
    assert_eq!(
        overlay_cmds(&fakes).last(),
        Some(&OverlayCmd::MoveTo(second))
    );
    assert!(!has(&rt, "session-select-list"));
    // Escape closes an open list without choosing.
    let moves = overlay_cmds(&fakes).len();
    tab_to(&mut rt, "session-select-trigger");
    press(&mut rt, Key::Down);
    assert!(has(&rt, "session-select-list"));
    press(&mut rt, Key::Escape);
    assert!(!has(&rt, "session-select-list"), "Escape closes the list");
    assert_eq!(overlay_cmds(&fakes).len(), moves, "nothing was chosen");
    // No trap: Tab from the last control goes on.
    tab_to(&mut rt, "session-end");
    press(&mut rt, Key::Tab);
    let next = focused(&rt);
    assert!(next.is_some(), "focus did not vanish");
    assert_ne!(
        next.as_deref(),
        Some("session-end"),
        "Tab from the last control goes on"
    );
    let mut seen = vec![next];
    for _ in 0..20 {
        press(&mut rt, Key::Tab);
        seen.push(focused(&rt));
    }
    assert!(
        seen.contains(&Some("session-end".to_string())),
        "the cycle comes round again: {seen:?}"
    );
    // End: Tab to End, Enter; the net answers.
    tab_to(&mut rt, "session-end");
    press(&mut rt, Key::Enter);
    assert_eq!(net_cmds(&fakes).last(), Some(&NetCmd::EndSession));
    answer(&mut rt, Event::EndOk);
    assert_eq!(rt.state.route, Route::Setup);
    assert_eq!(chosen(&rt), 0);
}

/// A std-only HTTP/1.1 POST to the stub on localhost (`url` is `http://127.0.0.1:port`).
fn http_post(url: &str, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
    let addr = url.trim_start_matches("http://");
    let mut s = TcpStream::connect(addr).expect("connect to the stub");
    s.set_read_timeout(Some(WAIT)).unwrap();
    let auth = bearer.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    let status = out
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = out
        .split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_string();
    (status, body)
}

#[test]
fn flow_against_the_stub() {
    let tokio_rt = tokio::runtime::Runtime::new().unwrap();
    let mock = tokio_rt
        .block_on(plodo_mock::start(plodo_mock::Config::default()))
        .unwrap();
    let endpoints = Endpoints {
        api: mock.api_url(),
        stream: mock.stream_url(),
    };
    let (etx, erx) = channel();
    let etx = std::sync::Mutex::new(etx);
    let handle = net::start(&endpoints, "0.0.0-test", move |e| {
        let _ = etx.lock().unwrap().send(e);
    })
    .unwrap();
    // This thread is the UI thread: the handler lives here and the events are dispatched here.
    plodo_app::effects::clear_unhandled();
    register(Group::Network, handle.handler());
    register(Group::Saving, Box::new(|_, _, _| {}));
    register(Group::Overlay, Box::new(|_, _, _| {}));
    let mut rt = runtime();
    let pump = |rt: &mut Runtime<State>, what: &str, done: &dyn Fn(&Runtime<State>) -> bool| {
        let end = Instant::now() + WAIT;
        while !done(rt) {
            assert!(Instant::now() < end, "timed out waiting for: {what}");
            if let Ok(ev) = erx.recv_timeout(Duration::from_millis(20)) {
                feed(rt, Intent::Session(ev));
            }
        }
    };
    pick(&mut rt, 0, 0);
    pick(&mut rt, 1, 0);
    click(&mut rt, "setup-start");
    pump(&mut rt, "the pill reaches Connected", &|rt| {
        rt.state.route == Route::Session && rt.state.pill() == Pill::Connected
    });
    assert!(shows(&rt, "Connected"));
    let session_id = rt.state.session().unwrap().id.clone();
    assert!(shows(&rt, &session_id), "the id is in the tab");
    // Three audience members vote through the stub's REST API: two for the first option, one for the second.
    for option in [0usize, 0, 1] {
        let (status, body) = http_post(
            &mock.api_url(),
            &format!("/v1/sessions/{session_id}/audience"),
            None,
            "",
        );
        assert_eq!(status, 200, "join: {body}");
        let token = body
            .split_once("\"token\":\"")
            .and_then(|(_, r)| r.split('"').next())
            .expect("an audience token")
            .to_string();
        let emoji = rt.state.session().unwrap().options[option].emoji.clone();
        let (status, body) = http_post(
            &mock.api_url(),
            &format!("/v1/sessions/{session_id}/votes"),
            Some(&token),
            &format!("{{\"vote\":\"{emoji}\"}}"),
        );
        assert!((200..300).contains(&status), "vote status {status}: {body}");
    }
    pump(&mut rt, "three votes are counted", &|rt| {
        rt.state
            .session()
            .is_some_and(|s| s.options.iter().map(|o| o.count).sum::<u64>() == 3)
    });
    let s = rt.state.session().unwrap();
    assert_eq!((s.options[0].count, s.options[1].count), (2, 1));
    rt.frame(1.0 / 60.0);
    assert!(
        count_label(&rt, 0).ends_with("total 2"),
        "{}",
        count_label(&rt, 0)
    );
    assert!(
        count_label(&rt, 1).ends_with("total 1"),
        "{}",
        count_label(&rt, 1)
    );
    click(&mut rt, "session-end");
    pump(&mut rt, "back on Setup", &|rt| {
        rt.state.route == Route::Setup && rt.state.machine.phase() == Phase::NoSession
    });
    assert!(has(&rt, "setup"));
    assert_eq!(rt.state.pill(), Pill::Ready);
    handle.shutdown();
    tokio_rt.block_on(mock.shutdown());
}

#[test]
fn flow_settings_layout_and_glow_reach_the_overlay_and_are_saved() {
    let (mut rt, fakes) = app();
    feed(&mut rt, Intent::GoTab(Route::Settings));
    // Four tiles, the first is today's look and the selected one.
    for i in 0..4 {
        assert!(has(&rt, &format!("settings-layout-{i}")), "tile {i}");
    }
    assert_eq!(rt.state.layout, Layout::BottomRight);
    click(&mut rt, "settings-layout-3");
    assert_eq!(rt.state.layout, Layout::AllSides);
    click(&mut rt, "settings-glow");
    assert!(rt.state.glow);
    // The glow is a switch of its own: choosing another layout keeps it.
    click(&mut rt, "settings-layout-1");
    assert_eq!((rt.state.layout, rt.state.glow), (Layout::BottomLeft, true));
    let looks: Vec<_> = overlay_cmds(&fakes)
        .into_iter()
        .filter_map(|c| match c {
            OverlayCmd::Look { layout, glow } => Some((layout, glow)),
            _ => None,
        })
        .collect();
    assert_eq!(
        looks,
        [
            (Layout::AllSides, false),
            (Layout::AllSides, true),
            (Layout::BottomLeft, true)
        ]
    );
    let saves = fakes
        .saving
        .borrow()
        .iter()
        .filter(|e| **e == AppEffect::SavePrefs)
        .count();
    assert_eq!(saves, 3, "every change is saved");
}
