//! Headless tests of the screens: the six poses at both content sizes, flows by pressing, one flow by keyboard only,
//! and the strings.

use std::cell::RefCell;

use plodo_core::app::strings as st;
use plodo_core::app::{
    AppEffect, Copied, DisplayInfo, Intent, Link, OverlayStatus, Restored, Route, Share, State,
    UpdateOffer, UpdateStage, apply,
};
use plodo_core::emoji::PALETTE;
use plodo_core::machine::Event;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx};

use super::root;

const SIZES: [(f32, f32); 2] = [(382.0, 674.0), (400.0, 715.0)];

/// A host token whose `exp` is year 2100 (as in `plodo-app/src/scenes.rs`).
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig";

thread_local! {
    static RECORDED: RefCell<Vec<Intent>> = const { RefCell::new(Vec::new()) };
}

/// The dispatch of the tests: records the intent, then applies it and opens what it asks to open.
fn recording(state: &mut State, intent: Intent, tx: &mut Tx) {
    RECORDED.with(|r| r.borrow_mut().push(intent.clone()));
    for effect in apply(state, intent) {
        if let AppEffect::OpenUrl(url) = effect {
            tx.open_url(&url).unwrap();
        }
    }
}

fn recorded() -> Vec<Intent> {
    RECORDED.with(|r| r.borrow().clone())
}

fn forget() {
    RECORDED.with(|r| r.borrow_mut().clear());
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    root(s, cx, recording)
}

fn choose(s: &mut State, count: usize) {
    for (slot, e) in PALETTE.iter().enumerate().take(count) {
        apply(
            s,
            Intent::ChooseEmoji {
                slot,
                id: e.id.to_string(),
            },
        );
    }
}

fn session_live() -> State {
    let mut s = State::new();
    choose(&mut s, 2);
    apply(&mut s, Intent::Start);
    apply(
        &mut s,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        }),
    );
    apply(&mut s, Intent::Session(Event::StreamOpened));
    s
}

