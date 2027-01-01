//! What a talk left behind, shown after it has ended: totals per reaction, its biggest bursts, and a way to copy it.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, Recap, State};
use plodo_core::format::format_count;
use plodo_core::timeline::clock;
use rune::{
    Beat, Color, Cx, El, Haptic, Live, LiveText, Sequence, Spring, Tx, WakeKey, col, el, row, text,
};

use super::motion::part;
use super::session::{face, name_of, picture};
use super::{Dispatch, go};
use crate::components::button::{PillVariant, pill_button};
use crate::components::icon::{Icons, icon, logo_on_dark};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Seconds the totals take to count up.
const COUNT_S: f64 = 0.8;

/// The totals while they count up: what is painted, what each ends at, and when the counting began.
#[derive(Default)]
struct Count {
    shown: Vec<LiveText>,
    to: Vec<u64>,
    since: Option<f64>,
    running: bool,
}

thread_local! {
    static ARRIVED: Cell<bool> = const { Cell::new(false) };
    static COUNT: RefCell<Count> = RefCell::default();
    static NUDGING: RefCell<Nudging> = RefCell::default();
}

/// Whether the copy button is to ask for attention, and since when its card has been up.
#[derive(Default)]
struct Nudging {
    wanted: bool,
    since: Option<f64>,
}

/// What the totals show right now (tests).
#[cfg(test)]
pub(crate) fn counted() -> Vec<u64> {
    COUNT.with_borrow(|c| {
        c.shown
            .iter()
            .filter_map(|t| t.get().parse().ok())
            .collect()
    })
}

/// Frame poll: moves the totals and the copy button's ask on. `shown` is whether there is a recap to show. Asks for
/// frames only while something moves.
pub fn poll(shown: bool, t: f64, tx: &mut Tx) {
    poll_nudge(shown, t, tx);
    COUNT.with_borrow_mut(|c| {
        if !c.running {
            return;
        }
        let p = ((t - *c.since.get_or_insert(t)) / COUNT_S).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - p).powi(3);
        for (text, to) in c.shown.iter().zip(&c.to) {
            text.set(format_count((*to as f64 * eased).round() as u64));
        }
        c.running = p < 1.0;
        if c.running {
            tx.wake_after(std::time::Duration::ZERO);
        }
    });
}

/// The live text of total number `i`. As the talk ends it starts from nothing; otherwise it says the total.
fn total_text(i: usize, n: u64, count_up: bool) -> LiveText {
    COUNT.with_borrow_mut(|c| {
        if c.shown.len() <= i {
            c.shown.resize_with(i + 1, || LiveText::new(""));
            c.to.resize(i + 1, 0);
        }
        c.to[i] = n;
        if count_up {
            c.shown[i].set(format_count(0));
            c.since = None;
            c.running = true;
        } else if !c.running {
            c.shown[i].set(format_count(n));
        }
        c.shown[i].clone()
    })
}

/// The card is a picture first: the same colours in light and dark.
fn navy() -> Color {
    Color::srgba_u8(6, 6, 79, 255)
}
fn card_quiet() -> Color {
    Color::srgba_u8(195, 211, 255, 255)
}
fn card_bar() -> Color {
    Color::srgba_u8(100, 181, 246, 255)
}
/// The card is 4:5, the tallest picture a social feed shows whole.
pub const CARD_W: f32 = 318.0;
const CARD_H: f32 = CARD_W * 1.25;
const CARD_RADIUS: f32 = 22.0;
const BARS_H: f32 = 48.0;
/// Width of the logo that signs the card (21 px high).
const SIGNATURE_W: f32 = 64.0;

/// Where the reactions of the pile lie, as `(left, top, size)`, the largest first.
const SPOTS: [(f32, f32, f32); 12] = [
    (114.0, 32.0, 86.0),
    (36.0, 56.0, 56.0),
    (216.0, 63.0, 52.0),
    (58.0, 13.0, 34.0),
    (208.0, 15.0, 38.0),
    (270.0, 82.0, 30.0),
    (16.0, 28.0, 28.0),
    (160.0, 8.0, 28.0),
    (14.0, 94.0, 26.0),
    (266.0, 39.0, 24.0),
    (98.0, 98.0, 26.0),
    (190.0, 103.0, 24.0),
];

