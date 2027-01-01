use super::display::DisplayInfo;
use super::*;
use crate::layout::Layout;
use crate::machine::{Phase, StreamState};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

const NOW: i64 = 1_000_000;

fn live_token() -> String {
    format!(
        "e30.{}.sig",
        URL_SAFE_NO_PAD.encode(format!("{{\"exp\":{}}}", NOW + 3600))
    )
}

fn id(i: usize) -> String {
    PALETTE[i].id.to_string()
}

fn disp(name: &str, x: i32, w: u32, h: u32, primary: bool) -> DisplayInfo {
    DisplayInfo {
        name: name.into(),
        title: None,
        position: (x, 0),
        size: (w, h),
        scale: 1.0,
        primary,
    }
}

fn two_displays() -> Vec<DisplayInfo> {
    vec![
        disp("A", 0, 1920, 1080, true),
        disp("B", 1920, 2560, 1440, false),
    ]
}

fn choose(s: &mut State, slot: usize, i: usize) {
    apply(s, Intent::ChooseEmoji { slot, id: id(i) });
}

/// A state with a running session on emoji 0 and 1.
/// A token that ran out long ago.
fn expired_token() -> String {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    format!("e30.{}.sig", URL_SAFE_NO_PAD.encode(r#"{"exp":1000}"#))
}

fn running() -> State {
    let mut s = State::new();
    choose(&mut s, 0, 0);
    choose(&mut s, 1, 1);
    apply(&mut s, Intent::Start);
    apply(
        &mut s,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: live_token(),
        }),
    );
    s
}

#[test]
fn app_setup_draft_rules() {
    let mut s = State::new();
    assert!(!s.can_start());
    assert_eq!(s.setup.dropdown().len(), 8);
    choose(&mut s, 0, 3);
    assert!(s.can_start());
    // no duplicate: the same emoji into another slot is ignored
    choose(&mut s, 1, 3);
    assert_eq!(s.setup.chosen_count(), 1);
    // dropdown offers the palette minus the chosen ones
    let d: Vec<&str> = s.setup.dropdown().iter().map(|e| e.id).collect();
    assert_eq!(d.len(), 7);
    assert!(!d.contains(&PALETTE[3].id));
    // a filled slot cannot be overwritten, a bad slot or id does nothing
    choose(&mut s, 0, 4);
    choose(&mut s, 7, 4);
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 1,
            id: "x".into(),
        },
    );
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 1,
            id: "\u{1F44D}\u{FE0F}".into(),
        },
    );
    assert_eq!(s.setup.chosen_ids(), vec![id(3)]);
    // dropdown only for an empty slot; choosing closes it
    apply(&mut s, Intent::OpenDropdown(0));
    assert_eq!(s.setup.open_slot(), None);
    apply(&mut s, Intent::OpenDropdown(1));
    assert_eq!(s.setup.open_slot(), Some(1));
    apply(&mut s, Intent::OpenDropdown(2));
    assert_eq!(s.setup.open_slot(), Some(2));
    apply(&mut s, Intent::CloseDropdown);
    assert_eq!(s.setup.open_slot(), None);
    apply(&mut s, Intent::OpenDropdown(1));
    choose(&mut s, 1, 0);
    assert_eq!(s.setup.open_slot(), None);
    // ids in slot order, byte for byte (the heart keeps U+FE0F)
    choose(&mut s, 2, 1);
    assert_eq!(s.setup.chosen_ids(), vec![id(3), id(0), id(1)]);
    assert_eq!(s.setup.chosen_ids()[2].chars().count(), 2);
    // pressing a chosen slot unselects it; pressing an empty one changes nothing
    apply(&mut s, Intent::PressSlot(1));
    assert_eq!(s.setup.chosen_ids(), vec![id(3), id(1)]);
    // the later pick moved up, so the empty slot is the last one
    apply(&mut s, Intent::PressSlot(2));
    apply(&mut s, Intent::PressSlot(9));
    assert_eq!(s.setup.chosen_count(), 2);
    apply(&mut s, Intent::ResetDraft);
    assert_eq!(s.setup, SetupDraft::default());
    assert!(!s.can_start());
    // Start with nothing chosen does nothing
    assert!(apply(&mut s, Intent::Start).is_empty());
    // Start sends the ids; not possible again while busy
    choose(&mut s, 0, 5);
    choose(&mut s, 1, 6);
    choose(&mut s, 2, 7);
    let fx = apply(&mut s, Intent::Start);
    assert_eq!(
        fx,
        vec![AppEffect::Net(NetCmd::CreateSession(vec![
            id(5),
            id(6),
            id(7)
        ]))]
    );
    assert!(s.machine.is_busy());
    assert!(!s.can_start());
    assert!(apply(&mut s, Intent::Start).is_empty());
    // create failed: the draft is kept and the notice shown
    apply(
        &mut s,
        Intent::Session(Event::CreateFailed {
            title: Some("Too many".into()),
            status: Some(400),
        }),
    );
    assert_eq!(s.setup.chosen_count(), 3);
    assert_eq!(s.route, Route::Setup);
    assert_eq!(s.notice().unwrap().text, "Too many");
    assert!(s.can_start());
}

#[test]
fn app_happy_path() {
    let mut s = State::new();
    choose(&mut s, 0, 3);
    choose(&mut s, 1, 4);
    apply(&mut s, Intent::Start);
    assert_eq!(s.route, Route::Setup);
    let fx = apply(
        &mut s,
        Intent::Session(Event::CreateOk {
            session_id: "ABC".into(),
            token: live_token(),
        }),
    );
    assert_eq!(
        fx,
        vec![AppEffect::SaveSession, AppEffect::Net(NetCmd::Connect)]
    );
    assert_eq!(s.route, Route::Session);
    assert_eq!(s.histories.len(), 2);
    assert_eq!(s.setup.chosen_count(), 0);
    assert_eq!(s.pill(), Pill::Connecting);
    apply(&mut s, Intent::Session(Event::StreamOpened));
    assert_eq!(s.pill(), Pill::Connected);
    for _ in 0..3 {
        apply(&mut s, Intent::Session(Event::Vote { emoji: id(3) }));
    }
    apply(
        &mut s,
        Intent::Session(Event::Vote {
            emoji: "\u{1F984}".into(),
        }),
    );
    let counts: Vec<u64> = s
        .session()
        .unwrap()
        .options
        .iter()
        .map(|o| o.count)
        .collect();
    assert_eq!(counts, [3, 0]);
    assert_eq!(s.histories[0].rate(), 3);
    // end
    // The recap at once: nothing waits for the server.
    let fx = apply(&mut s, Intent::EndSession { now: NOW });
    // The end is saved before the DELETE is asked for.
    assert!(matches!(fx[0], AppEffect::RememberEnd(_)), "{fx:?}");
    assert_eq!(fx[1], AppEffect::Net(NetCmd::EndSession));
    assert!(fx.contains(&AppEffect::SaveSession));
    assert_eq!(s.route, Route::Setup);
    assert!(s.histories.is_empty());
    // the old app rebuilt the configurator: the draft is empty again
    assert_eq!(s.setup.chosen_count(), 0);
    assert_eq!(s.machine.phase(), Phase::NoSession);
    assert_eq!(s.machine.stream(), StreamState::Idle);
    assert_eq!(s.pill(), Pill::Ready);
    // the Session tab cannot be opened without a session; settings can
    apply(&mut s, Intent::GoTab(Route::Session));
    assert_eq!(s.route, Route::Setup);
    apply(&mut s, Intent::GoTab(Route::Settings));
    assert_eq!(s.route, Route::Settings);
}

#[test]
fn app_end_by_terminate_and_from_settings() {
    let mut s = running();
    apply(&mut s, Intent::GoTab(Route::Settings));
    apply(&mut s, Intent::Session(Event::Terminate));
    // the user is on Settings: stays there; the tab leads to Setup now
    assert_eq!(s.route, Route::Settings);
    assert_eq!(s.notice().unwrap().text, machine::NOTICE_TERMINATED);
    apply(&mut s, Intent::GoTab(Route::Session));
    assert_eq!(s.route, Route::Setup);
    let mut s = running();
    apply(&mut s, Intent::Session(Event::Terminate));
    assert_eq!(s.route, Route::Setup);
}

#[test]
fn b8_switch_and_display() {
    let mut s = State::new();
    apply(&mut s, Intent::DisplaysChanged(two_displays()));
    // without a session
    assert_eq!(
        apply(&mut s, Intent::SetCelebrate(true)),
        vec![AppEffect::Overlay(OverlayCmd::Show), AppEffect::SavePrefs]
    );
    assert_eq!(
        apply(&mut s, Intent::SetCelebrate(false)),
        vec![AppEffect::Overlay(OverlayCmd::Hide), AppEffect::SavePrefs]
    );
    // with a session
    let mut s = running();
    apply(&mut s, Intent::DisplaysChanged(two_displays()));
    assert_eq!(
        apply(&mut s, Intent::SetCelebrate(true)),
        vec![AppEffect::Overlay(OverlayCmd::Show), AppEffect::SavePrefs]
    );
    // a display change only moves
    let b = two_displays()[1].key();
    let fx = apply(&mut s, Intent::ChooseDisplay(b.clone()));
    assert_eq!(
        fx,
        vec![
            AppEffect::Overlay(OverlayCmd::MoveTo(b.clone())),
            AppEffect::SavePrefs
        ]
    );
    assert_eq!(s.chosen_display(), Some(&b));
    // while the switch is off, still only a move
    apply(&mut s, Intent::SetCelebrate(false));
    let a = two_displays()[0].key();
    let fx = apply(&mut s, Intent::ChooseDisplay(a.clone()));
    assert!(
        fx.iter()
            .all(|e| !matches!(e, AppEffect::Overlay(OverlayCmd::Show | OverlayCmd::Hide)))
    );
    // an unknown display is refused
    let ghost = DisplayKey {
        name: "Z".into(),
        position: (5, 5),
        size: (1, 1),
    };
    assert!(apply(&mut s, Intent::ChooseDisplay(ghost)).is_empty());
    assert_eq!(s.chosen_display(), Some(&a));
    // unplug the chosen one: back to primary, dropdown follows, overlay moves, nothing saved
    apply(&mut s, Intent::ChooseDisplay(b.clone()));
    let fx = apply(
        &mut s,
        Intent::DisplaysChanged(vec![two_displays()[0].clone()]),
    );
    assert_eq!(fx, vec![AppEffect::Overlay(OverlayCmd::MoveTo(a.clone()))]);
    assert_eq!(s.chosen_display(), Some(&a));
    assert_eq!(s.preferred_display(), Some(&b));
    // plugged in again: the stored choice returns
    let fx = apply(&mut s, Intent::DisplaysChanged(two_displays()));
    assert_eq!(fx, vec![AppEffect::Overlay(OverlayCmd::MoveTo(b.clone()))]);
    // the same list again: nothing to do
    assert!(apply(&mut s, Intent::DisplaysChanged(two_displays())).is_empty());
}