fn session_reconnecting() -> State {
    let mut s = session_live();
    apply(&mut s, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
    // Long enough away to be shown at all.
    for half_second in 0..24 {
        let t = 1000.0 + f64::from(half_second) / 2.0;
        apply(&mut s, Intent::Sample { t });
    }
    s
}

/// The six poses of `plodo-app/src/scenes.rs`, made from intents.
fn poses() -> Vec<(&'static str, State)> {
    let mut setup3 = State::new();
    choose(&mut setup3, 3);
    let mut settings = State::new();
    apply(&mut settings, Intent::GoTab(Route::Settings));
    let mut burst = session_live();
    apply(&mut burst, Intent::SetCelebrate(true));
    vec![
        ("setup-empty", State::new()),
        ("setup-3", setup3),
        ("session-live", session_live()),
        ("session-reconnecting", session_reconnecting()),
        ("settings", settings),
        ("overlay-burst", burst),
    ]
}

fn runtime(state: State, size: (f32, f32)) -> Runtime<State> {
    forget();
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    rt.set_system_reduced_motion(true);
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

/// The button is macOS only: elsewhere the shell has no way to pin the window yet.
#[test]
fn stay_on_top_button_toggles_and_is_only_on_macos() {
    let mut rt = runtime(State::new(), (382.0, 674.0));
    if !cfg!(target_os = "macos") {
        assert!(!has(&rt, "pin"));
        return;
    }
    click(&mut rt, "pin");
    assert!(rt.state.pinned);
    click(&mut rt, "pin");
    assert!(!rt.state.pinned);
}

#[test]
fn poses_state_dependent_parts() {
    for size in SIZES {
        let rt = runtime(State::new(), size);
        for i in 0..PALETTE.len() {
            assert!(
                has(&rt, &format!("setup-emoji{i}")),
                "every reaction is on screen"
            );
        }
        assert!(info(&rt, "setup-start").unwrap().disabled, "Start waits");
        assert!(shows(&rt, st::SETUP_TITLE) && shows(&rt, st::SETUP_SUBTITLE));

        let mut three = State::new();
        choose(&mut three, 3);
        let rt = runtime(three, size);
        assert!(!info(&rt, "setup-start").unwrap().disabled);
        let first = info(&rt, "setup-emoji0").unwrap();
        assert_eq!(first.accessible_name.as_deref(), Some("Like"));
        assert_eq!(first.help.as_deref(), Some(st::SLOT_REMOVE_TOOLTIP));
        let fourth = info(&rt, "setup-emoji3").unwrap();
        assert!(fourth.disabled, "three is the most");
        assert_eq!(fourth.help.as_deref(), Some(st::SLOT_FULL_TOOLTIP));

        let rt = runtime(session_live(), size);
        assert_eq!(
            info(&rt, "pill").and_then(|e| e.accessible_name).as_deref(),
            Some("Connected")
        );
        assert!(shows(&rt, st::SESSION_WAITING));
        assert!(!shows(&rt, st::VOTES_MAY_BE_MISSING));
        assert!(!has(&rt, "session-card0"), "no lanes before a reaction");

        let mut voted = session_live();
        let emoji = voted.session().unwrap().options[0].emoji.clone();
        apply(&mut voted, Intent::Session(Event::Vote { emoji }));
        let rt = runtime(voted, size);
        assert!(!shows(&rt, st::SESSION_WAITING));
        let card = info(&rt, "session-card0").unwrap();
        assert_eq!(card.role, "group");
        assert_eq!(
            card.accessible_name.as_deref(),
            Some("Like: rate 1 per minute, total 1")
        );

        let rt = runtime(session_reconnecting(), size);
        assert!(
            info(&rt, "pill")
                .and_then(|e| e.accessible_name)
                .is_some_and(|n| n.starts_with("Reconnecting in "))
        );
        assert!(
            texts(&rt)
                .iter()
                .any(|t| t.starts_with(st::VOTES_MAY_BE_MISSING))
        );
    }
}

#[test]
fn overlay_reason_is_shown_when_the_overlay_is_unavailable() {
    use plodo_core::app::{Capability, OverlayReport};
    let mut s = session_live();
    apply(
        &mut s,
        Intent::OverlayReported(OverlayReport {
            click_through: Capability::Unsupported,
            always_on_top: Capability::Supported,
            placement: Capability::Supported,
        }),
    );
    let rt = runtime(s, SIZES[0]);
    let reason = info(&rt, "session-overlay-reason").expect("reason line");
    assert_eq!(
        reason.text.as_deref(),
        Some("Celebration unavailable: click-through unsupported")
    );
    let rt = runtime(session_live(), SIZES[0]);
    assert!(!has(&rt, "session-overlay-reason"));
}

#[test]
fn select_list_is_closed_when_the_next_session_starts() {
    let mut rt = runtime(session_live(), SIZES[0]);
    click(&mut rt, "session-select-trigger");
    assert!(has(&rt, "session-select-list"), "the list is open");
    rt.update(|s, _| {
        apply(s, Intent::EndSession { now: 1_700_000_100 });
    });
    rt.frame(1.0 / 60.0);
    assert!(!has(&rt, "session-select-trigger"), "the session is over");
    rt.update(|s, _| {
        choose(s, 2);
        apply(s, Intent::Start);
        apply(
            s,
            Intent::Session(Event::CreateOk {
                session_id: "ZIT-JH7".into(),
                token: TOKEN.into(),
            }),
        );
        apply(s, Intent::Session(Event::StreamOpened));
    });
    rt.frame(1.0 / 60.0);
    assert!(has(&rt, "session-select-trigger"), "the new session shows");
    assert!(!has(&rt, "session-select-list"), "the list is closed");
}

#[test]
fn a_reaction_is_picked_and_unpicked_in_place() {
    let mut rt = runtime(State::new(), SIZES[0]);
    click(&mut rt, "setup-emoji2");
    click(&mut rt, "setup-emoji0");
    let ids = vec![PALETTE[2].id.to_string(), PALETTE[0].id.to_string()];
    assert_eq!(
        rt.state.setup.chosen_ids(),
        ids,
        "in the order they were picked"
    );
    click(&mut rt, "setup-emoji2");
    assert_eq!(rt.state.setup.chosen_ids(), ids[1..]);
    assert_eq!(recorded().last(), Some(&Intent::PressSlot(0)));
    // A later pick comes after the one that stayed.
    click(&mut rt, "setup-emoji5");
    let ids = vec![PALETTE[0].id.to_string(), PALETTE[5].id.to_string()];
    assert_eq!(rt.state.setup.chosen_ids(), ids);
    // Space toggles a tile too.
    tab_to(&mut rt, "setup-emoji5");
    press(&mut rt, Key::Text(" ".into()));
    assert_eq!(rt.state.setup.chosen_ids(), ids[..1]);
}

#[test]
fn notice_is_shown_and_dismissed() {
    let mut s = State::new();
    choose(&mut s, 1);
    apply(&mut s, Intent::Start);
    apply(
        &mut s,
        Intent::Session(Event::CreateFailed {
            title: Some("Invalid options".into()),
            status: Some(400),
        }),
    );
    assert!(s.notice().is_some(), "a failed create leaves a notice");
    let mut rt = runtime(s, SIZES[0]);
    assert!(has(&rt, "notice-text"));
    // Words, not a button with a fill or an outline; by keyboard too.
    let dismiss = info(&rt, "notice-dismiss").unwrap();
    assert!(dismiss.effective_fill.is_none() && dismiss.border_color.is_none());
    assert_eq!(dismiss.accessible_name.as_deref(), Some("Dismiss"));
    tab_to(&mut rt, "notice-dismiss");
    press(&mut rt, Key::Enter);
    assert_eq!(recorded(), vec![Intent::DismissNotice]);
    assert!(!has(&rt, "notice-text"));
}

/// `runtime` with the motion on.
fn moving(state: State, size: (f32, f32)) -> Runtime<State> {
    forget();
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    rt.set_system_reduced_motion(false);
    rt.frame(0.0);
    rt
}

#[test]
fn a_toast_glows_at_the_bottom_edge_and_takes_the_glow_with_it() {
    let size = SIZES[0];
    let mut rt = moving(session_live(), size);
    let before: Vec<_> = ["session-group-id", "footer", "session-end"]
        .map(|k| info(&rt, k).unwrap().rect)
        .into();
    assert!(!has(&rt, "toast-glow"));
    click(&mut rt, "session-group-id");
    rt.settle_all();
    rt.frame(2.0);
    let glow = info(&rt, "toast-glow").expect("the glow");
    assert_eq!(
        [glow.rect[0], glow.rect[2], glow.rect[1] + glow.rect[3]],
        [0.0, size.0, size.1]
    );
    assert!(!glow.focusable);
    let after: Vec<_> = ["session-group-id", "footer", "session-end"]
        .map(|k| info(&rt, k).unwrap().rect)
        .into();
    assert_eq!(before, after, "nothing moves");
    // What stands in it can still be pressed: losing the stream brings the button, and the glow stays for its toast.
    apply(
        &mut rt.state,
        Intent::Session(Event::StreamEnded { jitter: 0.5 }),
    );
    for half_second in 0..24 {
        let t = 1000.0 + f64::from(half_second) / 2.0;
        apply(&mut rt.state, Intent::Sample { t });
    }
    rt.invalidate();
    rt.frame(2.5);
    assert!(shows(&rt, st::CONNECTION_LOST) && has(&rt, "notice-dismiss"));
    click(&mut rt, "pill-reconnect");
    assert_eq!(recorded().last(), Some(&Intent::Reconnect));
    apply(&mut rt.state, Intent::CopyExpired);
    rt.invalidate();
    rt.frame(3.0);
    assert!(!has(&rt, "toast-glow"), "it leaves with the toast");
}

#[test]
fn a_notice_glows_beside_itself_and_takes_the_glow_with_it() {
    let size = SIZES[0];
    let mut rt = moving(session_live(), size);
    assert!(!has(&rt, "notice-glow-left") && !has(&rt, "notice-glow-right"));
    apply(&mut rt.state, Intent::EndSession { now: 0 });
    apply(&mut rt.state, Intent::Start);
    choose(&mut rt.state, 1);
    apply(&mut rt.state, Intent::Start);
    apply(
        &mut rt.state,
        Intent::Session(Event::CreateFailed {
            title: None,
            status: Some(500),
        }),
    );
    rt.invalidate();
    rt.settle_all();
    rt.frame(2.0);
    let left = info(&rt, "notice-glow-left").expect("left").rect;
    let right = info(&rt, "notice-glow-right").expect("right").rect;
    assert_eq!([left[0], right[0] + right[2]], [0.0, size.0]);
    let notice = info(&rt, "notice-line").expect("the notice").rect;
    // Three times as tall, centred on it.
    for edge in [left, right] {
        assert!(
            (edge[3] - 3.0 * notice[3]).abs() < 0.5,
            "{edge:?} {notice:?}"
        );
        assert!(
            (edge[1] - (notice[1] - notice[3])).abs() < 0.5,
            "{edge:?} {notice:?}"
        );
    }
    click(&mut rt, "notice-dismiss");
    rt.frame(3.0);
    assert!(!has(&rt, "notice-glow-left") && !has(&rt, "notice-glow-right"));
}

#[test]
fn no_glow_with_reduced_motion_or_transparency_but_the_toast_is_there() {
    let mut s = session_live();
    apply(&mut s, Intent::CopySessionId);
    let rt = runtime(s, SIZES[0]);
    assert!(shows(&rt, st::COPIED_CODE) && !has(&rt, "toast-glow"));
    // Nor with reduced transparency.
    let mut s = session_live();
    apply(&mut s, Intent::CopySessionId);
    let mut rt = moving(s, SIZES[0]);
    assert!(has(&rt, "toast-glow"));
    rt.set_system_reduced_transparency(true);
    rt.invalidate();
    rt.frame(1.0);
    rt.settle_all();
    rt.frame(3.0);
    assert!(shows(&rt, st::COPIED_CODE) && !has(&rt, "toast-glow"));
}

/// The words of the footer on the brightest part of the glow at their height, over the window's own colour.
#[test]
fn footer_words_are_readable_in_the_glow() {
    use crate::theme::{Rgba, T, set_dark};
    let luminance = |c: [f32; 3]| {
        let lin = c.map(|v| {
            let v = v / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
    };
    let rgb = |c: Rgba| [c.r, c.g, c.b].map(f32::from);
    for what in [Copied::Code, Copied::Thanks] {
        let band = super::glow_band(
            super::glow_rgb(super::toast_says(what).0),
            crate::overlay::glow::Side::Bottom,
        );
        let (width, height) = band.size();
        for dark in [false, true] {
            set_dark(dark);
            let (window, words) = (rgb(T.colors.bg.resolved()), rgb(T.colors.text.resolved()));
            for (i, p) in band.rgba().as_chunks::<4>().0.iter().enumerate() {
                // The words are 9 to 31 points above the edge.
                let row = i as u32 / width;
                let up = (height - 1 - row) as f32 / height as f32 * super::GLOW_DEPTH;
                if !(9.0..=31.0).contains(&up) {
                    continue;
                }
                let a = f32::from(p[3]) / 255.0;
                let under: [f32; 3] =
                    std::array::from_fn(|k| f32::from(p[k]) * a + window[k] * (1.0 - a));
                let (x, y) = (luminance(under) + 0.05, luminance(words) + 0.05);
                assert!(x.max(y) / x.min(y) >= 4.5, "dark {dark}: {under:?}");
            }
        }
    }
    set_dark(false);
}

/// Between the logo and the status, clear of both, whatever each says.
#[test]
fn every_toast_fits_in_the_footer() {
    let live = session_live();
    // The longest delay the stream waits.
    let mut waiting = session_live();
    for _ in 0..12 {
        apply(
            &mut waiting,
            Intent::Session(Event::StreamEnded { jitter: 1.0 }),
        );
    }
    let all = [
        (Copied::Code, st::COPIED_CODE),
        (Copied::Qr, st::COPIED_QR),
        (Copied::Link, st::COPIED_LINK),
        (Copied::RecapPicture, st::COPIED_PICTURE),
        (Copied::InstallId, st::COPIED_INSTALL_ID),
        (Copied::Thanks, st::THANKS),
        (Copied::SlowStart, st::SLOW_START),
    ];
    for size in SIZES {
        for state in [&State::new(), &live, &waiting] {
            for (what, words) in all {
                let mut s = state.clone();
                apply(&mut s, Intent::Copied(what));
                let rt = runtime(s, size);
                assert!(shows(&rt, words));
                let rect = |key: &str| info(&rt, key).unwrap_or_else(|| panic!("{key}")).rect;
                let (logo, emoji) = (rect("footer-logo"), rect("toast-emoji"));
                let (said, status) = (rect("toast-words"), rect("pill"));
                assert!(
                    logo[0] + logo[2] + 4.0 <= emoji[0]
                        && emoji[0] + emoji[2] < said[0]
                        && said[0] + said[2] + 4.0 <= status[0],
                    "{words} at {size:?}: {logo:?} {emoji:?} {said:?} {status:?}"
                );
                let group = rect("pill-group");
                assert!(group[0] + group[2] <= size.0, "the status keeps its place");
                let bar = rect("footer");
                assert!(said[1] >= bar[1] && said[1] + said[3] <= size.1);
            }
        }
    }
}

#[test]
fn settings_links_go_through_dispatch() {
    let mut rt = runtime(poses().remove(4).1, SIZES[0]);
    let issue = info(&rt, "settings-issue").unwrap();
    assert_eq!(
        issue.accessible_name.as_deref(),
        Some(st::SETTINGS_ISSUE_BUTTON)
    );
    let _ = rt.try_click("settings-issue");
    assert_eq!(recorded(), [Intent::OpenLink(Link::Issue)]);
}

/// What assistive technology is told about the switch called `name`.
fn switched_on(rt: &Runtime<State>, name: &str) -> bool {
    let tree = rt.accessibility_tree();
    let node = tree
        .nodes
        .iter()
        .map(|(_, n)| format!("{n:?}"))
        .find(|d| d.contains("Switch") && d.contains(name))
        .expect("the switch in the accessibility tree");
    let at = node.find("toggled").expect("its state");
    node[at..]
        .chars()
        .take(24)
        .collect::<String>()
        .contains("True")
}

#[test]
fn the_settings_switch_shows_and_changes_the_answer() {
    for (share, on, after) in [
        (Share::Unasked, false, Share::Yes),
        (Share::No, false, Share::Yes),
        (Share::Yes, true, Share::No),
    ] {
        let mut state = State::new();
        apply(&mut state, Intent::Restore(Restored::default()));
        state.tour = None;
        state.share = share;
        apply(&mut state, Intent::GoTab(Route::Settings));
        let mut rt = runtime(state, SIZES[0]);
        assert!(shows(&rt, "Share usage data"));
        let switch = info(&rt, "settings-share").expect("the switch");
        assert_eq!(switch.role, "switch");
        assert_eq!(switch.accessible_name.as_deref(), Some("Share usage data"));
        assert_eq!(switched_on(&rt, "Share usage data"), on, "{share:?}");
        tab_to(&mut rt, "settings-share");
        press(&mut rt, Key::Enter);
        assert_eq!(recorded(), [Intent::SetShare(!on)]);
        assert_eq!(rt.state.share, after);
        assert_eq!(switched_on(&rt, "Share usage data"), !on);
    }
}

/// The saved answer is not known yet, and a press would be ignored: the switch must not look as if it works.
#[test]
fn the_settings_switch_waits_for_the_restore() {
    let mut state = State::new();
    apply(&mut state, Intent::GoTab(Route::Settings));
    let mut rt = runtime(state, SIZES[0]);
    assert!(info(&rt, "settings-share").unwrap().disabled);
    rt.update(|s, _| {
        apply(
            s,
            Intent::Restore(Restored {
                share: Share::Yes,
                install: Some(INSTALL.into()),
                new_installation: false,
                tour_seen: true,
                ..Restored::default()
            }),
        );
    });
    rt.frame(1.0 / 60.0);
    assert!(!info(&rt, "settings-share").unwrap().disabled);
    assert!(switched_on(&rt, "Share usage data"));
}

#[test]
fn keyboard_only_flow_from_empty_setup_to_start() {
    let mut rt = runtime(State::new(), SIZES[0]);
    tab_to(&mut rt, "setup-emoji1");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.setup.chosen_ids(), vec![PALETTE[1].id.to_string()]);
    tab_to(&mut rt, "setup-start");
    press(&mut rt, Key::Enter);
    assert_eq!(
        recorded(),
        vec![
            Intent::ChooseEmoji {
                slot: 0,
                id: PALETTE[1].id.to_string()
            },
            Intent::Start
        ]
    );
}

#[test]
fn keyboard_reaches_every_control_of_the_session_in_visual_order() {
    let mut rt = runtime(session_live(), SIZES[0]);
    let mut seen = Vec::new();
    for _ in 0..30 {
        press(&mut rt, Key::Tab);
        if let Some(k) = focused(&rt) {
            if seen.contains(&k) {
                break;
            }
            seen.push(k);
        }
    }
    let order = [
        "tabs-session",
        "session-group-id",
        "join-show",
        "session-group-link",
        "session-group-qr",
        "session-switch",
        "session-select-trigger",
        "session-end",
    ];
    let mut last = None;
    for k in order {
        let i = seen
            .iter()
            .position(|x| x == k)
            .unwrap_or_else(|| panic!("Tab never reached {k}: {seen:?}"));
        assert!(last.is_none_or(|l| i > l), "{k} is out of order: {seen:?}");
        last = Some(i);
    }
}

#[test]
fn a_build_without_the_support_link_shows_it_nowhere() {
    // The Mac App Store allows no link that asks for money outside its own purchases.
    for route in [None, Some(Route::Settings)] {
        for shown in [true, false] {
            let mut state = State::new();
            state.support_link = shown;
            let key = match route {
                None => "setup-link-support",
                Some(_) => "settings-link-support",
            };
            if let Some(r) = route {
                apply(&mut state, Intent::GoTab(r));
            }
            let rt = runtime(state, SIZES[0]);
            assert_eq!(info(&rt, key).is_some(), shown, "{key}");
        }
    }
}

#[test]
fn screens_links_take_focus_and_open() {
    let cases = [
        (State::new(), "setup-link-support", Link::Support),
        (State::new(), "setup-link-site", Link::Site),
        (State::new(), "setup-link-terms", Link::Terms),
        (tour(4), "tour-support", Link::Support),
        (tour(5), "question-privacy", Link::Privacy),
    ];
    for (state, key, link) in cases {
        let url = link.url();
        for how in [Key::Enter, Key::Text(" ".into())] {
            let mut rt = runtime(state.clone(), SIZES[0]);
            tab_to(&mut rt, key);
            assert_eq!(info(&rt, key).unwrap().role, "link", "{key}");
            rt.take_url_requests();
            press(&mut rt, how.clone());
            assert_eq!(recorded(), [Intent::OpenLink(link)], "{key}");
            let asked = rt.take_url_requests();
            assert_eq!(asked.len(), 1, "{key}: one request");
            assert!(
                asked[0].starts_with(url.trim_end_matches('/')),
                "{key}: {asked:?}"
            );
        }
    }
    // Settings: the GitHub link and the `Open issue` button-link.
    for (key, link) in [
        ("settings-link-github", Link::Source),
        ("settings-issue", Link::Issue),
        ("settings-link-licenses", Link::Licences),
        ("settings-link-privacy", Link::Privacy),
        ("settings-link-support", Link::Support),
    ] {
        let url = link.url();
        let mut state = State::new();
        apply(&mut state, Intent::GoTab(Route::Settings));
        let mut rt = runtime(state, SIZES[0]);
        tab_to(&mut rt, key);
        assert_eq!(info(&rt, key).unwrap().role, "link", "{key}");
        rt.take_url_requests();
        press(&mut rt, Key::Enter);
        assert_eq!(recorded(), [Intent::OpenLink(link)], "{key}");
        let asked = rt.take_url_requests();
        assert_eq!(asked.len(), 1, "{key}: one request");
        assert!(
            asked[0].starts_with(url.trim_end_matches('/')),
            "{key}: {asked:?}"
        );
    }
}

const INSTALL: &str = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";

/// The settings of someone who shares usage data.
fn sharing_settings() -> State {
    let mut s = State::new();
    apply(
        &mut s,
        Intent::Restore(Restored {
            share: Share::Yes,
            install: Some(INSTALL.into()),
            new_installation: false,
            tour_seen: true,
            ..Restored::default()
        }),
    );
    apply(&mut s, Intent::GoTab(Route::Settings));
    s
}

#[test]
fn settings_shows_the_install_id_only_while_sharing() {
    for size in SIZES {
        let mut rt = runtime(sharing_settings(), size);
        assert!(shows(&rt, "Installation ID") && shows(&rt, INSTALL));
        // Whole, on one line, inside its card, under the switch and above the policy.
        let id = info(&rt, "settings-install-id").unwrap().rect;
        let card = info(&rt, "settings-privacy-group").unwrap().rect;
        assert!(id[0] >= card[0] && id[0] + id[2] <= card[0] + card[2]);
        assert!(id[3] < 24.0, "one line: {id:?}");
        let top = |key: &str| info(&rt, key).unwrap().rect[1];
        assert!(top("settings-share") < id[1] && id[1] < top("settings-link-privacy"));
        let copy = info(&rt, "settings-install-copy").unwrap();
        assert_eq!(copy.role, "button");
        assert!(shows(&rt, "Copy"));
        tab_to(&mut rt, "settings-install-copy");
        press(&mut rt, Key::Enter);
        assert_eq!(recorded(), [Intent::CopyInstallId]);
        assert!(shows(&rt, st::COPIED_INSTALL_ID));

        tab_to(&mut rt, "settings-share");
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.share, Share::No);
        assert!(!shows(&rt, "Installation ID") && !shows(&rt, INSTALL));
        assert!(!has(&rt, "settings-install-copy"));
    }
    for share in [Share::Unasked, Share::No] {
        let mut s = sharing_settings();
        s.share = share;
        let rt = runtime(s, SIZES[0]);
        assert!(!shows(&rt, "Installation ID") && !shows(&rt, INSTALL));
    }
}

#[test]
fn settings_groups_are_in_order_and_hold_their_rows() {
    for size in SIZES {
        let rt = runtime(sharing_settings(), size);
        let rect = |key: &str| info(&rt, key).unwrap_or_else(|| panic!("{key}")).rect;
        let inside = |key: &str, card: &str| {
            let (r, c) = (rect(key), rect(card));
            assert!(
                r[1] >= c[1] && r[1] + r[3] <= c[1] + c[3],
                "{key} in {card}"
            );
        };
        for key in ["settings-share", "settings-link-privacy"] {
            inside(key, "settings-privacy-group");
        }
        for key in ["settings-tour", "settings-issue", "settings-link-support"] {
            inside(key, "settings-about-group");
        }
        let order = [
            "settings-celebration",
            "settings-h-privacy",
            "settings-privacy-group",
            "settings-h-about",
            "settings-about-group",
            "settings-links",
        ];
        for pair in order.windows(2) {
            let (a, b) = (rect(pair[0]), rect(pair[1]));
            assert!(a[1] + a[3] <= b[1], "{pair:?}: {a:?}, {b:?}");
        }
        // One line, with names assistive technology can read.
        for (key, name) in [
            ("settings-link-github", "Source code"),
            ("settings-link-licenses", "Licences"),
        ] {
            assert_eq!(rect(key)[1], rect("settings-link-github")[1]);
            let link = info(&rt, key).unwrap();
            assert_eq!(link.accessible_name.as_deref(), Some(name));
        }
    }
}

#[test]
fn every_control_has_a_tooltip() {
    let mut states = poses();
    states.push(("tour-3", tour(2)));
    states.push(("question", tour(5)));
    states.push(("settings, sharing", sharing_settings()));
    for (name, state) in states {
        let rt = runtime(state, SIZES[0]);
        let bare: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting && ["button", "checkbox", "switch", "tab", "combobox"].contains(&e.role)
            })
            .filter(|e| e.help.as_deref().is_none_or(str::is_empty))
            .map(|e| e.key)
            .collect();
        assert!(bare.is_empty(), "{name}: no tooltip on {bare:?}");
    }
}

