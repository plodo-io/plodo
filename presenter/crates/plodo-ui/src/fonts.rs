//! The four embedded fonts, their registration with Rune, and the text style of each type-scale role.

use rune::tok::{Family, TextStyle};

use crate::theme::{self, rem};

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
    /// Body text that stands out.
    Strong,
    /// The session code while the room joins, and after.
    Code,
    CodeSmall,
    /// The number of the last minute.
    Hero,
}

/// The system's own font, for body text (the visual identity keeps Quicksand for headings).
const UI: Family = Family::Named(
    "system-ui, -apple-system, .AppleSystemUIFont, Helvetica Neue, Segoe UI, Cantarell",
);

/// The text style for `role`. Colour is not part of a style; read it from `theme::T`.
pub const fn style(role: Role) -> TextStyle {
    let quick = Family::Named(QUICKSAND);
    match role {
        Role::Body => TextStyle::new(rem(0.95), 400.0)
            .family(UI)
            .lh(rem(0.95) * theme::LINE_HEIGHT_BODY),
        Role::Strong => TextStyle::new(rem(0.95), 600.0)
            .family(UI)
            .lh(rem(0.95) * theme::LINE_HEIGHT_BODY),
        Role::Title => TextStyle::new(rem(2.0), 700.0)
            .family(quick)
            .lh(rem(2.0) * theme::LINE_HEIGHT_TITLE),
        Role::Subtitle => TextStyle::new(rem(1.1), 400.0)
            .family(UI)
            .lh(rem(1.1) * theme::LINE_HEIGHT_SUBTITLE),
        Role::Title5 => TextStyle::new(rem(1.25), 700.0)
            .family(quick)
            .lh(rem(1.25) * theme::LINE_HEIGHT_TITLE),
        Role::Hero => TextStyle::new(rem(3.5), 700.0)
            .family(quick)
            .lh(rem(3.5) * 1.1),
        Role::Code => TextStyle::new(rem(3.0), 700.0)
            .family(Family::SystemMono)
            .lh(rem(3.0) * 1.2),
        Role::CodeSmall => TextStyle::new(rem(1.6), 700.0)
            .family(Family::SystemMono)
            .lh(rem(1.6) * 1.2),
        Role::Heading => TextStyle::new(theme::HEADING_PX, 400.0)
            .family(UI)
            .tracking(1.0)
            .lh(theme::HEADING_PX * theme::LINE_HEIGHT_BODY),
        // Bulma 0.7.5 generic.sass: `body { line-height: 1.5 }`, which every text without its own line height inherits.
        Role::Tag => TextStyle::new(rem(0.78), 400.0)
            .family(UI)
            .lh(rem(0.78) * theme::LINE_HEIGHT_BODY),
        Role::SessionTag => TextStyle::new(rem(0.7), 400.0).family(Family::Named(COURIER_PRIME)),
        Role::ButtonLarge => TextStyle::new(rem(1.25), 600.0).family(UI),
        Role::MonoId => TextStyle::new(rem(1.0), 700.0).family(Family::Named(COURIER_PRIME)),
    }
}
