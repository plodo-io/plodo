//! Headless tests of the screens: the six poses at both content sizes, flows by pressing, one flow by keyboard only,
//! and the strings.

use std::cell::RefCell;
use std::collections::BTreeSet;

use plodo_core::app::strings as st;
use plodo_core::app::{DisplayInfo, Intent, Route, State, apply};
use plodo_core::emoji::PALETTE;
use plodo_core::machine::{Event, Pill};
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, Tx};

use super::{NOTICE_DISMISS, root, settings};

const SIZES: [(f32, f32); 2] = [(382.0, 674.0), (400.0, 715.0)];

/// A host token whose `exp` is year 2100 (as in `plodo-app/src/scenes.rs`).
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig";

thread_local! {
    static RECORDED: RefCell<Vec<Intent>> = const { RefCell::new(Vec::new()) };
}

/// The dispatch of the tests: records the intent, then applies it.
fn recording(state: &mut State, intent: Intent, _: &mut Tx) {
    RECORDED.with(|r| r.borrow_mut().push(intent.clone()));
    apply(state, intent);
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
    s
}

fn display(name: &str, primary: bool) -> DisplayInfo {
    DisplayInfo {
        name: name.into(),
        position: (0, 0),
        size: (2560, 1440),
        scale: 1.0,
        primary,
    }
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

/// The keys a pose must show.
fn expected_keys(name: &str) -> &'static [&'static str] {
    match name {
        "setup-empty" => &[
            "setup-title",
            "setup-subtitle",
            "setup-slot0",
            "setup-slot1",
            "setup-slot2",
            "setup-start",
            "setup-foot1",
            "setup-foot2",
        ],
        "setup-3" => &["setup-slot0", "setup-slot2", "setup-reset", "setup-start"],
        "session-live" | "overlay-burst" => &[
            "session-group-id",
            "session-group-copy",
            "session-group-open",
            "session-select-trigger",
            "session-switch",
            "session-end",
            "session-card0",
            "session-card1",
            "tabs-id",
        ],
        "session-reconnecting" => &["session-end", "session-card0", "pill-reconnect"],
        "settings" => &[
            "settings-select-trigger",
            "settings-issue",
            "settings-support",
            "settings-about1",
            "settings-about2",
            "settings-involved",
            "settings-credit1",
        ],
        _ => &[],
    }
}

#[test]
fn poses_show_their_elements_and_nothing_is_wider_than_the_window() {
    for size in SIZES {
        for (name, state) in poses() {
            let rt = runtime(state, size);
            for key in ["tabs-session", "tabs-settings", "footer", "pill"] {
                assert!(has(&rt, key), "{name} at {size:?}: no {key}");
            }
            for key in expected_keys(name) {
                assert!(has(&rt, key), "{name} at {size:?}: no {key}");
            }
            for e in rt.elements().into_iter().filter(|e| !e.exiting) {
                let [x, _, w, _] = e.rect;
                assert!(
                    x >= -0.5 && x + w <= size.0 + 0.5,
                    "{name} at {size:?}: {:?} ({:?}) sticks out: x {x}, w {w}",
                    e.key,
                    e.role
                );
            }
        }
    }
}