#[test]
fn a_copy_shows_what_was_copied() {
    let mut rt = runtime(session_live(), SIZES[0]);
    assert!(!shows(&rt, st::COPIED_CODE));
    click(&mut rt, "session-group-id");
    assert!(shows(&rt, st::COPIED_CODE));
    let mut s = session_live();
    apply(&mut s, Intent::Copied(Copied::Qr));
    assert!(shows(&runtime(s, SIZES[0]), st::COPIED_QR));
}

/// The button itself, on every platform: the window only mounts it on macOS.
#[test]
fn pin_button_shows_and_toggles_the_switch() {
    fn alone(s: &State, _: &mut Cx<State>) -> El {
        rune::col()
            .w_full()
            .h_full()
            .child(super::pin_button(s.pinned, recording))
    }
    let mut rt = Runtime::new(State::new(), alone, SIZES[0], Env::new(true, 1.0));
    for on in [true, false] {
        rt.frame(1.0 / 60.0);
        click(&mut rt, "pin");
        assert_eq!(rt.state.pinned, on);
    }
}

#[test]
fn the_screen_list_at_the_bottom_of_the_session_stays_in_the_window() {
    let mut voted = session_live();
    let emoji = voted.session().unwrap().options[0].emoji.clone();
    for _ in 0..3 {
        apply(
            &mut voted,
            Intent::Session(Event::Vote {
                emoji: emoji.clone(),
            }),
        );
    }
    for (name, mut state) in [("waiting", session_live()), ("live", voted)] {
        let displays = (0..4)
            .map(|i| DisplayInfo {
                name: format!("D{i}"),
                title: Some(format!("A screen with a long name {i}")),
                position: (i * 1000, 0),
                size: (1000, 800),
                scale: 1.0,
                primary: i == 0,
            })
            .collect();
        apply(&mut state, Intent::DisplaysChanged(displays));
        let size = SIZES[0];
        let mut rt = runtime(state, size);
        click(&mut rt, "session-select-trigger");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        for i in 0..4 {
            let Some(o) = info(&rt, &format!("session-select-opt{i}")) else {
                panic!(
                    "{name}: no option {i}; trigger {:?}, list {:?}",
                    info(&rt, "session-select-trigger").map(|e| e.rect),
                    info(&rt, "session-select-list").map(|e| e.rect)
                );
            };
            let [x, y, w, h] = o.rect;
            assert!(
                x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1,
                "{name}: option {i} is outside the window: {:?} in {size:?}",
                o.rect
            );
        }
        // Whether the list is open is this thread's view state: close it for the next pose.
        click(&mut rt, "session-select-trigger");
    }
}

