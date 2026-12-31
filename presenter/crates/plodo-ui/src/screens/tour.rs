//! The tour of a new installation: one idea per page, in the whole window.
//!
//! Its motion is all entrances (nothing loops): a page slides in from the side the step came from, then what is on it
//! arrives in turn. Rune turns them into a short fade when the system asks for reduced motion.

use plodo_core::app::strings as st;
use plodo_core::app::tour::{Page, Tour, pages};
use plodo_core::app::{Intent, Link, State};
use plodo_core::emoji::PALETTE;
use rune::tok::TextStyle;
use rune::{Color, El, Spring, SpringPair, Transition, col, el, row, text};

use super::{Dispatch, Seg, flow, go};
use crate::components::button::{PillVariant, pill_button};
use crate::components::emoji::{decoration, emoji};
use crate::components::feel;
use crate::components::icon::{Icons, icon, logo, tray_mark};
use crate::components::list::grouped;
use crate::components::tabs;
use crate::fonts::{self, Role};
use crate::theme::{LINE_HEIGHT_BODY, LINE_HEIGHT_TITLE, T, rem};

/// Seconds after a page arrives before its parts follow, and between one part and the next.
const FIRST_S: f32 = 0.12;
const STEP_S: f32 = 0.1;
/// How far a page slides in from, and a part rises.
const PAGE_SLIDE: f32 = 28.0;
const RISE: f32 = 14.0;
/// Width of the logo on the first page.
const WELCOME_LOGO_W: f32 = 250.0;
/// The picture of the second page.
const SLIDE_W: f32 = 290.0;
const SLIDE_H: f32 = 176.0;
/// The reactions on it: palette index, left, top, size. The order is the order they float up in.
const FLOATING: [(usize, f32, f32, f32); 5] = [
    (2, 228.0, 124.0, 34.0),
    (1, 190.0, 96.0, 28.0),
    (3, 232.0, 68.0, 38.0),
    (0, 188.0, 44.0, 24.0),
    (4, 222.0, 16.0, 22.0),
];
/// The gap between the parts at the foot of a page, and the height kept for "Back".
const FOOT_GAP: f32 = rem(0.9);
const BACK_SLOT: f32 = rem(2.25);
/// The picture of the menu bar or the taskbar.
const BAR_W: f32 = 300.0;
const BAR_H: f32 = 136.0;
/// The emoji over the question: which, and how large (the mockup the owner approved).
const QUESTION_EMOJI: [(&str, f32); 3] = [
    ("\u{1F44F}", 30.0),
    ("\u{1F64C}", 58.0),
    ("\u{2764}\u{FE0F}", 30.0),
];

fn spring(duration: f32, bounce: f32) -> SpringPair {
    let s = Spring::new(duration, bounce);
    SpringPair::new(s, s)
}

/// Rises and fades in `delay` seconds after its page.
fn rise(e: El, delay: f32) -> El {
    e.transition(
        Transition::offset(0.0, RISE)
            .combined(Transition::opacity())
            .springs(spring(0.5, 0.0)),
    )
    .enter_delay(delay)
}

fn title(words: &str, delay: f32) -> El {
    rise(
        text(words.to_string())
            .key("tour-title")
            .role("heading")
            .font(fonts::style(Role::Title))
            .color(T.colors.text_strong.color())
            .wrap()
            .align(rune::Align::Center)
            .w_full(),
        delay,
    )
}

fn words(t: &str, delay: f32) -> El {
    rise(
        text(t.to_string())
            .key("tour-text")
            .font(fonts::style(Role::Body))
            .color(T.colors.muted.color())
            .wrap()
            .align(rune::Align::Center)
            .w_full(),
        delay,
    )
}