/// A reaction of the pile bounces in.
const DROP: [Beat; 3] = [
    Beat::new(0.0).scale(0.3).opacity(0.0),
    Beat::new(0.25).scale(1.14),
    Beat::new(0.4),
];

/// Seconds after the card is first drawn before the copy button first asks for attention.
const NUDGE_FIRST_S: f64 = 1.6;
/// Seconds between the starts of two asks; the button rests for most of it.
const NUDGE_EVERY_S: f64 = 5.0;
/// Seconds one ask takes: two small jumps, each sending out a ring.
const NUDGE_S: f64 = 1.45;
const JUMP_S: f64 = 0.35;
const RING_S: f64 = 0.65;
/// The second jump starts this long after the first.
const AGAIN_S: f64 = 0.75;
/// The timer for the next ask.
const NUDGE_WAKE: WakeKey = WakeKey::new(3);

struct Nudge {
    jump: Live<f32>,
    ring: Live<f32>,
    fade: Live<f32>,
}

fn nudge() -> &'static Nudge {
    static N: OnceLock<Nudge> = OnceLock::new();
    N.get_or_init(|| Nudge {
        jump: Live::new(1.0),
        ring: Live::new(1.0),
        fade: Live::new(0.0),
    })
}

/// The button's size, the ring's size and the ring's opacity, `t` seconds into an ask.
fn pose(t: f64) -> (f32, f32, f32) {
    let mut pose = (1.0, 1.0, 0.0);
    for start in [0.0, AGAIN_S] {
        let s = t - start;
        if (0.0..JUMP_S).contains(&s) {
            pose.0 = 1.0 + 0.22 * (std::f64::consts::PI * s / JUMP_S).sin() as f32;
        }
        if (0.0..RING_S).contains(&s) {
            let p = (s / RING_S) as f32;
            pose.1 = 1.0 + p;
            pose.2 = 0.9 * (1.0 - p * p);
        }
    }
    pose
}

/// Moves the copy button's ask on: frames only while it moves, one timer while it rests.
fn poll_nudge(shown: bool, t: f64, tx: &mut Tx) {
    let (jump, ring, fade) = NUDGING.with_borrow_mut(|n| {
        if !shown || !n.wanted {
            n.since = None;
            tx.cancel_wake(NUDGE_WAKE);
            return (1.0, 1.0, 0.0);
        }
        let since = t - *n.since.get_or_insert(t) - NUDGE_FIRST_S;
        let phase = since.rem_euclid(NUDGE_EVERY_S);
        if since >= 0.0 && phase < NUDGE_S {
            tx.wake_after(std::time::Duration::ZERO);
            pose(phase)
        } else {
            let wait = if since < 0.0 {
                -since
            } else {
                NUDGE_EVERY_S - phase
            };
            tx.wake_at_key(NUDGE_WAKE, t + wait);
            (1.0, 1.0, 0.0)
        }
    });
    let live = self::nudge();
    live.jump.set(jump);
    live.ring.set(ring);
    live.fade.set(fade);
}

const SHARE_PX: f32 = 34.0;

/// The button on the card's corner that copies it. It lies over the card, not in it, so it is not in the picture.
fn share(dispatch: Dispatch) -> El {
    let copy = go(dispatch, Intent::CopyRecapPicture);
    let white = |a: u8| Color::srgba_u8(255, 255, 255, a);
    let live = nudge();
    let ring = el()
        .key("recap-share-ring")
        .size(SHARE_PX, SHARE_PX)
        .radius(SHARE_PX / 2.0)
        .border(2.0, Color::WHITE)
        .live_scale(&live.ring)
        .live_opacity(&live.fade)
        .a11y_hidden();
    // It lies on the card's own dark colour in either appearance, so it lightens with white and grows.
    let button = el()
        .key("recap-share")
        .size(SHARE_PX, SHARE_PX)
        .center()
        .radius(SHARE_PX / 2.0)
        .fill(white(40))
        .press_scale(0.94)
        .hover_scale(1.18)
        .hover_fill(white(105))
        .press_fill(white(130))
        .role("button")
        .label(st::RECAP_PICTURE)
        .help(st::RECAP_PICTURE_TOOLTIP)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.haptic(Haptic::Selection);
            copy(s, tx);
        })
        .child(icon(Icons::Copy, 16.0, Color::WHITE));
    el().size(SHARE_PX, SHARE_PX)
        .child(el().pin(Some(0.0), Some(0.0), None, None).child(ring))
        .child(el().live_scale(&live.jump).child(button))
}

