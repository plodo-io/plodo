//! Settings screen: the celebration, and a short list of links about plodo.

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, Link, Share, State};
use rune::{Cx, El, Tx, col, row, text};

use super::{Dispatch, body, display_select, go};
use crate::components::icon::{Icons, icon};
use crate::components::layout_picker::layout_picker;
use crate::components::list::{grouped, list_block, list_row, section_header};
use crate::components::switch::switch;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Glyph of the "Open issue" button: the button's own font size (a Font Awesome glyph is as big as the text around it).
const ICON_PX: f32 = rem(1.0);

/// The row about licences: the attributions and licence texts of everything the app contains are in the linked file
/// (`cargo xtask notices`; also printed by `plodo --licenses`).
pub const CREDITS_LICENSES: &str = "Credits and open-source licences";

/// A row that opens `link` in the browser.
fn link_row(key: &str, label: &str, link: Link, dispatch: Dispatch) -> El {
    list_row(
        body(label),
        icon(Icons::ExternalLinkAlt, ICON_PX, T.colors.muted.color()),
    )
    .key(key.to_string())
    .role("link")
    .label(label)
    .help(link.url())
    .focusable(true)
    .press_on_return()
    .focus_ring(2.0, -2.0, T.colors.focus_ring.color())
    .on_press(go(dispatch, Intent::OpenLink(link)))
}

/// The random ID the usage data is stored under, with a chip that copies it: whoever asks for that data needs it.
fn install_row(id: &str, dispatch: Dispatch) -> El {
    let copy = row()
        .key("settings-install-copy")
        .px(rem(0.75))
        .py(rem(0.25))
        .radius(T.radius.control)
        .fill(T.colors.lightblue.color())
        .role("button")
        .label(st::SETTINGS_INSTALL_COPY)
        .help(st::SETTINGS_INSTALL_COPY_TOOLTIP)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(go(dispatch, Intent::CopyInstallId))
        .child(
            text(st::SETTINGS_INSTALL_COPY)
                .font(fonts::style(Role::Body))
                .color(T.colors.secondary.color())
                .nowrap(),
        );
    let label = row()
        .w_full()
        .items_center()
        .justify_between()
        .child(body(st::SETTINGS_INSTALL_LABEL))
        .child(copy);
    list_block(
        col().w_full().gap(rem(0.25)).child(label).child(
            text(id.to_string())
                .key("settings-install-id")
                .font(fonts::style(Role::Tag))
                .color(T.colors.text.color())
                .nowrap(),
        ),
    )
}

/// The settings screen: grouped rows, as the system's own settings are laid out.
pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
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
                body(st::SESSION_SCREEN_LABEL),
                display_select(s, "settings-select", st::SETTINGS_SCREEN_LABEL, dispatch),
            ),
            list_block(
                col()
                    .w_full()
                    .gap(rem(0.6))
                    .child(body(st::SETTINGS_LAYOUT_LABEL))
                    .child(layout_picker("settings-layout", s.layout, pick)),
            ),
            list_row(body(st::SETTINGS_GLOW_LABEL), glow),
        ],
    );
    let mut rows = vec![
        link_row(
            "settings-issue",
            st::SETTINGS_ISSUE_BUTTON,
            Link::Issue,
            dispatch,
        ),
        link_row(
            "settings-link-github",
            st::SETTINGS_INVOLVED_LINK,
            Link::Source,
            dispatch,
        ),
        link_row(
            "settings-link-licenses",
            CREDITS_LICENSES,
            Link::Licences,
            dispatch,
        ),
        link_row(
            "settings-link-privacy",
            st::SETTINGS_PRIVACY_LINK,
            Link::Privacy,
            dispatch,
        ),
    ];
    if s.support_link {
        rows.insert(
            2,
            link_row(
                "settings-link-support",
                st::SETUP_FOOTER_SUPPORT_LINK,
                Link::Support,
                dispatch,
            ),
        );
    }
    let tour = list_row(
        body(st::SETTINGS_TOUR_ROW),
        icon(Icons::Question, ICON_PX, T.colors.muted.color()),
    )
    .key("settings-tour")
    .role("button")
    .label(st::SETTINGS_TOUR_ROW)
    .help(st::SETTINGS_TOUR_TOOLTIP)
    .focusable(true)
    .press_on_return()
    .focus_ring(2.0, -2.0, T.colors.focus_ring.color())
    .on_press(go(dispatch, Intent::ShowTour));
    rows.insert(0, tour);
    // Last but one: right above the policy that explains it.
    let share = switch(
        "settings-share",
        cx,
        st::SETTINGS_SHARE_LABEL,
        st::SETTINGS_SHARE_TOOLTIP,
        s.share == Share::Yes,
        // A press before the saved answer is known would be ignored.
        s.prefs_known(),
        move |state: &mut State, tx: &mut Tx, on: bool| {
            dispatch(state, Intent::SetShare(on), tx);
        },
    );
    rows.insert(
        rows.len() - 1,
        list_row(body(st::SETTINGS_SHARE_LABEL), share),
    );
    if let Some(id) = s.install_id() {
        rows.insert(rows.len() - 1, install_row(id, dispatch));
    }
    let about = grouped("settings-about-group", rows);
    col()
        .key("settings")
        .w_full()
        .child(section_header(
            "settings-h-celebration",
            st::SETTINGS_CELEBRATION_TITLE,
        ))
        .child(celebration)
        .child(section_header("settings-h-about", st::SETTINGS_ABOUT_TITLE))
        .child(about)
        .child(
            text(st::SETTINGS_ABOUT_P1)
                .key("settings-about1")
                .font(fonts::style(Role::Tag))
                .color(T.colors.muted.color())
                .wrap()
                .w_full()
                .px(rem(1.0))
                .pt(rem(0.6)),
        )
}
