//! Setup screen: illustration, title, the three option slots, "Start session" and the two footnote lines
//! (`SetupScreen.vue`, `VotingConfigurator.vue`).

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, MAX_OPTIONS, State};
use plodo_core::emoji::PALETTE;
use rune::{Cx, El, HasPopup, Tx, col, el, text};

use super::{Dispatch, Seg, flow, go};
use crate::components::button::{Face, PillVariant, pill_button, square_button};
use crate::components::dropdown::{DropdownRow, dropdown};
use crate::components::emoji::emoji;
use crate::components::icon::{Icons, icon, illustration};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Share of the section width the illustration takes (`width="80%"`).
const ILLUSTRATION_SHARE: f32 = 0.8;
/// Emoji size inside an option slot and a dropdown row (`Twemoji.vue`: the default class `twa twa-30px`).
const EMOJI_PX: f32 = 30.0;
/// Question mark and undo icon size in the slots.
const SLOT_ICON_PX: f32 = 22.0;
/// The play glyph of Start session: the font size of a large button (`is-large`, 1.5 rem).
const START_ICON_PX: f32 = rem(1.5);
/// Gap between the slots: Bulma 0.7.5 buttons.sass `.buttons .button:not(:last-child)` has `margin-right: 0.5rem`, and
/// `.buttons .button` has `margin-bottom: 0.5rem`.
const SLOT_GAP: f32 = rem(0.5);
/// Space under the row of slots: the buttons' own `margin-bottom: 0.5rem` plus `.buttons:not(:last-child)`
/// (`margin-bottom: $block-spacing` = 1 rem, `plodo.scss:65`).
const SLOTS_MB: f32 = rem(0.5) + rem(1.0);
/// What an inline picture adds under itself in a line of body text: the picture sits on the baseline, and the line's
/// strut reaches `(line-height - content-area) / 2 + descent` below it (line-height 1.5, Quicksand ascent 1.0 and
/// descent 0.25 of the em).
const INLINE_BELOW_BASELINE: f32 = {
    let size = rem(1.0);
    (size * 1.5 - size * 1.25) / 2.0 + size * 0.25
};

fn slot_key(i: usize) -> String {
    format!("setup-slot{i}")
}

/// The slot `i`: the chosen emoji (press to unselect) or a question mark (press to open the dropdown), and the
/// dropdown of the remaining emoji under an open one.
fn slot(s: &State, i: usize, dispatch: Dispatch) -> El {
    let key = slot_key(i);
    let chosen = s.setup.slots()[i];
    let open = s.setup.open_slot() == Some(i);
    let button = match chosen {
        Some(p) => {
            let e = &PALETTE[p];
            square_button(
                &key,
                &format!("Remove {}", e.name),
                Some(st::SLOT_REMOVE_TOOLTIP),
                Face::Emoji(EMOJI_PX),
                emoji(e.id, EMOJI_PX).unwrap_or_else(|| el().size(EMOJI_PX, EMOJI_PX)),
                true,
                go(dispatch, Intent::PressSlot(i)),
            )
        }
        None => square_button(
            &key,
            &format!("Choose reaction {}", i + 1),
            Some(st::SLOT_CHOOSE_TOOLTIP),
            Face::Icon,
            icon(
                Icons::Question,
                SLOT_ICON_PX,
                T.colors.lightblue_darker.color(),
            ),
            true,
            go(dispatch, Intent::OpenDropdown(i)),
        )
        .has_popup(HasPopup::Menu)
        .expanded(open),
    };
    let remaining = s.setup.dropdown();
    let rows: Vec<DropdownRow> = remaining
        .iter()
        .map(|e| DropdownRow {
            icon: emoji(e.id, EMOJI_PX).unwrap_or_else(|| el().size(EMOJI_PX, EMOJI_PX)),
            name: e.name.to_string(),
        })
        .collect();
    let ids: Vec<&'static str> = remaining.iter().map(|e| e.id).collect();
    let menu = dropdown(
        "setup-menu",
        &key,
        "Reactions",
        open,
        rows,
        move |state: &mut State, tx: &mut Tx, row: usize| {
            if let Some(id) = ids.get(row) {
                dispatch(
                    state,
                    Intent::ChooseEmoji {
                        slot: i,
                        id: (*id).to_string(),
                    },
                    tx,
                );
            }
        },
        go(dispatch, Intent::CloseDropdown),
    );
    if open {
        super::lift(menu);
    }
    el().child(button)
}