/// How far the card leans towards the pointer (radians), and how much it grows.
const LEAN: f32 = 0.14;
const LIFT: f32 = 1.03;
const PERSPECTIVE: f32 = 900.0;
/// How far the reflection slides, as a share of the card, when the pointer is at an edge.
const SLIDE: f32 = 0.3;

/// Where the pointer has the card: its lean, where the light falls, and whether it is lit.
struct Tilt {
    x: Live<f32>,
    y: Live<f32>,
    lift: Live<f32>,
    light_at: Live<[f32; 2]>,
    light: Live<f32>,
}

fn tilt() -> &'static Tilt {
    static T: OnceLock<Tilt> = OnceLock::new();
    T.get_or_init(|| Tilt {
        x: Live::new(0.0),
        y: Live::new(0.0),
        lift: Live::new(1.0),
        light_at: Live::new([0.0, 0.0]),
        light: Live::new(0.0),
    })
}

/// Leans the card to a pointer at `(x, y)` of a card `w` by `h`; `None` lays it flat again.
fn lean(at: Option<(f32, f32, f32, f32)>) {
    let t = tilt();
    let Some((x, y, w, h)) = at else {
        t.x.set(0.0);
        t.y.set(0.0);
        t.lift.set(1.0);
        t.light.set(0.0);
        return;
    };
    let nx = (x / w * 2.0 - 1.0).clamp(-1.0, 1.0);
    let ny = (y / h * 2.0 - 1.0).clamp(-1.0, 1.0);
    // The corner under the pointer gives way, as if it were pressed.
    t.x.set(-ny * LEAN);
    t.y.set(nx * LEAN);
    t.lift.set(LIFT);
    // Opposite to the pointer, as what a glossy card mirrors would.
    t.light_at.set([-nx * w * SLIDE, -ny * h * SLIDE]);
    t.light.set(1.0);
}

/// The lean about both axes and the light, as they are now (tests).
#[cfg(test)]
pub(crate) fn tilted() -> [f32; 3] {
    let t = tilt();
    [t.x.get(), t.y.get(), t.light.get()]
}

/// Where the reflection has slid to (tests).
#[cfg(test)]
pub(crate) fn reflected() -> [f32; 2] {
    tilt().light_at.get()
}

/// The reflection in the card: a broad diagonal sheet of light, sharp on one side as on glass, that slides as the card
/// leans. It is not part of the picture.
fn glare() -> El {
    let t = tilt();
    let spring = Spring::new(0.35, 0.0);
    let white = |a: u8| Color::srgba_u8(255, 255, 255, a);
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .inert()
        .a11y_hidden()
        .child(
            // Three cards wide and high, so its edges never come into view.
            el().key("recap-glare")
                .size(CARD_W * 3.0, CARD_H * 3.0)
                .pin(Some(-CARD_W), Some(-CARD_H), None, None)
                .linear_gradient(
                    std::f32::consts::FRAC_PI_4 * 3.0,
                    [
                        (0.0, white(0)),
                        (0.36, white(0)),
                        (0.47, white(14)),
                        (0.515, white(40)),
                        (0.525, white(10)),
                        (0.56, white(4)),
                        (0.58, white(18)),
                        (0.66, white(0)),
                        (1.0, white(0)),
                    ],
                )
                .live_offset(t.light_at.smooth(spring))
                .live_opacity(t.light.smooth(spring)),
        )
}