/// A slide with the audience's reactions rising over it.
fn slide() -> El {
    let line = |y: f32, w: f32| {
        el().pin(Some(22.0), Some(y), None, None)
            .size(w, 8.0)
            .radius(4.0)
            .fill(Color::srgba_u8(207, 214, 234, 255))
    };
    // A slide is white in either appearance.
    let mut p = el()
        .key("tour-slide")
        .size(SLIDE_W, SLIDE_H)
        .radius(T.radius.card)
        .fill(Color::WHITE)
        .border(1.0, T.colors.border.color())
        .clip_rounded(T.radius.card)
        .a11y_hidden()
        .child(
            el().pin(Some(22.0), Some(28.0), None, None)
                .size(132.0, 14.0)
                .radius(4.0)
                .fill(Color::srgba_u8(6, 6, 79, 255)),
        )
        .child(line(58.0, 98.0))
        .child(line(76.0, 118.0))
        .child(line(94.0, 82.0));
    for (i, (which, x, y, size)) in FLOATING.into_iter().enumerate() {
        if let Some(e) = emoji(PALETTE[which].id, size) {
            p = p.child(
                el().key(format!("tour-float{i}"))
                    .pin(Some(x), Some(y), None, None)
                    .child(e.a11y_hidden())
                    .transition(
                        Transition::offset(0.0, 70.0)
                            .combined(Transition::opacity())
                            .springs(spring(1.3, 0.12)),
                    )
                    .enter_delay(0.45 + 0.28 * i as f32),
            );
        }
    }
    p
}

/// One numbered step of the third page.
fn step(n: usize, (head, body): (&str, &str)) -> El {
    row()
        .w_full()
        .items_start()
        .gap(rem(0.9))
        .px(rem(1.0))
        .py(rem(0.9))
        .child(
            el().size(26.0, 26.0)
                .radius(T.radius.pill)
                .fill(T.colors.lightblue.color())
                .items_center()
                .justify_center()
                .child(
                    text((n + 1).to_string())
                        .font(fonts::style(Role::Strong))
                        .color(T.colors.secondary.color()),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(head.to_string())
                        .font(fonts::style(Role::Strong))
                        .color(T.colors.text_strong.color())
                        .wrap(),
                )
                .child(
                    text(body.to_string())
                        .font(fonts::style(Role::Tag))
                        .color(T.colors.muted.color())
                        .wrap(),
                ),
        )
}

fn steps() -> El {
    let rows = st::TOUR_HOW_STEPS
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            rise(
                step(i, s).key(format!("tour-step{i}")),
                0.08 + 0.12 * i as f32,
            )
        })
        .collect();
    grouped("tour-steps", rows)
}

/// The menu bar (macOS) or the taskbar, with plodo's icon ringed and pointed at.
fn bar() -> El {
    const ICON: f32 = 30.0;
    let top = cfg!(target_os = "macos");
    let clock = |t: &str| {
        text(t.to_string())
            .font(fonts::style(Role::Tag))
            .color(T.colors.text.color())
            .nowrap()
    };
    let ring = el()
        .key("tour-ring")
        .pin(Some(-3.0), Some(-3.0), Some(-3.0), Some(-3.0))
        .radius(T.radius.control)
        .border(2.0, T.colors.secondary.color())
        .transition(
            Transition::scale(1.6)
                .combined(Transition::opacity())
                .springs(spring(0.9, 0.3)),
        )
        .enter_delay(0.6);
    let mark = el()
        .size(ICON, ICON)
        .items_center()
        .justify_center()
        .radius(T.radius.control)
        .fill(T.colors.lightblue_darker.color())
        .child(tray_mark(20.0, T.colors.text_strong.color()))
        .child(ring);
    let strip = row()
        .w_full()
        .h(40.0)
        .px(rem(1.0))
        .gap(rem(1.0))
        .items_center()
        .justify_end()
        .fill(T.colors.surface.color())
        .child(mark)
        .child(clock("Sun"))
        .child(clock("9:41"));
    let point = rise(
        row()
            .w_full()
            .justify_end()
            .px(rem(5.0))
            .py(rem(0.75))
            .child(
                text(format!(
                    "{} {}",
                    if top { "\u{2191}" } else { "\u{2193}" },
                    st::TOUR_WHERE_CLICK
                ))
                .font(fonts::style(Role::Strong))
                .color(T.colors.secondary.color())
                .nowrap(),
            ),
        0.9,
    );
    let mut b = col()
        .key("tour-bar")
        .size(BAR_W, BAR_H)
        .radius(T.radius.card)
        .fill(T.colors.lightblue.color())
        .border(1.0, T.colors.border.color())
        .clip_rounded(T.radius.card)
        .a11y_hidden();
    b = if top {
        b.child(strip).child(point)
    } else {
        b.justify_end().child(point).child(strip)
    };
    b
}

