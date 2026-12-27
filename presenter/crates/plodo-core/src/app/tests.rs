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
    let fx = apply(&mut s, Intent::EndSession { now: NOW });
    assert_eq!(fx, vec![AppEffect::Net(NetCmd::EndSession)]);
    assert_eq!(s.route, Route::Session);
    let fx = apply(&mut s, Intent::Session(Event::EndOk));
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
    // overlay unavailable: celebrate on gives no Show, off still hides
    apply(
        &mut s,
        Intent::OverlayReported(OverlayReport {
            placement: Capability::Failed,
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
fn app_copy_and_open_url() {
    let mut s = State::new();
    assert!(apply(&mut s, Intent::CopySessionId).is_empty());
    assert!(apply(&mut s, Intent::OpenJoinPage).is_empty());
    assert!(apply(&mut s, Intent::CopyJoinQr).is_empty());
    let mut s = running();
    assert_eq!(
        apply(&mut s, Intent::CopySessionId),
        vec![AppEffect::CopyText("ZIT-JH7".into())]
    );
    assert_eq!(
        apply(&mut s, Intent::CopyJoinQr),
        vec![AppEffect::CopyJoinQr(
            "https://www.plodo.io/#/start/ZIT-JH7".into()
        )]
    );
    assert_eq!(
        apply(&mut s, Intent::OpenJoinPage),
        vec![AppEffect::OpenUrl(
            "https://www.plodo.io/#/start/ZIT-JH7".into()
        )]
    );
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: true,
            layout: Layout::default(),
            glow: true,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::BottomLeft,
            glow: true,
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
        Intent::OpenJoinPage,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: true,
            layout: Layout::default(),
            glow: true,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            pinned: false,
            celebrate: false,
            layout: Layout::default(),
            glow: true,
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
        Event::EndOk,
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
            tour_seen: true,
            new_installation: false,
            talk: None,
            celebrate: false,
            pinned: true,
            layout: Layout::default(),
            glow: true,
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
    apply(&mut s, Intent::Session(Event::EndOk));
    let recap = s.recap.clone().expect("a recap");
    assert_eq!(recap.options[0].1, 3);
    assert_eq!(
        recap.timeline.moment(Some(0)).map(|m| (m.at, m.count)),
        Some((70, 3))
    );
    let fx = apply(&mut s, Intent::CopyRecap);
    let [AppEffect::CopyText(text)] = &fx[..] else {
        panic!("{fx:?}")
    };
    assert!(text.starts_with("plodo: 3 reactions in 1:15\n"), "{text}");
    assert!(text.contains("biggest burst 3 at 1:10"), "{text}");
    apply(&mut s, Intent::CloseRecap);
    assert!(s.recap.is_none());
}

#[test]
fn a_talk_without_reactions_leaves_no_recap() {
    let mut s = running();
    apply(&mut s, Intent::EndSession { now: NOW });
    apply(&mut s, Intent::Session(Event::EndOk));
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
                tour_seen: true,
                new_installation: false,
                celebrate: false,
                pinned: false,
                layout: Layout::default(),
                glow: true,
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
        celebrate: true,
        pinned: false,
        layout: Layout::default(),
        glow: true,
        display: None,
        session: None,
        talk: None,
        now: 0,
        t: f64::NAN,
        tour_seen,
        new_installation,
    }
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
        let fx = apply(&mut s, Intent::Restore(restored(new_installation, seen)));
        assert_eq!(s.tour, None, "{new_installation} {seen}");
        assert_eq!(s.tour_seen, seen);
        assert!(!fx.contains(&AppEffect::ShowTourWindow));
    }
}

#[test]
fn tour_has_four_pages_and_three_without_the_support_link() {
    for (support_link, count) in [(true, 4), (false, 3)] {
        let mut s = State::new();
        s.support_link = support_link;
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
            token: "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig".into(),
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
