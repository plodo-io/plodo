//! Session screen. Before the first reaction it is the invitation (code and QR); after it, the room: the pace of the
//! last minute, a lane per reaction over the whole talk and the biggest moment. The controls sit at the bottom.

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, OverlayStatus, State};
use plodo_core::emoji;
use plodo_core::format::format_count;
use plodo_core::machine::Pill;
use plodo_core::stats::RateHistory;
use plodo_core::throttle::Density;
use plodo_core::timeline::clock;
use rune::{Cx, El, Haptic, LiveRegion, Transition, Tx, col, el, row, text};

use super::motion::{hopping, number, part};
use super::{Dispatch, display_select, go};
use crate::components::emoji::emoji;
use crate::components::feel;
use crate::components::icon::{Icons, icon};
use crate::components::list::{card, grouped, list_row};
use crate::components::qr::qr_card;
use crate::components::segmented::{Segmented, segmented};
use crate::components::switch::switch;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

const ICON_PX: f32 = rem(1.0);
/// The code to scan while waiting, and the small one once the room has joined.
const QR_BIG: f32 = 160.0;
/// A lane: its height, and the width one character of its total takes. The bars get the rest of the row.
const LANE_H: f32 = 34.0;
const DIGIT_W: f32 = 12.0;
const BAR_GAP: f32 = 2.0;

/// Seconds since the Unix epoch, from the system clock (`Intent::EndSession` needs the time).
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn muted(t: impl Into<String>, role: Role) -> El {
    text(t.into())
        .font(fonts::style(role))
        .color(T.colors.muted.color())
        .nowrap()
}

pub(crate) fn name_of(id: &str) -> &'static str {
    emoji::PALETTE
        .iter()
        .find(|e| emoji::strip_vs16(e.id) == emoji::strip_vs16(id))
        .map_or("Reaction", |e| e.name)
}

pub(crate) fn picture(id: &str, size: f32) -> El {
    // A session restored from an older version may hold a reaction that is no longer in the set: the system draws it.
    emoji(id, size)
        .unwrap_or_else(|| {
            el().size(size, size).items_center().justify_center().child(
                text(id.to_string())
                    .font(fonts::style(Role::Title5))
                    .nowrap(),
            )
        })
        .a11y_hidden()
}

/// A reaction of this session, which travels to where the next screen has it.
pub(crate) fn face(key: String, id: &str, size: f32) -> El {
    el().key(key)
        .matched(format!("face-{id}"))
        .a11y_hidden()
        .child(picture(id, size))
}

/// A pressable thing with a name and a tooltip.
fn press(
    base: El,
    key: &str,
    name: String,
    tooltip: &str,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    base.key(key.to_string())
        .role("button")
        .label(name)
        .help(tooltip)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.0, T.colors.focus_ring.color())
        .on_press(on_press)
}

/// A small tinted button with a word in it.
fn chip(label: &str) -> El {
    feel::filled(row())
        .px(rem(0.75))
        .py(rem(0.35))
        .radius(T.radius.control)
        .fill(T.colors.lightblue.color())
        .child(
            text(label.to_string())
                .font(fonts::style(Role::Strong))
                .color(T.colors.secondary.color())
                .nowrap()
                .a11y_hidden(),
        )
}