#[test]
fn large_totals_are_shortened_and_the_lanes_stay_in_the_window() {
    let mut s = session_live();
    let emoji = s.session().unwrap().options[0].emoji.clone();
    for _ in 0..1_234_567 {
        apply(
            &mut s,
            Intent::Session(Event::Vote {
                emoji: emoji.clone(),
            }),
        );
    }
    for size in SIZES {
        let rt = runtime(s.clone(), size);
        assert!(shows(&rt, "1.23M"));
        for key in ["session-card0", "session-total0", "session-pace"] {
            let [x, _, w, _] = info(&rt, key).unwrap().rect;
            assert!(x >= 0.0 && x + w <= size.0, "{key}: {x} + {w} in {size:?}");
        }
        // The total ends where the card's padding begins: the bars have taken the rest.
        let [cx, _, cw, _] = info(&rt, "session-card0").unwrap().rect;
        let [tx, _, tw, _] = info(&rt, "session-total0").unwrap().rect;
        assert!(tx + tw <= cx + cw + 0.5);
    }
}

// --- The tour ---

/// The tour of a new installation.
fn tour(index: usize) -> State {
    let mut s = State::new();
    apply(&mut s, Intent::Restore(Restored::default()));
    apply(&mut s, Intent::RevealTour);
    for _ in 0..index {
        apply(&mut s, Intent::TourNext);
    }
    s
}

/// The tour shown again to someone who has answered the question.
fn answered_tour(index: usize) -> State {
    let mut s = tour(index);
    s.share = Share::No;
    s
}

#[test]
fn tour_every_page_fits_both_window_sizes() {
    for size in SIZES {
        for index in 0..5 {
            let rt = runtime(tour(index), size);
            assert!(!has(&rt, "tabs") && !has(&rt, "footer"), "the whole window");
            for key in ["tour-title", "tour-next", "tour-dots"] {
                let r = info(&rt, key)
                    .unwrap_or_else(|| panic!("{key} on page {index}"))
                    .rect;
                assert!(
                    r[1] >= 0.0 && r[1] + r[3] <= size.1,
                    "{key} {r:?} at {size:?}"
                );
            }
            let page = info(&rt, &format!("tour-page{index}")).unwrap().rect;
            let top = info(&rt, "tour-top").unwrap().rect;
            let foot = info(&rt, "tour-foot").unwrap().rect;
            assert!(
                page[1] >= top[1] + top[3] && page[1] + page[3] <= foot[1],
                "page {index} {page:?} runs into the bars at {size:?}"
            );
            assert_eq!(has(&rt, "tour-skip"), index < 4);
            assert!(!shows(&rt, st::TOUR_DONE), "the question comes next");
            assert_eq!(
                shows(&runtime(answered_tour(index), size), st::TOUR_DONE),
                index == 4
            );
            assert_eq!(has(&rt, "tour-back"), index > 0);
        }
    }
}

#[test]
fn tour_by_keyboard_goes_to_the_new_session() {
    let mut rt = runtime(answered_tour(0), (382.0, 674.0));
    tab_to(&mut rt, "tour-next");
    for _ in 0..5 {
        press(&mut rt, Key::Enter);
    }
    assert_eq!(rt.state.tour, None);
    assert!(has(&rt, "setup-start"));
}

/// Return pressed once too often must not answer the question.
#[test]
fn the_question_is_answered_only_on_purpose() {
    let mut rt = runtime(tour(0), (382.0, 674.0));
    tab_to(&mut rt, "tour-next");
    for _ in 0..8 {
        press(&mut rt, Key::Enter);
    }
    assert!(rt.state.asking());
    assert_eq!(rt.state.share, Share::Unasked);
}

/// The words are what people agree to: a change here needs a new look at the privacy policy.
#[test]
fn the_question_has_the_agreed_words() {
    let rt = runtime(tour(5), SIZES[0]);
    for words in [
        "Help make plodo better?",
        "Tell us which features help in a talk, and what breaks. That's how we pick what to fix next.",
        "Features you use, errors, app and system version",
        "A random ID for this installation, linked to the sessions you start and their statistics",
        "Never names, session codes or anything you type",
        "Stored in the EU, never sold or used for ads. Change your mind any time in Settings.",
        "Privacy policy",
        "No, thanks",
        "Yes, share",
    ] {
        assert!(shows(&rt, words), "{words}");
    }
    // In the colour of body text: the muted grey of the guide is below WCAG AA on the light window.
    assert_eq!(
        info(&rt, "tour-text").unwrap().text_color,
        Some(crate::theme::T.colors.text.color())
    );
}

/// Nothing may run into the buttons or off the window.
#[test]
fn the_question_fits_both_window_sizes() {
    for size in SIZES {
        let rt = runtime(tour(5), size);
        let title = info(&rt, "tour-title").unwrap().rect;
        assert!(title[3] < 40.0, "the title on one line: {title:?}");
        let page = info(&rt, "tour-page5").unwrap().rect;
        let top = info(&rt, "tour-top").unwrap().rect;
        let foot = info(&rt, "tour-foot").unwrap().rect;
        assert!(
            page[1] >= top[1] + top[3] && page[1] + page[3] <= foot[1],
            "{page:?} runs into the bars at {size:?}"
        );
        assert!(foot[1] + foot[3] <= size.1);
    }
}

#[test]
fn the_question_has_two_equal_answers_that_both_work() {
    for size in SIZES {
        for (key, share) in [("question-no", Share::No), ("question-yes", Share::Yes)] {
            let mut rt = runtime(tour(5), size);
            assert!(shows(&rt, st::QUESTION_TITLE) && shows(&rt, st::QUESTION_LEAD));
            for gone in ["tour-next", "tour-skip", "tour-back", "tour-dots"] {
                assert!(!has(&rt, gone), "{gone}");
            }
            let no = info(&rt, "question-no").unwrap().rect;
            let yes = info(&rt, "question-yes").unwrap().rect;
            assert!((no[2] - yes[2]).abs() < 0.5 && no[3] == yes[3] && no[1] == yes[1]);
            let look = |key: &str, label: &str| {
                let e = info(&rt, key).unwrap();
                let words = rt
                    .elements()
                    .into_iter()
                    .find(|e| !e.exiting && e.text.as_deref() == Some(label));
                (e.fill, e.border_color, e.radius, words.unwrap().text_color)
            };
            assert!(
                look("question-no", st::QUESTION_NO) == look("question-yes", st::QUESTION_YES),
                "neither answer stands out"
            );
            for (button, label) in [(no, st::QUESTION_NO), (yes, st::QUESTION_YES)] {
                let words = rt
                    .elements()
                    .into_iter()
                    .find(|e| !e.exiting && e.text.as_deref() == Some(label))
                    .unwrap()
                    .rect;
                assert!(
                    words[0] >= button[0] + 4.0
                        && words[0] + words[2] <= button[0] + button[2] - 4.0,
                    "{label}: {words:?} in {button:?}"
                );
            }
            click(&mut rt, key);
            assert_eq!(rt.state.share, share);
            assert!(has(&rt, "setup-start"));
            assert_eq!(shows(&rt, st::THANKS), share == Share::Yes);
        }
    }
}

/// A double-click (or an impatient third press) on the button that led here must not answer: the answers are clear of every
/// place that was pressed to get to the question.
#[test]
fn the_question_is_not_answered_by_pressing_on_where_the_guide_was_left() {
    for size in SIZES {
        // The Mac App Store build has a page less.
        for (support, last) in [(true, 4), (false, 3)] {
            for (key, from) in [
                ("tour-next", last),
                ("tour-skip", 0),
                ("tour-skip", last - 1),
            ] {
                let mut state = tour(0);
                state.support_link = support;
                for _ in 0..from {
                    apply(&mut state, Intent::TourNext);
                }
                let mut rt = runtime(state, size);
                let was = info(&rt, key).unwrap().rect;
                // Its middle, and near its four corners.
                for (fx, fy) in [(0.5, 0.5), (0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)] {
                    let at = (was[0] + fx * was[2], was[1] + fy * was[3]);
                    for _ in 0..4 {
                        rt.pointer_move(at.0, at.1);
                        rt.pointer_down(at.0, at.1);
                        rt.pointer_up(at.0, at.1);
                        rt.frame(1.0 / 60.0);
                    }
                    assert!(rt.state.asking(), "{key} at {size:?}");
                    assert_eq!(rt.state.share, Share::Unasked, "{key} at {size:?}");
                }
                rt.settle_all();
                rt.frame(1.0 / 60.0);
                // Nor may it open the policy.
                assert_eq!(rt.take_url_requests().len(), 0, "{key} at {size:?}");
                for answer in ["question-no", "question-yes", "question-privacy"] {
                    let r = info(&rt, answer).unwrap().rect;
                    let clear = r[1] + r[3] + 8.0 <= was[1] || r[1] >= was[1] + was[3] + 8.0;
                    assert!(clear, "{answer} {r:?} is too near {key} {was:?}");
                }
            }
        }
    }
}

#[test]
fn the_question_by_keyboard() {
    // Arrived at with the keyboard, or with the pointer: nothing has focus either way.
    let mut by_key = runtime(tour(4), SIZES[0]);
    tab_to(&mut by_key, "tour-next");
    press(&mut by_key, Key::Enter);
    let mut by_click = runtime(tour(4), SIZES[0]);
    click(&mut by_click, "tour-next");
    for mut rt in [by_key, by_click] {
        assert!(rt.state.asking());
        assert_eq!(focused(&rt), None);
        for key in [Key::Escape, Key::Enter, Key::Text(" ".into())] {
            press(&mut rt, key);
        }
        assert_eq!(rt.state.share, Share::Unasked);
        for key in ["question-privacy", "question-no", "question-yes"] {
            press(&mut rt, Key::Tab);
            assert_eq!(focused(&rt).as_deref(), Some(key));
            // Escape is no answer, wherever the focus is.
            press(&mut rt, Key::Escape);
            assert!(rt.state.asking() && rt.state.share == Share::Unasked);
            if focused(&rt).is_none() {
                tab_to(&mut rt, key);
            }
        }
    }
}