#[test]
fn b21_sampling_ignores_route() {
    let mut s = running();
    let mut t = 0.0;
    let vote = |s: &mut State, t: f64| {
        apply(s, Intent::Sample { t });
        apply(s, Intent::Session(Event::Vote { emoji: id(0) }));
    };
    vote(&mut s, t);
    for route in [
        Route::Session,
        Route::Settings,
        Route::Session,
        Route::Settings,
    ] {
        apply(&mut s, Intent::GoTab(route));
        for _ in 0..10 {
            t += 0.5;
            apply(&mut s, Intent::Sample { t });
        }
        vote(&mut s, t);
    }
    // 5 votes over 20 s, the history lived through every tab switch
    assert_eq!(s.histories[0].rate(), 5);
    assert_eq!(s.histories[1].rate(), 0);
    assert!(s.histories[0].len() > 10);
    // a non-finite time is ignored
    apply(&mut s, Intent::Sample { t: f64::NAN });
    assert_eq!(s.histories[0].rate(), 5);
    // no session: histories are empty and sampling does nothing
    let mut s = State::new();
    apply(&mut s, Intent::Sample { t: 1.0 });
    assert!(s.histories.is_empty());
}

#[test]
fn sample_older_than_the_clock_is_ignored() {
    let mut s = running();
    apply(&mut s, Intent::Sample { t: 59.5 });
    assert_eq!(s.clock, 59.5);
    apply(&mut s, Intent::Session(Event::Vote { emoji: id(0) }));
    let before = s.histories.clone();
    // a sample from before a posed scene: the clock stays, the histories stay
    apply(&mut s, Intent::Sample { t: 3.0 });
    assert_eq!(s.clock, 59.5);
    assert_eq!(s.histories, before);
    // the same time, and a later one, still count
    apply(&mut s, Intent::Sample { t: 59.5 });
    assert_eq!(s.clock, 59.5);
    apply(&mut s, Intent::Sample { t: 60.0 });
    assert_eq!(s.clock, 60.0);
}

#[test]
fn app_vote_spawns_only_when_celebrating() {
    let vote = Intent::Session(Event::Vote { emoji: id(0) });
    let spawn = AppEffect::Overlay(OverlayCmd::Spawn(id(0)));
    // celebrate off: counted, no spawn
    let mut s = running();
    apply(&mut s, Intent::SetCelebrate(false));
    let fx = apply(&mut s, vote.clone());
    assert!(!fx.contains(&spawn));
    assert!(fx.contains(&AppEffect::SaveSession));
    assert_eq!(s.session().unwrap().options[0].count, 1);
    assert_eq!(s.histories[0].rate(), 1);
    // celebrate on and overlay ok
    apply(&mut s, Intent::SetCelebrate(true));
    let fx = apply(&mut s, vote.clone());
    assert!(fx.contains(&spawn));
    // overlay unavailable: counted, not spawned
    apply(
        &mut s,
        Intent::OverlayReported(OverlayReport {
            click_through: Capability::Unsupported,
            ..OverlayReport::ALL_SUPPORTED
        }),
    );
    let fx = apply(&mut s, vote.clone());
    assert!(!fx.contains(&spawn));
    assert_eq!(s.session().unwrap().options[0].count, 3);
    assert_eq!(s.histories[0].rate(), 3);
    // an unknown emoji is neither counted nor spawned
    apply(
        &mut s,
        Intent::OverlayReported(OverlayReport::ALL_SUPPORTED),
    );
    let fx = apply(
        &mut s,
        Intent::Session(Event::Vote {
            emoji: "\u{1F984}".into(),
        }),
    );
    assert!(fx.is_empty());
    // overlay unsupported: celebrate on gives no Show, off still hides
    apply(
        &mut s,
        Intent::OverlayReported(OverlayReport {
            placement: Capability::Unsupported,
            ..OverlayReport::ALL_SUPPORTED
        }),
    );
    assert!(matches!(s.overlay_status, OverlayStatus::Unavailable(_)));
    assert_eq!(
        apply(&mut s, Intent::SetCelebrate(true)),
        vec![AppEffect::SavePrefs]
    );
    assert_eq!(
        apply(&mut s, Intent::SetCelebrate(false)),
        vec![AppEffect::Overlay(OverlayCmd::Hide), AppEffect::SavePrefs]
    );
    // a report that is not fully supported hides the overlay again
    let fx = apply(
        &mut s,
        Intent::OverlayReported(OverlayReport {
            always_on_top: Capability::Unsupported,
            ..OverlayReport::ALL_SUPPORTED
        }),
    );
    assert_eq!(fx, vec![AppEffect::Overlay(OverlayCmd::Hide)]);
}

#[test]
fn app_copy_the_code_the_link_and_the_qr() {
    let mut s = State::new();
    assert!(apply(&mut s, Intent::CopySessionId).is_empty());
    assert!(apply(&mut s, Intent::CopyJoinLink).is_empty());
    assert!(apply(&mut s, Intent::CopyJoinQr).is_empty());
    let mut s = running();
    assert_eq!(
        apply(&mut s, Intent::CopySessionId),
        vec![AppEffect::CopyText("ZIT-JH7".into())]
    );
    assert_eq!(
        apply(&mut s, Intent::CopyJoinQr),
        vec![AppEffect::CopyJoinQr(
            "https://www.plodo.io/start/ZIT-JH7".into()
        )]
    );
    assert_eq!(
        apply(&mut s, Intent::CopyJoinLink),
        vec![AppEffect::CopyText(
            "https://www.plodo.io/start/ZIT-JH7".into()
        )]
    );
    assert!(matches!(s.copied(), Some((Copied::Link, _))));
}

#[test]
fn app_restore_at_start() {
    let mut s = State::new();
    apply(&mut s, Intent::DisplaysChanged(two_displays()));
    let b = two_displays()[1].key();
    let session = Session {
        id: "RESTORED".into(),
        options: vec![
            crate::session::VoteOption {
                emoji: id(0),
                count: 40,
            },
            crate::session::VoteOption {
                emoji: id(1),
                count: 0,
            },
        ],
    };
    let fx = apply(
        &mut s,
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: true,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: Some(b.clone()),
            session: Some((session, live_token())),
            now: NOW,
            t: 10.0,
        }),
    );
    assert_eq!(
        fx,
        vec![
            AppEffect::Overlay(OverlayCmd::MoveTo(b.clone())),
            AppEffect::Overlay(OverlayCmd::Show),
            AppEffect::Net(NetCmd::Connect),
        ]
    );
    assert!(s.celebrate);
    assert_eq!(s.chosen_display(), Some(&b));
    assert_eq!(s.route, Route::Session);
    assert_eq!(s.pill(), Pill::Connecting);
    // the restored count is not a burst
    assert_eq!(s.histories[0].rate(), 0);
    apply(&mut s, Intent::Sample { t: 10.5 });
    assert_eq!(s.histories[0].rate(), 0);
    apply(&mut s, Intent::Session(Event::Vote { emoji: id(0) }));
    assert_eq!(s.histories[0].rate(), 1);
    // the stored display is not there yet: the choice resolves when the list arrives
    let mut s = State::new();
    let fx = apply(
        &mut s,
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: Some(b.clone()),
            session: None,
            now: NOW,
            t: 0.0,
        }),
    );
    assert!(fx.is_empty());
    assert_eq!(s.chosen_display(), None);
    let fx = apply(&mut s, Intent::DisplaysChanged(two_displays()));
    assert_eq!(fx, vec![AppEffect::Overlay(OverlayCmd::MoveTo(b))]);
    // an expired token: no session, a notice, the absence is saved
    let mut s = State::new();
    let old = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode("{\"exp\":5}"));
    let fx = apply(
        &mut s,
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: None,
            session: Some((
                Session {
                    id: "X".into(),
                    options: vec![],
                },
                old,
            )),
            now: NOW,
            t: 0.0,
        }),
    );
    assert_eq!(fx, vec![AppEffect::SaveSession]);
    assert_eq!(s.route, Route::Setup);
    assert_eq!(s.notice().unwrap().text, machine::NOTICE_TOKEN_EXPIRED);
}

#[test]
fn app_layout_and_glow_are_set_applied_to_the_overlay_and_saved() {
    let mut s = State::new();
    assert_eq!(
        (s.layout, s.glow),
        (Layout::BottomRight, true),
        "bottom right with the edge glow by default"
    );
    assert_eq!(
        apply(&mut s, Intent::SetLayout(Layout::AllSides)),
        vec![
            AppEffect::Overlay(OverlayCmd::Look {
                layout: Layout::AllSides,
                glow: true
            }),
            AppEffect::SavePrefs
        ]
    );
    // The glow is separate: it keeps the layout, and a new layout keeps the glow.
    assert_eq!(
        apply(&mut s, Intent::SetGlow(false)),
        vec![
            AppEffect::Overlay(OverlayCmd::Look {
                layout: Layout::AllSides,
                glow: false
            }),
            AppEffect::SavePrefs
        ]
    );
    assert_eq!(
        apply(&mut s, Intent::SetLayout(Layout::FullWidth)),
        vec![
            AppEffect::Overlay(OverlayCmd::Look {
                layout: Layout::FullWidth,
                glow: false
            }),
            AppEffect::SavePrefs
        ]
    );
    assert_eq!((s.layout, s.glow), (Layout::FullWidth, false));
}