/// The invitation: shown until the first reaction.
fn invitation(s: &State, id: &str, url: &str, ids: &[String], dispatch: Dispatch) -> El {
    let mut c = col()
        .key("session-invite")
        .w_full()
        .items_center()
        .child(muted(format!("Join at {}", s.site_name()), Role::Body))
        .child(press(
            feel::quiet(el().px(rem(0.5)).radius(T.radius.control)).child(
                text(id.to_string())
                    .key("join-code")
                    .matched("join-code")
                    .font(fonts::style(Role::Code))
                    .color(T.colors.text_strong.color())
                    .nowrap()
                    .a11y_hidden(),
            ),
            "session-group-id",
            format!("Copy session ID {id}"),
            st::SESSION_COPY_TOOLTIP,
            go(dispatch, Intent::CopySessionId),
        ))
        .child(
            el().pt(rem(0.5))
                .child(qr_card(url, QR_BIG, 8.0).key("join-qr")),
        )
        .child(
            row()
                .gap(rem(0.5))
                .pt(rem(0.75))
                .child(show_button(s, dispatch))
                .child(press(
                    chip("Copy link"),
                    "session-group-link",
                    "Copy link to the join page".into(),
                    st::SESSION_LINK_TOOLTIP,
                    go(dispatch, Intent::CopyJoinLink),
                ))
                .child(press(
                    chip("Copy QR"),
                    "session-group-qr",
                    "Copy QR code for the join page".into(),
                    st::SESSION_QR_TOOLTIP,
                    go(dispatch, Intent::CopyJoinQr),
                )),
        );
    let mut picks = row().gap(rem(0.75)).pt(rem(0.5));
    for (i, e) in ids.iter().enumerate() {
        picks = picks.child(face(format!("session-pick{i}"), e, 24.0));
    }
    // The words wait for the connection; their room and the reactions do not, so that nothing moves and the picked ones
    // have somewhere to travel to.
    let mut words = col().pt(rem(1.0)).h(rem(1.0) + rem(1.5)).items_center();
    if s.pill() == Pill::Connected {
        words = words.child(muted(st::SESSION_WAITING, Role::Body));
    }
    c = c.child(words).child(picks);
    if s.machine.votes_may_be_missing() {
        c = c.child(el().pt(rem(1.0)).child(missing(dispatch)));
    }
    c
}

/// Puts the join code on screen, or takes it away.
fn show_button(s: &State, dispatch: Dispatch) -> El {
    let (label, help) = if s.join_window {
        (st::JOIN_HIDE, st::JOIN_HIDE_TOOLTIP)
    } else {
        (st::JOIN_SHOW, st::JOIN_SHOW_TOOLTIP)
    };
    press(
        chip(label),
        "join-show",
        label.into(),
        help,
        go(dispatch, Intent::ToggleJoinWindow),
    )
}

/// The warning after a gap in the stream; a press puts it away.
fn missing(dispatch: Dispatch) -> El {
    press(
        feel::quiet(row()).child(
            text(format!("{} \u{00D7}", st::VOTES_MAY_BE_MISSING))
                .font(fonts::style(Role::Tag))
                .color(T.colors.danger_text.color())
                .nowrap()
                .a11y_hidden(),
        ),
        "session-missing",
        format!("{}. {}", st::VOTES_MAY_BE_MISSING, st::DISMISS_MISSING),
        st::DISMISS_MISSING,
        move |state: &mut State, tx: &mut Tx| dispatch(state, Intent::DismissMissing, tx),
    )
}

/// The code, small, once the room has joined.
fn strip(s: &State, id: &str, dispatch: Dispatch) -> El {
    card("session-strip").child(
        row()
            .w_full()
            .items_center()
            .gap(rem(0.5))
            .child(press(
                feel::quiet(col())
                    .radius(T.radius.control)
                    .child(muted(format!("Join at {}", s.site_name()), Role::Tag))
                    .child(
                        text(id.to_string())
                            .key("join-code")
                            .matched("join-code")
                            .font(fonts::style(Role::CodeSmall))
                            .color(T.colors.text_strong.color())
                            .nowrap()
                            .a11y_hidden(),
                    ),
                "session-group-id",
                format!("Copy session ID {id}"),
                st::SESSION_COPY_TOOLTIP,
                go(dispatch, Intent::CopySessionId),
            ))
            .child(el().grow(1.0))
            .child(copy_pill(dispatch))
            .child(screen_button(s, dispatch)),
    )
}

