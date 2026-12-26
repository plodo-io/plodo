//! Grouped list: a white rounded section whose rows are separated by inset hairlines (the macOS and iOS settings-form
//! pattern). The content layer: opaque, no glass.

use rune::{El, Shadow, col, el, row};

use super::glass::ink;

use crate::theme::{T, rem};

/// Minimum height of a row in px (the system's regular control row).
pub const ROW_HEIGHT: f32 = 48.0;

/// One row: `left` and `right` at the two ends, vertically centred.
pub fn list_row(left: El, right: El) -> El {
    row()
        .w_full()
        .min_h(ROW_HEIGHT)
        .px(rem(1.0))
        .py(rem(0.35))
        .items_center()
        .justify_between()
        .gap(rem(0.75))
        .child(left)
        .child(right)
}

/// The section: `rows` in a card, with a hairline inset from the left between neighbours. `key` names it.
pub fn grouped(key: &str, rows: Vec<El>) -> El {
    let mut c = col()
        .key(key.to_string())
        .w_full()
        .fill(T.colors.surface.color())
        .radius(T.radius.card)
        .continuous_corners()
        .border(1.0, ink((60, 60, 90, 22), (255, 255, 255, 22)))
        .box_shadow(Shadow {
            x: 0.0,
            y: 4.0,
            blur: 16.0,
            spread: -4.0,
            color: ink((27, 20, 100, 28), (0, 0, 0, 110)),
            inset: false,
        });
    let n = rows.len();
    for (i, r) in rows.into_iter().enumerate() {
        c = c.child(r);
        if i + 1 < n {
            c = c.child(
                el().w_full().h(1.0).pl(rem(1.0)).child(
                    el().w_full()
                        .h(1.0)
                        .fill(ink((60, 60, 90, 26), (255, 255, 255, 26))),
                ),
            );
        }
    }
    c
}

/// A plain card with a little padding, for content that is not a list of rows.
pub fn card(key: &str) -> El {
    grouped(key, Vec::new()).px(rem(0.9)).py(rem(0.6))
}

/// A row that holds one block of content (a paragraph) with the list's padding.
pub fn list_block(child: El) -> El {
    col().w_full().px(rem(1.0)).py(rem(0.75)).child(child)
}

/// The caption above a section: small, semibold, secondary, a little inset like the card's rows.
pub fn section_header(key: &str, title: &str) -> El {
    let mut style = crate::fonts::style(crate::fonts::Role::Tag);
    style.weight = 700.0;
    rune::text(title.to_string())
        .key(key.to_string())
        .role("heading")
        .font(style)
        .color(T.colors.muted.color())
        .nowrap()
        .ml(rem(1.0))
        .mb(rem(0.4))
        .mt(rem(1.25))
}
