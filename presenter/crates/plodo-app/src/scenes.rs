//! Named poses of the app state for the headless flags (`--snap --scene NAME`, `--list-scenes`).

use plodo_core::app::{
    DisplayInfo, Intent, Restored, Route, Share, State, UpdateOffer, UpdateStage, apply,
};
use plodo_core::emoji::PALETTE;
use plodo_core::layout::Layout;
use plodo_core::machine::Event;
use plodo_ui::overlay::Celebration;
use rune::Tx;

/// A host token whose `exp` is year 2100 (`{"exp":4102444800}`); the signature part is not read.
const TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig";

/// A scene: its name and the function that puts the state into the pose.
pub type Scene = (&'static str, fn(&mut State));

/// The scenes.
pub const SCENES: &[Scene] = &[
    ("setup-empty", setup_empty),
    ("setup-3", setup_3),
    ("update-ready", update_ready),
    ("session-waiting", session_waiting),
    ("session-live", session_live),
    ("session-reconnecting", session_reconnecting),
    ("session-lost", session_lost),
    ("session-not-connected", session_not_connected),
    ("start-slow", start_slow),
    ("start-offline", start_offline),
    ("start-server-trouble", start_server_trouble),
    ("start-needs-restart", start_needs_restart),
    ("start-not-resumed", start_not_resumed),
    ("recap", recap),
    ("settings", settings),
    ("overlay-burst", overlay_burst),
    ("overlay-bottom-left", overlay_burst),
    ("overlay-full-width", overlay_burst),
    ("overlay-all-sides", overlay_burst),
    ("overlay-glow", overlay_burst),
    // The store screenshots (`packaging/store-screenshots/`).
    ("settings-all-sides", settings_all_sides),
    ("overlay-store-full-width", overlay_burst),
    ("overlay-store-bottom-right", overlay_burst),
    ("overlay-store-all-sides", overlay_burst),
    ("tour-1", tour_1),
    ("tour-2", tour_2),
    ("tour-3", tour_3),
    ("tour-4", tour_4),
    ("tour-5", tour_5),
    ("question", question),
    ("question-thanks", question_thanks),
    ("session-copied", session_copied),
    ("setup-error", setup_error),
    ("settings-sharing", settings_sharing),
];

/// What `plodo --list-scenes` prints: one name per line.
#[must_use]
pub fn list() -> String {
    SCENES.iter().map(|(name, _)| format!("{name}\n")).collect()
}

/// A fresh state that keeps what the build decided (`app::new_state`): the Mac App Store build has no support link. Its
/// saved settings have been read, of someone who has seen the guide and does not share usage data.
fn reset(s: &mut State) {
    let (support_link, site) = (s.support_link, std::mem::take(&mut s.site));
    *s = State::new();
    s.support_link = support_link;
    s.site = site;
    apply(
        s,
        Intent::Restore(Restored {
            share: Share::No,
            new_installation: false,
            tour_seen: true,
            ..Restored::default()
        }),
    );
}

/// The tour on page `index`.
fn tour_at(s: &mut State, index: usize) {
    reset(s);
    apply(s, Intent::ShowTour);
    for _ in 0..index {
        apply(s, Intent::TourNext);
    }
}

fn tour_1(s: &mut State) {
    tour_at(s, 0);
}

fn tour_2(s: &mut State) {
    tour_at(s, 1);
}

fn tour_3(s: &mut State) {
    tour_at(s, 2);
}

fn tour_4(s: &mut State) {
    tour_at(s, 3);
}

fn tour_5(s: &mut State) {
    tour_at(s, 4);
}

/// "Help make plodo better?", as a new installation gets it after the guide.
fn question(s: &mut State) {
    reset(s);
    apply(s, Intent::Restore(Restored::default()));
    apply(s, Intent::RevealTour);
    apply(s, Intent::SkipTour);
}

/// The session code has just been copied.
fn session_copied(s: &mut State) {
    session_waiting(s);
    apply(s, Intent::CopySessionId);
}

/// The session could not be created.
fn setup_error(s: &mut State) {
    setup_3(s);
    apply(s, Intent::Start);
    apply(
        s,
        Intent::Session(Event::CreateFailed {
            title: None,
            status: None,
        }),
    );
}

/// Right after a yes to the question.
fn question_thanks(s: &mut State) {
    question(s);
    apply(s, Intent::AnswerShare(true));
}

/// The settings of someone who shares usage data, with a made-up ID.
fn settings_sharing(s: &mut State) {
    reset(s);
    apply(s, Intent::SetShare(true));
    let id = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";
    apply(s, Intent::InstallId(Some(id.into())));
    apply(s, Intent::GoTab(Route::Settings));
}

fn setup_empty(s: &mut State) {
    reset(s);
}

/// Puts the palette entries `indices` into slots 0, 1, 2 in this order.
fn choose(s: &mut State, indices: &[usize]) {
    for (slot, &i) in indices.iter().enumerate() {
        if let Some(e) = PALETTE.get(i) {
            apply(
                s,
                Intent::ChooseEmoji {
                    slot,
                    id: e.id.to_string(),
                },
            );
        }
    }
}

/// Love, funny and applause.
const SHOT_EMOJI: [usize; 3] = [1, 4, 2];

fn setup_3(s: &mut State) {
    reset(s);
    choose(s, &SHOT_EMOJI);
}

/// The start screen with a newer version waiting.
fn update_ready(s: &mut State) {
    setup_3(s);
    apply(
        s,
        Intent::UpdateOffered(Some(UpdateOffer {
            version: "2.1.0".into(),
            stage: UpdateStage::Ready,
        })),
    );
}

/// Reactions of each option in every half minute of a talk of a little over nine minutes.
const TALK: [[u8; 19]; 3] = [
    [0, 1, 2, 1, 0, 0, 3, 4, 2, 1, 0, 2, 5, 9, 6, 2, 3, 4, 3],
    [0, 0, 0, 1, 1, 0, 0, 0, 2, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0],
    [1, 2, 0, 0, 1, 2, 1, 0, 0, 3, 4, 2, 1, 2, 1, 0, 2, 3, 2],
];

fn session_waiting(s: &mut State) {
    reset(s);
    choose(s, &SHOT_EMOJI);
    apply(s, Intent::Start);
    apply(
        s,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        }),
    );
    apply(s, Intent::Session(Event::StreamOpened));
    one_display(s);
}