fn heart() -> El {
    el().key("tour-heart")
        .size(104.0, 104.0)
        .radius(T.radius.pill)
        .fill(T.colors.lightblue.color())
        .items_center()
        .justify_center()
        .a11y_hidden()
        .children(emoji(PALETTE[1].id, 52.0).map(El::a11y_hidden))
        .transition(
            Transition::scale(0.4)
                .combined(Transition::opacity())
                .springs(spring(0.7, 0.45)),
        )
        .enter_delay(FIRST_S)
}

/// The look of a tinted chip.
fn chip(key: &str, label: &str) -> El {
    row()
        .px(rem(1.25))
        .py(rem(0.75))
        .gap(rem(0.5))
        .items_center()
        .radius(T.radius.control)
        .fill(T.colors.lightblue.color())
        .key(key.to_string())
        .label(label)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .child(
            text(label.to_string())
                .font(fonts::style(Role::Strong))
                .color(T.colors.secondary.color())
                .nowrap(),
        )
}

/// The tinted chip that opens the sponsorship page.
fn support_chip(dispatch: Dispatch) -> El {
    chip("tour-support", st::SETUP_FOOTER_SUPPORT_LINK)
        .href(Link::Support.url())
        .on_press(go(dispatch, Intent::OpenLink(Link::Support)))
        .child(icon(
            Icons::ExternalLinkAlt,
            rem(0.85),
            T.colors.secondary.color(),
        ))
}

/// The two answers: the same chip twice, neither the default button, so that Return pressed through the guide answers nothing.
fn answers(dispatch: Dispatch) -> El {
    let answer = |key, label, tooltip: &str, yes| {
        chip(key, label)
            .role("button")
            .help(tooltip)
            // Low enough to stay clear of where "Next" was.
            .py(rem(0.5))
            .grow(1.0)
            .flex_basis(0.0)
            .justify_center()
            .on_press(go(dispatch, Intent::AnswerShare(yes)))
    };
    row()
        .key("question-answers")
        .w_full()
        .gap(rem(0.75))
        .child(answer(
            "question-no",
            st::QUESTION_NO,
            st::QUESTION_NO_TOOLTIP,
            false,
        ))
        .child(answer(
            "question-yes",
            st::QUESTION_YES,
            st::QUESTION_YES_TOOLTIP,
            true,
        ))
}

/// Body text a size down, for the rows and the footnote of the question.
fn small(size: f32) -> TextStyle {
    let mut style = fonts::style(Role::Body);
    style.size = size;
    style.lh(size * LINE_HEIGHT_BODY)
}

/// Size of the question's title: it fits on one line, which the guide's titles need not.
const QUESTION_TITLE_PX: f32 = rem(1.7);

