//! Named poses of the app state for the headless flags (`--snap --scene NAME`, `--list-scenes`).

use plodo_core::app::{DisplayInfo, Intent, Route, State, apply};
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
    ("session-waiting", session_waiting),
    ("session-live", session_live),
    ("session-reconnecting", session_reconnecting),
    ("recap", recap),
    ("settings", settings),
    ("overlay-burst", overlay_burst),
    ("overlay-bottom-left", overlay_burst),
    ("overlay-full-width", overlay_burst),
    ("overlay-all-sides", overlay_burst),
    ("overlay-glow", overlay_burst),
];

/// What `plodo --list-scenes` prints: one name per line.
#[must_use]
pub fn list() -> String {
    SCENES.iter().map(|(name, _)| format!("{name}\n")).collect()
}

fn setup_empty(s: &mut State) {
    *s = State::new();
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

/// Heart, thumbs down, grinning face: the order of `start-session.png`.
const SHOT_EMOJI: [usize; 3] = [2, 4, 0];

fn setup_3(s: &mut State) {
    *s = State::new();
    choose(s, &SHOT_EMOJI);
}

/// Reactions of each option in every half minute of a talk of a little over nine minutes.
const TALK: [[u8; 19]; 3] = [
    [0, 1, 2, 1, 0, 0, 3, 4, 2, 1, 0, 2, 5, 9, 6, 2, 3, 4, 3],
    [0, 0, 0, 1, 1, 0, 0, 0, 2, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0],
    [1, 2, 0, 0, 1, 2, 1, 0, 0, 3, 4, 2, 1, 2, 1, 0, 2, 3, 2],
];

fn session_waiting(s: &mut State) {
    *s = State::new();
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
    apply(s, Intent::Session(Event::EndOk));
}

fn session_reconnecting(s: &mut State) {
    session_live(s);
    apply(s, Intent::Session(Event::StreamEnded { jitter: 0.5 }));
}

fn settings(s: &mut State) {
    *s = State::new();
    apply(s, Intent::GoTab(Route::Settings));
}

/// The main window of `overlay-burst`: the live session with the celebration switched on (what
/// the main window shows while the overlay plays).
fn overlay_burst(s: &mut State) {
    session_live(s);
}

/// Emoji of the burst, in spawn order: the three of the session, then the rest of the palette.
const BURST: [usize; 8] = [2, 4, 0, 3, 1, 5, 6, 7];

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
];

/// The burst in `layout`, with or without the edge glow.
fn look(c: &mut Celebration, layout: Layout, glow: bool) {
    c.set_look(layout, glow);
    burst(c);
}

fn burst(c: &mut Celebration) {
    // The headless overlay surface is the size the scenes are rendered at (`ci/render-scenes.sh`), not the live default.
    c.set_size((960.0, 540.0));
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
        assert!(pose("overlay-burst").celebrate);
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
        assert_eq!(ids, [PALETTE[2].id, PALETTE[4].id, PALETTE[0].id]);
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
}