#[test]
fn app_restore_of_a_glow_switched_off_tells_the_overlay_and_the_default_look_does_not() {
    let restored = |glow| {
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow,
            density: Default::default(),
            display: None,
            session: None,
            now: NOW,
            t: 0.0,
        })
    };
    let look = |fx: &[AppEffect]| {
        fx.iter()
            .any(|e| matches!(e, AppEffect::Overlay(OverlayCmd::Look { .. })))
    };
    let mut s = State::new();
    let fx = apply(&mut s, restored(false));
    assert!(!s.glow, "a glow that was switched off stays off");
    assert!(fx.contains(&AppEffect::Overlay(OverlayCmd::Look {
        layout: Layout::default(),
        glow: false
    })));
    let mut s = State::new();
    let fx = apply(&mut s, restored(true));
    assert!(s.glow);
    assert!(!look(&fx), "the overlay starts with this look already");
}

#[test]
fn app_restore_brings_back_layout_and_glow_and_tells_the_overlay() {
    let mut s = State::new();
    let fx = apply(
        &mut s,
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::BottomLeft,
            glow: true,
            density: Default::default(),
            display: None,
            session: None,
            now: NOW,
            t: 0.0,
        }),
    );
    assert_eq!((s.layout, s.glow), (Layout::BottomLeft, true));
    assert!(fx.contains(&AppEffect::Overlay(OverlayCmd::Look {
        layout: Layout::BottomLeft,
        glow: true
    })));
}

fn all_intents() -> Vec<Intent> {
    let mut v = vec![
        Intent::PressSlot(0),
        Intent::PressSlot(usize::MAX),
        Intent::ResetDraft,
        Intent::OpenDropdown(0),
        Intent::OpenDropdown(2),
        Intent::OpenDropdown(usize::MAX),
        Intent::CloseDropdown,
        Intent::Start,
        Intent::CopySessionId,
        Intent::CopyJoinQr,
        Intent::SetLayout(Layout::AllSides),
        Intent::SetGlow(true),
        Intent::CopyJoinLink,
        Intent::SetCelebrate(true),
        Intent::SetCelebrate(false),
        Intent::ChooseDisplay(two_displays()[1].key()),
        Intent::EndSession { now: NOW },
        Intent::EndSession { now: i64::MAX },
        Intent::Reconnect,
        Intent::GoTab(Route::Setup),
        Intent::GoTab(Route::Session),
        Intent::GoTab(Route::Settings),
        Intent::DismissNotice,
        Intent::DisplaysChanged(two_displays()),
        Intent::DisplaysChanged(vec![]),
        Intent::DisplaysChanged(vec![disp("A", 0, 1, 1, false)]),
        Intent::OverlayReported(OverlayReport::ALL_SUPPORTED),
        Intent::OverlayReported(OverlayReport {
            click_through: Capability::Failed,
            ..OverlayReport::ALL_SUPPORTED
        }),
        Intent::Sample { t: 0.0 },
        Intent::Sample { t: 1e9 },
        Intent::Sample { t: -5.0 },
        Intent::Sample { t: f64::NAN },
        Intent::Sample { t: f64::INFINITY },
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: true,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: Some(two_displays()[0].key()),
            session: Some((
                Session {
                    id: "R".into(),
                    options: vec![],
                },
                live_token(),
            )),
            now: NOW,
            t: f64::NAN,
        }),
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: None,
            session: None,
            now: 0,
            t: 3.0,
        }),
    ];
    for slot in [0, 1, 2, 3] {
        for i in 0..PALETTE.len() {
            v.push(Intent::ChooseEmoji { slot, id: id(i) });
        }
    }
    let events = [
        Event::UserCreate { emoji_ids: vec![] },
        Event::UserCreate {
            emoji_ids: vec![id(0), id(1)],
        },
        Event::CreateOk {
            session_id: "S".into(),
            token: live_token(),
        },
        Event::CreateOk {
            session_id: "S".into(),
            token: "junk".into(),
        },
        Event::CreateFailed {
            title: None,
            status: None,
        },
        Event::AppStart {
            session: Session {
                id: "A".into(),
                options: vec![],
            },
            token: live_token(),
            now: NOW,
        },
        Event::StreamOpened,
        Event::StreamEnded { jitter: 0.5 },
        Event::StreamEnded { jitter: f64::NAN },
        Event::RetryTimerFired,
        Event::Tick,
        Event::Reconnect,
        Event::Vote { emoji: id(0) },
        Event::Vote {
            emoji: String::new(),
        },
        Event::Terminate,
        Event::Other {
            name: "audienceJoined".into(),
        },
        Event::UserEnd { now: NOW },
        Event::StreamProved,
        Event::EndFailed { status: None },
        Event::EndFailed { status: Some(404) },
        Event::DismissNotice,
    ];
    v.extend(events.into_iter().map(Intent::Session));
    v
}

#[test]
fn app_total() {
    let intents = all_intents();
    // every intent as the first and as the second step, from fresh and from a running session
    for first in &intents {
        for start in [State::new(), running()] {
            for second in &intents {
                let mut s = start.clone();
                apply(&mut s, first.clone());
                apply(&mut s, second.clone());
                invariants(&s);
            }
        }
    }
    // long deterministic walks (a small linear congruential generator, no RNG crate)
    for seed in 1..=20u64 {
        let mut x = seed;
        let mut s = State::new();
        for _ in 0..600 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let i = (x >> 33) as usize % intents.len();
            apply(&mut s, intents[i].clone());
            invariants(&s);
        }
    }
}

fn invariants(s: &State) {
    let n = s.session().map_or(0, |x| x.options.len());
    assert!(s.histories.is_empty() || s.histories.len() == n);
    if s.session().is_none() {
        assert!(s.histories.is_empty());
        assert_ne!(s.route, Route::Session);
    }
    assert!(s.setup.chosen_count() <= MAX_OPTIONS);
    let mut seen = s.setup.slots().iter().flatten().collect::<Vec<_>>();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), s.setup.chosen_count());
}

#[test]
fn stay_on_top_is_saved_and_restored() {
    let mut s = State::new();
    assert!(!s.pinned, "off until asked for");
    assert_eq!(
        apply(&mut s, Intent::SetPinned(true)),
        vec![AppEffect::SavePrefs]
    );
    assert!(s.pinned);
    let mut restored = State::new();
    apply(
        &mut restored,
        Intent::Restore(Restored {
            session_lost: None,
            recap: None,
            tour_seen: true,
            share: Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
            talk: None,
            celebrate: false,
            pinned: true,
            layout: Layout::default(),
            glow: true,
            density: Default::default(),
            display: None,
            session: None,
            now: 0,
            t: 0.0,
        }),
    );
    assert!(restored.pinned);
}

#[test]
fn copying_the_code_says_so_until_it_expires() {
    let mut s = running();
    apply(&mut s, Intent::CopySessionId);
    assert_eq!(s.copied(), Some((Copied::Code, 1)));
    // Again restarts the notice, and the QR code replaces it (the app says so once the picture is there).
    apply(&mut s, Intent::CopySessionId);
    assert_eq!(s.copied(), Some((Copied::Code, 2)));
    apply(&mut s, Intent::Copied(Copied::Qr));
    assert_eq!(s.copied(), Some((Copied::Qr, 3)));
    apply(&mut s, Intent::CopyExpired);
    assert_eq!(s.copied(), None);
    // Without a session nothing is copied.
    let mut idle = State::new();
    apply(&mut idle, Intent::CopySessionId);
    assert_eq!(idle.copied(), None);
}

fn vote(s: &mut State, i: usize) {
    let emoji = s.session().expect("a session").options[i].emoji.clone();
    apply(s, Intent::Session(Event::Vote { emoji }));
}

#[test]
fn an_ended_talk_leaves_a_recap_until_it_is_dismissed() {
    let mut s = running();
    apply(&mut s, Intent::Sample { t: 100.0 });
    apply(&mut s, Intent::Sample { t: 175.0 });
    for _ in 0..3 {
        vote(&mut s, 0);
    }
    assert_eq!(s.timeline.elapsed, 75);
    assert!(s.recap.is_none());
    apply(&mut s, Intent::EndSession { now: NOW });
    let recap = s.recap.clone().expect("a recap");
    assert_eq!(recap.options[0].1, 3);
    assert_eq!(
        recap.timeline.moment(Some(0)).map(|m| (m.at, m.count)),
        Some((70, 3))
    );
    let fx = apply(&mut s, Intent::CloseRecap);
    assert!(s.recap.is_none());
    assert_eq!(fx, [AppEffect::SaveSession], "gone from the disk too");
    assert_eq!(apply(&mut s, Intent::CloseRecap), []);
}

#[test]
fn a_talk_without_reactions_leaves_no_recap() {
    let mut s = running();
    apply(&mut s, Intent::EndSession { now: NOW });
    assert!(s.recap.is_none());
}

