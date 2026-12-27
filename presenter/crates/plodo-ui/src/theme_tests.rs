//! Tests of the tokens: what has to stay readable, and what has to stay grey.

use crate::components::tabs::SELECTED_DARK;
use crate::theme::{Rgba, T, set_dark};

/// WCAG relative luminance.
fn luminance(c: Rgba) -> f32 {
    let channel = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
}

/// WCAG contrast ratio of two opaque colours.
fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn a_placeholder_is_readable_on_a_card_in_light_and_dark() {
    for dark in [false, true] {
        set_dark(dark);
        let ratio = contrast(T.colors.placeholder.resolved(), T.colors.surface.resolved());
        assert!(ratio >= 4.5, "dark {dark}: {ratio}");
    }
    set_dark(false);
}

/// Dark backgrounds are the system's neutral greys, never a tint of the brand blue (owner).
#[test]
fn the_dark_backgrounds_are_grey_and_the_text_on_them_readable() {
    let neutral = |c: Rgba| c.r.abs_diff(c.g) <= 6 && c.b.abs_diff(c.r) <= 6;
    set_dark(true);
    let (r, g, b, a) = SELECTED_DARK;
    let tab = Rgba { r, g, b, a };
    assert_eq!(a, 255);
    for (name, fill) in [
        ("surface", T.colors.surface.resolved()),
        ("window", T.colors.bg.resolved()),
        ("border", T.colors.border.resolved()),
        ("selected tab", tab),
    ] {
        assert!(neutral(fill), "{name}: {} {} {}", fill.r, fill.g, fill.b);
    }
    for fill in [T.colors.surface.resolved(), tab] {
        let ratio = contrast(T.colors.text_strong.resolved(), fill);
        assert!(ratio >= 4.5, "{ratio}");
    }
    set_dark(false);
}
