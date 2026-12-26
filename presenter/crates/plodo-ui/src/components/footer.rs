//! Footer: logo at the left, status pill at the right (`MainLayout.vue:7-20`, 06 section 6.9).

use rune::{El, el, row};

use super::glint;
use crate::theme::T;

/// Logo width in px (`<img width="50px">`).
const LOGO_W: f32 = 50.0;
/// Height of the footer in px, and its gap to the window's edges (none: it runs edge to edge).
pub const FOOTER_HEIGHT: f32 = 40.0;
pub const FOOTER_MARGIN: f32 = 0.0;

/// The footer: the bottom strip of the window, logo at the left and the status pill at the right (HIG: a bottom bar holds
/// only a little information about the window's content, never a critical action). It has no fill and no hairline of its
/// own (owner decision, 2026-12-26): it shows the window's colour. Nothing can show through it, because the scrolling
/// content is clipped above it (`screens::root`). `key` names the strip; `logo` is the ready logo element (scaled to
/// 50 px wide by the footer); `pill` is the status pill element built by `pill::status_pill`. `reduced` is kept for the
/// caller's symmetry with the glass bars. The caller pins it to the bottom.
pub fn footer(key: &str, logo: El, pill: El, _reduced: bool) -> El {
    row()
        .key(key.to_string())
        .w_full()
        .h(FOOTER_HEIGHT)
        .px(T.space.footer_x)
        .items_center()
        .justify_between()
        .child(el().key(format!("{key}-logo")).w(LOGO_W).child(glint::over(
            logo,
            LOGO_W,
            LOGO_W / crate::components::icon::LOGO_ASPECT,
        )))
        .child(el().key(format!("{key}-pill")).child(pill))
}

#[cfg(test)]
mod tests {}