#[test]
fn a_restart_keeps_the_talk_and_counts_the_time_away() {
    let mut before = running();
    apply(&mut before, Intent::Sample { t: 0.0 });
    apply(&mut before, Intent::Sample { t: 30.0 });
    vote(&mut before, 0);
    let session = before.session().expect("a session").clone();
    let talk = crate::persist::SavedTalk {
        session_id: session.id.clone(),
        saved_at: NOW - 60,
        timeline: before.timeline.clone(),
    };
    let restored = |talk| {
        let mut s = State::new();
        apply(
            &mut s,
            Intent::Restore(Restored {
                session_lost: None,
                recap: None,
                tour_seen: true,
                share: Share::No,
                install: None,
                new_installation: false,
                unreadable: false,
                celebrate: false,
                pinned: false,
                layout: Layout::default(),
                glow: true,
                density: Default::default(),
                display: None,
                session: Some((session.clone(), live_token())),
                talk: Some(talk),
                now: NOW,
                t: 5.0,
            }),
        );
        s
    };
    let mut s = restored(talk.clone());
    assert_eq!(s.timeline.elapsed, 90);
    apply(&mut s, Intent::Sample { t: 15.0 });
    assert_eq!(s.timeline.elapsed, 100);
    assert_eq!(s.timeline.bars(0)[3], 1);
    let other = restored(crate::persist::SavedTalk {
        session_id: "ANOTHER".into(),
        ..talk
    });
    assert_eq!(
        other.timeline.elapsed, 0,
        "another session's talk is not taken"
    );
}

/// What the disk held comes back: the recap that was up, or one made of a session whose token ran out in the meantime.
#[test]
fn a_restart_keeps_the_recap() {
    let mut before = running();
    apply(&mut before, Intent::Sample { t: 0.0 });
    vote(&mut before, 0);
    let session = before.session().expect("a session").clone();
    let talk = crate::persist::SavedTalk {
        session_id: session.id.clone(),
        saved_at: NOW,
        timeline: before.timeline.clone(),
    };
    apply(&mut before, Intent::EndSession { now: NOW });
    let saved = before.recap.clone().expect("a recap");

    let mut s = State::new();
    let mut r = restored(false, true);
    r.recap = Some(Box::new(saved.clone()));
    apply(&mut s, Intent::Restore(r));
    assert_eq!(s.recap, Some(saved.clone()));

    let mut s = State::new();
    let mut r = restored(false, true);
    r.now = NOW;
    r.session = Some((session, expired_token()));
    r.talk = Some(talk);
    let fx = apply(&mut s, Intent::Restore(r));
    assert!(s.session().is_none());
    assert_eq!(s.recap, Some(saved));
    assert!(fx.contains(&AppEffect::SaveSession));
}

#[test]
fn a_steady_room_is_neither_more_nor_less_than_the_minute_before() {
    for offset in [0.0, 1.0, 3.5, 7.0] {
        let mut s = running();
        for half in 0..600_u32 {
            let t = f64::from(half) / 2.0 + offset;
            apply(&mut s, Intent::Sample { t });
            if half % 10 == 3 {
                vote(&mut s, 0);
            }
            if half >= 260 {
                assert_eq!(
                    s.pace(),
                    (12, Some(12)),
                    "offset {offset}, half second {half}"
                );
            }
        }
    }
}

// --- The tour of a new installation ---

fn restored(new_installation: bool, tour_seen: bool) -> Restored {
    Restored {
        session_lost: None,
        recap: None,
        celebrate: true,
        pinned: false,
        layout: Layout::default(),
        glow: true,
        density: Default::default(),
        display: None,
        session: None,
        talk: None,
        now: 0,
        t: f64::NAN,
        tour_seen,
        share: Share::Unasked,
        install: None,
        new_installation,
        unreadable: false,
    }
}

/// An installation ID, as the app layer makes it.
const INSTALL: &str = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";

/// The saved ID that goes with the saved answer `share`.
fn install_of(share: Share) -> Option<SavedInstallId> {
    (share == Share::Yes).then(|| INSTALL.into())
}

#[test]
fn tour_starts_for_a_new_installation_and_counts_as_seen_at_once() {
    let mut s = State::new();
    let fx = apply(&mut s, Intent::Restore(restored(true, false)));
    assert!(s.tour.is_some_and(|t| t.index == 0 && !t.revealed));
    assert!(s.tour_seen);
    assert!(fx.contains(&AppEffect::SavePrefs) && fx.contains(&AppEffect::ShowTourWindow));
    apply(&mut s, Intent::RevealTour);
    assert!(s.tour.is_some_and(|t| t.revealed));
}

#[test]
fn tour_stays_away_from_an_installation_that_has_saved_anything() {
    for (new_installation, seen) in [(false, false), (false, true), (true, true)] {
        let mut s = State::new();
        let answered = Restored {
            share: Share::No,
            install: None,
            ..restored(new_installation, seen)
        };
        let fx = apply(&mut s, Intent::Restore(answered));
        assert_eq!(s.tour, None, "{new_installation} {seen}");
        assert_eq!(s.tour_seen, seen);
        assert!(!fx.contains(&AppEffect::ShowTourWindow));
    }
}

#[test]
fn tour_has_five_pages_and_four_without_the_support_link() {
    for (support_link, count) in [(true, 5), (false, 4)] {
        let mut s = State::new();
        s.support_link = support_link;
        s.share = Share::No;
        apply(&mut s, Intent::ShowTour);
        for i in 1..count {
            apply(&mut s, Intent::TourNext);
            assert_eq!(s.tour.map(|t| (t.index, t.backwards)), Some((i, false)));
        }
        apply(&mut s, Intent::TourBack);
        assert_eq!(
            s.tour.map(|t| (t.index, t.backwards)),
            Some((count - 2, true))
        );
        apply(&mut s, Intent::TourNext);
        apply(&mut s, Intent::TourNext);
        assert_eq!((s.tour, s.route), (None, Route::Setup));
    }
}

#[test]
fn tour_skip_and_replay_leave_to_the_running_session() {
    let mut s = State::new();
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 0,
            id: PALETTE[0].id.to_string(),
        },
    );
    apply(&mut s, Intent::Start);
    apply(
        &mut s,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: live_token(),
        }),
    );
    apply(&mut s, Intent::GoTab(Route::Settings));
    apply(&mut s, Intent::ShowTour);
    apply(&mut s, Intent::TourBack);
    assert_eq!(
        s.tour.map(|t| t.index),
        Some(0),
        "nothing before the first page"
    );
    apply(&mut s, Intent::EndTour);
    assert_eq!((s.tour, s.route), (None, Route::Session));
    // Without a tour up, leaving it changes nothing.
    apply(&mut s, Intent::GoTab(Route::Settings));
    apply(&mut s, Intent::EndTour);
    assert_eq!(s.route, Route::Settings);
}

// --- Usage data: the answer and the events ---

use super::tour::Page;

const DAY: i64 = 86_400;

fn telemetry_in(fx: Vec<AppEffect>) -> Vec<AppEvent> {
    fx.into_iter()
        .filter_map(|e| match e {
            AppEffect::Telemetry(event) => Some(event),
            _ => None,
        })
        .collect()
}

/// Applies the intents and returns the usage events they made.
fn events(s: &mut State, intents: impl IntoIterator<Item = Intent>) -> Vec<AppEvent> {
    intents
        .into_iter()
        .flat_map(|i| telemetry_in(apply(s, i)))
        .collect()
}

/// What an event is sent as.
fn wire(events: &[AppEvent]) -> serde_json::Value {
    serde_json::to_value(events).unwrap()
}

fn opened(first_run: bool) -> AppEvent {
    AppEvent::AppOpened {
        first_run,
        displays: 2,
    }
}

/// A started app with the saved answer `share`, the start's own events left out.
fn started(share: Share) -> State {
    let mut s = State::new();
    let r = Restored {
        share,
        install: install_of(share),
        now: NOW,
        ..restored(false, true)
    };
    apply(&mut s, Intent::Restore(r));
    apply(&mut s, Intent::DisplaysChanged(two_displays()));
    s
}

/// A new installation with the guide up.
fn new_installation() -> State {
    let mut s = State::new();
    let r = Restored {
        now: NOW,
        ..restored(true, false)
    };
    assert_eq!(events(&mut s, [Intent::Restore(r)]), []);
    assert_eq!(
        events(&mut s, [Intent::DisplaysChanged(two_displays())]),
        []
    );
    s
}

fn create_ok() -> Intent {
    Intent::Session(Event::CreateOk {
        session_id: "ZIT-JH7".into(),
        token: live_token(),
    })
}

fn stream_ended() -> Intent {
    Intent::Session(Event::StreamEnded { jitter: 0.5 })
}

/// Everything that is counted, in one talk and around it.
fn a_whole_talk() -> Vec<Intent> {
    let start = |status| {
        [
            Intent::ChooseEmoji { slot: 0, id: id(0) },
            Intent::Start,
            status,
        ]
    };
    let mut all = vec![
        Intent::OverlayReported(OverlayReport::ALL_SUPPORTED),
        Intent::SetLayout(Layout::AllSides),
        Intent::SetGlow(false),
        Intent::SetCelebrate(false),
        Intent::SetPinned(true),
        Intent::ChooseDisplay(two_displays()[1].key()),
        Intent::OpenLink(Link::Issue),
        Intent::UpdateOutcome(UpdateOutcome::CheckFailed),
        Intent::UpdateOutcome(UpdateOutcome::Answered {
            step: UpdateStep::Install,
            accept: true,
        }),
    ];
    all.extend(start(Intent::Session(Event::CreateFailed {
        title: Some("Bad".into()),
        status: Some(400),
    })));
    all.push(Intent::ResetDraft);
    all.extend(start(create_ok()));
    all.extend([
        stream_ended(),
        Intent::Session(Event::StreamOpened),
        Intent::CopySessionId,
        Intent::CopyJoinQr,
        Intent::CopyJoinLink,
        Intent::ToggleJoinWindow,
        Intent::Session(Event::Vote { emoji: id(0) }),
        stream_ended(),
        Intent::EndSession { now: NOW },
        Intent::Session(Event::EndFailed { status: Some(500) }),
        Intent::Copied(Copied::RecapPicture),
        Intent::Clock { now: NOW + DAY },
        Intent::ShowTour,
        Intent::EndTour,
    ]);
    all
}

