//! Status pill: a Bulma `tag` in the footer, with the reconnect add-on whenever a session exists
//! (`SessionHealth.vue`, 06 section 6.6; plan line 110 and bug decision B9).

use plodo_core::app::strings;
use plodo_core::machine::Pill;
use rune::{El, Tx, el, row, text};

use crate::fonts::{self, Role};
use crate::theme::{Rgba, T};

// OPEN: the fill of the two not-connected states. The old app's only not-connected tag is `is-danger`
// ("Connecting..."), `is-success` otherwise; Reconnecting takes the danger fill too.
const NOT_CONNECTED_FILL: Rgba = T.colors.danger;
/// Tag height and horizontal padding in em of the tag font (Bulma `.tag`: 2em, 0.75em).
const TAG_HEIGHT_EM: f32 = 2.0;
const TAG_PAD_EM: f32 = 0.75;
/// An icon that is the only child of a tag has side margins of `-0.375em` (tag.sass, `.icon:first-child:last-child`).
const TAG_ICON_MARGIN_EM: f32 = -0.375;
/// The add-on's icon is `b-icon size="is-small"`: 1 rem square (icon.sass).
const ADDON_ICON: f32 = crate::theme::rem(1.0);

/// Whether the add-on with the reconnect button shows: whenever a session exists (`SessionHealth.vue` shows it for
/// `sessionStream.connected`; decision B9 widens it to Connecting and Reconnecting), not for Ready.
pub fn has_reconnect_button(pill: Pill) -> bool {
    !matches!(pill, Pill::Ready)
}

/// The visible text of `pill`: `Pill::label()` and nothing else (plan row B9 overrides the old "Connecting...").
pub fn pill_text(pill: Pill) -> String {
    pill.label()
}

/// The accessible name of `pill` (plan section 9.7).
fn pill_name(pill: Pill) -> &'static str {
    match pill {
        Pill::Ready => "Ready",
        Pill::Connecting => "Connecting",
        Pill::Connected => "Connected",
        Pill::Reconnecting { .. } => "Reconnecting",
    }
}

/// The status pill for `pill`; `key` names its coloured tag (the add-on is `{key}-reconnect`, both inside
/// `{key}-group`).
///
/// `reconnect_icon` is the ready icon element of the add-on (1 rem, in the primary colour), `on_reconnect` runs when
/// the add-on is pressed; the add-on exists unless the pill is `Pill::Ready`. The group is as wide as its parts: put
/// it at the right of a row and it grows to the left.
pub fn status_pill<S: 'static>(
    key: &str,
    pill: Pill,
    reconnect_icon: El,
    on_reconnect: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let style = fonts::style(Role::Tag);
    let fill = match pill {
        Pill::Ready | Pill::Connected => T.colors.success,
        Pill::Connecting | Pill::Reconnecting { .. } => NOT_CONNECTED_FILL,
    };
    let addon_shown = has_reconnect_button(pill);
    let r = T.radius.control;
    let label = el()
        .key(key.to_string())
        .role("status")
        .label(pill_name(pill))
        .h(TAG_HEIGHT_EM * style.size)
        .px(TAG_PAD_EM * style.size)
        .fill(fill.color())
        .corners(if addon_shown {
            [r, 0.0, 0.0, r]
        } else {
            [r; 4]
        })
        .items_center()
        .justify_center()
        .child(
            text(pill_text(pill))
                .font(style)
                .color(T.colors.surface.color())
                .nowrap(),
        );
    let mut tag = row().key(format!("{key}-group")).child(label);
    if addon_shown {
        let addon = el()
            .key(format!("{key}-reconnect"))
            .h(TAG_HEIGHT_EM * style.size)
            .w(2.0 * TAG_PAD_EM * style.size + ADDON_ICON + 2.0 * TAG_ICON_MARGIN_EM * style.size)
            .fill(T.colors.border.color())
            .corners([0.0, r, r, 0.0])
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
    fn pill_text_is_the_core_label_and_the_name_stays_fixed() {
        for secs in [1, 9, 10, 64] {
            let pill = Pill::Reconnecting { in_secs: secs };
            assert_eq!(pill_text(pill), pill.label());
            assert_eq!(pill_text(pill), format!("Reconnecting in {secs}s"));
            let rt = rt_with(pill);
            let tree = rt.accessibility_json();
            assert_eq!(find_a11y(&tree, "pill").unwrap()["name"], "Reconnecting");
        }
    }

    #[test]
    fn pill_tag_height_and_addon_whenever_a_session_exists() {
        let h = 2.0 * crate::fonts::style(Role::Tag).size;
        for (pill, ..) in STATES {
            let rt = rt_with(pill);
            let t = info(&rt, "pill").unwrap().rect;
            assert!((t[3] - h).abs() <= 1.0, "{pill:?}: tag height {}", t[3]);
            let addon = info(&rt, "pill-reconnect");
            assert_eq!(addon.is_some(), pill != Pill::Ready, "{pill:?}");
            if let Some(a) = addon {
                assert!(
                    (a.rect[3] - h).abs() <= 1.0 && a.rect[0] >= t[0] + t[2] - 0.5,
                    "add-on right of the text"
                );
                // `2 x 0.75em + 1 rem - 2 x 0.375em` = 22.9 px (the screenshot's add-on is 23 px wide).
                assert!(
                    (a.rect[2] - 22.9).abs() <= 0.5,
                    "add-on width {}",
                    a.rect[2]
                );
            }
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
