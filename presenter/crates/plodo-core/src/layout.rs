//! Where on the screen the reactions are shown, and the colour of the glow where they enter.
//!
//! The presentation comes first: every layout keeps the emoji in a band at the edge of the screen and never lets them climb into the
//! middle of the slide. The bands, as shares of the screen:
//!
//! ```text
//! BottomRight   right third of the width, lower third of the height
//! BottomLeft    left third of the width, lower third of the height
//! FullWidth     the whole width, lower fifth of the height
//! AllSides      a band along every edge, a sixth of the shorter side deep, the emoji drifting inward
//! ```

use serde::{Deserialize, Serialize};

use crate::emoji::strip_vs16;

/// How the reactions are laid out on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// From the bottom right (the original look).
    #[default]
    BottomRight,
    /// From the bottom left.
    BottomLeft,
    /// Along the whole bottom edge.
    FullWidth,
    /// From all four edges.
    AllSides,
}

impl Layout {
    /// The four layouts, in the order of the selector.
    pub const ALL: [Layout; 4] = [
        Layout::BottomRight,
        Layout::BottomLeft,
        Layout::FullWidth,
        Layout::AllSides,
    ];

    /// The name under the tile of the selector.
    pub const fn label(self) -> &'static str {
        match self {
            Layout::BottomRight => "Bottom right",
            Layout::BottomLeft => "Bottom left",
            Layout::FullWidth => "Full width",
            Layout::AllSides => "All sides",
        }
    }

    /// One sentence for the tooltip and the screen reader.
    pub const fn describe(self) -> &'static str {
        match self {
            Layout::BottomRight => "Reactions float up from the bottom right",
            Layout::BottomLeft => "Reactions float up from the bottom left",
            Layout::FullWidth => "Reactions float up along the whole bottom edge",
            Layout::AllSides => "Reactions float in from all four sides",
        }
    }

    /// Position in [`Layout::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Layout::BottomRight => 0,
            Layout::BottomLeft => 1,
            Layout::FullWidth => 2,
            Layout::AllSides => 3,
        }
    }
}

/// The colour a reaction glows in where it enters: the emoji's own main colour (by the palette of vote emoji), or a soft blue for
/// any other emoji.
pub fn glow_rgb(emoji: &str) -> (u8, u8, u8) {
    match strip_vs16(emoji).as_str() {
        "\u{1F600}" => (255, 196, 40), // smile: yellow
        "\u{1F621}" => (240, 80, 40),  // pouting: red-orange
        "\u{2764}" => (240, 40, 70),   // love: red
        "\u{1F44D}" => (255, 190, 50), // like: yellow
        "\u{1F44E}" => (255, 170, 50), // dislike: amber
        "\u{2615}" => (255, 135, 40),  // coffee: warm orange
        "\u{1F4A9}" => (255, 112, 70), // poo: coral (brown glows like dirt)
        "\u{1F985}" => (40, 200, 235), // eagle: sky blue
        _ => (90, 140, 255),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emoji::PALETTE;

    #[test]
    fn layouts_are_four_distinct_with_labels_and_indices() {
        assert_eq!(Layout::ALL.len(), 4);
        for (i, l) in Layout::ALL.iter().enumerate() {
            assert_eq!(l.index(), i);
            assert!(!l.label().is_empty());
        }
        assert_eq!(
            Layout::default(),
            Layout::BottomRight,
            "today's look is the default"
        );
    }

    #[test]
    fn layouts_are_stored_by_name() {
        assert_eq!(
            serde_json::to_string(&Layout::FullWidth).unwrap(),
            "\"full-width\""
        );
        for l in Layout::ALL {
            let s = serde_json::to_string(&l).unwrap();
            assert_eq!(serde_json::from_str::<Layout>(&s).unwrap(), l);
        }
        assert!(serde_json::from_str::<Layout>("\"sideways\"").is_err());
    }

    #[test]
    fn every_palette_emoji_glows_in_its_own_colour_and_others_in_blue() {
        let mut seen = std::collections::HashSet::new();
        for e in PALETTE {
            assert_ne!(
                glow_rgb(e.id),
                (90, 140, 255),
                "{} has a colour of its own",
                e.name
            );
            seen.insert(glow_rgb(e.id));
        }
        assert!(seen.len() >= 5, "the colours differ: {seen:?}");
        assert_eq!(glow_rgb("\u{1F389}"), (90, 140, 255));
        assert_eq!(
            glow_rgb("\u{2764}"),
            glow_rgb("\u{2764}\u{FE0F}"),
            "with or without the variation selector"
        );
    }
}
