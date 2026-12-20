//! The palette of eight vote emoji, in the order of the 1.0.1 app, and their Twemoji asset ids.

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

/// Palette order and names: presenter-app/src/components/VotingConfigurator.vue:73-82.
pub const PALETTE: [PaletteEmoji; 8] = [
    PaletteEmoji {
        id: "\u{1F600}",
        name: "Smile",
        asset_id: "1f600",
    },
    PaletteEmoji {
        id: "\u{1F621}",
        name: "Pouting",
        asset_id: "1f621",
    },
    PaletteEmoji {
        id: "\u{2764}\u{FE0F}",
        name: "Love",
        asset_id: "2764",
    },
    PaletteEmoji {
        id: "\u{1F44D}",
        name: "Like",
        asset_id: "1f44d",
    },
    PaletteEmoji {
        id: "\u{1F44E}",
        name: "Dislike",
        asset_id: "1f44e",
    },
    PaletteEmoji {
        id: "\u{2615}\u{FE0F}",
        name: "Coffee",
        asset_id: "2615",
    },
    PaletteEmoji {
        id: "\u{1F4A9}",
        name: "Poo",
        asset_id: "1f4a9",
    },
    PaletteEmoji {
        id: "\u{1F985}",
        name: "Eagle",
        asset_id: "1f985",
    },
];

/// Extra asset (flexed biceps, Settings copy), plan 7.4.
pub const ASSET_ID_MUSCLE: &str = "1f4aa";
/// Extra asset (star, Settings copy), plan 7.4.
pub const ASSET_ID_STAR: &str = "2b50";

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
        // Order and names: VotingConfigurator.vue:73-82
        let names: Vec<_> = PALETTE.iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            [
                "Smile", "Pouting", "Love", "Like", "Dislike", "Coffee", "Poo", "Eagle"
            ]
        );
        assert_eq!(PALETTE[2].id.chars().count(), 2); // VotingConfigurator.vue:75 keeps U+FE0F
        assert_eq!(find("\u{2764}").unwrap().asset_id, "2764");
        assert_eq!(strip_vs16("\u{2615}\u{FE0F}"), "\u{2615}");
    }
}
