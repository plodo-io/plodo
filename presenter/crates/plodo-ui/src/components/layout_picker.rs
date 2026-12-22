//! The layout picker of the settings: four small tiles, each a miniature screen with the area the reactions use lit up.
//! One of them is selected; arrow keys move between them like radio buttons.

use plodo_core::layout::Layout;
use rune::{Color, El, Tx, col, el, row, text};

use super::dropdown::focus_ring;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Size of a miniature screen in points (16:10).
const W: f32 = 64.0;
const H: f32 = 40.0;
/// Width of a tile: the same for all, so the labels do not push them about.
const TILE_W: f32 = 84.0;
/// Depth of the bands of the all-sides miniature.
const BAND: f32 = 6.0;

/// The areas of `layout` as `(x, y, w, h)` on the miniature.
pub fn zones(layout: Layout) -> Vec<(f32, f32, f32, f32)> {
    match layout {
        Layout::BottomRight => vec![(W * 2.0 / 3.0, H * 2.0 / 3.0, W / 3.0, H / 3.0)],
        Layout::BottomLeft => vec![(0.0, H * 2.0 / 3.0, W / 3.0, H / 3.0)],
        Layout::FullWidth => vec![(0.0, H * 0.8, W, H * 0.2)],
        Layout::AllSides => vec![
            (0.0, 0.0, W, BAND),
            (0.0, H - BAND, W, BAND),
            (0.0, BAND, BAND, H - 2.0 * BAND),
            (W - BAND, BAND, BAND, H - 2.0 * BAND),
        ],
    }
}

fn miniature(layout: Layout) -> El {
    let mut screen = el()
        .size(W, H)
        .radius(5.0)
        .clip_rounded(5.0)
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [
                (0.0, Color::srgba_u8(42, 58, 138, 255)),
                (1.0, Color::srgba_u8(27, 20, 100, 255)),
            ],
        );
    for (x, y, w, h) in zones(layout) {
        screen = screen.child(
            el().absolute(x, y)
                .size(w, h)
                .fill(Color::srgba_u8(111, 208, 255, 220)),
        );
    }
    screen
}

fn tile<S: 'static>(
    key: &str,
    layout: Layout,
    selected: bool,
    on_pick: impl Fn(&mut S, &mut Tx, Layout) + 'static,
) -> El {
    let mut style = fonts::style(Role::Tag);
    if selected {
        style.weight = 700.0;
    }
    let label_color = if selected {
        T.colors.primary.color()
    } else {
        T.colors.muted.color()
    };
    let ring = if selected {
        T.colors.secondary.color()
    } else {
        T.colors.border.color()
    };
    let frame = el()
        .radius(7.0)
        .px(if selected { 2.0 } else { 1.0 })
        .py(if selected { 2.0 } else { 1.0 })
        .fill(ring)
        .child(miniature(layout));
    let label = text(layout.label().to_string())
        .font(style)
        .color(label_color)
        .nowrap();
    focus_ring(
        col()
            .key(format!("{key}-{}", layout.index()))
            .role("radio")
            .label(layout.describe())
            .help(layout.describe())
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .w(TILE_W)
            .items_center()
            .gap(rem(0.3))
            .child(frame)
            .child(label)
            .on_press(move |s: &mut S, tx: &mut Tx| on_pick(s, tx, layout)),
    )
}

/// The picker: one tile per layout, `selected` marked. `key` names it; the tiles are `{key}-0` to `{key}-3`.
pub fn layout_picker<S: 'static>(
    key: &str,
    selected: Layout,
    on_pick: impl Fn(&mut S, &mut Tx, Layout) + Clone + 'static,
) -> El {
    let mut r = row()
        .key(key.to_string())
        .role("radiogroup")
        .label("Reaction layout")
        .w_full()
        .justify_around()
        .focus_group();
    for layout in Layout::ALL {
        r = r.child(tile(key, layout, layout == selected, on_pick.clone()));
    }
    r
}