#[test]
fn tour_skip_and_the_settings_row_that_brings_it_back() {
    let mut rt = runtime(tour(0), (382.0, 674.0));
    click(&mut rt, "tour-skip");
    assert!(rt.state.asking(), "the question first");
    let mut rt = runtime(answered_tour(0), (382.0, 674.0));
    click(&mut rt, "tour-skip");
    assert_eq!(rt.state.tour, None);
    click(&mut rt, "tabs-settings");
    click(&mut rt, "settings-tour");
    assert_eq!(rt.state.tour.map(|t| t.index), Some(0));
}

#[test]
fn tour_of_the_mac_store_build_has_no_support_page() {
    let mut s = answered_tour(0);
    s.support_link = false;
    for _ in 0..3 {
        apply(&mut s, Intent::TourNext);
    }
    let rt = runtime(s, (382.0, 674.0));
    assert!(shows(&rt, st::TOUR_DONE) && !has(&rt, "tour-support") && !has(&rt, "tour-skip"));
}

/// The first page of a new installation comes in after the window's first frame, which plays no entrance.
#[test]
fn tour_opens_with_the_logo_and_who_this_is() {
    let mut s = tour(0);
    s.tour = s.tour.map(|t| plodo_core::app::Tour {
        revealed: false,
        ..t
    });
    let mut rt = moving(s, SIZES[0]);
    assert!(!has(&rt, "tour-logo"), "hidden until revealed");
    apply(&mut rt.state, Intent::RevealTour);
    rt.invalidate();
    rt.frame(0.1);
    rt.frame(0.2);
    assert!(info(&rt, "tour-logo").unwrap().opacity < 1.0, "it comes in");
    rt.settle_all();
    rt.frame(5.0);
    let logo = info(&rt, "tour-logo").unwrap();
    assert_eq!(logo.opacity, 1.0);
    assert!(logo.rect[2] >= 0.6 * SIZES[0].0, "large: {:?}", logo.rect);
    assert!(shows(&rt, "Welcome to plodo"));
    assert!(shows(
        &rt,
        "Live emoji reactions from your audience, floating over your slides."
    ));
}

/// The reactions of the next page rise when it comes, and come to rest.
#[test]
fn tour_reactions_rise_with_their_page() {
    let mut rt = moving(tour(0), SIZES[0]);
    rt.click("tour-next");
    rt.frame(0.1);
    rt.frame(0.2);
    let early = info(&rt, "tour-float0").unwrap();
    for i in 0..600 {
        rt.frame(0.2 + f64::from(i) / 60.0);
    }
    let settled = info(&rt, "tour-float0").unwrap();
    assert!(
        early.rect[1] > settled.rect[1] + 10.0 || early.opacity < 0.5,
        "not moving: {:?} then {:?}",
        early.rect,
        settled.rect
    );
    rt.frame(20.0);
    assert_eq!(
        info(&rt, "tour-float0").unwrap().rect,
        settled.rect,
        "at rest"
    );
}

#[test]
fn a_request_on_its_way_is_named_on_its_button() {
    let mut s = State::new();
    choose(&mut s, 1);
    apply(&mut s, Intent::Start);
    let rt = runtime(s, SIZES[0]);
    assert!(texts(&rt).iter().any(|t| t == "Starting…"));
}

fn frames(rt: &mut Runtime<State>, seconds: f64) {
    for _ in 0..(seconds * 60.0).round().max(1.0) as u32 {
        rt.frame(1.0 / 60.0);
    }
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    rt.click(key);
    frames(rt, 1.0 / 60.0);
}

fn centre(rt: &Runtime<State>, key: &str) -> (f32, f32) {
    let r = info(rt, key).unwrap_or_else(|| panic!("{key}")).rect;
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

/// Whether holding the pointer down on `key` changes how it looks.
fn answers_a_press(state: State, key: &str) -> bool {
    let mut rt = moving(state, (400.0, 1800.0));
    frames(&mut rt, 1.0);
    let (x, y) = centre(&rt, key);
    rt.pointer_move(x, y);
    frames(&mut rt, 0.5);
    let look = |rt: &Runtime<State>| {
        let e = info(rt, key).unwrap();
        (e.scale, format!("{:?}", e.effective_fill))
    };
    let hovered = look(&rt);
    rt.pointer_down(x, y);
    frames(&mut rt, 0.3);
    look(&rt) != hovered
}

#[test]
fn every_pressable_answers_while_held() {
    const ROLES: [&str; 7] = [
        "button", "tab", "radio", "checkbox", "switch", "link", "combobox",
    ];
    let mut poses = poses();
    let mut waiting = session_live();
    apply(&mut waiting, Intent::SetCelebrate(true));
    poses.push(("sharing", sharing_settings()));
    poses.push(("waiting", waiting));
    let mut silent = Vec::new();
    for (name, state) in poses {
        let keys: Vec<String> = moving(state.clone(), (400.0, 1800.0))
            .elements()
            .into_iter()
            .filter(|e| ROLES.contains(&e.role) && !e.disabled && !e.inert)
            .filter_map(|e| e.key)
            .collect();
        for key in keys {
            // A link inside a sentence stays as text is; the system gives it the pointing hand.
            if key.contains("-link-terms")
                || key.starts_with("setup-link")
                || key == "settings-link-github"
                || key == "settings-link-licenses"
            {
                continue;
            }
            if !answers_a_press(state.clone(), &key) {
                silent.push(format!("{name}: {key}"));
            }
        }
    }
    assert!(silent.is_empty(), "no answer to a press: {silent:#?}");
}

#[test]
fn the_selection_glides_to_the_pressed_tab_and_level() {
    for (from, to, pill) in [
        ("tabs-session", "tabs-settings", "tabs-pill"),
        (
            "session-density-2",
            "session-density-0",
            "session-density-pill",
        ),
    ] {
        let mut s = session_live();
        apply(&mut s, Intent::SetCelebrate(true));
        let mut rt = moving(s, (400.0, 1800.0));
        frames(&mut rt, 1.0);
        let selected = |rt: &Runtime<State>| {
            rt.elements()
                .into_iter()
                .find(|e| !e.exiting && e.key.as_deref().is_some_and(|k| k.starts_with(pill)))
                .unwrap_or_else(|| panic!("no {pill}"))
                .rect[0]
        };
        let start = selected(&rt);
        tap(&mut rt, to);
        frames(&mut rt, 0.05);
        let under_way = selected(&rt);
        frames(&mut rt, 1.0);
        let end = selected(&rt);
        assert!((start - end).abs() > 20.0, "{from} to {to}: {start} {end}");
        assert!(
            (under_way - end).abs() > 2.0,
            "{from} to {to}: it jumped to {under_way}"
        );
    }
}

#[test]
fn a_picked_reaction_and_its_number_pop_in() {
    let mut rt = moving(State::new(), SIZES[0]);
    frames(&mut rt, 0.5);
    tap(&mut rt, "setup-emoji1");
    frames(&mut rt, 0.03);
    let badge = info(&rt, "setup-order1").unwrap();
    assert!(badge.scale < 0.95, "{}", badge.scale);
    frames(&mut rt, 1.5);
    assert!((info(&rt, "setup-order1").unwrap().scale - 1.0).abs() < 0.01);
}

fn count_x(rt: &Runtime<State>) -> f32 {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref().is_some_and(|t| t.ends_with(" of 3")))
        .unwrap()
        .rect[0]
        - info(rt, "setup-title").unwrap().rect[0]
}

/// How far the count strays sideways in the next 0.4 s.
fn shake(rt: &mut Runtime<State>, rest: f32) -> f32 {
    let mut most: f32 = 0.0;
    for _ in 0..24 {
        frames(rt, 1.0 / 60.0);
        most = most.max((count_x(rt) - rest).abs());
    }
    most
}

#[test]
fn a_fourth_pick_shakes_the_count_and_picks_nothing() {
    let mut s = State::new();
    choose(&mut s, 3);
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    let rest = count_x(&rt);
    let ids = rt.state.setup.chosen_ids();
    let (x, y) = centre(&rt, "setup-emoji3");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    assert!(shake(&mut rt, rest) > 2.0, "the count did not move");
    assert_eq!(rt.state.setup.chosen_ids(), ids);
    assert!(info(&rt, "setup-emoji3").unwrap().disabled);
    // Back on the screen later, it stands still.
    tap(&mut rt, "tabs-settings");
    frames(&mut rt, 1.0);
    tap(&mut rt, "tabs-session");
    assert!(shake(&mut rt, rest) < 0.5, "it shook again by itself");
}

#[test]
fn picks_and_levels_tap_the_trackpad() {
    let mut s = State::new();
    let mut rt = moving(s.clone(), SIZES[0]);
    tap(&mut rt, "setup-emoji1");
    assert_eq!(rt.take_haptics(), vec![rune::Haptic::Selection]);
    s = session_live();
    apply(&mut s, Intent::SetCelebrate(true));
    let mut rt = moving(s, (400.0, 1800.0));
    frames(&mut rt, 0.5);
    tap(&mut rt, "session-density-0");
    assert_eq!(rt.take_haptics(), vec![rune::Haptic::Selection]);
    frames(&mut rt, 0.5);
    tap(&mut rt, "session-density-0");
    assert!(rt.take_haptics().is_empty(), "nothing changed");
}

#[test]
fn a_reaction_picked_before_the_screen_showed_stands_still() {
    let mut s = State::new();
    choose(&mut s, 3);
    let rt = moving(s, SIZES[0]);
    let face = info(&rt, "setup-face0").unwrap();
    assert!((face.scale - 1.0).abs() < 0.001, "{}", face.scale);
}

#[test]
fn support_comes_before_reporting_a_bug() {
    let mut s = State::new();
    apply(&mut s, Intent::GoTab(Route::Settings));
    s.support_link = true;
    let rt = runtime(s, (400.0, 1800.0));
    let y = |key: &str| info(&rt, key).unwrap().rect[1];
    assert!(y("settings-tour") < y("settings-link-support"));
    assert!(y("settings-link-support") < y("settings-issue"));
}

