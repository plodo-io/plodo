//! The palette of eight vote emoji and their Twemoji asset ids.

/// U+FE0F VARIATION SELECTOR-16.
pub const VS16: char = '\u{FE0F}';

/// One palette entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteEmoji {
    /// Option id exactly as the old app sends it (U+FE0F included where it has one).
    pub id: &'static str,
    /// English name.
    pub name: &'static str,
    /// Lowercase hex codepoints without U+FE0F (Twemoji file stem).
    pub asset_id: &'static str,
}

/// Palette order and names: what an audience says to a talk.
pub const PALETTE: [PaletteEmoji; 8] = [
    PaletteEmoji {
        id: "\u{1F44D}",
        name: "Like",
        asset_id: "1f44d",
    },
    PaletteEmoji {
        id: "\u{2764}\u{FE0F}",
        name: "Love",
        asset_id: "2764",
    },
    PaletteEmoji {
        id: "\u{1F44F}",
        name: "Applause",
        asset_id: "1f44f",
    },
    PaletteEmoji {
        id: "\u{1F389}",
        name: "Celebrate",
        asset_id: "1f389",
    },
    PaletteEmoji {
        id: "\u{1F602}",
        name: "Funny",
        asset_id: "1f602",
    },
    PaletteEmoji {
        id: "\u{1F92F}",
        name: "Mind blown",
        asset_id: "1f92f",
    },
    PaletteEmoji {
        id: "\u{1F914}",
        name: "Thinking",
        asset_id: "1f914",
    },
    PaletteEmoji {
        id: "\u{1F44E}",
        name: "Dislike",
        asset_id: "1f44e",
    },
];

/// Removes every U+FE0F, for comparing emoji strings.
pub fn strip_vs16(s: &str) -> String {
    s.chars().filter(|&c| c != VS16).collect()
}

/// Looks a palette entry up by id, ignoring U+FE0F on both sides.
pub fn find(id: &str) -> Option<&'static PaletteEmoji> {
    let wanted = strip_vs16(id);
    PALETTE.iter().find(|e| strip_vs16(e.id) == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m5_palette_matches_server_regex() {
        // Server rejects ASCII in options (plan M5): every id is all non-ASCII.
        for e in PALETTE {
            assert!(!e.id.is_empty());
            assert!(e.id.chars().all(|c| !c.is_ascii()), "{}", e.name);
            assert!(
                e.asset_id
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_uppercase())
            );
        }
        // Order and names.
        let names: Vec<_> = PALETTE.iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            [
                "Like",
                "Love",
                "Applause",
                "Celebrate",
                "Funny",
                "Mind blown",
                "Thinking",
                "Dislike"
            ]
        );
        assert_eq!(PALETTE[1].id.chars().count(), 2); // the heart keeps U+FE0F
        assert_eq!(find("\u{2764}").unwrap().asset_id, "2764");
        assert_eq!(strip_vs16("\u{2615}\u{FE0F}"), "\u{2615}");
    }
}
