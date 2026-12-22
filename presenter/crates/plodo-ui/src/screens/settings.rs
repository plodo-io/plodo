//! Settings screen: celebration display, support, about, get involved and the attributions
//! (`SettingsScreen.vue`).

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, State};
use rune::{Cx, El, Tx, col};

use super::{Dispatch, Seg, body, display_select, flow, level_label};
use crate::components::button::outlined_button;
use crate::components::icon::{Icons, icon};
use crate::components::layout_picker::layout_picker;
use crate::components::list::{grouped, list_block, list_row, section_header};
use crate::components::switch::switch;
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

/// A paragraph of the settings text, inside a grouped section.
fn para_plain(key: &str, segs: &[Seg]) -> El {
    flow(
        key,
        segs,
        fonts::style(Role::Body),
        T.colors.text.color(),
        T.colors.primary.color(),
        false,
    )
}

/// The settings screen: sections of grouped rows, as the system's own settings are laid out.
pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let text_colour = T.colors.text.color();
    let pick = move |state: &mut State, tx: &mut Tx, layout| {
        dispatch(state, Intent::SetLayout(layout), tx);
    };
    let glow = switch(
        "settings-glow",
        cx,
        st::SETTINGS_GLOW_LABEL,
        st::SETTINGS_GLOW_TOOLTIP,
        s.glow,
        true,
        move |state: &mut State, tx: &mut Tx, on: bool| {
            dispatch(state, Intent::SetGlow(on), tx);
        },
    );
    let celebration = grouped(
        "settings-celebration",
        vec![
            list_row(
                level_label(
                    icon(Icons::Tv, ICON_PX, text_colour),
                    st::SETTINGS_SCREEN_LABEL,
                    text_colour,
                    false,
                ),
                display_select(s, "settings-select", st::SETTINGS_SCREEN_LABEL, dispatch),
            ),
            list_block(
                col()
                    .w_full()
                    .gap(rem(0.6))
                    .child(body(st::SETTINGS_LAYOUT_LABEL))
                    .child(layout_picker("settings-layout", s.layout, pick)),
            ),
            list_row(
                level_label(
                    icon(Icons::Heart, ICON_PX, text_colour),
                    st::SETTINGS_GLOW_LABEL,
                    text_colour,
                    false,
                ),
                glow,
            ),
        ],
    );

    let issue = list_row(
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
    let para_in = |key: &str, segs: &[Seg]| list_block(para_plain(key, segs));

    col()
        .key("settings")
        .w_full()
        .child(section_header(
            "settings-h-celebration",
            st::SETTINGS_CELEBRATION_TITLE,
        ))
        .child(celebration)
        .child(section_header(
            "settings-h-support",
            st::SETTINGS_SUPPORT_TITLE,
        ))
        .child(grouped(
            "settings-support-group",
            vec![
                para_in(
                    "settings-support",
                    &[
                        Seg::Words(st::SETTINGS_SUPPORT_BEFORE),
                        Seg::Emoji(st::SETTINGS_SUPPORT_EMOJI),
                        Seg::Words(st::SETTINGS_SUPPORT_AFTER),
                    ],
                ),
                issue,
            ],
        ))
        .child(section_header("settings-h-about", st::SETTINGS_ABOUT_TITLE))
        .child(grouped(
            "settings-about-group",
            vec![
                para_in("settings-about1", &[Seg::Words(st::SETTINGS_ABOUT_P1)]),
                para_in("settings-about2", &[Seg::Words(st::SETTINGS_ABOUT_P2)]),
            ],
        ))
        .child(section_header(
            "settings-h-involved",
            st::SETTINGS_INVOLVED_TITLE,
        ))
        .child(grouped(
            "settings-involved-group",
            vec![para_in(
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
            )],
        ))
        .child(section_header("settings-h-credits", CREDITS_TITLE))
        .child(
            col()
                .px(rem(1.0))
                .child(credit("settings-credit1", CREDITS_TWEMOJI))
                .child(credit("settings-credit2", CREDITS_FONT_AWESOME))
                .child(credit("settings-credit3", CREDITS_FONTS)),
        )
}
