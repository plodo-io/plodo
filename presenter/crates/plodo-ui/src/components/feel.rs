//! How a pressable thing answers: it tints or brightens under the pointer and gives way while held. Every control takes
//! one of the three. Rune keeps it still under Reduce Motion; the tints stay.

use rune::{Color, El};

use super::glass::ink;

/// How far a control gives way while held.
const GIVE: f32 = 0.96;

fn tint(strength: u8) -> Color {
    ink((0, 0, 60, strength), (255, 255, 255, strength + 6))
}

/// A thing with a fill of its own: a button, a chip, a tile.
pub fn filled(e: El) -> El {
    let lift = if crate::theme::dark() { 1.12 } else { 0.96 };
    e.press_scale(GIVE).hover_brightness(lift)
}

/// The one main button of a screen: it rises towards the pointer and lightens.
pub fn primary(e: El) -> El {
    // A step lighter than the accent in either appearance, still dark enough for white words.
    let lighter = Color::srgba_u8(70, 70, 232, 255);
    e.press_scale(GIVE)
        .hover_scale(1.03)
        .hover_fill(lighter)
        .hover_border(lighter)
}

/// Words or an icon alone: the fill appears under the pointer.
pub fn quiet(e: El) -> El {
    e.press_scale(GIVE)
        .hover_fill(tint(10))
        .press_fill(tint(20))
}

/// A whole row of a list: it tints and keeps its size.
pub fn list_item(e: El) -> El {
    e.radius(crate::theme::T.radius.card)
        .hover_fill(tint(8))
        .press_fill(tint(20))
}
