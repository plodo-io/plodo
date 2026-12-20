//! Session screen: id row, display row, celebration row, "End session" and one stat card per option
//! (`PlayingSession.vue`).

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, OverlayStatus, State};
use plodo_core::emoji;
use plodo_core::stats::RateHistory;
use rune::{Cx, El, LiveRegion, Tx, col, el, row, text};

use super::{Dispatch, display_select, go, level, level_label};
use crate::components::button::{PillVariant, pill_button};
use crate::components::group::button_group;
use crate::components::icon::{Icons, icon};
use crate::components::stat_card::stat_card;
use crate::components::switch::switch;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Size of the small icons (Bulma 0.7.5 icon.sass: `.icon.is-small` is 1 rem square).
const ICON_PX: f32 = rem(1.0);

/// Seconds since the Unix epoch, from the system clock (`Intent::EndSession` needs the time).
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The session screen. Without a session it shows nothing (the route follows the state).
pub fn view(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let Some(session) = s.session() else {
        return col().key("session").w_full();
    };
    let secondary = T.colors.secondary.color();
    let copy = go(dispatch, Intent::CopySessionId);

    let id_row = level(
        level_label(
            icon(Icons::Asterisk, ICON_PX, secondary),
            st::SESSION_ID_LABEL,
            secondary,
            true,
        ),
        button_group(
            "session-group",
            &session.id,
            icon(Icons::Copy, ICON_PX, secondary),
            icon(Icons::ExternalLinkAlt, ICON_PX, T.colors.muted.color()),
            copy,
            go(dispatch, Intent::CopySessionId),
            go(dispatch, Intent::OpenJoinPage),
        ),
    );

    let hairline = el()
        .key("session-hr")
        .w_full()
        .h(2.0)
        // `hr { margin: 1rem 0 }` (`plodo.scss:68`); its top margin collapses with the `level`'s `margin-bottom: 1rem`
        // above it (CSS adjoining margins), so only the bottom one adds space.
        .mb(rem(1.0))
        .fill(T.colors.footer.color());

    let screen_row = level(
        level_label(
            icon(Icons::Tv, ICON_PX, T.colors.text.color()),
            st::SESSION_SCREEN_LABEL,
            T.colors.text.color(),
            false,
        ),
        display_select(s, "session-select", st::SETTINGS_SCREEN_LABEL, dispatch),
    );

    let sw = switch(
        "session-switch",
        cx,
        st::SESSION_CELEBRATE_LABEL,
        st::SESSION_CELEBRATE_TOOLTIP,
        s.celebrate,
        true,
        move |state: &mut State, tx: &mut Tx, on: bool| {
            dispatch(state, Intent::SetCelebrate(on), tx);
        },
    );
    let celebrate_row = level(
        level_label(
            icon(Icons::Heart, ICON_PX, T.colors.text.color()),
            st::SESSION_CELEBRATE_LABEL,
            T.colors.text.color(),
            false,
        ),
        sw,
    );
    let reason = match &s.overlay_status {
        OverlayStatus::Unavailable(why) => Some(
            text(why.clone())
                .key("session-overlay-reason")
                .font(fonts::style(Role::Tag))
                .color(T.colors.danger.color())
                .wrap()
                .live_region(LiveRegion::Polite)
                .w_full()
                .mb(rem(1.0)),
        ),
        _ => None,
    };

    let end = row()
        .w_full()
        .justify_center()
        // `.buttons`: each button has `margin-bottom: 0.5rem`, and the row (not the last child) has
        // `margin-bottom: $block-spacing` = 1 rem (Bulma 0.7.5 buttons.sass).
        .mb(rem(0.5) + rem(1.0))
        .child(pill_button(
            "session-end",
            PillVariant::Secondary,
            st::SESSION_END,
            Some(icon(Icons::SignOutAlt, ICON_PX, T.colors.surface.color())),
            true,
            move |state: &mut State, tx: &mut Tx| {
                dispatch(state, Intent::EndSession { now: now() }, tx);
            },
        ));

    let mut cards = col().key("session-cards").w_full().gap(T.space.card_gap);
    let empty = RateHistory::new();
    for (i, opt) in session.options.iter().enumerate() {
        let hist = s.histories.get(i).unwrap_or(&empty);
        let rate = hist.rate();
        let name = emoji::PALETTE
            .iter()
            .find(|e| emoji::strip_vs16(e.id) == emoji::strip_vs16(&opt.emoji))
            .map_or("Reaction", |e| e.name);
        cards = cards.child(
            col()
                .key(format!("session-card{i}"))
                .w_full()
                .role("group")
                .label(format!(
                    "{name}: rate {rate} per minute, total {}",
                    opt.count
                ))
                .live_region(LiveRegion::Polite)
                .child(stat_card(
                    &opt.emoji,
                    rate,
                    hist.trend(),
                    opt.count,
                    &hist.sparkline(),
                    s.machine.votes_may_be_missing(),
                )),
        );
    }

    let mut c = col()
        .key("session")
        .w_full()
        .child(id_row)
        .child(hairline)
        .child(screen_row)
        .child(celebrate_row);
    if let Some(r) = reason {
        c = c.child(r);
    }
    c.child(end).child(cards)
}