fn one_display(s: &mut State) {
    apply(
        s,
        Intent::DisplaysChanged(vec![DisplayInfo {
            name: "Primary".into(),
            title: None,
            position: (0, 0),
            size: (2560, 1440),
            scale: 1.0,
            primary: true,
        }]),
    );
}

fn session_live(s: &mut State) {
    session_waiting(s);
    apply(s, Intent::SetCelebrate(true));
    // Fixed votes at fixed times: the model is fed what the net thread and the sample tick would.
    for half_second in 0..TALK[0].len() as u32 * 60 {
        apply(
            s,
            Intent::Sample {
                t: f64::from(half_second) / 2.0,
            },
        );
        let (half_minute, within) = (half_second / 60, half_second % 60);
        for (&index, counts) in SHOT_EMOJI.iter().zip(TALK.iter()) {
            let count = counts[half_minute as usize];
            // Spread over the half minute.
            for k in 0..u32::from(count) {
                if within == k * 60 / u32::from(count) {
                    apply(
                        s,
                        Intent::Session(Event::Vote {
                            emoji: PALETTE[index].id.to_string(),
                        }),
                    );
                }
            }
        }
    }
}

fn recap(s: &mut State) {
    session_live(s);
    apply(s, Intent::EndSession { now: 0 });
}

/// Sample ticks for `seconds`, from the clock's time `from`.
fn wait(s: &mut State, from: f64, seconds: u32) {
    for half_second in 0..=seconds * 2 {
        apply(
            s,
            Intent::Sample {
                t: from + f64::from(half_second) / 2.0,
            },
        );
    }
}