#[test]
fn nothing_is_emitted_without_a_yes() {
    // Not answered: the guide was closed before the question.
    let mut unasked = new_installation();
    apply(&mut unasked, Intent::EndTour);
    for (mut s, share) in [(unasked, Share::Unasked), (started(Share::No), Share::No)] {
        assert_eq!(events(&mut s, a_whole_talk()), [], "{share:?}");
        assert_eq!(s.share, share, "none of it is an answer");
    }
    // The same talk does have something to tell.
    let told = events(&mut started(Share::Yes), a_whole_talk());
    assert_eq!(told.len(), 20, "{told:?}");
}

#[test]
fn the_question_itself_tells_nothing_before_or_after_a_no() {
    let mut s = new_installation();
    let intents = [
        Intent::OpenLink(Link::Support),
        Intent::SkipTour,
        Intent::OpenLink(Link::Privacy),
        Intent::AnswerShare(false),
    ];
    assert_eq!(events(&mut s, intents), []);
    assert_eq!(events(&mut s, a_whole_talk()), []);
}

#[test]
fn skip_still_asks() {
    let mut s = new_installation();
    let fx = apply(&mut s, Intent::SkipTour);
    assert!(s.asking());
    assert!(s.share_asked);
    assert_eq!((s.share, s.share_to_save()), (Share::Unasked, Share::No));
    assert_eq!(fx, [AppEffect::SavePrefs]);
    // Skipping or going on or back does not get past it.
    for i in [Intent::SkipTour, Intent::TourNext, Intent::TourBack] {
        assert_eq!(apply(&mut s, i), []);
        assert!(s.asking());
    }
}

#[test]
fn the_question_follows_the_last_page_with_and_without_the_support_link() {
    for (support_link, last) in [(true, Page::Support), (false, Page::Where)] {
        let mut s = State::new();
        s.support_link = support_link;
        apply(&mut s, Intent::Restore(restored(true, false)));
        while s.tour_page() != Some(last) {
            assert_ne!(s.tour_page(), Some(Page::Question));
            apply(&mut s, Intent::TourNext);
        }
        assert!(!s.share_asked);
        apply(&mut s, Intent::TourNext);
        assert!(s.asking() && s.share_asked);
        apply(&mut s, Intent::AnswerShare(true));
        assert_eq!((s.tour, s.route), (None, Route::Setup));
    }
}

#[test]
fn closing_on_the_question_is_a_no() {
    let mut s = new_installation();
    apply(&mut s, Intent::SkipTour);
    let fx = apply(&mut s, Intent::EndTour);
    assert_eq!(fx, [AppEffect::SavePrefs]);
    assert_eq!((s.share, s.tour), (Share::No, None));
    // What was held is gone: a later yes tells of today, not of the guide.
    assert_eq!(
        events(&mut s, [Intent::SetShare(true)]),
        [opened(true)],
        "no tour_done"
    );
}

#[test]
fn closing_the_tour_is_not_an_answer() {
    let mut s = new_installation();
    apply(&mut s, Intent::TourNext);
    let fx = apply(&mut s, Intent::EndTour);
    assert_eq!(fx, []);
    assert_eq!(s.tour, None);
    assert!(!s.share_asked);
    assert_eq!(s.share_to_save(), Share::Unasked);
}

#[test]
fn a_replay_keeps_the_answer() {
    for share in [Share::No, Share::Yes] {
        let mut s = started(share);
        apply(&mut s, Intent::ShowTour);
        apply(&mut s, Intent::SkipTour);
        assert_eq!((s.tour, s.share), (None, share), "skipped");
        apply(&mut s, Intent::ShowTour);
        for _ in 0..5 {
            assert!(!s.asking());
            apply(&mut s, Intent::TourNext);
        }
        assert_eq!((s.tour, s.share), (None, share), "to the end");
        assert!(!s.share_asked);
    }
}

#[test]
fn an_answer_without_the_question_is_ignored() {
    let mut s = new_installation();
    apply(&mut s, Intent::SkipTour);
    apply(&mut s, Intent::AnswerShare(false));
    // The page is still fading out when the other button is pressed.
    assert_eq!(apply(&mut s, Intent::AnswerShare(true)), []);
    assert_eq!(s.share, Share::No);
}

#[test]
fn the_switch_answers_while_unasked() {
    // Yes: what is held is sent, and there is no question any more.
    let mut s = new_installation();
    apply(&mut s, Intent::EndTour);
    let fx = apply(&mut s, Intent::SetShare(true));
    assert_eq!(fx[0], AppEffect::SavePrefs, "the answer comes first");
    assert_eq!(
        telemetry_in(fx),
        [
            opened(true),
            AppEvent::TourDone {
                left: TourLeft::Skipped,
                page: Page::Welcome
            }
        ]
    );
    apply(&mut s, Intent::ShowTour);
    apply(&mut s, Intent::SkipTour);
    assert_eq!(s.tour, None);
    // No: dropped.
    let mut s = new_installation();
    apply(&mut s, Intent::EndTour);
    assert_eq!(
        apply(&mut s, Intent::SetShare(false)),
        [AppEffect::SavePrefs]
    );
    assert_eq!(s.share, Share::No);
}

#[test]
fn a_yes_emits_the_held_events() {
    let mut s = new_installation();
    apply(&mut s, Intent::TourNext);
    apply(&mut s, Intent::SkipTour);
    // A day goes by on the question: still one app_opened.
    assert_eq!(events(&mut s, [Intent::Clock { now: NOW + DAY }]), []);
    let told = events(&mut s, [Intent::AnswerShare(true)]);
    assert_eq!(
        told,
        [
            opened(true),
            AppEvent::TourDone {
                left: TourLeft::Skipped,
                page: Page::What
            }
        ]
    );
    assert_eq!((s.tour, s.route), (None, Route::Setup));
    assert_eq!(events(&mut s, [Intent::Clock { now: NOW + DAY }]), []);
}

#[test]
fn a_later_yes_sends_one_app_opened() {
    let mut s = started(Share::No);
    assert_eq!(events(&mut s, [Intent::SetShare(true)]), [opened(false)]);
    // The switch pressed to where it is, the same day, another list of displays: nothing more.
    let again = [
        Intent::SetShare(true),
        Intent::Clock { now: NOW + 60 },
        Intent::DisplaysChanged(two_displays()),
    ];
    assert_eq!(events(&mut s, again), []);
    // Off and on again the same day: a new installation ID, so it opens again.
    assert_eq!(events(&mut s, [Intent::SetShare(false)]), []);
    assert_eq!(events(&mut s, [Intent::SetShare(true)]), [opened(false)]);
}

#[test]
fn app_opened_waits_for_the_preferences_and_the_displays() {
    let saved_yes = || {
        Intent::Restore(Restored {
            share: Share::Yes,
            install: install_of(Share::Yes),
            now: NOW,
            ..restored(false, true)
        })
    };
    let displays = || Intent::DisplaysChanged(two_displays());
    let mut s = State::new();
    assert_eq!(events(&mut s, [saved_yes()]), []);
    assert_eq!(events(&mut s, [displays()]), [opened(false)]);
    let mut s = State::new();
    assert_eq!(events(&mut s, [Intent::Clock { now: NOW }, displays()]), []);
    assert_eq!(events(&mut s, [saved_yes()]), [opened(false)]);
}

#[test]
fn a_new_day_opens_again() {
    let mut s = started(Share::Yes);
    assert!(s.session().is_none());
    let midnight = (NOW / DAY + 1) * DAY;
    let clock = |now| [Intent::Clock { now }];
    assert_eq!(events(&mut s, clock(midnight - 1)), []);
    assert_eq!(events(&mut s, clock(midnight)), [opened(false)]);
    assert_eq!(events(&mut s, clock(midnight + 3600)), []);
    // A clock set back is not a new day.
    assert_eq!(events(&mut s, clock(midnight - 1)), []);
    assert_eq!(events(&mut s, clock(midnight + DAY)), [opened(false)]);
}

#[test]
fn an_old_install_is_asked_once_and_not_during_a_session() {
    let session = Session {
        id: "ZIT-JH7".into(),
        options: vec![],
    };
    for tour_seen in [false, true] {
        let mut s = State::new();
        let fx = apply(&mut s, Intent::Restore(restored(false, tour_seen)));
        assert!(s.asking(), "the question alone");
        assert!(s.tour.is_some_and(|t| !t.revealed));
        assert!(fx.contains(&AppEffect::SavePrefs) && fx.contains(&AppEffect::ShowTourWindow));
        assert_eq!(s.share_to_save(), Share::No, "once");
        // The guide was not up, so it was not left either.
        apply(&mut s, Intent::DisplaysChanged(two_displays()));
        assert_eq!(events(&mut s, [Intent::AnswerShare(true)]), [opened(false)]);

        // Into a session, running or expired: not now, and not later in this run.
        let expired = format!("e30.{}.sig", URL_SAFE_NO_PAD.encode("{\"exp\":5}"));
        for token in [live_token(), expired] {
            let mut s = State::new();
            let r = Restored {
                session: Some((session.clone(), token)),
                now: NOW,
                ..restored(false, tour_seen)
            };
            let fx = apply(&mut s, Intent::Restore(r));
            assert_eq!((s.tour, s.share_asked), (None, false));
            assert!(!fx.contains(&AppEffect::ShowTourWindow));
            assert_eq!(s.share_to_save(), Share::Unasked);
        }
    }
}

#[test]
fn switching_off_forgets() {
    let mut s = started(Share::Yes);
    assert_eq!(
        apply(&mut s, Intent::SetShare(false)),
        [AppEffect::ForgetInstall, AppEffect::SavePrefs]
    );
    assert_eq!(events(&mut s, a_whole_talk()), []);
}

