//! What a talk left behind, shown after it has ended: totals per reaction, its biggest bursts, and a way to copy it.

use std::cell::{Cell, RefCell};

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, Recap, State};
use plodo_core::format::format_count;
use plodo_core::timeline::clock;
use rune::{Cx, El, LiveText, Tx, col, el, row, text};

use super::motion::part;
use super::session::{face, name_of, picture};
use super::{Dispatch, go};
use crate::components::button::{PillVariant, pill_button};
use crate::components::feel;
use crate::components::list::{grouped, list_row, section_header};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

fn words(t: impl Into<String>, role: Role, strong: bool) -> El {
    let colour = if strong {
        T.colors.text_strong.color()
    } else {
        T.colors.muted.color()
    };
    text(t.into())
        .font(fonts::style(role))
        .color(colour)
        .nowrap()
}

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

/// Frame poll: moves the totals on. Asks for frames only while they count.
pub fn poll(t: f64, tx: &mut Tx) {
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

pub fn view(r: &Recap, cx: &mut Cx<State>, dispatch: Dispatch, ending: bool) -> El {
    // Once per ending: a later rebuild of the same screen must not start it over.
    let fresh = ending && !ARRIVED.replace(true);
    if !ending {
        ARRIVED.set(false);
    }
    let count_up = fresh && !cx.is_reduced_motion();
    let total: u64 = r.options.iter().map(|(_, n)| n).sum();
    let minutes = r.timeline.elapsed.div_ceil(60).max(1);
    let plural =
        |n: u64, one: &str| format!("{} {one}{}", format_count(n), if n == 1 { "" } else { "s" });

    let mut share = row().w_full().py(rem(1.25));
    for (i, (emoji, n)) in r.options.iter().enumerate() {
        let percent = (*n * 100 + total / 2).checked_div(total).unwrap_or(0);
        share = share.child(
            col()
                .key(format!("recap-share{i}"))
                .grow(1.0)
                .items_center()
                .role("group")
                .label(format!("{}: {n}, {percent}%", name_of(emoji)))
                .child(face(format!("recap-face{i}"), emoji, 40.0))
                .child(part(
                    words(format_count(*n), Role::Title, true)
                        .live_text(&total_text(i, *n, count_up)),
                    2,
                    ending,
                ))
                .child(part(
                    words(format!("{percent}%"), Role::Tag, false),
                    3,
                    ending,
                )),
        );
    }

    let moments: Vec<El> = r
        .options
        .iter()
        .enumerate()
        .filter_map(|(i, (emoji, _))| {
            let m = r.timeline.moment(Some(i))?;
            Some(list_row(
                row()
                    .items_center()
                    .gap(rem(0.75))
                    .child(picture(emoji, 28.0))
                    .child(
                        col()
                            .child(words(st::RECAP_BURST, Role::Strong, true))
                            .child(words(
                                format!("{} into the talk", clock(m.at)),
                                Role::Tag,
                                false,
                            )),
                    ),
                words(format_count(m.count.into()), Role::Title5, true),
            ))
        })
        .collect();

    let mut c = col()
        .key("recap")
        .w_full()
        // What is left of the window, less whatever an alert above has taken.
        .grow(1.0)
        .child(el().grow(1.0))
        .child(part(
            col()
                .w_full()
                .items_center()
                .child(words(st::RECAP_TITLE, Role::Title, true).key("recap-title"))
                .child(words(
                    format!(
                        "{} · {}",
                        plural(minutes, "minute"),
                        plural(total, "reaction")
                    ),
                    Role::Body,
                    false,
                )),
            0,
            ending,
        ))
        .child(share);
    if !moments.is_empty() {
        c = c
            .child(part(
                section_header("recap-h-moments", st::RECAP_MOMENTS),
                4,
                ending,
            ))
            .child(part(grouped("recap-moments", moments), 5, ending));
    }
    c.child(el().grow(1.0)).child(part(
        col()
            .w_full()
            .items_center()
            .gap(rem(0.5))
            .pt(rem(1.0))
            .child(pill_button(
                "recap-new",
                PillVariant::Primary,
                st::RECAP_NEW,
                None,
                true,
                go(dispatch, Intent::CloseRecap),
            ))
            .child(
                feel::quiet(row())
                    .key("recap-copy")
                    .px(rem(1.0))
                    .py(rem(0.4))
                    .radius(T.radius.control)
                    .role("button")
                    .label(st::RECAP_COPY)
                    .help(st::RECAP_COPY_TOOLTIP)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
                    .on_press(go(dispatch, Intent::CopyRecap))
                    .child(
                        text(st::RECAP_COPY)
                            .font(fonts::style(Role::Strong))
                            .color(T.colors.secondary.color())
                            .nowrap()
                            .a11y_hidden(),
                    ),
            ),
        6,
        ending,
    ))
}