/// The question about usage data. To be read, not skimmed: its words have the body colour, not the guide's muted one, and the
/// footnote the lightest grey that is still easy to read on the window.
fn question(dispatch: Dispatch) -> El {
    let hands = row()
        .key("question-emoji")
        .items_center()
        .justify_center()
        .gap(rem(1.25))
        .a11y_hidden()
        .children(
            QUESTION_EMOJI
                .into_iter()
                .filter_map(|(id, size)| decoration(id, size)),
        );
    let mut heading = fonts::style(Role::Title);
    heading.size = QUESTION_TITLE_PX;
    let heading = heading.lh(QUESTION_TITLE_PX * LINE_HEIGHT_TITLE);
    let rows = st::QUESTION_ROWS
        .into_iter()
        .enumerate()
        .map(|(i, (picture, words))| {
            row()
                .key(format!("question-row{i}"))
                .w_full()
                .items_center()
                .gap(rem(0.75))
                .px(rem(1.0))
                .py(rem(0.75))
                .children(decoration(picture, 20.0))
                .child(
                    text(words)
                        .font(small(rem(0.88)))
                        .color(T.colors.text.color())
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                )
        })
        .collect();
    let footnote = text(st::QUESTION_FOOTNOTE)
        .key("question-footnote")
        .font(small(rem(0.82)))
        .color(T.colors.placeholder.color())
        .wrap()
        .align(rune::Align::Center)
        .w_full();
    let policy = flow(
        "question-links",
        &[Seg::Link(
            "question-privacy",
            st::SETTINGS_PRIVACY_LINK,
            Link::Privacy,
        )],
        small(rem(0.88)),
        T.colors.muted.color(),
        T.colors.secondary.color(),
        true,
        dispatch,
    );
    col()
        .w_full()
        .items_center()
        .gap(rem(1.4))
        .child(rise(hands, 0.0))
        .child(
            col()
                .w_full()
                .gap(rem(0.6))
                .child(title(st::QUESTION_TITLE, 0.0).font(heading))
                .child(words(st::QUESTION_LEAD, FIRST_S).color(T.colors.text.color())),
        )
        .child(rise(grouped("question-rows", rows), FIRST_S + STEP_S))
        .child(col().w_full().gap(rem(0.4)).child(footnote).child(policy))
}