/// The stream has been away long enough for the alert.
fn session_lost(s: &mut State) {
    session_live(s);
    apply(s, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
    wait(s, 600.0, 12);
}

/// The same outage with the alert put away: the dot and the warning stay.
fn session_reconnecting(s: &mut State) {
    session_lost(s);
    apply(s, Intent::DismissNotice);
}

fn session_not_connected(s: &mut State) {
    reset(s);
    choose(s, &SHOT_EMOJI);
    apply(s, Intent::Start);
    apply(
        s,
        Intent::Session(Event::CreateOk {
            session_id: "ZIT-JH7".into(),
            token: TOKEN.into(),
        }),
    );
    one_display(s);
    wait(s, 1.0, 9);
}

fn start_slow(s: &mut State) {
    setup_3(s);
    apply(s, Intent::Start);
    wait(s, 1.0, 9);
}

fn start_failed(s: &mut State, event: Event) {
    setup_3(s);
    apply(s, Intent::Start);
    apply(s, Intent::Session(event));
}

fn start_offline(s: &mut State) {
    let title = Some("unused".into());
    start_failed(
        s,
        Event::CreateFailed {
            title,
            status: None,
        },
    );
}

fn start_server_trouble(s: &mut State) {
    start_failed(
        s,
        Event::CreateFailed {
            title: None,
            status: Some(503),
        },
    );
}

fn start_needs_restart(s: &mut State) {
    start_failed(s, Event::NetUnavailable);
}

fn start_not_resumed(s: &mut State) {
    reset(s);
    apply(s, Intent::Session(Event::ResumeFailed { gone: true }));
}

fn settings(s: &mut State) {
    reset(s);
    apply(s, Intent::GoTab(Route::Settings));
}

/// The settings during a talk: reactions can only fly while a session runs.
fn settings_all_sides(s: &mut State) {
    session_live(s);
    apply(s, Intent::GoTab(Route::Settings));
    apply(s, Intent::SetLayout(Layout::AllSides));
    apply(s, Intent::SetGlow(true));
}

/// The main window of `overlay-burst`: the live session with the celebration switched on (what
/// the main window shows while the overlay plays).
fn overlay_burst(s: &mut State) {
    session_live(s);
}

/// Emoji of the burst, in spawn order: the three of the session, then the rest of the palette.
const BURST: [usize; 8] = [1, 4, 2, 0, 3, 5, 6, 7];

/// A named pose of the overlay: it changes the overlay state at clock 0.
pub type OverlayScene = (&'static str, fn(&mut Celebration));

/// The overlay window's own `overlay-burst`: a handful of emoji spawned at clock 0 on the seed
/// the overlay was made with, so `--at 1.0` shows them in flight.
pub const OVERLAY_SCENES: &[OverlayScene] = &[
    ("overlay-burst", burst),
    ("overlay-bottom-left", |c| {
        look(c, Layout::BottomLeft, false)
    }),
    ("overlay-full-width", |c| look(c, Layout::FullWidth, true)),
    ("overlay-all-sides", |c| look(c, Layout::AllSides, true)),
    ("overlay-glow", |c| look(c, Layout::BottomRight, true)),
    ("overlay-store-full-width", |c| {
        stream(c, Layout::FullWidth, SMALL_SCREEN, &SHOT_EMOJI, 26)
    }),
    // Love and applause only: the live window beside it has no laughs in its last minute.
    ("overlay-store-bottom-right", |c| {
        stream(c, Layout::BottomRight, DESKTOP, &[1, 2], 7)
    }),
    ("overlay-store-all-sides", |c| {
        stream(c, Layout::AllSides, DESKTOP, &SHOT_EMOJI, 24)
    }),
];

/// Surfaces of the store screenshots' overlays, in points (16:9). The desktop is the size the app window beside it is drawn
/// for; the small screen has no window on it and shows the emoji larger.
const SMALL_SCREEN: (f32, f32) = (896.0, 504.0);
const DESKTOP: (f32, f32) = (1344.0, 756.0);

/// `count` reactions of the palette entries `emoji` that came in one after another over a couple of seconds, with the glow.
fn stream(c: &mut Celebration, layout: Layout, size: (f32, f32), emoji: &[usize], count: usize) {
    c.pose_glows();
    c.set_look(layout, true);
    c.set_size(size);
    let mut tx = Tx::default();
    for i in 0..count {
        // Five is coprime with the counts used: the ages are spread out and not in spawn order, and the emoji take turns
        // from the youngest to the oldest.
        let rank = (i * 5) % count;
        let Some(e) = emoji.get(rank % emoji.len()).and_then(|&n| PALETTE.get(n)) else {
            continue;
        };
        c.spawn(e.id, &mut tx);
        c.backdate_last(rank as f64 / count as f64 * 1.8);
    }
}

/// The burst in `layout`, with or without the edge glow.
fn look(c: &mut Celebration, layout: Layout, glow: bool) {
    c.set_look(layout, glow);
    burst(c);
}

fn burst(c: &mut Celebration) {
    // The headless overlay surface is the size the scenes are rendered at (`ci/render-scenes.sh`), not the live default.
    c.set_size((960.0, 540.0));
    c.pose_glows();
    let mut tx = Tx::default();
    for &i in &BURST {
        c.spawn(PALETTE[i].id, &mut tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plodo_core::machine::Pill;

    fn pose(name: &str) -> State {
        let f = SCENES.iter().find(|(n, _)| *n == name).map(|(_, f)| *f);
        let mut s = State::new();
        f.expect("scene exists")(&mut s);
        s
    }

    #[test]
    fn scenes_put_the_state_into_their_pose() {
        assert_eq!(pose("setup-empty").setup.chosen_count(), 0);
        assert_eq!(pose("setup-3").setup.chosen_count(), 3);
        let live = pose("session-live");
        assert_eq!(live.route, Route::Session);
        assert_eq!(live.pill(), Pill::Connected);
        assert!(matches!(
            pose("session-reconnecting").pill(),
            Pill::Reconnecting { .. }
        ));
        assert_eq!(pose("settings").route, Route::Settings);
        assert!(pose("settings").prefs_known(), "its switches work");
        assert!(pose("settings-all-sides").prefs_known());
        assert!(pose("overlay-burst").celebrate);
        assert!(pose("question").asking());
        assert!(pose("question-thanks").copied().is_some());
        assert!(pose("session-copied").copied().is_some());
        assert!(pose("setup-error").notice().is_some());
    }

    /// The store screenshots are rendered from these scenes: what the build left out must stay out.
    #[test]
    fn scenes_keep_what_the_build_decided() {
        for (name, scene) in SCENES {
            let mut s = State::new();
            s.support_link = false;
            s.site = "https://example.test".into();
            scene(&mut s);
            assert!(!s.support_link, "scene {name}");
            assert_eq!(s.site, "https://example.test", "scene {name}");
        }
    }

    #[test]
    fn scenes_session_live_has_the_numbers_of_the_screenshot() {
        let s = pose("session-live");
        let session = s.session().expect("a session");
        assert_eq!(session.id, "ZIT-JH7");
        let counts: Vec<u64> = session.options.iter().map(|o| o.count).collect();
        let talked: Vec<u64> = TALK
            .iter()
            .map(|c| c.iter().map(|&n| u64::from(n)).sum())
            .collect();
        assert_eq!(counts, talked);
        let ids: Vec<&str> = session.options.iter().map(|o| o.emoji.as_str()).collect();
        assert_eq!(ids, [PALETTE[1].id, PALETTE[4].id, PALETTE[2].id]);
        let rates: Vec<u64> = s.histories.iter().map(|h| h.rate()).collect();
        // The last minute is the last two half minutes of each.
        let last: Vec<u64> = TALK
            .iter()
            .map(|c| c[17..].iter().map(|&n| u64::from(n)).sum())
            .collect();
        assert_eq!(rates, last);
        assert!(s.histories.iter().all(|h| h.sparkline().max > 0));
        assert!(s.celebrate);
        let labels = plodo_core::app::display::labels(s.displays());
        assert_eq!(labels[0].1, "Primary");
        assert_eq!(s.pill(), Pill::Connected);
    }

    #[test]
    fn scenes_two_calls_give_equal_states() {
        for (name, _) in SCENES {
            assert!(pose(name) == pose(name), "scene {name}");
        }
    }

    #[test]
    fn scenes_overlay_burst_spawns_the_same_emoji_every_time() {
        let make = || {
            let mut c = Celebration::new((1280.0, 720.0), 1);
            burst(&mut c);
            c
        };
        assert_eq!(make().len(), BURST.len());
        assert_eq!(OVERLAY_SCENES[0].0, "overlay-burst");
    }

    #[test]
    fn every_overlay_scene_puts_its_reactions_on_the_surface() {
        for (name, scene) in OVERLAY_SCENES {
            let mut c = Celebration::new((1280.0, 720.0), 1);
            scene(&mut c);
            let want = match *name {
                "overlay-store-full-width" => 26,
                "overlay-store-bottom-right" => 7,
                "overlay-store-all-sides" => 24,
                _ => BURST.len(),
            };
            assert_eq!(c.len(), want, "scene {name}");
        }
    }
}