#[test]
fn poses_state_dependent_parts() {
    for size in SIZES {
        let rt = runtime(State::new(), size);
        assert!(!has(&rt, "setup-reset"), "no reset while nothing is chosen");
        assert!(info(&rt, "setup-start").unwrap().disabled, "Start waits");
        assert!(shows(&rt, st::SETUP_TITLE) && shows(&rt, st::SETUP_SUBTITLE));

        let mut three = State::new();
        choose(&mut three, 3);
        let rt = runtime(three, size);
        assert!(has(&rt, "setup-reset"));
        assert!(!info(&rt, "setup-start").unwrap().disabled);
        assert_eq!(
            info(&rt, "setup-slot0").unwrap().accessible_name.as_deref(),
            Some("Remove Smile")
        );
        assert_eq!(
            info(&rt, "setup-reset").unwrap().help.as_deref(),
            Some("Start over")
        );

        let rt = runtime(session_live(), size);
        assert!(shows(&rt, "Connected"));
        assert!(!shows(&rt, st::VOTES_MAY_BE_MISSING));
        let card = info(&rt, "session-card0").unwrap();
        assert_eq!(card.role, "group");
        assert_eq!(
            card.accessible_name.as_deref(),
            Some("Smile: rate 0 per minute, total 0")
        );

        let rt = runtime(session_reconnecting(), size);
        assert!(texts(&rt).iter().any(|t| t.starts_with("Reconnecting in ")));
        assert!(shows(&rt, st::VOTES_MAY_BE_MISSING));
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
fn setup_flow_by_pressing() {
    for size in SIZES {
        let mut rt = runtime(State::new(), size);
        click(&mut rt, "setup-slot0");
        assert!(has(&rt, "setup-menu"), "the dropdown opens");
        assert_eq!(rt.state.setup.open_slot(), Some(0));
        click(&mut rt, "setup-menu-row0");
        assert_eq!(rt.state.setup.chosen_ids(), vec![PALETTE[0].id.to_string()]);
        assert_eq!(
            info(&rt, "setup-slot0").unwrap().accessible_name.as_deref(),
            Some("Remove Smile"),
            "the slot shows the choice"
        );
        click(&mut rt, "setup-slot0");
        assert_eq!(rt.state.setup.chosen_count(), 0, "pressed again: empty");
        assert_eq!(
            info(&rt, "setup-slot0").unwrap().accessible_name.as_deref(),
            Some("Choose reaction 1")
        );
        click(&mut rt, "setup-slot0");
        click(&mut rt, "setup-menu-row0");
        click(&mut rt, "setup-start");
        let id = PALETTE[0].id.to_string();
        assert_eq!(
            recorded(),
            vec![
                Intent::OpenDropdown(0),
                Intent::ChooseEmoji {
                    slot: 0,
                    id: id.clone()
                },
                Intent::PressSlot(0),
                Intent::OpenDropdown(0),
                Intent::ChooseEmoji { slot: 0, id },
                Intent::Start,
            ]
        );
    }
}

#[test]
fn select_list_is_closed_when_the_next_session_starts() {
    let mut rt = runtime(session_live(), SIZES[0]);
    click(&mut rt, "session-select-trigger");
    assert!(has(&rt, "session-select-list"), "the list is open");
    rt.update(|s, _| {
        apply(s, Intent::EndSession { now: 1_700_000_100 });
        apply(s, Intent::Session(Event::EndOk));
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
fn reset_and_dropdown_close_are_recorded() {
    let mut rt = runtime(State::new(), SIZES[0]);
    click(&mut rt, "setup-slot1");
    press(&mut rt, Key::Escape);
    click(&mut rt, "setup-slot0");
    click(&mut rt, "setup-menu-row2");
    click(&mut rt, "setup-reset");
    assert_eq!(rt.state.setup.chosen_count(), 0);
    let r = recorded();
    assert_eq!(r[0], Intent::OpenDropdown(1));
    assert_eq!(r[1], Intent::CloseDropdown);
    assert_eq!(r.last(), Some(&Intent::ResetDraft));
}

#[test]
fn session_presses_record_their_intents() {
    for size in SIZES {
        let mut s = session_live();
        apply(
            &mut s,
            Intent::DisplaysChanged(vec![display("DP-1", true), display("DP-2", false)]),
        );
        let mut rt = runtime(s, size);
        click(&mut rt, "session-group-copy");
        click(&mut rt, "session-group-id");
        click(&mut rt, "session-group-open");
        click(&mut rt, "session-switch");
        click(&mut rt, "session-select-trigger");
        assert!(has(&rt, "session-select-list"), "the select opens");
        click(&mut rt, "session-select-opt1");
        assert!(!has(&rt, "session-select-list"), "and closes on choice");
        click(&mut rt, "tabs-settings");
        click(&mut rt, "tabs-session");
        click(&mut rt, "session-end");
        let r = recorded();
        assert_eq!(r[0], Intent::CopySessionId);
        assert_eq!(r[1], Intent::CopySessionId);
        assert_eq!(r[2], Intent::OpenJoinPage);
        assert_eq!(r[3], Intent::SetCelebrate(true));
        assert_eq!(
            r[4],
            Intent::ChooseDisplay(rt.state.displays()[1].key()),
            "the second entry is the external display"
        );
        assert_eq!(r[5], Intent::GoTab(Route::Settings));
        assert_eq!(r[6], Intent::GoTab(Route::Session));
        assert!(matches!(r[7], Intent::EndSession { now } if now > 1_700_000_000));
        assert_eq!(r.len(), 8);
    }
}

#[test]
fn reconnect_is_recorded() {
    let mut rt = runtime(session_reconnecting(), SIZES[0]);
    click(&mut rt, "pill-reconnect");
    assert_eq!(recorded(), vec![Intent::Reconnect]);
}

#[test]
fn switching_the_celebration_off_is_recorded() {
    let mut s = session_live();
    apply(&mut s, Intent::SetCelebrate(true));
    let mut rt = runtime(s, SIZES[0]);
    click(&mut rt, "session-switch");
    assert_eq!(recorded(), vec![Intent::SetCelebrate(false)]);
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
    click(&mut rt, "notice-dismiss");
    assert_eq!(recorded(), vec![Intent::DismissNotice]);
    assert!(!has(&rt, "notice-text"));
}

#[test]
fn settings_links_do_not_go_through_dispatch() {
    let mut rt = runtime(poses().remove(4).1, SIZES[0]);
    let issue = info(&rt, "settings-issue").unwrap();
    assert_eq!(
        issue.accessible_name.as_deref(),
        Some(st::SETTINGS_ISSUE_BUTTON)
    );
    let _ = rt.try_click("settings-issue");
    assert!(recorded().is_empty());
}

#[test]
fn keyboard_only_flow_from_empty_setup_to_start() {
    let mut rt = runtime(State::new(), SIZES[0]);
    tab_to(&mut rt, "setup-slot0");
    press(&mut rt, Key::Enter);
    assert_eq!(recorded(), vec![Intent::OpenDropdown(0)]);
    assert_eq!(
        focused(&rt).as_deref(),
        Some("setup-menu-row0"),
        "the first row has focus"
    );
    press(&mut rt, Key::Down);
    assert_eq!(focused(&rt).as_deref(), Some("setup-menu-row1"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.setup.chosen_ids(), vec![PALETTE[1].id.to_string()]);
    tab_to(&mut rt, "setup-slot1");
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Escape);
    assert_eq!(
        rt.state.setup.open_slot(),
        None,
        "Escape closes the dropdown"
    );
    tab_to(&mut rt, "setup-start");
    press(&mut rt, Key::Enter);
    assert_eq!(
        recorded(),
        vec![
            Intent::OpenDropdown(0),
            Intent::ChooseEmoji {
                slot: 0,
                id: PALETTE[1].id.to_string()
            },
            Intent::OpenDropdown(1),
            Intent::CloseDropdown,
            Intent::Start,
        ]
    );
}

#[test]
fn keyboard_moves_between_the_tabs() {
    let mut rt = runtime(State::new(), SIZES[0]);
    tab_to(&mut rt, "tabs-session");
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.route, Route::Settings);
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.route, Route::Setup);
    assert_eq!(
        recorded(),
        vec![
            Intent::GoTab(Route::Settings),
            Intent::GoTab(Route::Session)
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
        "session-group-copy",
        "session-group-open",
        "session-select-trigger",
        "session-switch",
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

// --- strings ---

/// Every constant of strings.rs: name and value.
const CONSTANTS: &[(&str, &str)] = &[
    ("TAB_SESSION", st::TAB_SESSION),
    ("TAB_SETTINGS", st::TAB_SETTINGS),
    ("SETUP_TITLE", st::SETUP_TITLE),
    ("SETUP_SUBTITLE", st::SETUP_SUBTITLE),
    ("SETUP_START", st::SETUP_START),
    ("SETUP_RESET_TOOLTIP", st::SETUP_RESET_TOOLTIP),
    (
        "SETUP_FOOTER_SUPPORT_BEFORE",
        st::SETUP_FOOTER_SUPPORT_BEFORE,
    ),
    ("SETUP_FOOTER_SUPPORT_LINK", st::SETUP_FOOTER_SUPPORT_LINK),
    ("SETUP_FOOTER_SUPPORT_AFTER", st::SETUP_FOOTER_SUPPORT_AFTER),
    ("SETUP_FOOTER_SUPPORT_URL", st::SETUP_FOOTER_SUPPORT_URL),
    ("SETUP_FOOTER_READ_MORE", st::SETUP_FOOTER_READ_MORE),
    ("SETUP_FOOTER_SITE_URL", st::SETUP_FOOTER_SITE_URL),
    ("SESSION_ID_LABEL", st::SESSION_ID_LABEL),
    ("SESSION_COPY_TOOLTIP", st::SESSION_COPY_TOOLTIP),
    ("SESSION_OPEN_TOOLTIP", st::SESSION_OPEN_TOOLTIP),
    ("SESSION_SCREEN_LABEL", st::SESSION_SCREEN_LABEL),
    ("SESSION_CELEBRATE_LABEL", st::SESSION_CELEBRATE_LABEL),
    ("SESSION_CELEBRATE_TOOLTIP", st::SESSION_CELEBRATE_TOOLTIP),
    ("SESSION_END", st::SESSION_END),
    ("SCREEN_PLACEHOLDER", st::SCREEN_PLACEHOLDER),
    ("RECONNECT_TOOLTIP", st::RECONNECT_TOOLTIP),
    ("SETTINGS_CELEBRATION_TITLE", st::SETTINGS_CELEBRATION_TITLE),
    ("SETTINGS_SCREEN_LABEL", st::SETTINGS_SCREEN_LABEL),
    ("SETTINGS_SUPPORT_TITLE", st::SETTINGS_SUPPORT_TITLE),
    ("SETTINGS_SUPPORT_BEFORE", st::SETTINGS_SUPPORT_BEFORE),
    ("SETTINGS_SUPPORT_EMOJI", st::SETTINGS_SUPPORT_EMOJI),
    ("SETTINGS_SUPPORT_AFTER", st::SETTINGS_SUPPORT_AFTER),
    ("SETTINGS_ISSUE_LABEL", st::SETTINGS_ISSUE_LABEL),
    ("SETTINGS_ISSUE_BUTTON", st::SETTINGS_ISSUE_BUTTON),
    ("SETTINGS_ISSUE_URL", st::SETTINGS_ISSUE_URL),
    ("SETTINGS_ABOUT_TITLE", st::SETTINGS_ABOUT_TITLE),
    ("SETTINGS_ABOUT_P1", st::SETTINGS_ABOUT_P1),
    ("SETTINGS_ABOUT_P2", st::SETTINGS_ABOUT_P2),
    ("SETTINGS_INVOLVED_TITLE", st::SETTINGS_INVOLVED_TITLE),
    ("SETTINGS_INVOLVED_BEFORE", st::SETTINGS_INVOLVED_BEFORE),
    ("SETTINGS_INVOLVED_LINK", st::SETTINGS_INVOLVED_LINK),
    ("SETTINGS_INVOLVED_URL", st::SETTINGS_INVOLVED_URL),
    ("SETTINGS_INVOLVED_MIDDLE", st::SETTINGS_INVOLVED_MIDDLE),
    ("SETTINGS_INVOLVED_EMOJI_1", st::SETTINGS_INVOLVED_EMOJI_1),
    ("SETTINGS_INVOLVED_MIDDLE_2", st::SETTINGS_INVOLVED_MIDDLE_2),
    ("SETTINGS_INVOLVED_EMOJI_2", st::SETTINGS_INVOLVED_EMOJI_2),
    ("VOTES_MAY_BE_MISSING", st::VOTES_MAY_BE_MISSING),
];

/// The strings.rs source, read at test time.
fn strings_source() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../plodo-core/src/app/strings.rs"
    );
    std::fs::read_to_string(path).expect("strings.rs")
}

/// Names of the constants in the source, and which of them follow a `// OPEN:` line.
fn source_constants() -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut all, mut open) = (BTreeSet::new(), BTreeSet::new());
    let mut pending = false;
    for line in strings_source().lines() {
        let t = line.trim();
        if t.starts_with("// OPEN:") {
            pending = true;
        } else if let Some(rest) = t.strip_prefix("pub const ") {
            let name = rest.split(':').next().unwrap_or_default().to_string();
            if pending {
                open.insert(name.clone());
            }
            all.insert(name);
            pending = false;
        } else if t.starts_with("pub fn") {
            pending = false;
        }
    }
    (all, open)
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn constants_list_is_complete() {
    let (all, open) = source_constants();
    let listed: BTreeSet<String> = CONSTANTS.iter().map(|(n, _)| (*n).to_string()).collect();
    assert_eq!(
        all, listed,
        "CONSTANTS must list every constant of strings.rs"
    );
    assert!(open.contains("VOTES_MAY_BE_MISSING"));
}

#[test]
fn constants_not_marked_open_are_in_the_vue_files_word_for_word() {
    // plodo-core's own test of strings.rs is a spot check ("a later test compares these with the files"), so this
    // is the comparison.
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../presenter-app/src");
    let mut vue = String::new();
    for dir in ["views", "components"] {
        let entries = std::fs::read_dir(format!("{root}/{dir}")).expect("the old app's folder");
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "vue") {
                vue.push_str(&std::fs::read_to_string(e.path()).expect("a Vue file"));
                vue.push(' ');
            }
        }
    }
    let vue = collapse(&vue);
    let (_, open) = source_constants();
    let mut checked = 0;
    for (name, value) in CONSTANTS {
        if open.contains(*name) {
            continue;
        }
        assert!(
            vue.contains(&collapse(value)),
            "{name} = {value:?} is not in the Vue files"
        );
        checked += 1;
    }
    assert!(checked >= 38, "only {checked} constants were compared");
}

/// The words a screen may show: those of the constants, of the OPEN texts of the screens and of the pill, and the
/// dynamic ones named by the caller.
fn allowed_words(extra: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |t: &str| out.extend(t.split_whitespace().map(str::to_string));
    for (_, v) in CONSTANTS {
        add(v);
    }
    for t in [
        NOTICE_DISMISS,
        settings::CREDITS_TITLE,
        settings::CREDITS_TWEMOJI,
        settings::CREDITS_FONT_AWESOME,
        settings::CREDITS_FONTS,
    ] {
        add(t);
    }
    for p in [
        Pill::Ready,
        Pill::Connecting,
        Pill::Connected,
        Pill::Reconnecting { in_secs: 3 },
    ] {
        add(&crate::components::pill::pill_text(p));
    }
    for t in extra {
        add(t);
    }
    out
}

#[test]
fn every_text_a_screen_shows_is_a_constant() {
    let mut two = session_live();
    apply(
        &mut two,
        Intent::DisplaysChanged(vec![display("DP-1", true), display("DP-2", false)]),
    );
    let mut states: Vec<(&str, State)> = poses();
    states.push(("two-displays", two));
    // The option emoji are drawn as text on platforms with a colour-emoji font: their ids are constants too.
    let mut extra = vec!["ZIT-JH7", "Primary", "(2560x1440)", "RATE", "TOTAL", "/m"];
    extra.extend(plodo_core::emoji::PALETTE.iter().map(|e| e.id));
    let allowed = allowed_words(&extra);
    for (name, state) in states {
        let rt = runtime(state, SIZES[0]);
        for t in texts(&rt) {
            for word in t.split_whitespace() {
                // counts and the numbering of external displays are dynamic
                let dynamic = word
                    .chars()
                    .all(|c| c.is_ascii_digit() || ".,kM%".contains(c))
                    || (word.ends_with('s')
                        && word.len() > 1
                        && word[..word.len() - 1].chars().all(|c| c.is_ascii_digit()))
                    || word.starts_with("External")
                    || word.ends_with("):");
                assert!(
                    dynamic || allowed.contains(word),
                    "{name}: the word {word:?} in {t:?} is not from strings.rs or an OPEN text"
                );
            }
        }
    }
}

#[test]
fn screens_links_take_focus_and_open() {
    let cases = [
        (
            State::new(),
            "setup-link-support",
            st::SETUP_FOOTER_SUPPORT_URL,
        ),
        (State::new(), "setup-link-site", st::SETUP_FOOTER_SITE_URL),
    ];
    for (state, key, url) in cases {
        for how in [Key::Enter, Key::Text(" ".into())] {
            let mut rt = runtime(state.clone(), SIZES[0]);
            tab_to(&mut rt, key);
            assert_eq!(info(&rt, key).unwrap().role, "link", "{key}");
            rt.take_url_requests();
            press(&mut rt, how.clone());
            let asked = rt.take_url_requests();
            assert_eq!(asked.len(), 1, "{key}: one request");
            assert!(
                asked[0].starts_with(url.trim_end_matches('/')),
                "{key}: {asked:?}"
            );
        }
    }
    // Settings: the GitHub link and the `Open issue` button-link.
    for (key, url) in [
        ("settings-link-github", st::SETTINGS_INVOLVED_URL),
        ("settings-issue", st::SETTINGS_ISSUE_URL),
    ] {
        let mut state = State::new();
        apply(&mut state, Intent::GoTab(Route::Settings));
        let mut rt = runtime(state, SIZES[0]);
        tab_to(&mut rt, key);
        assert_eq!(info(&rt, key).unwrap().role, "link", "{key}");
        rt.take_url_requests();
        press(&mut rt, Key::Enter);
        let asked = rt.take_url_requests();
        assert_eq!(asked.len(), 1, "{key}: one request");
        assert!(
            asked[0].starts_with(url.trim_end_matches('/')),
            "{key}: {asked:?}"
        );
    }
}

// ---- layout: nothing overlaps, nothing sticks out, everything can be reached --------------------------------------------

type Rect = [f32; 4];

fn right(r: Rect) -> f32 {
    r[0] + r[2]
}

fn bottom(r: Rect) -> f32 {
    r[1] + r[3]
}

/// How far two rectangles reach into each other, in px (the smaller of the overlap in x and in y; 0 when apart).
fn intrusion(a: Rect, b: Rect) -> f32 {
    let x = right(a).min(right(b)) - a[0].max(b[0]);
    let y = bottom(a).min(bottom(b)) - a[1].max(b[1]);
    x.min(y).max(0.0)
}

/// Slack for the one overlap the old CSS asks for: a button group's `margin-left: -1px` (Bulma `has-addons`).
const GROUP_SLACK: f32 = 1.01;
/// Rounding of the layout.
const EPS: f32 = 0.5;

/// A live element with a key, as `(key, path, rect)`.
fn keyed(rt: &Runtime<State>) -> Vec<(String, String, Rect)> {
    rt.elements()
        .into_iter()
        .filter(|e| !e.exiting && e.rect[2] > 0.0 && e.rect[3] > 0.0)
        .filter_map(|e| e.key.map(|k| (k, e.path, e.rect)))
        .collect()
}

fn rect_of(list: &[(String, String, Rect)], key: &str) -> Rect {
    list.iter()
        .find(|(k, _, _)| k == key)
        .unwrap_or_else(|| panic!("no element {key}"))
        .2
}

/// `inner` is a path below `outer` (a path ends in `/`-separated steps; the test only needs the prefix).
fn below(inner: &str, outer: &str) -> bool {
    inner.len() > outer.len()
        && inner.starts_with(outer)
        && inner[outer.len()..].starts_with(['/', '.', '['])
}

fn scroll_max(rt: &Runtime<State>) -> f32 {
    // `scroll` is `[offset, minimum, maximum]` in the node of the scroll view; the keys come out sorted, so `scroll`
    // follows `key` inside the same object.
    let json = rt.accessibility_json().to_string();
    let at = json
        .find("\"key\":\"content\"")
        .expect("content is in the tree");
    let rest = &json[at..];
    let s = rest.find("\"scroll\":[").expect("content is a scroll view") + "\"scroll\":[".len();
    let list = &rest[s..s + rest[s..].find(']').expect("a list")];
    list.split(',')
        .nth(2)
        .expect("three numbers")
        .trim()
        .parse()
        .expect("a number")
}

/// At both sizes, in every pose: the content fills the window and is the scroll view, the tab bar floats at the top and
/// the footer at the bottom (with their margins), both over the content, which keeps clear of them at rest; and its
/// scrolling range is exactly what the screen is taller than the view: the last line can be scrolled to, and no further.
#[test]
fn layout_shell_floats_the_bars_and_scrolls_exactly() {
    for (name, state) in poses() {
        for size in SIZES {
            let rt = runtime(state.clone(), size);
            let all = keyed(&rt);
            let at = format!("{name} at {size:?}");
            let tabs = rect_of(&all, "tabs");
            let content = rect_of(&all, "content");
            let footer = rect_of(&all, "footer");
            let screen = rect_of(&all, "screen");
            assert!(
                content[1].abs() < EPS && (bottom(content) - size.1).abs() < EPS,
                "{at}: the content fills the window"
            );
            assert!(tabs[1].abs() < EPS, "{at}: the tab bar is at the top");
            assert!(
                (bottom(footer) - (size.1 - crate::components::footer::FOOTER_MARGIN)).abs() < EPS,
                "{at}: the footer floats its margin above the window's end"
            );
            // The screen's own padding keeps its first and last line clear of the bars at rest.
            let top_clear = crate::components::tabs::BAR_TOP + crate::components::tabs::BAR_HEIGHT;
            assert!(screen[1] >= -EPS, "{at}: the screen starts in the window");
            assert!(
                (screen[1] + crate::theme::T.space.section + top_clear) >= bottom(tabs) - EPS,
                "{at}: the screen's top padding clears the tab bar"
            );
            let overflow = (bottom(screen) - bottom(content)).max(0.0);
            assert!(
                (scroll_max(&rt) - overflow).abs() < EPS,
                "{at}: scroll range {} against what the screen overflows by, {overflow}",
                scroll_max(&rt)
            );
        }
    }
}

/// At both sizes, in every pose: keyed elements that do not contain each other do not overlap, and a keyed element
/// lies inside its keyed parent. Elements inside `content` are compared where they stand unscrolled.
#[test]
fn layout_nothing_overlaps_and_nothing_sticks_out() {
    for (name, state) in poses() {
        for size in SIZES {
            let rt = runtime(state.clone(), size);
            let all = keyed(&rt);
            // What is inside the scroll view is clipped by it: it is not compared with the tab bar and the footer.
            let content_path = all
                .iter()
                .find(|(k, _, _)| k == "content")
                .unwrap()
                .1
                .clone();
            // The bars and the veil float over the content by design: they are not compared with what is under them.
            let floating: Vec<_> = all
                .iter()
                .filter(|(k, _, _)| matches!(k.as_str(), "veil" | "bar-top" | "bar-bottom"))
                .map(|(_, p, _)| p.clone())
                .collect();
            let is_floating = |p: &String| floating.iter().any(|f| p == f || below(p, f));
            for (i, (ka, pa, ra)) in all.iter().enumerate() {
                for (kb, pb, rb) in &all[i + 1..] {
                    if below(pa, pb) || below(pb, pa) || pa == pb {
                        continue;
                    }
                    if below(pa, &content_path) != below(pb, &content_path) {
                        continue;
                    }
                    if ka == "veil" || kb == "veil" || is_floating(pa) != is_floating(pb) {
                        continue;
                    }
                    // The bars and the content are both under the root: only the floating layer is compared inside itself.
                    if (ka == "content" || kb == "content") && (is_floating(pa) || is_floating(pb))
                    {
                        continue;
                    }
                    assert!(
                        intrusion(*ra, *rb) <= GROUP_SLACK,
                        "{name} at {size:?}: {ka} {ra:?} overlaps {kb} {rb:?}"
                    );
                }
                // Inside the keyed parent that is nearest in the path.
                let parent = all
                    .iter()
                    .filter(|(_, p, _)| below(pa, p))
                    .max_by_key(|(_, p, _)| p.len());
                // The scroll view is meant to be overflown; `layout_shell_stacks_and_scrolls_exactly` checks its range.
                if let Some((kp, _, rp)) = parent.filter(|(k, _, _)| k != "content") {
                    let out = (rp[0] - ra[0])
                        .max(ra[0] + ra[2] - (rp[0] + rp[2]))
                        .max(rp[1] - ra[1])
                        .max(bottom(*ra) - bottom(*rp));
                    assert!(
                        out <= GROUP_SLACK,
                        "{name} at {size:?}: {ka} {ra:?} sticks out of {kp} {rp:?} by {out}"
                    );
                }
            }
        }
    }
}

/// `setup-empty` and `setup-3`: the slots (three, and the reset button) stand in one row, centred in the section, and
/// the Start button lies under that row, not over it (`VotingConfigurator.vue`: `.buttons.is-centered`, a block-level
/// flex box as wide as its container that wraps only when it must).
#[test]
fn layout_setup_slots_stay_in_one_row_above_start() {
    for (name, keys) in [
        (
            "setup-empty",
            vec!["setup-slot0", "setup-slot1", "setup-slot2"],
        ),
        (
            "setup-3",
            vec!["setup-slot0", "setup-slot1", "setup-slot2", "setup-reset"],
        ),
    ] {
        let state = poses().into_iter().find(|(n, _)| *n == name).unwrap().1;
        for size in SIZES {
            let rt = runtime(state.clone(), size);
            let all = keyed(&rt);
            let first = rect_of(&all, keys[0]);
            let section = rect_of(&all, "setup");
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for k in &keys {
                let r = rect_of(&all, k);
                assert!(
                    (r[1] - first[1]).abs() < EPS,
                    "{name} at {size:?}: {k} is on the first row"
                );
                lo = lo.min(r[0]);
                hi = hi.max(right(r));
            }
            assert!(
                (lo + hi - 2.0 * section[0] - section[2]).abs() < 2.0 * EPS,
                "{name} at {size:?}: the row is centred in the section"
            );
            let row = rect_of(&all, "setup-slots");
            let start = rect_of(&all, "setup-start");
            assert!(
                bottom(row) <= start[1] + EPS,
                "{name} at {size:?}: Start is under the slots"
            );
            assert!(
                bottom(first) <= row[1] + row[3] + EPS && (row[3] - first[3]).abs() < EPS,
                "{name} at {size:?}: the row is one slot high"
            );
        }
    }
}