#[test]
fn the_install_id_stays_out_of_debug() {
    let mut s = started(Share::Yes);
    assert_eq!(s.install_id(), Some(INSTALL));
    let intent = Intent::InstallId(Some(INSTALL.into()));
    let restored = saved(Share::Yes);
    let shown = format!("{s:?} {intent:?} {restored:?}");
    assert!(!shown.contains(INSTALL), "{shown}");
    apply(&mut s, intent);
    assert_eq!(s.install_id(), Some(INSTALL));
}

/// Every variant of an enum without data. A new one does not compile until it is listed.
macro_rules! every {
    ($t:ident: $($v:ident),+) => {{
        let _ = |x: $t| match x { $($t::$v => ()),+ };
        [$($t::$v),+]
    }};
}

/// Every event with every value the app can send. The matches are there to fail when a kind is added: list it below then.
fn every_event() -> Vec<AppEvent> {
    let _ = |e: AppEvent| match e {
        AppEvent::AppOpened { .. }
        | AppEvent::TourDone { .. }
        | AppEvent::OverlayChecked { .. }
        | AppEvent::SettingChanged(
            Setting::Layout(_)
            | Setting::Glow(_)
            | Setting::Density(_)
            | Setting::Celebrate(_)
            | Setting::Pinned(_)
            | Setting::Display(DisplayChange::Changed),
        )
        | AppEvent::InviteUsed { .. }
        | AppEvent::RecapCopied {}
        | AppEvent::Failed(
            Failure::Create { .. }
            | Failure::Stream
            | Failure::End { .. }
            | Failure::UpdateCheck
            | Failure::UpdateDownload
            | Failure::UpdateRestart,
        )
        | AppEvent::UpdateAnswered { .. }
        | AppEvent::LinkOpened { .. } => (),
    };
    let mut all = vec![AppEvent::AppOpened {
        first_run: true,
        displays: 2,
    }];
    for left in every!(TourLeft: Finished, Skipped) {
        // The guide is never left on the question.
        let pages = every!(Page: Welcome, What, How, Where, Support, Question);
        all.extend(
            pages
                .into_iter()
                .filter(|page| *page != Page::Question)
                .map(|page| AppEvent::TourDone { left, page }),
        );
    }
    all.extend(every!(Capability: Supported, Unsupported, Failed).map(|c| {
        AppEvent::OverlayChecked {
            click_through: c,
            on_top: c,
            placement: c,
        }
    }));
    let layouts = every!(Layout: BottomRight, BottomLeft, FullWidth, AllSides);
    all.extend(layouts.map(|l| AppEvent::SettingChanged(Setting::Layout(l))));
    let steps = every!(Density: Calm, Lively, Full);
    all.extend(steps.map(|d| AppEvent::SettingChanged(Setting::Density(d))));
    all.extend(
        [
            Setting::Glow(false),
            Setting::Celebrate(false),
            Setting::Pinned(false),
            Setting::Display(DisplayChange::Changed),
        ]
        .map(AppEvent::SettingChanged),
    );
    all.extend(
        every!(Invite: Code, Link, Qr, Screen, Page).map(|how| AppEvent::InviteUsed { how }),
    );
    all.push(AppEvent::RecapCopied {});
    all.extend(
        [
            Failure::Create { status: Some(429) },
            Failure::Create { status: None },
            Failure::End { status: Some(500) },
            Failure::End { status: None },
            Failure::Stream,
            Failure::UpdateCheck,
            Failure::UpdateDownload,
            Failure::UpdateRestart,
        ]
        .map(AppEvent::Failed),
    );
    all.extend(
        every!(UpdateStep: Install, Restart)
            .map(|step| AppEvent::UpdateAnswered { step, accept: true }),
    );
    let links = every!(Link: Support, Issue, Source, Licences, Site, Terms, Privacy);
    all.extend(links.map(|link| AppEvent::LinkOpened { link }));
    all
}

/// The server drops what it does not know, without a word. So the web tests send it this file, which is what the app can send:
/// a new event fails here first, and there until the server lists it.
#[test]
fn the_server_is_tested_with_every_event() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../web/test/fixtures/app-events.json"
    );
    let want = serde_json::to_value(every_event()).unwrap();
    if std::env::var_os("PLODO_WRITE_FIXTURES").is_some() {
        let text = serde_json::to_string_pretty(&want).unwrap();
        std::fs::write(path, text + "\n").unwrap();
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let have: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
    assert!(
        have == want,
        "{path} is out of date: run this test with PLODO_WRITE_FIXTURES=1, then the web tests"
    );
}

fn saved(share: Share) -> Intent {
    Intent::Restore(Restored {
        share,
        install: install_of(share),
        now: NOW,
        ..restored(false, true)
    })
}

/// Before the restore the saved answer is not known, so none is taken: the saved one stands.
#[test]
fn an_answer_before_the_restore_is_not_taken() {
    for share in [Share::No, Share::Yes] {
        for on in [false, true] {
            let mut s = State::new();
            assert_eq!(apply(&mut s, Intent::SetShare(on)), []);
            assert_eq!(s.share, Share::Unasked);
            let fx = apply(&mut s, saved(share));
            assert_eq!(s.share, share, "saved {share:?}, pressed {on}");
            assert!(!fx.contains(&AppEffect::SavePrefs));
        }
    }
}

#[test]
fn the_guide_before_the_restore_does_not_ask_and_saves_nothing() {
    for leave in [Intent::SkipTour, Intent::EndTour] {
        let mut s = State::new();
        for i in [Intent::ShowTour, leave] {
            assert_eq!(apply(&mut s, i), []);
        }
        assert_eq!((s.tour, s.share_asked), (None, false));
        assert_eq!(apply(&mut s, Intent::AnswerShare(true)), []);
        assert_eq!(s.share, Share::Unasked);
    }
}

#[test]
fn a_restore_during_the_guide_leaves_it_working() {
    for share in [Share::Unasked, Share::No, Share::Yes] {
        let mut s = State::new();
        apply(&mut s, Intent::ShowTour);
        apply(&mut s, Intent::TourNext);
        apply(&mut s, saved(share));
        assert_eq!(s.tour_page(), Some(Page::What), "{share:?}: still there");
        apply(&mut s, Intent::SkipTour);
        assert_eq!(s.asking(), share == Share::Unasked);
        assert_eq!(s.tour.is_none(), share != Share::Unasked);
    }
}

#[test]
fn a_guide_left_before_the_restore_is_told_only_after_a_saved_yes() {
    let done = AppEvent::TourDone {
        left: TourLeft::Skipped,
        page: Page::Welcome,
    };
    for (share, want) in [(Share::No, vec![]), (Share::Yes, vec![done])] {
        let mut s = State::new();
        assert_eq!(events(&mut s, [Intent::ShowTour, Intent::SkipTour]), []);
        assert_eq!(events(&mut s, [saved(share)]), want);
        // And only then: nothing is left over for a later change of mind.
        apply(&mut s, Intent::SetShare(false));
        assert_eq!(events(&mut s, [Intent::SetShare(true)]), []);
    }
}

#[test]
fn a_session_made_before_the_restore_is_not_covered_by_the_question() {
    let mut creating = State::new();
    choose(&mut creating, 0, 0);
    apply(&mut creating, Intent::Start);
    for mut s in [creating, running()] {
        let fx = apply(&mut s, saved(Share::Unasked));
        assert_eq!((s.tour, s.share_asked), (None, false));
        assert!(!fx.contains(&AppEffect::ShowTourWindow));
    }
}

#[test]
fn unreadable_settings_are_not_asked_about() {
    let mut s = State::new();
    let r = Restored {
        unreadable: true,
        ..restored(false, false)
    };
    assert!(!apply(&mut s, Intent::Restore(r)).contains(&AppEffect::SavePrefs));
    assert_eq!((s.tour, s.share_asked), (None, false));
}

#[test]
fn the_install_id_is_kept_only_with_a_yes() {
    let give = || Intent::InstallId(Some(INSTALL.into()));
    for share in [Share::Unasked, Share::No] {
        let mut s = started(share);
        assert_eq!(apply(&mut s, give()), []);
        assert_eq!(s.install_id(), None, "{share:?}");
        assert_eq!(apply(&mut s, Intent::CopyInstallId), []);
    }
    let mut s = started(Share::No);
    apply(&mut s, Intent::SetShare(true));
    assert_eq!(s.install_id(), None, "the app layer makes it");
    apply(&mut s, give());
    assert_eq!(s.install_id(), Some(INSTALL));
    // Copying it tells nobody: only the clipboard gets it.
    assert_eq!(
        apply(&mut s, Intent::CopyInstallId),
        [AppEffect::CopyText(INSTALL.into())]
    );
    assert_eq!(s.copied().map(|c| c.0), Some(Copied::InstallId));
    apply(&mut s, Intent::SetShare(false));
    assert_eq!(s.install_id(), None);
    apply(&mut s, Intent::SetShare(true));
    assert_eq!(s.install_id(), None, "a new yes needs a new one");
}

#[test]
fn only_a_yes_to_the_question_is_thanked() {
    let asked = || {
        let mut s = new_installation();
        apply(&mut s, Intent::SkipTour);
        assert!(s.asking());
        s
    };
    let mut s = asked();
    apply(&mut s, Intent::AnswerShare(true));
    assert_eq!(s.copied().map(|c| c.0), Some(Copied::Thanks));
    apply(&mut s, Intent::CopyExpired);
    // A second press while the question leaves is no answer, so no thanks either.
    apply(&mut s, Intent::AnswerShare(true));
    assert_eq!(s.copied(), None);
    for no in [Intent::AnswerShare(false), Intent::EndTour] {
        let mut s = asked();
        apply(&mut s, no);
        assert_eq!((s.share, s.copied()), (Share::No, None));
    }
    let mut s = started(Share::No);
    apply(&mut s, Intent::SetShare(true));
    assert_eq!((s.share, s.copied()), (Share::Yes, None), "the switch");
}

