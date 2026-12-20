//! The four embedded fonts, their registration with Rune, and the text style of each type-scale role.

use rune::tok::{Family, TextStyle};

use crate::theme::{self, rem, type_px};

pub const QUICKSAND_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Quicksand-Regular.ttf");
pub const QUICKSAND_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Quicksand-Bold.ttf");
pub const COURIER_PRIME_REGULAR: &[u8] =
    include_bytes!("../../../assets/fonts/CourierPrime-Regular.ttf");
pub const COURIER_PRIME_BOLD: &[u8] = include_bytes!("../../../assets/fonts/CourierPrime-Bold.ttf");

/// For `AppSpec { fonts: FONTS, .. }`: Rune registers these at start-up.
pub const FONTS: &[&[u8]] = &[
    QUICKSAND_REGULAR,
    QUICKSAND_BOLD,
    COURIER_PRIME_REGULAR,
    COURIER_PRIME_BOLD,
];

/// Family names the files register under (checked by the `theme_fonts_*` tests).
pub const QUICKSAND: &str = "Quicksand";
pub const COURIER_PRIME: &str = "Courier Prime";

/// `AppSpec::families` pair: sans slot, mono slot.
pub const FAMILIES: (&str, &str) = (QUICKSAND, COURIER_PRIME);

/// Registers the four fonts at run time (windowless tests, or an app that does not use `AppSpec::fonts`).
/// Returns the registered family names in registration order.
pub fn register(tx: &mut rune::Tx) -> Vec<String> {
    FONTS
        .iter()
        .flat_map(|bytes| tx.add_static_font(bytes))
        .collect()
}

/// One entry of the type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Body text, 14.667 px, line height 1.5.
    Body,
    /// `.title` / `.title.is-3`, 2 rem, bold face.
    Title,
    /// `.subtitle`, 1.25 rem.
    Subtitle,
    /// `.title.is-5`, 1.25 rem, bold face.
    Title5,
    /// `.heading` (RATE / TOTAL): about 11 px, 1 px letter spacing; the caller upper-cases.
    Heading,
    /// Tag and footnote, 0.75 rem.
    Tag,
    /// Session tag and the `/m` unit, 0.7 rem.
    SessionTag,
    /// Large button label, 1.5 rem.
    ButtonLarge,
    /// Session id in the button group: Courier Prime Bold, body size.
    MonoId,
}

/// The text style for `role`. Colour is not part of a style; read it from `theme::T`.
pub const fn style(role: Role) -> TextStyle {
    let quick = Family::Named(QUICKSAND);
    match role {
        Role::Body => sized(
            type_px(rem(1.0), 0.0),
            400.0,
            quick,
            theme::LINE_HEIGHT_BODY,
        ),
        Role::Title => sized(
            type_px(rem(2.0), 0.0),
            700.0,
            quick,
            theme::LINE_HEIGHT_TITLE,
        ),
        Role::Subtitle => sized(
            type_px(rem(1.25), 0.0),
            400.0,
            quick,
            theme::LINE_HEIGHT_SUBTITLE,
        ),
        Role::Title5 => sized(
            type_px(rem(1.25), 0.0),
            700.0,
            quick,
            theme::LINE_HEIGHT_TITLE,
        ),
        Role::Heading => TextStyle::new(type_px(theme::HEADING_PX, SMALL_FLOOR_PX), 400.0)
            .family(quick)
            .tracking(1.0)
            .lh(type_px(theme::HEADING_PX, SMALL_FLOOR_PX) * theme::LINE_HEIGHT_BODY),
        // Bulma 0.7.5 generic.sass: `body { line-height: 1.5 }`, which every text without its own line height inherits.
        Role::Tag => sized(
            type_px(rem(0.75), SMALL_FLOOR_PX),
            400.0,
            quick,
            theme::LINE_HEIGHT_BODY,
        ),
        Role::SessionTag => TextStyle::new(type_px(rem(0.7), SMALL_FLOOR_PX), 400.0)
            .family(Family::Named(COURIER_PRIME)),
        Role::ButtonLarge => TextStyle::new(type_px(rem(1.5), 0.0), 400.0).family(quick),
        Role::MonoId => {
            TextStyle::new(type_px(rem(1.0), 0.0), 700.0).family(Family::Named(COURIER_PRIME))
        }
    }
}

/// Smallest text size on macOS (px = pt): the system's small control size is 11 pt, the footnote 10 pt.
const SMALL_FLOOR_PX: f32 = 10.5;

const fn sized(px: f32, weight: f32, family: Family, line_height: f32) -> TextStyle {
    TextStyle::new(px, weight)
        .family(family)
        .lh(px * line_height)
}
