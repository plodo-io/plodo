//! Setup screen: title, the reactions to pick from (all of them on screen, up to three), "Start session", the terms
//! line and two small links.

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, Link, MAX_OPTIONS, State};
use plodo_core::emoji::PALETTE;
use rune::{Cx, El, col, el, row, text};

use super::{Dispatch, Seg, flow, go};
use crate::components::button::{PillVariant, pill_button};
use crate::components::emoji::emoji;
use crate::components::glass;
use crate::components::icon::{Icons, icon};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Emoji size in a tile, and the tile's side.
const EMOJI_PX: f32 = 40.0;
const TILE: f32 = 70.0;
const TILE_GAP: f32 = 10.0;
/// Tiles in a row: the eight make two rows.
const COLUMNS: f32 = 4.0;
/// The number on a picked tile.
const BADGE: f32 = 20.0;
/// The play glyph of Start session: the font size of a large button (`is-large`, 1.5 rem).
const START_ICON_PX: f32 = rem(1.5);

/// The reaction `i` of the palette. Press to pick it, press again to drop it; a picked one shows its place in the
/// order the audience sees. With three picked the others wait.
fn tile(s: &State, i: usize, dispatch: Dispatch) -> El {
    let e = &PALETTE[i];
    let slots = s.setup.slots();
    let picked = slots.iter().position(|p| *p == Some(i));
    let free = slots.iter().position(Option::is_none);
    let tooltip = match (picked, free) {
        (Some(_), _) => st::SLOT_REMOVE_TOOLTIP,
        (None, Some(_)) => st::SLOT_CHOOSE_TOOLTIP,
        (None, None) => st::SLOT_FULL_TOOLTIP,
    };
    let mut t = el()
        .key(format!("setup-emoji{i}"))
        .role("checkbox")
        .label(e.name)
        .checked(picked.is_some())
        .help(tooltip)
        .size(TILE, TILE)
        .radius(T.radius.tile)
        .items_center()
        .justify_center()
        .fill(T.colors.surface.color())
        .border(T.control.border, T.colors.border.color())
        .child(
            emoji(e.id, EMOJI_PX)
                .unwrap_or_else(|| el().size(EMOJI_PX, EMOJI_PX))
                .a11y_hidden(),
        );
    if let Some(n) = picked {
        t = t
            .fill(glass::ink((0, 0, 205, 30), (195, 211, 255, 52)))
            .border(2.0, T.colors.primary.color())
            .child(
                el().key(format!("setup-order{i}"))
                    .pin(None, Some(-6.0), Some(-6.0), None)
                    .size(BADGE, BADGE)
                    .radius(T.radius.pill)
                    .fill(T.colors.secondary.color())
                    .items_center()
                    .justify_center()
                    .a11y_hidden()
                    .child(
                        text((n + 1).to_string())
                            .font(fonts::style(Role::Tag))
                            .color(T.colors.surface.color()),
                    ),
            );
    }
    let intent = match (picked, free) {
        (Some(slot), _) => Some(Intent::PressSlot(slot)),
        (None, Some(slot)) => Some(Intent::ChooseEmoji {
            slot,
            id: e.id.to_string(),
        }),
        (None, None) => None,
    };
    match intent {
        Some(intent) => t
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, T.colors.focus_ring.color())
            .on_press(go(dispatch, intent)),
        None => t.disabled(true).layer_opacity(T.control.disabled_opacity),
    }
}

/// The setup screen.
/// The last line: the site, after the sponsorship link where the build may show one.
fn site_links(support: bool) -> Vec<Seg<'static>> {
    let mut line = Vec::new();
    if support {
        line.push(Seg::Link(
            "setup-link-support",
            st::SETUP_FOOTER_SUPPORT_LINK,
            Link::Support,
        ));
        line.push(Seg::Words(" · "));
    }
    line.push(Seg::Link(
        "setup-link-site",
        st::SETUP_FOOTER_SITE_LINK,
        Link::Site,
    ));
    line
}

pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let mut grid = row()
        .key("setup-grid")
        .w(COLUMNS * TILE + (COLUMNS - 1.0) * TILE_GAP)
        .flex_wrap()
        .gaps(TILE_GAP, TILE_GAP)
        .mb(rem(0.75));
    for i in 0..PALETTE.len() {
        grid = grid.child(tile(s, i, dispatch));
    }

    let start = pill_button(
        "setup-start",
        PillVariant::Primary,
        if s.is_starting() {
            st::SETUP_STARTING
        } else {
            st::SETUP_START
        },
        // `<b-icon icon="play" size="is-small">` in a large button: the glyph takes the button's font size (Buefy gives
        // the `fas` pack no size class for `is-small`), in the 1.5em box of `button.rs`.
        Some(icon(
            Icons::Play,
            START_ICON_PX,
            if s.can_start() {
                rune::Color::WHITE
            } else {
                T.colors.footnote.color()
            },
        )),
        s.can_start(),
        go(dispatch, Intent::Start),
    )
    .help(if s.can_start() {
        st::START_TOOLTIP
    } else {
        st::START_DISABLED_TOOLTIP
    });
    let start = if s.can_start() {
        start.default_button()
    } else {
        start
    };

    let tag = fonts::style(Role::Tag);
    let foot = |key: &str, segs: &[Seg]| {
        flow(
            key,
            segs,
            tag,
            T.colors.footnote.color(),
            T.colors.muted.color(),
            true,
            dispatch,
        )
    };
    let count = format!("{} of {MAX_OPTIONS}", s.setup.chosen_count());

    col()
        .key("setup")
        .w_full()
        // Centred between the bars when the content is shorter than the window.
        .min_h(super::content_height(cx))
        .justify_center()
        .items_center()
        .child(
            text(st::SETUP_TITLE.to_string())
                .key("setup-title")
                .font(fonts::style(Role::Title))
                .color(T.colors.text_strong.color())
                .wrap()
                .align(rune::Align::Center)
                .w_full()
                .mb(rem(0.25)),
        )
        .child(
            text(st::SETUP_SUBTITLE.to_string())
                .key("setup-subtitle")
                .font(fonts::style(Role::Body))
                .color(T.colors.muted.color())
                .wrap()
                .align(rune::Align::Center)
                .w_full()
                .mb(rem(1.5)),
        )
        .child(grid)
        .child(
            text(count)
                .key("setup-count")
                .font(tag)
                .color(T.colors.muted.color())
                .mb(rem(1.5)),
        )
        .child(start)
        .child(col().w_full().items_center().pt(rem(0.75)).child(foot(
            "setup-foot3",
            &[
                Seg::Words(st::SETUP_TERMS_BEFORE),
                Seg::Link("setup-link-terms", st::SETUP_TERMS_LINK, Link::Terms),
            ],
        )))
        .child(
            col()
                .w_full()
                .items_center()
                .pt(rem(2.0))
                .child(foot("setup-foot1", &site_links(s.support_link))),
        )
}
