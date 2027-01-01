//! The floating card that shows the join code to the room: the code as large as the card allows, with the address and the
//! session id under it. No title bar and no frame: white with rounded corners in light and dark, so that a phone reads it,
//! dragged by any part of itself, closed with the × in its corner.

use plodo_core::app::{Intent, State, strings};
use rune::{Cx, El, Family, ResizeEdge, TextStyle, col, el, text};

use super::{Dispatch, go};
use crate::components::qr::qr_picture;
use crate::components::{feel, glint};
use crate::fonts;
use crate::theme::T;

/// Corner radius of the card, in points (the macOS window clips to the same).
pub const RADIUS: f32 = 24.0;
/// The card's ink, whatever the appearance: it is always white.
const INK: u32 = 0x11_11_14;
const GREY: u32 = 0x6b_6b_70;
/// Side of the corner that resizes (Windows and Linux; macOS resizes a frameless window by its edges itself).
const GRIP: f32 = 18.0;

/// The window's content. Without a session there is nothing to show (the window is closed then).
pub fn join_window(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let (w, h) = cx.window_size();
    // The words grow with the card, so that the id can be typed from the back of the room.
    let k = (w / 360.0).min(h / 440.0).clamp(0.6, 3.0);
    let mut card = col()
        .key("join-window")
        .size(w, h)
        .items_center()
        .justify_center()
        .gap(4.0 * k)
        .radius(RADIUS)
        .fill(rune::Color::WHITE)
        .clip_rounded(RADIUS)
        .window_drag();
    glint::set_reduced(cx.is_reduced_motion());
    let (Some(id), Some(url)) = (s.session().map(|x| x.id.clone()), s.join_url()) else {
        return card;
    };
    let side = (w - 40.0 * k).min(h - 120.0 * k).max(0.0);
    let line = |words: String, size: f32, family: Family, weight: f32, colour: u32| {
        text(words)
            .font(TextStyle::new(size, weight).family(family).lh(size * 1.25))
            .color(rune::Color::srgb(colour))
            .nowrap()
    };
    let ui = fonts::style(fonts::Role::Body).family;
    card = card
        .child(
            el().size(side, side)
                .key("join-window-qr")
                .child(qr_picture(&url).size(side, side)),
        )
        .child(line(
            format!("Scan to react \u{00B7} {}", s.site_name()),
            15.0 * k,
            ui,
            400.0,
            GREY,
        ))
        .child(line(id, 34.0 * k, Family::SystemMono, 700.0, INK));
    // The card is white in both appearances, so the tints under the pointer are its own: the theme's are white in dark.
    let close = feel::quiet(el())
        .hover_fill(rune::Color::srgba_u8(0, 0, 60, 15))
        .press_fill(rune::Color::srgba_u8(0, 0, 60, 30))
        .key("join-window-close")
        .pin(Some(10.0), Some(10.0), None, None)
        .size(28.0, 28.0)
        .items_center()
        .justify_center()
        .radius(14.0)
        .role("button")
        .label(strings::JOIN_HIDE)
        .help(strings::JOIN_HIDE_TOOLTIP)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(go(dispatch, Intent::ToggleJoinWindow))
        .child(line("\u{00D7}".into(), 20.0, ui, 400.0, GREY).a11y_hidden());
    let grip = el()
        .pin(None, None, Some(0.0), Some(0.0))
        .size(GRIP, GRIP)
        .window_resize(ResizeEdge::SouthEast);
    if !cx.is_reduced_motion() {
        card = card.child(glint::card_band(w, h));
    }
    card.child(close).child(grip)
}