/// A crash, or a hand edit, can part the answer from its ID. Whatever is in doubt is a no, and is put right on disk.
#[test]
fn an_answer_and_an_id_that_do_not_match_are_a_no() {
    for (share, install, after) in [
        (Share::Yes, None, Share::No),
        (Share::No, Some(INSTALL), Share::No),
        (Share::Unasked, Some(INSTALL), Share::Unasked),
    ] {
        for unreadable in [false, true] {
            let mut s = State::new();
            let r = Restored {
                share,
                install: install.map(SavedInstallId::from),
                unreadable,
                tour_seen: true,
                ..restored(false, true)
            };
            let fx = apply(&mut s, Intent::Restore(r));
            assert_eq!((s.share, s.install_id()), (after, None));
            assert_eq!(
                fx.contains(&AppEffect::SavePrefs),
                !unreadable,
                "{share:?}, unreadable {unreadable}"
            );
            apply(&mut s, Intent::DisplaysChanged(two_displays()));
            assert_eq!(events(&mut s, [Intent::Clock { now: NOW + DAY }]), []);
        }
    }
}

fn failed_stream() -> AppEvent {
    AppEvent::Failed(Failure::Stream)
}

/// A session of someone who shares, its stream not open yet.
fn sharing_session() -> State {
    let mut s = started(Share::Yes);
    choose(&mut s, 0, 0);
    assert_eq!(events(&mut s, [Intent::Start, create_ok()]), []);
    s
}

#[test]
fn a_stream_that_never_opens_fails_once() {
    let mut s = sharing_session();
    assert_eq!(events(&mut s, [stream_ended()]), [failed_stream()]);
    for _ in 0..5 {
        let retry = [Intent::Session(Event::RetryTimerFired), stream_ended()];
        assert_eq!(events(&mut s, retry), []);
    }
    // The next session counts for itself.
    let next = [
        Intent::EndSession { now: NOW },
        Intent::ChooseEmoji { slot: 0, id: id(0) },
        Intent::Start,
        create_ok(),
        stream_ended(),
    ];
    assert_eq!(events(&mut s, next), [failed_stream()]);
}

#[test]
fn an_offline_stream_fails_once() {
    let mut s = sharing_session();
    for _ in 0..2 {
        assert_eq!(
            events(&mut s, [Intent::Session(Event::StreamOpened)]),
            [],
            "open"
        );
        assert_eq!(events(&mut s, [stream_ended()]), [failed_stream()]);
        let refused = Event::StreamRefused {
            now: NOW,
            jitter: 0.5,
        };
        let retries = [
            Intent::Session(Event::RetryTimerFired),
            stream_ended(),
            Intent::Reconnect,
            Intent::Session(refused),
        ];
        assert_eq!(events(&mut s, retries), []);
    }
}

#[test]
fn an_outage_from_before_the_yes_is_not_told() {
    let mut s = sharing_session();
    apply(&mut s, Intent::SetShare(false));
    apply(&mut s, stream_ended());
    apply(&mut s, Intent::SetShare(true));
    assert_eq!(events(&mut s, [stream_ended()]), []);
}

// One test per row of the catalogue, as it is sent.

#[test]
fn event_app_opened() {
    let mut s = new_installation();
    apply(&mut s, Intent::EndTour);
    let told = events(&mut s, [Intent::SetShare(true)]);
    assert_eq!(
        wire(&told[..1]),
        serde_json::json!([{"name": "app_opened", "props": {"first_run": true, "displays": 2}}])
    );
}

#[test]
fn event_tour_done() {
    let pages = ["welcome", "what", "how", "where", "support"];
    for (i, page) in pages.into_iter().enumerate() {
        for (leave, how) in [
            (Intent::SkipTour, "skipped"),
            (Intent::EndTour, "skipped"),
            (Intent::TourNext, "finished"),
        ] {
            if how == "finished" && i + 1 < pages.len() {
                continue;
            }
            let mut s = started(Share::Yes);
            apply(&mut s, Intent::ShowTour);
            for _ in 0..i {
                assert_eq!(events(&mut s, [Intent::TourNext]), []);
            }
            assert_eq!(
                wire(&events(&mut s, [leave])),
                serde_json::json!([{"name": "tour_done", "props": {"left": how, "page": page}}])
            );
        }
    }
}

#[test]
fn event_overlay_checked() {
    let report = OverlayReport {
        click_through: Capability::Supported,
        always_on_top: Capability::Unsupported,
        placement: Capability::Failed,
    };
    let told = events(&mut started(Share::Yes), [Intent::OverlayReported(report)]);
    assert_eq!(
        wire(&told),
        serde_json::json!([{"name": "overlay_checked", "props": {
            "click_through": "supported", "on_top": "unsupported", "placement": "failed"
        }}])
    );
}

#[test]
fn event_setting_changed() {
    let mut s = started(Share::Yes);
    let other = two_displays()[1].key();
    let cases = [
        (
            Intent::SetLayout(Layout::BottomLeft),
            "layout",
            serde_json::json!("bottom-left"),
        ),
        (
            Intent::SetLayout(Layout::FullWidth),
            "layout",
            serde_json::json!("full-width"),
        ),
        (
            Intent::SetLayout(Layout::AllSides),
            "layout",
            serde_json::json!("all-sides"),
        ),
        (
            Intent::SetLayout(Layout::BottomRight),
            "layout",
            serde_json::json!("bottom-right"),
        ),
        (Intent::SetGlow(false), "glow", serde_json::json!(false)),
        (
            Intent::SetDensity(crate::throttle::Density::Calm),
            "density",
            serde_json::json!("calm"),
        ),
        (
            Intent::SetCelebrate(false),
            "celebrate",
            serde_json::json!(false),
        ),
        (Intent::SetPinned(true), "pinned", serde_json::json!(true)),
        (
            Intent::ChooseDisplay(other),
            "display",
            serde_json::json!("changed"),
        ),
    ];
    for (intent, name, value) in cases {
        assert_eq!(
            wire(&events(&mut s, [intent.clone()])),
            serde_json::json!([{"name": "setting_changed", "props": {"name": name, "value": value}}])
        );
        assert_eq!(events(&mut s, [intent]), [], "{name}: not changed");
    }
}

/// Putting the code on screen is an invitation; taking it away is not.
#[test]
fn only_showing_the_code_on_screen_is_counted() {
    let mut s = sharing_session();
    assert_eq!(events(&mut s, [Intent::ToggleJoinWindow]).len(), 1);
    assert!(events(&mut s, [Intent::ToggleJoinWindow]).is_empty());
    assert!(events(&mut s, [Intent::ToggleJoinWindow]).len() == 1);
    assert!(events(&mut s, [Intent::JoinWindowClosed]).is_empty());
}

#[test]
fn event_invite_used() {
    let mut s = sharing_session();
    for (intent, how) in [(Intent::CopySessionId, "code"), (Intent::CopyJoinQr, "qr")] {
        assert_eq!(
            wire(&events(&mut s, [intent])),
            serde_json::json!([{"name": "invite_used", "props": {"how": how}}])
        );
    }
}

#[test]
fn event_recap_copied() {
    let mut s = sharing_session();
    let copied = Intent::Copied(Copied::RecapPicture);
    let end = [
        Intent::Session(Event::Vote { emoji: id(0) }),
        Intent::EndSession { now: NOW },
    ];
    assert_eq!(events(&mut s, end), []);
    assert_eq!(
        events(&mut s, [Intent::CopyRecapPicture]),
        [],
        "not yet on the clipboard"
    );
    assert_eq!(
        wire(&events(&mut s, [copied])),
        serde_json::json!([{"name": "recap_copied", "props": {}}])
    );
}

#[test]
fn event_failed() {
    let failed = |props: serde_json::Value| serde_json::json!([{"name": "failed", "props": props}]);
    for (status, props) in [
        (
            Some(429),
            serde_json::json!({"what": "create", "status": 429}),
        ),
        (None, serde_json::json!({"what": "create"})),
    ] {
        let mut s = started(Share::Yes);
        let event = || {
            Intent::Session(Event::CreateFailed {
                title: Some("Text of the server".into()),
                status,
            })
        };
        assert_eq!(events(&mut s, [event()]), [], "nothing was being created");
        choose(&mut s, 0, 0);
        assert_eq!(
            wire(&events(&mut s, [Intent::Start, event()])),
            failed(props)
        );
    }
    let mut s = sharing_session();
    let end = |status| {
        [
            Intent::EndSession { now: NOW },
            Intent::Session(Event::EndFailed { status }),
        ]
    };
    assert_eq!(
        wire(&events(&mut s, end(Some(500)))),
        failed(serde_json::json!({"what": "end", "status": 500}))
    );
    assert_eq!(
        wire(&events(&mut s, end(None))),
        failed(serde_json::json!({"what": "end"}))
    );
    assert!(s.session().is_none(), "over, whatever became of the DELETE");
    // The server has forgotten the session: it is over, which is what was asked for.
    assert_eq!(events(&mut s, end(Some(404))), []);
    assert!(s.session().is_none());
    for (outcome, what) in [
        (UpdateOutcome::CheckFailed, "update_check"),
        (UpdateOutcome::DownloadFailed, "update_download"),
        (UpdateOutcome::RestartFailed, "update_restart"),
    ] {
        assert_eq!(
            wire(&events(&mut s, [Intent::UpdateOutcome(outcome)])),
            failed(serde_json::json!({"what": what}))
        );
    }
}

#[test]
fn event_update_answered() {
    let mut s = started(Share::Yes);
    for (step, name) in [
        (UpdateStep::Install, "install"),
        (UpdateStep::Restart, "restart"),
    ] {
        for accept in [true, false] {
            let outcome = UpdateOutcome::Answered { step, accept };
            assert_eq!(
                wire(&events(&mut s, [Intent::UpdateOutcome(outcome)])),
                serde_json::json!([{"name": "update_answered", "props": {"step": name, "accept": accept}}])
            );
        }
    }
}

