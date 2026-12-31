//! The connection status in the footer: a dot, whose words are its tooltip and its accessible name, and a reconnect button
//! beside it when there is a connection to try again.

use plodo_core::app::strings;
use plodo_core::machine::Pill;
use rune::{El, Tx, el, row};

use super::feel;
use crate::fonts::{self, Role};
use crate::theme::T;

const TAG_HEIGHT_EM: f32 = 2.0;
/// The status dot.
const DOT: f32 = 9.0;
/// The width of a ring's line.
const RING: f32 = 2.0;

pub fn has_reconnect_button(pill: Pill) -> bool {
    // Only where there is something to do: a connection to try again.
    matches!(pill, Pill::Reconnecting { .. } | Pill::Offline)
}

/// The status dot for `pill`; `key` names it (the add-on is `{key}-reconnect`, both inside `{key}-group`). Its shape says
/// as much as its colour, so that it reads without telling red from green: solid when all is well, a grey ring while on its
/// way, a red ring (with the button beside it) when it has to be tried again. The words are the tooltip and the accessible
/// name.
///
/// `reconnect_icon` is the ready icon element of the add-on (1 rem, in the primary colour), `on_reconnect` runs when
/// the add-on is pressed.
pub fn status_pill<S: 'static>(
    key: &str,
    pill: Pill,
    reconnect_icon: El,
    on_reconnect: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let style = fonts::style(Role::Tag);
    // Keyed, so that it changes through the colours between.
    let mark = el()
        .key(format!("{key}-mark"))
        .size(DOT, DOT)
        .radius(DOT / 2.0);
    let mark = match pill {
        Pill::Ready | Pill::Connected => mark.fill(T.colors.success.color()),
        // On its way is not a fault: red is kept for a connection that has to be tried again.
        Pill::Starting | Pill::Connecting => mark.border(RING, T.colors.muted.color()),
        Pill::Offline | Pill::Reconnecting { .. } => mark.border(RING, T.colors.danger.color()),
    };
    let label = pill.label();
    let dot = el()
        .key(key.to_string())
        .role("status")
        .label(label.clone())
        .help(label)
        // Larger than the dot, for the pointer.
        .size(TAG_HEIGHT_EM * style.size, TAG_HEIGHT_EM * style.size)
        .items_center()
        .justify_center()
        .child(mark);
    let mut tag = row().key(format!("{key}-group")).items_center().child(dot);
    if has_reconnect_button(pill) {
        let addon = feel::quiet(el())
            .key(format!("{key}-reconnect"))
            .size(TAG_HEIGHT_EM * style.size, TAG_HEIGHT_EM * style.size)
            .radius(T.radius.pill)
            .items_center()
            .justify_center()
            .child(reconnect_icon)
            .role("button")
            .label(strings::RECONNECT_TOOLTIP)
            .help(strings::RECONNECT_TOOLTIP)
            .focusable(true)
            .press_on_return()
            .focus_ring(0.125 * style.size, 0.0, T.colors.focus_ring.color())
            .on_press(on_reconnect);
        tag = tag.child(addon);
    }
    tag
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    struct St {
        pill: Pill,
        reconnects: u32,
    }

    fn view(s: &St, _: &mut Cx<St>) -> El {
        status_pill(
            "pill",
            s.pill,
            el().size(11.0, 11.0).fill(T.colors.primary.color()),
            |s: &mut St, _: &mut Tx| s.reconnects += 1,
        )
    }

    fn rt_with(pill: Pill) -> Runtime<St> {
        let mut rt = Runtime::new(
            St {
                pill,
                reconnects: 0,
            },
            view,
            (382.0, 100.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn info(rt: &Runtime<St>, key: &str) -> Option<rune::ElementInfo> {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
    }

    fn find_a11y<'a>(
        v: &'a rune::rune_json::Value,
        key: &str,
    ) -> Option<&'a rune::rune_json::Value> {
        if v["key"] == key {
            return Some(v);
        }
        v["children"]
            .as_array()?
            .iter()
            .find_map(|c| find_a11y(c, key))
    }

    #[test]
    fn the_dot_has_the_words_as_its_tooltip_and_name() {
        for (pill, words) in [
            (Pill::Ready, "Ready"),
            (Pill::Offline, "No connection"),
            (Pill::Connecting, "Connecting\u{2026}"),
            (Pill::Connected, "Connected"),
            (Pill::Reconnecting { in_secs: 5 }, "Reconnecting in 5s"),
        ] {
            let rt = rt_with(pill);
            let dot = info(&rt, "pill").expect("the dot");
            assert_eq!(dot.help.as_deref(), Some(words), "{pill:?}");
            let tree = rt.accessibility_json();
            let node = find_a11y(&tree, "pill").expect("status node");
            assert_eq!(node["role"], "status", "{pill:?}");
            assert_eq!(node["name"], words, "{pill:?}");
        }
    }

    #[test]
    fn pill_addon_runs_reconnect_has_tooltip_and_name() {
        let mut rt = rt_with(Pill::Reconnecting { in_secs: 3 });
        let a = info(&rt, "pill-reconnect").unwrap();
        assert_eq!(a.help.as_deref(), Some("Reconnect"));
        assert_eq!(a.role, "button");
        assert_eq!(a.accessible_name.as_deref(), Some("Reconnect"));
        let (x, y) = (a.rect[0] + a.rect[2] / 2.0, a.rect[1] + a.rect[3] / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.reconnects, 1);
    }
}