#[test]
fn a_gliding_pill_passes_under_the_words_it_leaves() {
    for (from, to, pill) in [
        ("tabs-session", "tabs-settings", "tabs-pill"),
        (
            "session-density-0",
            "session-density-2",
            "session-density-pill",
        ),
    ] {
        let mut s = session_live();
        apply(&mut s, Intent::SetCelebrate(true));
        if from == "session-density-0" {
            apply(
                &mut s,
                Intent::SetDensity(plodo_core::throttle::Density::ALL[0]),
            );
        }
        let mut rt = moving(s, (400.0, 1800.0));
        frames(&mut rt, 1.0);
        tap(&mut rt, to);
        let mut covered = 0;
        for _ in 0..30 {
            frames(&mut rt, 1.0 / 60.0);
            let (x, y) = centre(&rt, from);
            let stack: Vec<String> = rt
                .elements_at(x, y)
                .into_iter()
                .filter_map(|p| p.key.as_deref().map(str::to_string))
                .collect();
            let at = |want: &str| stack.iter().position(|k| k.starts_with(want));
            if let (Some(p), Some(f)) = (at(pill), at(from)) {
                covered += 1;
                assert!(f < p, "{from}: the pill is on top: {stack:?}");
            }
        }
        assert!(covered > 0, "{from}: the pill never passed over it");
    }
}

#[test]
fn links_show_a_pointing_hand() {
    let mut settings = State::new();
    apply(&mut settings, Intent::GoTab(Route::Settings));
    settings.support_link = true;
    let mut setup = State::new();
    setup.support_link = true;
    for (state, keys) in [
        (
            settings,
            &[
                "settings-link-privacy",
                "settings-issue",
                "settings-link-support",
                "settings-link-github",
                "settings-link-licenses",
            ][..],
        ),
        (
            setup,
            &["setup-link-terms", "setup-link-site", "setup-link-support"][..],
        ),
    ] {
        let mut rt = runtime(state, (400.0, 1800.0));
        for key in keys {
            let (x, y) = centre(&rt, key);
            rt.pointer_move(x, y);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.cursor(), rune::Cursor::Pointer, "{key}");
        }
    }
}

#[test]
fn the_words_of_a_choice_never_fade_as_the_pill_arrives() {
    for (to, word) in [
        ("tabs-settings", "Settings"),
        ("tabs-settings", "Session"),
        ("session-density-0", "Calm"),
        ("session-density-0", "Full"),
    ] {
        let mut s = session_live();
        apply(&mut s, Intent::SetCelebrate(true));
        let mut rt = moving(s, (400.0, 1800.0));
        frames(&mut rt, 1.0);
        tap(&mut rt, to);
        for frame in 0..20 {
            let seen: Vec<f32> = rt
                .elements()
                .into_iter()
                .filter(|e| e.text.as_deref() == Some(word))
                .map(|e| e.opacity)
                .collect();
            assert_eq!(seen, [1.0], "{to}, {word}, frame {frame}");
            frames(&mut rt, 1.0 / 60.0);
        }
    }
}

#[test]
fn the_start_button_rises_under_the_pointer() {
    let mut s = State::new();
    choose(&mut s, 1);
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    let (x, y) = centre(&rt, "setup-start");
    let at_rest = info(&rt, "setup-start").unwrap();
    rt.pointer_move(x, y);
    frames(&mut rt, 0.5);
    let hovered = info(&rt, "setup-start").unwrap();
    assert!(hovered.scale > 1.01, "{}", hovered.scale);
    assert_ne!(
        format!("{:?}", at_rest.effective_fill),
        format!("{:?}", hovered.effective_fill)
    );
}

/// What the network does: no input caused it, so the app asks for it to be animated.
fn arrives(rt: &mut Runtime<State>, intent: Intent) {
    rt.update(move |s, tx| {
        tx.animated();
        apply(s, intent);
    });
    frames(rt, 1.0 / 60.0);
}

fn rect_of(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    info(rt, key).unwrap_or_else(|| panic!("{key}")).rect
}

#[test]
fn the_tabs_bring_their_screen_in_from_their_side() {
    let mut rt = moving(session_live(), SIZES[0]);
    frames(&mut rt, 1.0);
    for (tab, key, sign) in [
        ("tabs-settings", "settings", 1.0),
        ("tabs-session", "session", -1.0),
    ] {
        tap(&mut rt, tab);
        let under_way = rect_of(&rt, key)[0];
        frames(&mut rt, 1.0);
        let rest = rect_of(&rt, key)[0];
        assert!((under_way - rest) * sign > 3.0, "{tab}: {under_way} {rest}");
    }
}

#[test]
fn the_picked_reactions_travel_to_the_waiting_screen() {
    let mut s = State::new();
    choose(&mut s, 2);
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    let tile = rect_of(&rt, "setup-face0");
    tap(&mut rt, "setup-start");
    arrives(
        &mut rt,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        }),
    );
    let setting_out = rect_of(&rt, "session-pick0")[1];
    frames(&mut rt, 1.5);
    let there = rect_of(&rt, "session-pick0")[1];
    assert!(
        (setting_out - tile[1]).abs() < (there - tile[1]).abs(),
        "from {} by {setting_out} to {there}",
        tile[1]
    );
}

#[test]
fn the_first_reaction_folds_the_invitation_into_the_strip() {
    let mut s = session_live();
    apply(&mut s, Intent::SetCelebrate(true));
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    // The session id travels into the strip; the large code leaves.
    let big = rect_of(&rt, "join-code");
    arrives(
        &mut rt,
        Intent::Session(Event::Vote {
            emoji: PALETTE[0].id.to_string(),
        }),
    );
    let setting_out = rect_of(&rt, "join-code")[3];
    frames(&mut rt, 1.5);
    let small = rect_of(&rt, "join-code")[3];
    assert!(
        small < setting_out && setting_out <= big[3],
        "{big:?} {setting_out} {small}"
    );
    assert!(!has(&rt, "join-qr"));
}

fn recap_count(rt: &Runtime<State>) -> u64 {
    super::recap::counted().first().copied().unwrap_or_else(|| {
        panic!("nothing counted: {:?}", texts(rt));
    })
}

#[test]
fn the_recap_arrives_in_turn_and_counts_up() {
    let mut s = session_live();
    for _ in 0..40 {
        apply(
            &mut s,
            Intent::Session(Event::Vote {
                emoji: PALETTE[0].id.to_string(),
            }),
        );
    }
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    tap(&mut rt, "session-end");
    let title = info(&rt, "recap-title").unwrap();
    assert!(title.opacity < 0.9);
    assert_eq!(recap_count(&rt), 0);
    let mut tx_t = 10.0;
    rt.update(|_, tx| {
        super::recap::poll(true, 10.0, tx);
    });
    tx_t += 0.3;
    rt.update(move |_, tx| {
        super::recap::poll(true, tx_t, tx);
    });
    let part = recap_count(&rt);
    assert!(part > 0 && part < 40, "{part}");
    rt.update(|_, tx| {
        super::recap::poll(true, 20.0, tx);
    });
    assert_eq!(recap_count(&rt), 40);
}

#[test]
fn the_screen_list_grows_from_its_button() {
    let mut s = State::new();
    apply(&mut s, Intent::GoTab(Route::Settings));
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    tap(&mut rt, "settings-select-trigger");
    let list = info(&rt, "settings-select-list").unwrap();
    assert!(list.scale < 0.99, "{}", list.scale);
}

#[test]
fn a_screen_that_is_left_is_gone_at_once() {
    let mut s = session_live();
    apply(&mut s, Intent::SetCelebrate(true));
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    for press in ["tabs-settings", "tabs-session", "session-end"] {
        tap(&mut rt, press);
        frames(&mut rt, 2.0 / 60.0);
        let left: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| e.exiting && e.opacity > 0.01 && e.path.contains("content/screen/"))
            .map(|e| (e.path, e.opacity))
            .take(3)
            .collect();
        assert!(left.is_empty(), "{press}: {left:?}");
        frames(&mut rt, 1.0);
    }
}

fn vote(i: usize) -> Intent {
    Intent::Session(Event::Vote {
        emoji: PALETTE[i].id.to_string(),
    })
}

/// A live session on screen, at rest, with the sample clock running.
fn live_room() -> Runtime<State> {
    let mut s = session_live();
    apply(&mut s, Intent::SetCelebrate(true));
    // Reacted to, so that it is the room and not the invitation; two, so that a third does not move the others.
    for i in [0, 0, 0, 1, 1] {
        apply(&mut s, vote(i));
    }
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 1.0);
    rt
}

/// A second goes by.
fn later(rt: &mut Runtime<State>) {
    let t = rt.state.clock() + 1.0;
    arrives(rt, Intent::Sample { t });
}

fn first_text(rt: &Runtime<State>, prefix: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.text.is_some() && e.key.as_deref().is_some_and(|k| k.starts_with(prefix)))
        .unwrap_or_else(|| panic!("{prefix}"))
}

#[test]
fn a_number_that_changes_rolls_up_into_place() {
    let mut rt = live_room();
    for prefix in ["session-pace-n", "session-total0-n"] {
        let rest = first_text(&rt, prefix).rect[1];
        arrives(&mut rt, vote(0));
        let rolling = first_text(&rt, prefix);
        assert!(
            rolling.rect[1] > rest + 2.0,
            "{prefix}: {} {rest}",
            rolling.rect[1]
        );
        assert_eq!(rolling.opacity, 1.0, "{prefix} would flicker in a burst");
        // Inside its own box: the box stays, the new number comes from just under it and the old one leaves over it.
        let frame = prefix.trim_end_matches("-n");
        let frame = if frame == "session-pace" {
            "session-pace-number"
        } else {
            frame
        };
        let [_, y, _, h] = rect_of(&rt, frame);
        assert!((y - rest).abs() < 0.5, "{prefix}: the box moved");
        assert!(
            rolling.rect[1] > y + h * 0.5,
            "{prefix} did not come from below the box"
        );
        let left = rt
            .elements()
            .into_iter()
            .find(|e| {
                e.exiting
                    && e.text.is_some()
                    && e.key.as_deref().is_some_and(|k| k.starts_with(prefix))
            })
            .unwrap_or_else(|| panic!("{prefix}: the old one is gone at once"));
        assert!(
            left.rect[1] < rest,
            "{prefix}: the old one did not leave upwards"
        );
        frames(&mut rt, 1.0);
        assert!((first_text(&rt, prefix).rect[1] - rest).abs() < 0.5);
    }
}

