//! How one screen gives way to the next. What both show (the picked reactions, the code, the QR) travels; the rest
//! arrives, and what leaves is gone at once, so that two screens are never seen through each other.

use std::cell::{Cell, RefCell};

use plodo_core::app::{Route, State};
use rune::{Beat, Edge, El, Sequence, Spring, SpringPair, Transition, el, text};

/// What the window shows between its two bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Setup,
    Recap,
    /// A session nobody has reacted to yet: the invitation.
    Waiting,
    Live,
    Settings,
}

/// The view `s` asks for. The app compares it before and after what no input caused, to ask for it to be animated.
pub fn view_of(s: &State) -> View {
    match s.route {
        Route::Setup if s.recap.is_some() => View::Recap,
        Route::Setup => View::Setup,
        Route::Session => match s.session() {
            Some(x) if x.options.iter().any(|o| o.count > 0) => View::Live,
            _ => View::Waiting,
        },
        Route::Settings => View::Settings,
    }
}

thread_local! {
    /// The view shown and the one before it.
    static SHOWN: Cell<Option<(View, Option<View>)>> = const { Cell::new(None) };
}

/// Records that `now` is shown and returns what was shown before it.
pub(crate) fn show(now: View) -> Option<View> {
    let (was, before) = SHOWN.get().map_or((None, None), |(v, b)| (Some(v), b));
    let before = if was == Some(now) { before } else { was };
    SHOWN.set(Some((now, before)));
    before
}

/// How far a screen slides in from its tab's side, and how far a part rises.
const SLIDE: f32 = 28.0;
const RISE: f32 = 14.0;
/// Seconds between one part and the next, and before the first, while what travels is on its way.
const FIRST_S: f32 = 0.12;
const STEP_S: f32 = 0.06;

/// The arriving part takes its time; what leaves must not borrow that spring, or it lingers under the new screen.
fn spring() -> SpringPair {
    SpringPair::new(Spring::new(0.4, 0.0), Spring::NONE)
}

/// Comes in from `(x, y)` points away; leaves at once.
fn from(x: f32, y: f32) -> Transition {
    Transition::asymmetric(
        Transition::offset(x, y)
            .combined(Transition::opacity())
            .springs(spring()),
        Transition::none(),
    )
}

/// The key of the whole screen and how it arrives.
pub(crate) fn screen(now: View, before: Option<View>) -> (&'static str, Transition) {
    match now {
        View::Settings => ("view-settings", from(SLIDE, 0.0)),
        _ if before == Some(View::Settings) => ("view-main", from(-SLIDE, 0.0)),
        // The parts of the recap arrive one by one.
        View::Recap => ("view-recap", Transition::none()),
        View::Setup => ("view-setup", from(0.0, RISE)),
        View::Waiting | View::Live => ("view-session", from(0.0, RISE)),
    }
}

/// The part number `i` of a screen: it rises after the ones before it, when `staged`.
pub(crate) fn part(e: El, i: u8, staged: bool) -> El {
    if staged {
        e.transition(from(0.0, RISE))
            .enter_delay(FIRST_S + STEP_S * f32::from(i))
    } else {
        e.transition(Transition::none())
    }
}

/// A number that changes inside its own box, like a counter: the new one slides up into it as the old one slides out.
pub(crate) fn number(key: &str, value: String, name: &str, style: impl FnOnce(El) -> El) -> El {
    let words = text(value.clone()).key(format!("{name}-n{value}"));
    let turn = Spring::new(0.3, 0.0);
    el().key(key.to_string()).clip_y().child(
        style(words).transition(
            Transition::asymmetric(
                Transition::move_edge(Edge::Bottom),
                Transition::move_edge(Edge::Top),
            )
            .springs(SpringPair::new(turn, turn)),
        ),
    )
}

/// A short hop: up, past its place a little, and back.
const HOP: [Beat; 3] = [
    Beat::new(0.0),
    Beat::new(0.12).translate(0.0, -6.0),
    Beat::new(0.32),
];

/// One reaction's total as last seen, how many hops it has made, and the sample it last hopped in.
#[derive(Default)]
struct Hops {
    seen: Option<u64>,
    made: u32,
    at: f64,
}

thread_local! {
    static HOPS: RefCell<Vec<Hops>> = RefCell::default();
}

/// Forgets the hops: coming back to the room does not replay them.
pub(crate) fn rest() {
    HOPS.with_borrow_mut(Vec::clear);
}

/// `e` hops when the total of lane `i` has grown, at most once in a sample: a flood must not keep it in the air.
pub(crate) fn hopping(e: El, i: usize, count: u64, clock: f64) -> El {
    let made = HOPS.with_borrow_mut(|hops| {
        if hops.len() <= i {
            hops.resize_with(i + 1, Hops::default);
        }
        let h = &mut hops[i];
        if h.seen.is_some_and(|seen| count > seen) && (h.made == 0 || h.at != clock) {
            h.made += 1;
            h.at = clock;
        }
        h.seen = Some(count);
        h.made
    });
    // A new key for each hop, so that the sequence plays again.
    let slot = el()
        .key(format!("hop{i}-{made}"))
        .transition(Transition::none())
        .child(e);
    if made > 0 {
        slot.sequence(Sequence::new(&HOP))
    } else {
        slot
    }
}