fn page(which: Page, dispatch: Dispatch) -> El {
    let c = col().w_full().items_center().gap(rem(1.5));
    match which {
        Page::Welcome => c
            .gap(rem(2.0))
            .child(
                // The title says the name.
                el().key("tour-logo")
                    .a11y_hidden()
                    .child(logo(WELCOME_LOGO_W))
                    .transition(
                        Transition::scale(0.8)
                            .combined(Transition::opacity())
                            .springs(spring(0.7, 0.25)),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(rem(0.8))
                    .child(title(st::TOUR_WELCOME_TITLE, FIRST_S + STEP_S))
                    .child(words(st::TOUR_WELCOME_TEXT, FIRST_S + 2.0 * STEP_S)),
            ),
        Page::What => c
            .child(rise(slide(), 0.0))
            .child(title(st::TOUR_WHAT_TITLE, FIRST_S))
            .child(words(st::TOUR_WHAT_TEXT, FIRST_S + STEP_S)),
        Page::How => c.child(title(st::TOUR_HOW_TITLE, 0.0)).child(steps()),
        Page::Where => {
            let (head, body) = if cfg!(target_os = "macos") {
                (st::TOUR_WHERE_TITLE_MAC, st::TOUR_WHERE_TEXT_MAC)
            } else if cfg!(target_os = "windows") {
                (st::TOUR_WHERE_TITLE_TRAY, st::TOUR_WHERE_TEXT_WINDOWS)
            } else {
                (st::TOUR_WHERE_TITLE_TRAY, st::TOUR_WHERE_TEXT_LINUX)
            };
            c.child(rise(bar(), 0.0))
                .child(title(head, FIRST_S))
                .child(words(body, FIRST_S + STEP_S))
        }
        Page::Support => c
            .child(heart())
            .child(title(st::TOUR_SUPPORT_TITLE, FIRST_S + STEP_S))
            .child(words(st::TOUR_SUPPORT_TEXT, FIRST_S + 2.0 * STEP_S))
            .child(rise(support_chip(dispatch), FIRST_S + 3.0 * STEP_S)),
        Page::Question => question(dispatch),
    }
}

/// A word that can be pressed.
fn plain(key: &str, label: &str, tooltip: &str, intent: Intent, dispatch: Dispatch) -> El {
    feel::quiet(el())
        .key(key.to_string())
        .px(rem(0.75))
        .py(rem(0.35))
        .radius(T.radius.control)
        .role("button")
        .label(label)
        .help(tooltip)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(go(dispatch, intent))
        .child(
            text(label.to_string())
                .font(fonts::style(Role::Body))
                .color(T.colors.muted.color())
                .nowrap()
                .a11y_hidden(),
        )
}

/// The tour, to be put in the window's surface.
pub fn view(s: &State, t: Tour, dispatch: Dispatch) -> El {
    // The question comes after the guide and is not one of its pages: no dots, no way on but an answer.
    let guide = pages(s.support_link, false);
    let asking = s.asking();
    let index = if asking {
        guide.len()
    } else {
        t.index.min(guide.len() - 1)
    };
    let which = if asking { Page::Question } else { guide[index] };
    let last = index + 1 >= guide.len();
    let done = last && !s.tour_pages().contains(&Page::Question);

    // The strip drags the window, as the tab bar does elsewhere; the traffic lights are at its left.
    let mut top = row()
        .key("tour-top")
        .w_full()
        .h(tabs::BAR_TOP + tabs::BAR_HEIGHT + rem(0.5))
        .px(rem(0.5))
        .items_center()
        .justify_end()
        .window_drag();
    if !last {
        top = top.child(plain(
            "tour-skip",
            st::TOUR_SKIP,
            st::TOUR_SKIP_TOOLTIP,
            Intent::SkipTour,
            dispatch,
        ));
    }

    let mut middle = col()
        .key("tour-middle")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_center()
        .px(rem(1.75))
        .clip_x();
    // The question hangs from the top, which keeps its link clear of where "Next" was.
    middle = if asking {
        middle.pt(rem(1.25))
    } else {
        middle.justify_center()
    };
    if t.revealed {
        let from = if t.backwards { -PAGE_SLIDE } else { PAGE_SLIDE };
        middle = middle.child(
            page(which, dispatch)
                .key(format!("tour-page{index}"))
                // In from the side of the step; the page before only fades, so it never travels against it.
                .transition(Transition::asymmetric(
                    Transition::offset(from, 0.0)
                        .combined(Transition::opacity())
                        .springs(spring(0.4, 0.0)),
                    Transition::opacity(),
                )),
        );
    }

    let mut dots =
        row()
            .key("tour-dots")
            .gap(8.0)
            .label(format!("Page {} of {}", index + 1, guide.len()));
    for i in 0..guide.len() {
        let on = i == index;
        dots = dots.child(
            el().key(format!("tour-dot{i}"))
                .h(7.0)
                .animated_width(if on { 20.0 } else { 7.0 }, Spring::new(0.35, 0.15))
                .radius(T.radius.pill)
                .fill(if on {
                    T.colors.secondary.color()
                } else {
                    T.colors.border.color()
                }),
        );
    }

    let next = pill_button(
        "tour-next",
        PillVariant::Primary,
        if done { st::TOUR_DONE } else { st::TOUR_NEXT },
        None,
        true,
        go(dispatch, Intent::TourNext),
    )
    .help(if done {
        st::TOUR_DONE_TOOLTIP
    } else {
        st::TOUR_NEXT_TOOLTIP
    })
    .w_full()
    .justify_center()
    .default_button();

    // The slot keeps its height on the first page, so the button does not move.
    let mut back = row().w_full().h(BACK_SLOT).justify_center();
    if index > 0 {
        back = back.child(plain(
            "tour-back",
            st::TOUR_BACK,
            st::TOUR_BACK_TOOLTIP,
            Intent::TourBack,
            dispatch,
        ));
    }

    let foot = col()
        .key("tour-foot")
        .w_full()
        .items_center()
        .gap(FOOT_GAP)
        .px(rem(1.75))
        .pb(rem(0.9));
    let foot = if asking {
        // Where "Back" was, clear of the guide's button above it: a double-click on "Next" must not answer.
        foot.child(answers(dispatch))
    } else {
        foot.child(dots).child(next).child(back)
    };

    col()
        .key("tour")
        .w_full()
        .h_full()
        .child(top)
        .child(middle)
        .child(foot)
}