#[test]
fn the_reaction_that_came_in_hops() {
    let mut rt = live_room();
    let face = |rt: &Runtime<State>, key: &str| rect_of(rt, key)[1];
    let (a, b) = (face(&rt, "session-face0"), face(&rt, "session-face1"));
    let sample = rt.state.clock() + 0.5;
    arrives(&mut rt, Intent::Sample { t: sample });
    arrives(&mut rt, vote(0));
    let mut low = [a, b];
    for _ in 0..24 {
        low[0] = low[0].min(face(&rt, "session-face0"));
        low[1] = low[1].min(face(&rt, "session-face1"));
        frames(&mut rt, 1.0 / 60.0);
    }
    assert!(a - low[0] > 2.0, "no hop: {} from {a}", low[0]);
    assert!(b - low[1] < 0.5, "the other one hopped too");
    // Coming back to the screen does not replay it.
    tap(&mut rt, "tabs-settings");
    frames(&mut rt, 1.0);
    tap(&mut rt, "tabs-session");
    frames(&mut rt, 1.0);
    let rest = face(&rt, "session-face0");
    for _ in 0..24 {
        frames(&mut rt, 1.0 / 60.0);
        assert!((face(&rt, "session-face0") - rest).abs() < 0.5);
    }
}

#[test]
fn the_newest_bar_grows() {
    let mut rt = live_room();
    // The quieter lane: the loudest one is already as tall as a lane gets.
    let bar = |rt: &Runtime<State>| rect_of(rt, "session-bar1-0")[3];
    let before = bar(&rt);
    arrives(&mut rt, vote(1));
    let under_way = bar(&rt);
    frames(&mut rt, 1.0);
    let after = bar(&rt);
    assert!(
        before < after && under_way < after - 1.0,
        "{before} {under_way} {after}"
    );
}

#[test]
fn the_content_eases_down_under_an_alert() {
    let mut rt = live_room();
    let top = rect_of(&rt, "session-pace")[1];
    for t in 0..14 {
        later(&mut rt);
        if t == 0 {
            arrives(&mut rt, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
        }
        if rt.state.alert().is_some() {
            break;
        }
    }
    assert!(rt.state.alert().is_some());
    let under_way = rect_of(&rt, "session-pace")[1];
    frames(&mut rt, 1.0);
    let after = rect_of(&rt, "session-pace")[1];
    assert!(
        after > top + 10.0 && under_way < after - 1.0,
        "{top} {under_way} {after}"
    );
}

#[test]
fn the_connection_dot_changes_through_the_colours_between() {
    let mut rt = live_room();
    let colour = |rt: &Runtime<State>| {
        let e = info(rt, "pill-mark").expect("the dot");
        format!("{:?} {:?}", e.effective_fill, e.border_color)
    };
    let before = colour(&rt);
    arrives(&mut rt, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
    for _ in 0..14 {
        later(&mut rt);
    }
    frames(&mut rt, 1.0);
    let down = colour(&rt);
    assert_ne!(before, down);
    arrives(&mut rt, Intent::Session(Event::StreamOpened));
    let under_way = colour(&rt);
    frames(&mut rt, 1.0);
    let back = colour(&rt);
    assert!(
        under_way != down && under_way != back,
        "{down} {under_way} {back}"
    );
}

#[test]
fn the_pin_tilts_in_when_it_is_stuck() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut rt = moving(State::new(), SIZES[0]);
    frames(&mut rt, 1.0);
    let width = |rt: &Runtime<State>| rect_of(rt, "pin-icon")[2];
    let upright = width(&rt);
    tap(&mut rt, "pin");
    frames(&mut rt, 3.0 / 60.0);
    let under_way = width(&rt);
    frames(&mut rt, 1.0);
    let stuck = width(&rt);
    assert!(
        stuck > upright + 2.0 && under_way < stuck - 0.2,
        "{upright} {under_way} {stuck}"
    );
}

#[test]
fn a_reaction_picked_again_pops_again() {
    let mut rt = moving(State::new(), SIZES[0]);
    frames(&mut rt, 0.5);
    for round in 0..3 {
        tap(&mut rt, "setup-emoji1");
        frames(&mut rt, 2.0 / 60.0);
        let face = info(&rt, "setup-face1").unwrap().scale;
        assert!(face < 0.95, "round {round}: no pop, {face}");
        frames(&mut rt, 1.5);
        tap(&mut rt, "setup-emoji1");
        frames(&mut rt, 1.5);
    }
}

#[test]
fn an_alert_does_not_push_the_recap_buttons_out_of_the_window() {
    for size in SIZES {
        let mut s = session_live();
        apply(&mut s, vote(0));
        let mut rt = moving(s, size);
        frames(&mut rt, 1.0);
        arrives(&mut rt, Intent::Session(Event::Terminate));
        frames(&mut rt, 2.0);
        assert!(rt.state.alert().is_some() && rt.state.recap.is_some());
        let [_, y, _, h] = rect_of(&rt, "content");
        let [_, by, _, bh] = rect_of(&rt, "recap-new");
        assert!(
            by + bh <= y + h,
            "{size:?}: ends at {} of {}",
            by + bh,
            y + h
        );
    }
}

/// A talk that has ended, on screen and at rest.
fn ended(size: (f32, f32)) -> Runtime<State> {
    let mut s = session_live();
    for i in [0, 0, 0, 1] {
        apply(&mut s, vote(i));
    }
    let mut rt = moving(s, size);
    frames(&mut rt, 1.0);
    tap(&mut rt, "session-end");
    frames(&mut rt, 2.0);
    rt
}

#[test]
fn the_recap_card_holds_the_talk_and_can_be_copied() {
    for size in SIZES {
        let mut rt = ended(size);
        let [x, y, w, h] = rect_of(&rt, "recap-card");
        assert!(x >= 0.0 && x + w <= size.0, "{size:?}");
        assert!((h / w - 1.25).abs() < 0.01, "4:5, not {w} x {h}");
        for words in ["reactions from your audience", "crowd favourite"] {
            let e = rt
                .elements()
                .into_iter()
                .find(|e| e.text.as_deref() == Some(words))
                .unwrap_or_else(|| panic!("{words}"));
            assert!(e.path.contains("recap-card") && e.rect[1] >= y && e.rect[1] < y + h);
        }
        // The signature stands clear of the figures.
        let at = |words: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.text.as_deref() == Some(words) && e.path.contains("recap-card"))
                .unwrap()
                .rect
        };
        let [_, cy, _, ch] = at("crowd favourite");
        // The logo signs the card and its copied picture, bottom right, in its own proportions.
        let signatures: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some("recap-signature"))
            .collect();
        assert_eq!(signatures.len(), 2, "on the card and in the picture");
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("plodo.io") && e.path.contains("recap-")),
            "the logo, not the address in type"
        );
        let [lx, ly, lw, lh] = signatures
            .iter()
            .find(|e| e.path.contains("recap-card"))
            .expect("on the card")
            .rect;
        assert!((lw / lh - crate::components::icon::LOGO_ASPECT).abs() < 0.05);
        assert!(lx > x + w / 2.0 && lx + lw <= x + w && ly + lh <= y + h);
        let gap = ly - (cy + ch);
        assert!(gap >= 20.0, "{gap}");
        assert!(shows(&rt, "Done"));
        assert!(!shows(&rt, "Copy summary"));
        let [_, top, _, height] = rect_of(&rt, "content");
        let [_, by, _, bh] = rect_of(&rt, "recap-new");
        assert!(by + bh <= top + height, "{size:?}: the buttons are in view");
        let share = info(&rt, "recap-share").unwrap();
        assert!(
            !share.path.contains("recap-card"),
            "the button is not part of the picture"
        );
        let [sx, sy, sw, _] = share.rect;
        assert!(sx + sw <= x + w && sx > x + w / 2.0 && sy >= y, "{size:?}");
        tap(&mut rt, "recap-share");
        assert_eq!(rt.take_haptics().len(), 1);
    }
}

/// Runs `seconds` with the app's poll, and counts the rings sent out while doing so.
fn rings(rt: &mut Runtime<State>, t: &mut f64, seconds: f64) -> usize {
    let (mut count, mut seen) = (0, false);
    for _ in 0..(seconds * 60.0) as u32 {
        *t += 1.0 / 60.0;
        let now = *t;
        rt.frame(1.0 / 60.0);
        rt.update(move |s, tx| super::recap::poll(s.recap.is_some(), now, tx));
        let out = info(rt, "recap-share-ring").is_some_and(|e| e.opacity > 0.2 && e.scale > 1.2);
        count += usize::from(out && !seen);
        seen = out;
    }
    count
}

#[test]
fn the_share_button_keeps_drawing_the_eye_with_a_rest_between() {
    let mut rt = ended(SIZES[0]);
    let mut t = 10.0;
    assert_eq!(
        rings(&mut rt, &mut t, 4.0),
        2,
        "two, once the card is there"
    );
    assert_eq!(rings(&mut rt, &mut t, 2.0), 0, "then a rest");
    assert_eq!(rings(&mut rt, &mut t, 10.0), 4, "and again, twice");

    let mut rt = ended(SIZES[0]);
    rt.set_system_reduced_motion(true);
    frames(&mut rt, 0.5);
    assert_eq!(rings(&mut rt, &mut t, 10.0), 0, "Reduce Motion");
}

#[test]
fn the_share_button_stands_out_under_the_pointer() {
    let mut rt = ended(SIZES[0]);
    let rest = info(&rt, "recap-share").unwrap();
    let [x, y, w, h] = rest.rect;
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    frames(&mut rt, 1.0);
    let hovered = info(&rt, "recap-share").unwrap();
    assert!(hovered.scale > 1.1, "{}", hovered.scale);
}