/// The setup screen.
pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let section_w = cx.window_size().0 - 2.0 * T.space.section - 2.0 * rem(1.0);

    let mut slots = rune::row()
        .key("setup-slots")
        // `.buttons` is a block-level flex box: as wide as its container, so the slots wrap only when they must.
        .w_full()
        .flex_wrap()
        .justify_center()
        .gaps(SLOT_GAP, SLOT_GAP)
        .mb(SLOTS_MB);
    for i in 0..MAX_OPTIONS {
        slots = slots.child(slot(s, i, dispatch));
    }
    if s.setup.chosen_count() > 0 {
        slots = slots.child(square_button(
            "setup-reset",
            st::SETUP_RESET_TOOLTIP,
            Some(st::SETUP_RESET_TOOLTIP),
            Face::Icon,
            icon(Icons::Undo, SLOT_ICON_PX, T.colors.secondary.color()),
            true,
            go(dispatch, Intent::ResetDraft),
        ));
    }

    let start = pill_button(
        "setup-start",
        PillVariant::Success,
        st::SETUP_START,
        // `<b-icon icon="play" size="is-small">` in a large button: the glyph takes the button's font size (Buefy gives
        // the `fas` pack no size class for `is-small`), in the 1.5em box of `button.rs`.
        Some(icon(
            Icons::Play,
            START_ICON_PX,
            if s.can_start() {
                rune::Color::WHITE
            } else {
                T.colors.footnote.color()
            },
        )),
        s.can_start(),
        go(dispatch, Intent::Start),
    )
    .help(if s.can_start() {
        st::START_TOOLTIP
    } else {
        st::START_DISABLED_TOOLTIP
    });
    let start = if s.can_start() {
        start.default_button()
    } else {
        start
    };

    let tag = fonts::style(Role::Tag);
    let foot = |key: &str, segs: &[Seg]| {
        flow(
            key,
            segs,
            tag,
            T.colors.footnote.color(),
            T.colors.muted.color(),
            true,
        )
    };

    col()
        .key("setup")
        .w_full()
        // Centred between the bars when the content is shorter than the window.
        .min_h(super::content_height(cx))
        .justify_center()
        .items_center()
        .child(
            el().key("setup-illustration")
                .w_full()
                .pt(rem(1.0))
                // `<img>` is inline in the section: the line box reaches below the picture.
                .pb(rem(0.25) + INLINE_BELOW_BASELINE)
                .center()
                .child(illustration(section_w * ILLUSTRATION_SHARE)),
        )
        .child(
            col()
                .w_full()
                .items_center()
                .pb(rem(1.0))
                .child(
                    text(st::SETUP_TITLE.to_string())
                        .key("setup-title")
                        .font(fonts::style(Role::Title))
                        .color(T.colors.secondary.color())
                        .wrap()
                        .align(rune::Align::Center)
                        .w_full()
                        .pt(0.0)
                        // Scoped `padding-bottom: 1rem`, then the title's `margin-bottom` (`%block`: 1 rem) meets the
                        // subtitle's `.title + .subtitle { margin-top: -1.25rem }` (title.sass) and they collapse to
                        // 1 rem - 1.25 rem, which is negative: the subtitle moves up into the padding.
                        .pb(rem(1.0) + rem(1.0) - rem(1.25)),
                )
                .child(
                    text(st::SETUP_SUBTITLE.to_string())
                        .key("setup-subtitle")
                        .font(fonts::style(Role::Subtitle))
                        .color(T.colors.text.color())
                        .wrap()
                        .align(rune::Align::Center)
                        .w_full()
                        // `%block:not(:last-child)` (title.sass): `margin-bottom: $block-spacing` = 1 rem.
                        .mb(rem(1.0)),
                )
                .child(slots)
                .child(start),
        )
        .child(
            col()
                .w_full()
                .items_center()
                .py(rem(1.0))
                .child(foot(
                    "setup-foot1",
                    &[
                        Seg::Words(st::SETUP_FOOTER_SUPPORT_BEFORE),
                        Seg::Link(
                            "setup-link-support",
                            st::SETUP_FOOTER_SUPPORT_LINK,
                            st::SETUP_FOOTER_SUPPORT_URL,
                        ),
                        Seg::Words(st::SETUP_FOOTER_SUPPORT_AFTER),
                    ],
                ))
                .child(foot(
                    "setup-foot2",
                    &[
                        Seg::Words(st::SETUP_FOOTER_READ_MORE),
                        Seg::Link(
                            "setup-link-site",
                            st::SETUP_FOOTER_SITE_URL,
                            st::SETUP_FOOTER_SITE_URL,
                        ),
                    ],
                ))
                .child(foot(
                    "setup-foot3",
                    &[
                        Seg::Words(st::SETUP_TERMS_BEFORE),
                        Seg::Link(
                            "setup-link-terms",
                            st::SETUP_TERMS_LINK,
                            st::SETUP_TERMS_URL,
                        ),
                    ],
                )),
        )
}