/// The live row's one copy button with two presses in it: the link, and the picture of the code.
fn copy_pill(dispatch: Dispatch) -> El {
    let half = |word: &str| {
        feel::quiet(row())
            .items_center()
            .gap(rem(0.4))
            .px(rem(0.6))
            .py(rem(0.35))
            .radius(T.radius.control)
            .child(
                text(word.to_string())
                    .font(fonts::style(Role::Strong))
                    .color(T.colors.secondary.color())
                    .nowrap()
                    .a11y_hidden(),
            )
    };
    let mark = icon(Icons::Copy, ICON_PX, T.colors.secondary.color());
    let link = text("Link".to_string())
        .font(fonts::style(Role::Strong))
        .color(T.colors.secondary.color())
        .nowrap()
        .a11y_hidden();
    row()
        .key("session-copy")
        .items_center()
        .radius(T.radius.control)
        .fill(T.colors.lightblue.color())
        .child(press(
            feel::quiet(row())
                .items_center()
                .gap(rem(0.4))
                .px(rem(0.6))
                .py(rem(0.35))
                .radius(T.radius.control)
                .child(mark)
                .child(link),
            "session-group-link",
            "Copy link to the join page".into(),
            st::SESSION_LINK_TOOLTIP,
            go(dispatch, Intent::CopyJoinLink),
        ))
        .child(el().size(1.0, 18.0).fill(T.colors.bg.color()))
        .child(press(
            half("QR"),
            "session-group-qr",
            "Copy QR code for the join page".into(),
            st::SESSION_QR_TOOLTIP,
            go(dispatch, Intent::CopyJoinQr),
        ))
}

/// The live row's switch for the code on screen: filled while it is there.
fn screen_button(s: &State, dispatch: Dispatch) -> El {
    let (word, name, help, fill, ink) = if s.join_window {
        (
            st::JOIN_HIDE_SHORT,
            st::JOIN_HIDE,
            st::JOIN_HIDE_TOOLTIP,
            T.colors.secondary,
            T.colors.bg,
        )
    } else {
        (
            st::JOIN_SHOW_SHORT,
            st::JOIN_SHOW,
            st::JOIN_SHOW_TOOLTIP,
            T.colors.lightblue,
            T.colors.secondary,
        )
    };
    press(
        feel::filled(row())
            .items_center()
            .gap(rem(0.4))
            .px(rem(0.75))
            .py(rem(0.35))
            .radius(T.radius.control)
            .fill(fill.color())
            .child(icon(Icons::Qrcode, ICON_PX, ink.color()))
            .child(
                text(word.to_string())
                    .font(fonts::style(Role::Strong))
                    .color(ink.color())
                    .nowrap()
                    .a11y_hidden(),
            ),
        "join-show",
        name.into(),
        help,
        go(dispatch, Intent::ToggleJoinWindow),
    )
}

/// The pace: reactions in the last minute, and how that compares.
fn hero(s: &State) -> El {
    let (last, before) = s.pace();
    let words = if last == 1 {
        st::SESSION_PACE_ONE
    } else {
        st::SESSION_PACE
    };
    let compared = before.filter(|&b| b > 0 && b != last);
    let up = compared.is_some_and(|b| last > b);
    let line = compared.map_or_else(
        // Nothing to compare: the place stays, so that the words above do not move.
        || " ".to_string(),
        |b| {
            format!(
                "{} {} than the minute before",
                format_count(last.abs_diff(b)),
                if up { "more" } else { "fewer" }
            )
        },
    );
    let trend = text(line)
        .key("session-trend")
        .font(fonts::style(Role::Strong))
        .color(if up {
            T.colors.good_text.color()
        } else {
            T.colors.muted.color()
        })
        .nowrap();
    let trend = if compared.is_some() {
        trend
    } else {
        trend.a11y_hidden()
    };
    col()
        .key("session-pace")
        .w_full()
        .px(rem(0.25))
        .role("group")
        .label(format!("{last} {words}"))
        .child(
            row()
                .items_center()
                .gap(rem(0.6))
                .child(number(
                    "session-pace-number",
                    format_count(last),
                    "session-pace",
                    |t| {
                        t.font(fonts::style(Role::Hero))
                            .color(T.colors.text_strong.color())
                            .nowrap()
                    },
                ))
                .child(col().child(muted(words, Role::Body)).child(trend)),
        )
}