#[test]
fn the_card_leans_and_catches_the_light_under_the_pointer() {
    let mut rt = ended(SIZES[0]);
    let [x, y, w, h] = rect_of(&rt, "recap-card");
    assert_eq!(super::recap::tilted(), [0.0, 0.0, 0.0], "flat at rest");
    // Low on the right: that corner gives way.
    rt.pointer_move(x + w * 0.9, y + h * 0.9);
    frames(&mut rt, 0.5);
    let [lean_x, lean_y, light] = super::recap::tilted();
    assert!(lean_x < -0.03 && lean_y > 0.03, "{lean_x} {lean_y}");
    assert!(light > 0.5);
    // A reflection lies over the whole card and slides a little the other way: it is not a spot under the pointer.
    let [_, _, gw, gh] = rect_of(&rt, "recap-glare");
    assert!(gw > 2.0 * w && gh > 2.0 * h, "{gw} x {gh}");
    let [at_x, at_y] = super::recap::reflected();
    assert!(at_x < 0.0 && at_y < 0.0, "{at_x} {at_y}");
    assert!(
        at_x.abs() < w / 2.0,
        "it moves less than the pointer: {at_x}"
    );
    // The share button is on the card, not off it.
    let [sx, sy, sw, sh] = rect_of(&rt, "recap-share");
    rt.pointer_move(sx + sw / 2.0, sy + sh / 2.0);
    frames(&mut rt, 0.5);
    assert!(super::recap::tilted()[2] > 0.5, "still lit over the button");
    rt.pointer_move(2.0, 2.0);
    frames(&mut rt, 0.5);
    assert_eq!(super::recap::tilted(), [0.0, 0.0, 0.0], "and settles again");

    let mut rt = ended(SIZES[0]);
    rt.set_system_reduced_motion(true);
    frames(&mut rt, 0.5);
    rt.pointer_move(x + w * 0.9, y + h * 0.9);
    frames(&mut rt, 0.5);
    assert_eq!(super::recap::tilted(), [0.0, 0.0, 0.0], "Reduce Motion");
}

#[test]
fn end_session_is_in_view_without_scrolling() {
    for size in SIZES {
        for lost in [false, true] {
            let mut s = session_live();
            for i in [0, 0, 1] {
                apply(&mut s, vote(i));
            }
            if lost {
                // The overlay cannot be shown: a line more under the controls.
                s.overlay_status = OverlayStatus::Unavailable("No screen for the overlay".into());
            }
            let mut rt = moving(s, size);
            frames(&mut rt, 2.0);
            let [_, y, _, h] = rect_of(&rt, "session-end");
            let [_, footer, _, _] = rect_of(&rt, "footer");
            assert!(y + h <= footer, "{size:?} {lost}: {} of {footer}", y + h);
        }
    }
}

#[test]
fn end_session_stays_in_view_under_an_alert() {
    for size in SIZES {
        let mut s = session_live();
        for i in [0, 0, 1] {
            apply(&mut s, vote(i));
        }
        apply(&mut s, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
        for half_second in 0..240 {
            let t = 1000.0 + f64::from(half_second) / 2.0;
            apply(&mut s, Intent::Sample { t });
        }
        assert!(s.alert().is_some(), "no alert to test under");
        let mut rt = moving(s, size);
        frames(&mut rt, 2.0);
        let [_, y, _, h] = rect_of(&rt, "session-end");
        let [_, footer, _, _] = rect_of(&rt, "footer");
        assert!(y + h <= footer, "{size:?}: {} of {footer}", y + h);
    }
}

#[test]
fn the_pace_does_not_move_when_the_comparison_comes_and_goes() {
    let words = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find(|e| {
                e.text
                    .as_deref()
                    .is_some_and(|t| t.contains("in the last minute"))
            })
            .expect("the pace")
            .rect
    };
    let mut without = session_live();
    apply(&mut without, vote(0));
    assert!(without.pace().1.is_none_or(|b| b == 0));
    let mut without = moving(without, SIZES[1]);
    frames(&mut without, 2.0);

    // Two whole minutes watched, with reactions in the first of them.
    let mut with = session_live();
    for second in 0..=130 {
        apply(
            &mut with,
            Intent::Sample {
                t: 1000.0 + f64::from(second),
            },
        );
        if second == 50 || second == 125 {
            apply(&mut with, vote(0));
            apply(&mut with, vote(0));
        }
    }
    apply(&mut with, vote(0));
    assert!(with.pace().1.is_some_and(|b| b > 0), "{:?}", with.pace());
    let mut with = moving(with, SIZES[1]);
    frames(&mut with, 2.0);
    assert!(info(&with, "session-trend").is_some());
    assert_eq!(words(&without)[1], words(&with)[1]);
}

fn offer(s: &mut State, stage: UpdateStage) {
    apply(
        s,
        Intent::UpdateOffered(Some(UpdateOffer {
            version: "2.1.0".into(),
            stage,
        })),
    );
}

#[test]
fn an_update_is_one_line_with_one_press_and_never_over_a_talk() {
    for size in SIZES {
        let mut s = State::new();
        choose(&mut s, 3);
        offer(&mut s, UpdateStage::Ready);
        forget();
        let mut rt = moving(s, size);
        frames(&mut rt, 2.0);
        assert!(shows(&rt, "plodo 2.1.0 is ready"), "{size:?}");
        let [_, y, _, h] = rect_of(&rt, "setup-start");
        let [_, footer, _, _] = rect_of(&rt, "footer");
        assert!(y + h <= footer, "{size:?}: Start stays in view");
        tap(&mut rt, "update-take");
        assert_eq!(recorded(), [Intent::TakeUpdate]);
        tap(&mut rt, "notice-dismiss");
        frames(&mut rt, 1.0);
        assert!(!shows(&rt, "plodo 2.1.0 is ready"));

        let mut talking = session_live();
        offer(&mut talking, UpdateStage::Ready);
        let mut rt = moving(talking, size);
        frames(&mut rt, 2.0);
        assert!(!shows(&rt, "plodo 2.1.0 is ready"), "not during a talk");
    }
}

#[test]
fn an_update_says_how_far_it_is() {
    for (stage, words, action) in [
        (
            UpdateStage::Download,
            "plodo 2.1.0 is ready",
            Some("Download"),
        ),
        (
            UpdateStage::Downloading(40),
            "Downloading plodo 2.1.0\u{2026} 40%",
            None,
        ),
        (
            UpdateStage::Restart,
            "plodo 2.1.0 is ready",
            Some("Restart"),
        ),
    ] {
        let mut s = State::new();
        offer(&mut s, stage);
        let mut rt = moving(s, SIZES[0]);
        frames(&mut rt, 2.0);
        assert!(shows(&rt, words), "{stage:?}");
        match action {
            Some(a) => assert!(shows(&rt, a), "{stage:?}"),
            None => assert!(info(&rt, "update-take").is_none()),
        }
    }
}

fn after_a_reaction() -> State {
    let mut s = session_live();
    apply(
        &mut s,
        Intent::Session(Event::Vote {
            emoji: PALETTE[0].id.to_string(),
        }),
    );
    s
}

#[test]
fn the_join_code_can_be_put_on_screen_before_and_after_the_first_reaction() {
    for size in SIZES {
        for (state, key) in [
            (session_live(), "join-show"),
            (after_a_reaction(), "join-show"),
        ] {
            forget();
            let mut rt = moving(state, size);
            frames(&mut rt, 2.0);
            assert!(has(&rt, "session-group-qr"), "{size:?} {key}");
            tap(&mut rt, key);
            assert_eq!(recorded(), [Intent::ToggleJoinWindow]);
            let [_, y, _, h] = rect_of(&rt, "session-end");
            let [_, footer, _, _] = rect_of(&rt, "footer");
            assert!(y + h <= footer, "{size:?} {key}: {} of {footer}", y + h);
        }
    }
}

#[test]
fn the_button_says_when_it_takes_the_code_off_the_screen() {
    let mut s = session_live();
    apply(&mut s, Intent::ToggleJoinWindow);
    let mut rt = moving(s, SIZES[0]);
    frames(&mut rt, 2.0);
    assert!(shows(&rt, "Hide from screen"));
    assert!(!shows(&rt, "Show on screen"));
}

fn join_view(s: &State, cx: &mut Cx<State>) -> El {
    super::join::join_window(s, cx, recording)
}

#[test]
fn the_join_window_holds_the_code_at_any_size() {
    for size in [(220.0, 270.0), (360.0, 440.0), (1400.0, 900.0)] {
        let mut rt = Runtime::new(session_live(), join_view, size, Env::new(true, 1.0));
        frames(&mut rt, 1.0);
        forget();
        let [x, y, w, h] = rect_of(&rt, "join-window-qr");
        assert!(w >= 120.0 && h >= 120.0, "{size:?}: {w}x{h}");
        assert!(
            x >= 0.0 && y >= 0.0 && x + w <= size.0 && y + h <= size.1,
            "{size:?}"
        );
        assert!(shows(&rt, "ZIT-JH7"), "{size:?}");
        tap(&mut rt, "join-window-close");
        assert_eq!(
            recorded(),
            [Intent::ToggleJoinWindow],
            "its own way to close"
        );
    }
}

#[test]
fn the_join_card_shines_now_and_then_and_not_with_reduced_motion() {
    for reduced in [false, true] {
        let mut rt = Runtime::new(
            session_live(),
            join_view,
            (360.0, 440.0),
            Env::new(true, 1.0),
        );
        rt.set_system_reduced_motion(reduced);
        frames(&mut rt, 0.5);
        assert_eq!(info(&rt, "join-window-shine").is_some(), !reduced);
    }
}

#[test]
fn the_live_row_has_a_labelled_button_for_the_code_on_screen() {
    for size in SIZES {
        for (shown, word) in [(false, "Show"), (true, "Hide")] {
            let mut state = after_a_reaction();
            if shown {
                apply(&mut state, Intent::ToggleJoinWindow);
            }
            let mut rt = moving(state, size);
            frames(&mut rt, 2.0);
            assert!(shows(&rt, word), "{size:?} {word}");
            assert!(!has(&rt, "join-qr"), "no code too small to scan");
            let [x, _, w, _] = rect_of(&rt, "join-show");
            let [card_x, _, card_w, _] = rect_of(&rt, "session-strip");
            assert!(
                x + w <= card_x + card_w,
                "{size:?}: {} of {}",
                x + w,
                card_x + card_w
            );
        }
    }
}

#[test]
fn the_link_can_be_copied_before_and_after_the_first_reaction() {
    for size in SIZES {
        for state in [session_live(), after_a_reaction()] {
            forget();
            let mut rt = moving(state, size);
            frames(&mut rt, 2.0);
            assert!(!shows(&rt, "Open page"));
            tap(&mut rt, "session-group-link");
            assert_eq!(recorded(), [Intent::CopyJoinLink], "{size:?}");
        }
    }
}