/// The card as it lies on the window: it leans and catches the light under the pointer, carries the copy button and,
/// on a dark window, a rim to lift it off.
fn stage(card: El, dispatch: Dispatch, still: bool) -> El {
    let t = tilt();
    let spring = Spring::new(0.35, 0.15);
    let mut stage = el()
        .key("recap-stage")
        .w(CARD_W)
        .perspective(PERSPECTIVE)
        .live_rotate_x(t.x.smooth(spring))
        .live_rotate_y(t.y.smooth(spring))
        .live_scale(t.lift.smooth(spring))
        .child(card)
        .child(glare());
    if !still {
        stage = stage
            .on_pointer_move_local(|_: &mut State, e, _| lean(Some((e.x, e.y, e.w, e.h))))
            .on_hover_change(|_: &mut State, inside, _| {
                if !inside {
                    lean(None);
                }
            });
    }
    if crate::theme::dark() {
        stage = stage.child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(CARD_RADIUS)
                .border(1.0, Color::srgba_u8(255, 255, 255, 46))
                .inert()
                .a11y_hidden(),
        );
    }
    stage.child(
        el().pin(None, Some(10.0), Some(10.0), None)
            .child(share(dispatch)),
    )
}

/// Which reaction lies in each spot: every one that came has a place, and the more it came the more it has.
fn shares(options: &[(String, u64)]) -> Vec<usize> {
    let mut places: Vec<u32> = vec![0; options.len()];
    (0..SPOTS.len())
        .filter_map(|_| {
            // The next spot to the one that is furthest below its share (d'Hondt), after one each.
            let next = (0..options.len())
                .filter(|&i| options[i].1 > 0)
                .max_by_key(|&i| {
                    if places[i] == 0 {
                        (1, options[i].1)
                    } else {
                        (0, options[i].1 / u64::from(places[i] + 1))
                    }
                })?;
            places[next] += 1;
            Some(next)
        })
        .collect()
}

fn pile(r: &Recap, ending: bool, twin: bool) -> El {
    // It takes the room the words under it leave.
    let mut pile = el().w(CARD_W).grow(1.0).a11y_hidden();
    let mut met = vec![false; r.options.len()];
    for (spot, i) in shares(&r.options).into_iter().enumerate() {
        let (x, y, size) = SPOTS[spot];
        let emoji = &r.options[i].0;
        // The first of each comes from the chart; the rest drop in around them.
        let one = if twin {
            picture(emoji, size)
        } else if std::mem::replace(&mut met[i], true) {
            let drop = el()
                .key(format!("recap-drop{spot}"))
                .child(picture(emoji, size));
            if ending {
                drop.sequence(Sequence::new(&DROP))
            } else {
                drop
            }
        } else {
            face(format!("recap-face{i}"), emoji, size)
        };
        pile = pile.child(el().pin(Some(x), Some(y), None, None).child(one));
    }
    pile
}

/// The whole talk, one bar for each stretch of it, the busiest in white.
fn bars(r: &Recap) -> El {
    let mut all: Vec<u32> = Vec::new();
    for i in 0..r.options.len() {
        for (j, n) in r.timeline.bars(i).into_iter().enumerate() {
            if all.len() <= j {
                all.push(0);
            }
            all[j] += n;
        }
    }
    let max = all.iter().copied().max().unwrap_or(0).max(1);
    let mut bars = row().w_full().h(BARS_H).items_end().gap(2.0).a11y_hidden();
    for n in all {
        bars = bars.child(
            el().grow(1.0)
                .h((n as f32 / max as f32 * BARS_H).max(2.0))
                .radius(2.0)
                .fill(if n == max { Color::WHITE } else { card_bar() }),
        );
    }
    bars
}

/// The card's text is read on a phone in a feed, so it is set larger than the window's.
fn set(t: impl Into<String>, role: Role, size: f32, colour: Color) -> El {
    let mut style = fonts::style(role);
    style.size = size;
    text(t.into())
        .font(style.lh(size * 1.15))
        .color(colour)
        .nowrap()
}

fn figure(value: El, caption: &str) -> El {
    col()
        .child(value)
        .child(set(caption, Role::Tag, 13.0, card_quiet()))
}