#[test]
fn event_link_opened() {
    for (link, name) in [
        (Link::Support, "support"),
        (Link::Issue, "issue"),
        (Link::Source, "source"),
        (Link::Licences, "licences"),
        (Link::Site, "site"),
        (Link::Terms, "terms"),
        (Link::Privacy, "privacy"),
    ] {
        let open = AppEffect::OpenUrl(link.url().into());
        let fx = apply(&mut started(Share::No), Intent::OpenLink(link));
        assert_eq!(
            fx.as_slice(),
            std::slice::from_ref(&open),
            "opened without a yes, and that is all"
        );
        let fx = apply(&mut started(Share::Yes), Intent::OpenLink(link));
        assert_eq!(fx[0], open);
        assert_eq!(
            wire(&telemetry_in(fx)),
            serde_json::json!([{"name": "link_opened", "props": {"link": name}}])
        );
    }
}

#[test]
fn a_lost_connection_is_an_alert_until_it_is_back_or_put_away() {
    let mut s = State::new();
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 0,
            id: crate::emoji::PALETTE[0].id.to_string(),
        },
    );
    apply(&mut s, Intent::Start);
    let ok = Event::CreateOk {
        session_id: "ABC-DEF".into(),
        token: "t".into(),
    };
    apply(&mut s, Intent::Session(ok));
    apply(&mut s, Intent::Session(Event::StreamOpened));
    let lost = Intent::Session(Event::StreamEnded { jitter: 0.5 });
    let mut t = 0.0;
    let mut wait = |s: &mut State, seconds: f64| {
        let end = t + seconds;
        while t < end {
            t += 0.5;
            apply(s, Intent::Sample { t });
        }
    };
    // Back within a few seconds: nothing is said at all.
    apply(&mut s, lost.clone());
    wait(&mut s, 3.0);
    assert_eq!(s.alert(), None);
    assert!(!s.machine.votes_may_be_missing(), "nothing was lost");
    apply(&mut s, Intent::Session(Event::StreamOpened));
    apply(&mut s, Intent::Session(Event::StreamProved));
    assert_eq!((s.alert(), s.copied()), (None, None));

    apply(&mut s, lost.clone());
    wait(&mut s, 11.0);
    assert_eq!(s.alert(), Some("Connection lost"));
    assert!(
        s.machine.votes_may_be_missing(),
        "away past what the server holds"
    );
    apply(&mut s, Intent::DismissNotice);
    assert_eq!(s.alert(), None);
    apply(&mut s, Intent::Session(Event::StreamOpened));
    assert_eq!(s.copied().map(|c| c.0), Some(Copied::ConnectedAgain));
    apply(&mut s, Intent::CopyExpired);
    // Opened and dropped at once: the same outage, so neither the alert that was put away nor the news again.
    apply(&mut s, lost.clone());
    wait(&mut s, 11.0);
    apply(&mut s, Intent::Session(Event::StreamOpened));
    assert_eq!((s.alert(), s.copied()), (None, None));
    apply(&mut s, Intent::Session(Event::StreamProved));
    apply(&mut s, lost);
    wait(&mut s, 11.0);
    assert_eq!(s.alert(), Some("Connection lost"), "the next loss");
    apply(&mut s, Intent::Session(Event::StreamOpened));
    assert_eq!(s.alert(), None);
}

#[test]
fn a_first_stream_and_a_start_that_are_slow_are_said_so() {
    let mut s = State::new();
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 0,
            id: crate::emoji::PALETTE[0].id.to_string(),
        },
    );
    apply(&mut s, Intent::Start);
    let mut t = 0.0;
    let mut wait = |s: &mut State, seconds: f64| {
        let end = t + seconds;
        while t < end {
            t += 0.5;
            apply(s, Intent::Sample { t });
        }
    };
    wait(&mut s, 7.0);
    assert_eq!(s.copied(), None);
    wait(&mut s, 3.0);
    assert_eq!(s.copied(), Some((Copied::SlowStart, 1)));
    let mut answered = s.clone();
    let failed = Event::CreateFailed {
        title: None,
        status: Some(503),
    };
    apply(&mut answered, Intent::Session(failed));
    assert_eq!(answered.copied(), None, "the wait is over");
    wait(&mut s, 30.0);
    assert_eq!(s.copied().map(|c| c.1), Some(1), "once");
    let ok = Event::CreateOk {
        session_id: "ABC-DEF".into(),
        token: "t".into(),
    };
    apply(&mut s, Intent::Session(ok));
    wait(&mut s, 7.0);
    assert_eq!(s.alert(), None);
    wait(&mut s, 3.0);
    assert_eq!(s.alert(), Some(strings::NOT_CONNECTED_YET));
    apply(&mut s, Intent::CopyExpired);
    apply(&mut s, Intent::Session(Event::StreamOpened));
    assert_eq!((s.alert(), s.copied()), (None, None));
}

#[test]
fn a_saved_session_that_cannot_be_resumed_is_said_so() {
    let mut s = State::new();
    let lost = Restored {
        session_lost: Some(crate::persist::Lost::Gone),
        new_installation: false,
        ..Restored::default()
    };
    apply(&mut s, Intent::Restore(lost));
    assert_eq!(s.alert(), Some(strings::NOT_RESUMED));
}

#[test]
fn a_sleep_does_not_count_towards_the_alert() {
    let mut s = State::new();
    apply(
        &mut s,
        Intent::ChooseEmoji {
            slot: 0,
            id: crate::emoji::PALETTE[0].id.to_string(),
        },
    );
    apply(&mut s, Intent::Start);
    let ok = Event::CreateOk {
        session_id: "ABC-DEF".into(),
        token: "t".into(),
    };
    for e in [ok, Event::StreamOpened, Event::StreamEnded { jitter: 0.5 }] {
        apply(&mut s, Intent::Session(e));
    }
    apply(&mut s, Intent::Sample { t: 1.0 });
    apply(&mut s, Intent::Sample { t: 3600.0 });
    assert_eq!(s.alert(), None);
}

#[test]
fn a_failed_overlay_is_tried_again_and_an_unsupported_one_is_not() {
    use super::overlay::{Capability, OverlayReport};
    let shows = |fx: &[AppEffect]| fx.contains(&AppEffect::Overlay(OverlayCmd::Show));
    for (cap, again) in [(Capability::Failed, true), (Capability::Unsupported, false)] {
        let mut s = State::new();
        let report = OverlayReport {
            placement: cap,
            ..OverlayReport::ALL_SUPPORTED
        };
        apply(&mut s, Intent::OverlayReported(report));
        apply(&mut s, Intent::SetCelebrate(false));
        assert_eq!(
            shows(&apply(&mut s, Intent::SetCelebrate(true))),
            again,
            "{cap:?}"
        );
        apply(
            &mut s,
            Intent::ChooseEmoji {
                slot: 0,
                id: crate::emoji::PALETTE[0].id.to_string(),
            },
        );
        apply(&mut s, Intent::Start);
        let ok = Event::CreateOk {
            session_id: "ABC-DEF".into(),
            token: "t".into(),
        };
        assert_eq!(shows(&apply(&mut s, Intent::Session(ok))), again, "{cap:?}");
        // It worked this time: nothing more to try.
        apply(
            &mut s,
            Intent::OverlayReported(OverlayReport::ALL_SUPPORTED),
        );
        assert_eq!(s.overlay_status, OverlayStatus::Ok);
    }
}

#[test]
fn the_number_of_reactions_is_kept_and_handed_to_the_overlay() {
    use crate::throttle::Density;
    let mut s = State::default();
    assert_eq!(s.density, Density::Full);
    assert_eq!(
        apply(&mut s, Intent::SetDensity(Density::Calm)),
        vec![
            AppEffect::Overlay(OverlayCmd::Density(Density::Calm)),
            AppEffect::SavePrefs
        ]
    );
    assert_eq!(apply(&mut s, Intent::SetDensity(Density::Calm)), vec![]);
    let mut again = State::default();
    apply(
        &mut again,
        Intent::Restore(Restored {
            density: Density::Lively,
            ..Restored::default()
        }),
    );
    assert_eq!(again.density, Density::Lively);
}

#[test]
fn without_a_net_thread_the_pill_is_not_green() {
    let mut s = State::new();
    apply(&mut s, Intent::Session(Event::NetUnavailable));
    assert_eq!(s.pill(), Pill::Offline);
}

#[test]
fn the_recap_picture_is_asked_of_the_app_only_when_there_is_a_recap() {
    let mut s = State::new();
    assert!(apply(&mut s, Intent::CopyRecapPicture).is_empty());
    s.recap = Some(Recap::default());
    assert_eq!(
        apply(&mut s, Intent::CopyRecapPicture),
        vec![AppEffect::CopyRecapPicture]
    );
    assert_eq!(s.copied(), None, "said only once it is on the clipboard");
}

#[test]
fn the_join_window_is_shown_and_hidden_during_a_session_only() {
    let mut idle = State::new();
    assert!(apply(&mut idle, Intent::ToggleJoinWindow).is_empty());
    assert!(!idle.join_window);

    let mut s = running();
    assert_eq!(
        apply(&mut s, Intent::ToggleJoinWindow),
        [AppEffect::ShowJoinWindow(true)]
    );
    assert_eq!(
        apply(&mut s, Intent::ToggleJoinWindow),
        [AppEffect::ShowJoinWindow(false)]
    );
    apply(&mut s, Intent::ToggleJoinWindow);
    assert!(apply(&mut s, Intent::JoinWindowClosed).is_empty());
    assert!(!s.join_window, "its own close button");
}

#[test]
fn the_join_window_closes_when_the_session_ends() {
    let mut s = running();
    apply(&mut s, Intent::ToggleJoinWindow);
    let fx = apply(&mut s, Intent::EndSession { now: NOW });
    assert!(s.session().is_none(), "ended at once");
    assert!(fx.contains(&AppEffect::ShowJoinWindow(false)));
    assert!(!s.join_window);
}