/// The bars of one lane, all lanes on one scale; the tallest of this lane stands out.
fn bars(lane: usize, values: &[u32], max: u32) -> El {
    let top = values.iter().copied().max().unwrap_or(0);
    let mut r = row()
        .grow(1.0)
        .h(LANE_H)
        .items_end()
        .gap(BAR_GAP)
        .a11y_hidden();
    for (j, &v) in values.iter().enumerate() {
        let h = if v == 0 {
            2.0
        } else {
            (v as f32 / max.max(1) as f32 * LANE_H).max(4.0)
        };
        let colour = if v == 0 {
            T.colors.border.color()
        } else {
            T.colors.secondary.color()
        };
        // Keyed, so that it grows from what it was.
        let mut bar = el()
            .key(format!("session-bar{lane}-{j}"))
            .grow(1.0)
            .h(h)
            .radius(2.0)
            .fill(colour);
        if v != 0 && v != top {
            bar = bar.layer_opacity(0.55);
        }
        r = r.child(bar);
    }
    r
}

/// How many reactions are drawn.
fn density(s: &State, dispatch: Dispatch) -> El {
    let labels = Density::ALL.map(Density::label);
    segmented(
        Segmented {
            key: "session-density",
            name: st::SESSION_DENSITY_LABEL,
            tooltip: st::SESSION_DENSITY_TOOLTIP,
            labels: &labels,
            chosen: Density::ALL
                .iter()
                .position(|d| *d == s.density)
                .unwrap_or(2),
            enabled: s.celebrate,
        },
        move |state: &mut State, to: usize, tx: &mut Tx| {
            if let Some(d) = Density::ALL.get(to) {
                if *d != state.density {
                    tx.haptic(Haptic::Selection);
                }
                dispatch(state, Intent::SetDensity(*d), tx);
            }
        },
    )
}

/// The controls under the room: celebration, the screen it is on, and ending the session.
fn controls(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let text_colour = T.colors.text.color();
    let sw = switch(
        "session-switch",
        cx,
        st::SESSION_CELEBRATE_LABEL,
        st::SESSION_CELEBRATE_TOOLTIP,
        s.celebrate,
        true,
        move |state: &mut State, tx: &mut Tx, on: bool| {
            dispatch(state, Intent::SetCelebrate(on), tx);
        },
    );
    let label = |t: &str| {
        text(t.to_string())
            .font(fonts::style(Role::Body))
            .color(text_colour)
            .nowrap()
    };
    let form = grouped(
        "session-form",
        vec![
            list_row(label(st::SESSION_CELEBRATE_LABEL), sw),
            list_row(label(st::SESSION_DENSITY_LABEL), density(s, dispatch)),
            list_row(
                label(st::SESSION_SCREEN_LABEL),
                display_select(s, "session-select", st::SETTINGS_SCREEN_LABEL, dispatch),
            ),
        ],
    );
    let mut c = col().w_full().child(form);
    if let OverlayStatus::Unavailable(why) = &s.overlay_status {
        c = c.child(
            text(why.clone())
                .key("session-overlay-reason")
                .font(fonts::style(Role::Tag))
                .color(T.colors.danger.color())
                .wrap()
                .live_region(LiveRegion::Polite)
                .w_full()
                .pt(rem(0.5)),
        );
    }
    let end = st::SESSION_END;
    c.child(
        row().w_full().justify_center().pt(rem(0.5)).child(press(
            feel::quiet(row())
                .px(rem(1.0))
                .py(rem(0.4))
                .radius(T.radius.control)
                .child(
                    text(end)
                        .font(fonts::style(Role::Strong))
                        .color(T.colors.danger_text.color())
                        .nowrap()
                        .a11y_hidden(),
                ),
            "session-end",
            end.into(),
            st::END_TOOLTIP,
            move |state: &mut State, tx: &mut Tx| {
                dispatch(state, Intent::EndSession { now: now() }, tx);
            },
        )),
    )
}