/// The card: the copy button copies it, so everything a reader needs is inside it.
fn card(r: &Recap, count_up: bool, ending: bool, twin: bool) -> El {
    let total: u64 = r.options.iter().map(|(_, n)| n).sum();
    let strong = |t: String| set(t, Role::Title5, 23.0, Color::WHITE);
    // Spread to both edges, so the longest captions keep their distance.
    let mut figures = row().w_full().justify_between().child(figure(
        strong(clock(r.timeline.elapsed)),
        st::RECAP_CARD_LENGTH,
    ));
    if let Some(m) = r.timeline.moment(None) {
        figures = figures.child(figure(strong(clock(m.at)), st::RECAP_CARD_MOMENT));
    }
    // The first of those that came most.
    if let Some((emoji, n)) = r.options.iter().rev().max_by_key(|(_, n)| *n) {
        let percent = (*n * 100 + total / 2).checked_div(total).unwrap_or(0);
        figures = figures.child(figure(
            row()
                .items_center()
                .gap(rem(0.3))
                .child(picture(emoji, 21.0))
                .child(strong(format!("{percent}%"))),
            st::RECAP_CARD_FAVOURITE,
        ));
    }
    let said: Vec<String> = r
        .options
        .iter()
        .map(|(emoji, n)| format!("{}: {n}", name_of(emoji)))
        .collect();
    col()
        .key(if twin { "recap-picture" } else { "recap-card" })
        .size(CARD_W, CARD_H)
        .fill(navy())
        .radius(CARD_RADIUS)
        .clip_rounded(CARD_RADIUS)
        .role("group")
        .label(format!(
            "{} {}, {}",
            format_count(total),
            st::RECAP_CARD_REACTIONS,
            said.join(", ")
        ))
        .child(pile(r, ending, twin))
        .child(
            col()
                .w_full()
                .px(rem(1.5))
                .pb(rem(1.0))
                .gap(rem(0.6))
                .child(
                    col()
                        .child(if twin {
                            set(format_count(total), Role::Hero, 76.0, Color::WHITE)
                        } else {
                            set(format_count(total), Role::Hero, 76.0, Color::WHITE)
                                .live_text(&total_text(0, total, count_up))
                        })
                        .child(set(
                            st::RECAP_CARD_REACTIONS,
                            Role::Body,
                            18.0,
                            card_quiet(),
                        )),
                )
                .child(bars(r))
                .child(figures)
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        // Air between the figures and the signature.
                        .mt(rem(0.9))
                        .child(
                            el().key("recap-signature")
                                .role("img")
                                .label(st::RECAP_CARD_SITE)
                                .child(logo_on_dark(SIGNATURE_W)),
                        ),
                ),
        )
}

pub fn view(r: &Recap, cx: &mut Cx<State>, dispatch: Dispatch, ending: bool) -> El {
    // Once per ending: a later rebuild of the same screen must not start it over.
    let fresh = ending && !ARRIVED.replace(true);
    if !ending {
        ARRIVED.set(false);
    }
    let count_up = fresh && !cx.is_reduced_motion();
    if fresh || cx.is_reduced_motion() {
        lean(None);
    }
    NUDGING.with_borrow_mut(|n| {
        n.wanted = !cx.is_reduced_motion();
        if fresh {
            n.since = None;
        }
    });

    col()
        .key("recap")
        .w_full()
        .items_center()
        // What is left of the window, less whatever an alert above has taken.
        .grow(1.0)
        .child(el().grow(1.0))
        .child(part(
            text(st::RECAP_TITLE)
                .key("recap-title")
                .font(fonts::style(Role::Title5))
                .color(T.colors.text_strong.color())
                .nowrap()
                .mb(rem(1.25)),
            0,
            ending,
        ))
        .child(part(
            stage(
                card(r, count_up, ending, false),
                dispatch,
                cx.is_reduced_motion(),
            ),
            0,
            ending,
        ))
        .child(el().grow(1.0))
        .child(part(
            col()
                .w_full()
                .items_center()
                .pt(rem(0.75))
                .child(pill_button(
                    "recap-new",
                    PillVariant::Primary,
                    st::RECAP_DONE,
                    None,
                    true,
                    go(dispatch, Intent::CloseRecap),
                )),
            3,
            ending,
        ))
        // What the copy button copies: the same card, flat and finished, drawn out of sight. A capture takes on the
        // lean and the size of what is above an element, so the card on the window cannot be the one.
        .child(
            el().pin(Some(-4000.0), Some(0.0), None, None)
                .inert()
                .a11y_hidden()
                .child(card(r, false, false, true)),
        )
}
