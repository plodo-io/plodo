//! Settings screen: celebration display, support, about, get involved and the attributions
//! (`SettingsScreen.vue`).

use plodo_core::app::State;
use plodo_core::app::strings as st;
use rune::{Cx, El, Tx, col, el};

use super::{Dispatch, Seg, body, display_select, flow, heading, level, level_label};
use crate::components::button::outlined_button;
use crate::components::icon::{Icons, icon};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Glyph of the "Open issue" button: the button's own font size (a Font Awesome glyph is as big as the text around it).
const ICON_PX: f32 = rem(1.0);

// OPEN: the old app has no attributions; the wording is that of presenter/THIRD_PARTY_NOTICES.md.
/// Heading of the attributions.
pub const CREDITS_TITLE: &str = "Credits";
/// Twemoji attribution.
pub const CREDITS_TWEMOJI: &str = "Emoji graphics: Twemoji by Twitter, Inc. and other contributors, maintained at github.com/jdecked/twemoji, licensed under CC-BY 4.0 (creativecommons.org/licenses/by/4.0/). The pictures were scaled and, for some uses, converted to PNG.";
/// Font Awesome attribution.
pub const CREDITS_FONT_AWESOME: &str = "Icons: Font Awesome Free by Fonticons, Inc. (fontawesome.com), licensed under CC BY 4.0 (creativecommons.org/licenses/by/4.0/).";
/// Fonts attribution.
pub const CREDITS_FONTS: &str = "Fonts: Quicksand (copyright 2011 The Quicksand Project Authors) and Courier Prime (copyright 2015 The Courier Prime Project Authors), licensed under the SIL Open Font License 1.1.";

/// A paragraph of the settings text: 1 rem below.
fn para(key: &str, segs: &[Seg]) -> El {
    flow(
        key,
        segs,
        fonts::style(Role::Body),
        T.colors.text.color(),
        T.colors.primary.color(),
        false,
    )
    .mb(rem(1.0))
}

/// The settings screen.
pub fn view(s: &State, _cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let text_colour = T.colors.text.color();
    let celebration = col()
        .child(heading(st::SETTINGS_CELEBRATION_TITLE, 1.25).mb(rem(1.0)))
        .child(level(
            level_label(
                icon(Icons::Tv, ICON_PX, text_colour),
                st::SETTINGS_SCREEN_LABEL,
                text_colour,
                false,
            ),
            display_select(s, "settings-select", st::SETTINGS_SCREEN_LABEL, dispatch),
        ));

    let hairline = el()
        .w_full()
        .h(2.0)
        .my(rem(1.0))
        .fill(T.colors.footer.color());

    let issue = level(
        body(st::SETTINGS_ISSUE_LABEL),
        outlined_button(
            "settings-issue",
            st::SETTINGS_ISSUE_BUTTON,
            Some(icon(
                Icons::ExternalLinkAlt,
                ICON_PX,
                T.colors.secondary.color(),
            )),
            true,
            |_: &mut State, tx: &mut Tx| {
                tx.open_url(st::SETTINGS_ISSUE_URL).ok();
            },
        )
        .role("link"),
    );

    let small = fonts::style(Role::Tag);
    let credit = |key: &str, t: &'static str| {
        flow(
            key,
            &[Seg::Words(t)],
            small,
            T.colors.footnote.color(),
            T.colors.muted.color(),
            false,
        )
        .mb(rem(0.5))
    };

    col()
        .key("settings")
        .w_full()
        .child(celebration)
        .child(hairline)
        .child(heading(st::SETTINGS_SUPPORT_TITLE, 1.25).mb(rem(1.0)))
        .child(para(
            "settings-support",
            &[
                Seg::Words(st::SETTINGS_SUPPORT_BEFORE),
                Seg::Emoji(st::SETTINGS_SUPPORT_EMOJI),
                Seg::Words(st::SETTINGS_SUPPORT_AFTER),
            ],
        ))
        .child(issue)
        .child(heading(st::SETTINGS_ABOUT_TITLE, 1.25).mb(rem(1.0)))
        .child(para(
            "settings-about1",
            &[Seg::Words(st::SETTINGS_ABOUT_P1)],
        ))
        .child(para(
            "settings-about2",
            &[Seg::Words(st::SETTINGS_ABOUT_P2)],
        ))
        .child(heading(st::SETTINGS_INVOLVED_TITLE, 1.0).mb(rem(1.0)))
        .child(para(
            "settings-involved",
            &[
                Seg::Words(st::SETTINGS_INVOLVED_BEFORE),
                Seg::Link(
                    "settings-link-github",
                    st::SETTINGS_INVOLVED_LINK,
                    st::SETTINGS_INVOLVED_URL,
                ),
                Seg::Words(st::SETTINGS_INVOLVED_MIDDLE),
                Seg::Emoji(st::SETTINGS_INVOLVED_EMOJI_1),
                Seg::Words(st::SETTINGS_INVOLVED_MIDDLE_2),
                Seg::Emoji(st::SETTINGS_INVOLVED_EMOJI_2),
            ],
        ))
        .child(heading(CREDITS_TITLE, 1.0).mb(rem(0.5)))
        .child(credit("settings-credit1", CREDITS_TWEMOJI))
        .child(credit("settings-credit2", CREDITS_FONT_AWESOME))
        .child(credit("settings-credit3", CREDITS_FONTS))
}
