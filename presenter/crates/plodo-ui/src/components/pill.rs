//! Status pill: a Bulma `tag` in the footer, with the reconnect add-on whenever a session exists
//! (`SessionHealth.vue`, 06 section 6.6; plan line 110 and bug decision B9).

use plodo_core::app::strings;
use plodo_core::machine::Pill;
use rune::{El, Tx, el, row, text};

use crate::fonts::{self, Role};
use crate::theme::{T, rem};

const TAG_HEIGHT_EM: f32 = 2.0;
/// The status dot.
const DOT: f32 = 7.0;

pub fn has_reconnect_button(pill: Pill) -> bool {
    // Only where there is something to do: a connection to try again.
    matches!(pill, Pill::Reconnecting { .. } | Pill::Offline)
}

/// The visible text of `pill`: `Pill::label()` and nothing else (plan row B9 overrides the old "Connecting...").
pub fn pill_text(pill: Pill) -> String {
    pill.label()
}

/// The accessible name of `pill` (plan section 9.7).
fn pill_name(pill: Pill) -> &'static str {
    match pill {
        Pill::Ready => "Ready",
        Pill::Offline => "No connection",
        Pill::Starting => "Starting",
        Pill::Connecting => "Connecting",
        Pill::Connected => "Connected",
        Pill::Reconnecting { .. } => "Reconnecting",
    }
}

/// The status pill for `pill`; `key` names its coloured tag (the add-on is `{key}-reconnect`, both inside
/// `{key}-group`).
///
/// `reconnect_icon` is the ready icon element of the add-on (1 rem, in the primary colour), `on_reconnect` runs when
/// the add-on is pressed; `words` is the colour of the text; the add-on exists unless the pill is `Pill::Ready`. The group is as wide as its parts: put
/// it at the right of a row and it grows to the left.
pub fn status_pill<S: 'static>(
    key: &str,
    pill: Pill,
    words: rune::Color,
    reconnect_icon: El,
    on_reconnect: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let style = fonts::style(Role::Tag);
    let dot = match pill {
        Pill::Ready | Pill::Connected => T.colors.success,
        // On its way is not a fault: red is kept for a connection that has to be tried again.
        Pill::Starting | Pill::Connecting => T.colors.muted,
        Pill::Offline | Pill::Reconnecting { .. } => T.colors.danger,
    };
    let label = row()
        .key(key.to_string())
        .role("status")
        .label(pill_name(pill))
        .h(TAG_HEIGHT_EM * style.size)
        .items_center()
        .gap(rem(0.4))
        .child(el().size(DOT, DOT).radius(DOT / 2.0).fill(dot.color()))
        .child(text(pill_text(pill)).font(style).color(words).nowrap());
    let mut tag = row()
        .key(format!("{key}-group"))
        .items_center()
        .gap(rem(0.5))
        .child(label);
    if has_reconnect_button(pill) {
        let addon = el()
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
            T.colors.muted.color(),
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

    fn texts(rt: &Runtime<St>) -> Vec<String> {
        rt.elements().into_iter().filter_map(|e| e.text).collect()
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

    const STATES: [(Pill, &str, &str); 4] = [
        (Pill::Ready, "Ready", "Ready"),
        (Pill::Connecting, "Connecting\u{2026}", "Connecting"),
        (Pill::Connected, "Connected", "Connected"),
        (
            Pill::Reconnecting { in_secs: 5 },
            "Reconnecting in 5s",
            "Reconnecting",
        ),
    ];

    #[test]
    fn pill_each_state_gives_its_text_and_name() {
        for (pill, shown, name) in STATES {
            let rt = rt_with(pill);
            assert_eq!(texts(&rt), [shown], "{pill:?}");
            let tree = rt.accessibility_json();
            let node = find_a11y(&tree, "pill").expect("status node");
            assert_eq!(node["role"], "status", "{pill:?}");
            assert_eq!(node["name"], name, "{pill:?}");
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