/// The session screen. Without a session it shows nothing (the route follows the state).
pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch, first: bool) -> El {
    let (Some(session), Some(url)) = (s.session(), s.join_url()) else {
        return col().key("session").w_full();
    };
    let ids: Vec<String> = session.options.iter().map(|o| o.emoji.clone()).collect();
    let quiet = session.options.iter().all(|o| o.count == 0);
    let mut c = col().key("session").w_full().gap(T.space.card_gap);

    if quiet {
        c = c
            .child(invitation(s, &session.id, &url, &ids, dispatch).transition(Transition::none()));
    } else {
        let t = &s.timeline;
        let empty = RateHistory::new();
        let all: Vec<Vec<u32>> = (0..session.options.len()).map(|i| t.bars(i)).collect();
        let max = all.iter().flatten().copied().max().unwrap_or(0);
        let mut lanes = card("session-cards");
        // One column for the totals, as wide as the longest, so that the bars of all lanes line up.
        let totals: Vec<String> = session
            .options
            .iter()
            .map(|o| format_count(o.count))
            .collect();
        let total_w = totals.iter().map(String::len).max().unwrap_or(1) as f32 * DIGIT_W;
        for (i, (opt, values)) in session.options.iter().zip(&all).enumerate() {
            let rate = s.histories.get(i).unwrap_or(&empty).rate();
            lanes = lanes.child(
                row()
                    .key(format!("session-card{i}"))
                    .w_full()
                    .items_center()
                    .gap(rem(0.6))
                    .py(rem(0.3))
                    .role("group")
                    .label(format!(
                        "{}: rate {rate} per minute, total {}",
                        name_of(&opt.emoji),
                        opt.count
                    ))
                    .child(hopping(
                        face(format!("session-face{i}"), &opt.emoji, 28.0),
                        i,
                        opt.count,
                        s.clock(),
                    ))
                    .child(bars(i, values, max))
                    .child(row().w(total_w).justify_end().child(number(
                        &format!("session-total{i}"),
                        format_count(opt.count),
                        &format!("session-total{i}"),
                        |t| {
                            t.font(fonts::style(Role::Title5))
                                .color(T.colors.text_strong.color())
                                .nowrap()
                        },
                    ))),
            );
        }
        // The axis, with the warning about lost votes in it, so that nothing moves when it appears.
        let mut axis = row()
            .w_full()
            .justify_between()
            .pl(28.0 + rem(0.6))
            .child(muted("Start", Role::Tag).a11y_hidden());
        if s.machine.votes_may_be_missing() {
            axis = axis.child(missing(dispatch));
        }
        // "Now" sits under the end of the bars, not under the totals.
        lanes = lanes.child(
            axis.child(muted("Now", Role::Tag).a11y_hidden())
                .pr(total_w + rem(0.6)),
        );
        // As the first reaction comes, the room arrives under the strip.
        c = c
            .child(strip(s, &session.id, dispatch))
            .child(part(hero(s), 0, first))
            .child(part(lanes, 1, first));
        // Under an alert its place is needed: ending the session stays in view.
        if let Some(m) = t.moment(None).filter(|_| s.alert().is_none()) {
            let emoji_id = ids.get(m.option).cloned().unwrap_or_default();
            c = c.child(
                row()
                    .key("session-moment")
                    .w_full()
                    .items_center()
                    .gap(rem(0.75))
                    .px(rem(0.9))
                    .py(rem(0.4))
                    .radius(T.radius.card)
                    .fill(T.colors.lightblue.color())
                    .child(picture(&emoji_id, 28.0))
                    .child(
                        row()
                            .grow(1.0)
                            .flex_wrap()
                            .items_center()
                            .gaps(0.0, rem(0.5))
                            .child(
                                text(st::SESSION_MOMENT)
                                    .font(fonts::style(Role::Strong))
                                    .color(T.colors.text_strong.color())
                                    .nowrap(),
                            )
                            .child(muted(
                                format!(
                                    "{} into the talk · {} in 30 s",
                                    clock(m.at),
                                    format_count(m.count.into())
                                ),
                                Role::Tag,
                            )),
                    ),
            );
        }
    }
    // Keyed, so that they stay the same controls when what is above them changes.
    c.child(controls(s, cx, dispatch).key("session-controls"))
}
