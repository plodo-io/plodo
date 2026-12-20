//! Tab bar: "Session" and "Settings", centred, with the optional session-id tag (`TabMenu.vue`, 06 section 6.4).

use plodo_core::app::strings;
use rune::{El, Shadow, Tx, col, el, row, text};

use super::glass;
use crate::fonts::{self, Role};
use crate::theme::T;

/// Margin between "Session" and the id tag, in em of the tag's font (`.session-tag`: `0.5em`).
const TAG_MARGIN_EM: f32 = 0.5;
/// Tag height and horizontal padding in em of the tag's font (Bulma `.tag`: height 2em, padding 0.75em).
const TAG_HEIGHT_EM: f32 = 2.0;
const TAG_PAD_EM: f32 = 0.75;
/// Gap between a tab's icon and its label, in em of the body font (Bulma 0.7.5 tabs.sass: `.icon:first-child`
/// has `margin-right: 0.5em`).
const ICON_GAP_EM: f32 = 0.5;
/// Focus ring width in em of the body font (06 section 5).
const RING_EM: f32 = 0.125;

/// The two tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The session screen.
    Session,
    /// The settings screen.
    Settings,
}

/// Height of the segmented control and of the bar that holds it, in px.
pub const BAR_HEIGHT: f32 = 36.0;
/// Space above the control (the macOS title bar band holds the traffic lights beside it).
pub const BAR_TOP: f32 = 8.0;
/// Space between the capsule and a segment.
const SEGMENT_INSET: f32 = 3.0;

/// One segment of the control: icon, label and the optional tag; the selected one is a white pill.
fn tab<S: 'static>(
    key: String,
    name: &str,
    selected: bool,
    icon: El,
    tag: Option<El>,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let body = fonts::style(Role::Body);
    // The selected label is the brand navy on the light pill, and the strong text colour on the dark one.
    let color = match (selected, crate::theme::dark()) {
        (true, false) => T.colors.primary,
        (true, true) => T.colors.text_strong,
        (false, _) => T.colors.muted,
    };
    let mut label = row().items_center().child(
        text(name.to_string())
            .font(body)
            .color(color.color())
            .nowrap(),
    );
    if let Some(t) = tag {
        label = label.child(t);
    }
    let seg_h = BAR_HEIGHT - 2.0 * SEGMENT_INSET;
    let mut r = row()
        .items_center()
        .justify_center()
        .gap(ICON_GAP_EM * body.size)
        .h(seg_h)
        .px(0.9 * body.size)
        .radius(glass::capsule_radius(seg_h))
        .child(icon)
        .child(label);
    if selected {
        r = r
            .fill(glass::ink((255, 255, 255, 235), (99, 99, 104, 255)))
            .box_shadow(Shadow {
                x: 0.0,
                y: 1.0,
                blur: 4.0,
                spread: 0.0,
                color: glass::ink((20, 20, 60, 38), (0, 0, 0, 90)),
                inset: false,
            });
    }
    r.key(key)
        .role("tab")
        .label(name)
        .a11y_selected(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(RING_EM * body.size, 0.0, T.colors.focus_ring.color())
        .on_press(on_press)
}

/// The tab bar: a glass capsule with two segments, centred under the top edge. `key` names it (segments get
/// `{key}-session` and `{key}-settings`, the tag `{key}-id`); `active` is the selected one; the icons are ready
/// elements; `session_id` is the optional tag beside "Session"; the handlers run when a segment is pressed or arrow-keyed
/// to. `reduced` is the system's Reduce Transparency.
///
/// The bar around the capsule is a window-drag region. Left and right arrows move between the segments.
#[allow(clippy::too_many_arguments)]
pub fn tab_bar<S: 'static>(
    key: &str,
    active: Tab,
    session_icon: El,
    settings_icon: El,
    session_id: Option<&str>,
    reduced: bool,
    on_session: impl Fn(&mut S, &mut Tx) + 'static,
    on_settings: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let tag = session_id.map(|id| {
        let style = fonts::style(Role::SessionTag);
        el().key(format!("{key}-id"))
            .h(TAG_HEIGHT_EM * style.size)
            .px(TAG_PAD_EM * style.size)
            .ml(TAG_MARGIN_EM * style.size)
            .fill(glass::ink((46, 49, 146, 22), (147, 150, 255, 40)))
            .radius(glass::capsule_radius(TAG_HEIGHT_EM * style.size))
            .items_center()
            .justify_center()
            .child(
                text(id.to_string())
                    .font(style)
                    .color(T.colors.secondary.color())
                    .nowrap(),
            )
    });
    let segments = row()
        .items_center()
        .focus_group()
        .focus_follows()
        .child(tab(
            format!("{key}-session"),
            strings::TAB_SESSION,
            active == Tab::Session,
            session_icon,
            tag,
            on_session,
        ))
        .child(tab(
            format!("{key}-settings"),
            strings::TAB_SETTINGS,
            active == Tab::Settings,
            settings_icon,
            None,
            on_settings,
        ));
    let capsule = glass::glass(
        row()
            .key(format!("{key}-capsule"))
            .items_center()
            .padding(SEGMENT_INSET)
            .child(segments),
        glass::capsule_radius(BAR_HEIGHT),
        reduced,
    );
    col()
        .key(key.to_string())
        .role("tablist")
        .w_full()
        .pt(BAR_TOP)
        .items_center()
        .window_drag()
        .child(capsule)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    struct St {
        active: Tab,
        presses: u32,
    }

    fn stand_in(w: f32, h: f32) -> El {
        el().size(w, h).fill(T.colors.primary.color())
    }

    fn view_with_tag(s: &St, _: &mut Cx<St>) -> El {
        tab_bar(
            "tabs",
            s.active,
            stand_in(14.0, 14.0),
            stand_in(14.0, 14.0),
            Some("K7F3QX"),
            false,
            |s: &mut St, _: &mut Tx| {
                s.active = Tab::Session;
                s.presses += 1;
            },
            |s: &mut St, _: &mut Tx| {
                s.active = Tab::Settings;
                s.presses += 1;
            },
        )
    }

    fn view_plain(s: &St, _: &mut Cx<St>) -> El {
        tab_bar(
            "tabs",
            s.active,
            stand_in(14.0, 14.0),
            stand_in(14.0, 14.0),
            None,
            false,
            |s: &mut St, _: &mut Tx| s.active = Tab::Session,
            |s: &mut St, _: &mut Tx| s.active = Tab::Settings,
        )
    }

    fn rt_with(view: fn(&St, &mut Cx<St>) -> El) -> Runtime<St> {
        let mut rt = Runtime::new(
            St {
                active: Tab::Session,
                presses: 0,
            },
            view,
            (382.0, 200.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt
    }

    fn rect(rt: &Runtime<St>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element {key}"))
            .rect
    }

    fn click(rt: &mut Runtime<St>, key: &str) {
        let r = rect(rt, key);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn arrow(rt: &mut Runtime<St>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
    }

    fn focused(rt: &Runtime<St>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|e| e.focused)
            .and_then(|e| e.key)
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

    fn has_state(node: &rune::rune_json::Value, state: &str) -> bool {
        node["states"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s == state))
    }

    #[test]
    fn tabs_tag_has_token_height_and_sits_beside_session() {
        let rt = rt_with(view_with_tag);
        let tag = rect(&rt, "tabs-id");
        assert!(
            (tag[3] - 2.0 * rem7()).abs() <= 1.0,
            "tag height {}",
            tag[3]
        );
        let session = rect(&rt, "tabs-session");
        assert!(
            tag[0] > session[0] && tag[0] + tag[2] <= session[0] + session[2] + 0.5,
            "tag inside the Session tab"
        );
        let settings = rect(&rt, "tabs-settings");
        assert!(
            settings[0] >= session[0] + session[2] - 0.5,
            "Settings right of Session"
        );
    }

    fn rem7() -> f32 {
        crate::theme::rem(0.7)
    }

    #[test]
    fn tabs_without_id_have_no_tag_and_bar_is_centred() {
        let rt = rt_with(view_plain);
        assert!(
            rt.elements()
                .iter()
                .all(|e| e.key.as_deref() != Some("tabs-id"))
        );
        let (a, b) = (rect(&rt, "tabs-session"), rect(&rt, "tabs-settings"));
        let left = a[0];
        let right = 382.0 - (b[0] + b[2]);
        assert!(
            (left - right).abs() <= 1.0,
            "centred: left {left}, right {right}"
        );
    }

    #[test]
    fn tabs_press_runs_handler() {
        let mut rt = rt_with(view_with_tag);
        click(&mut rt, "tabs-settings");
        assert_eq!(rt.state.active, Tab::Settings);
        click(&mut rt, "tabs-session");
        assert_eq!(rt.state.active, Tab::Session);
        assert_eq!(rt.state.presses, 2);
    }

    #[test]
    fn tabs_arrow_keys_move_between_tabs() {
        let mut rt = rt_with(view_plain);
        arrow(&mut rt, Key::Tab);
        assert_eq!(
            focused(&rt).as_deref(),
            Some("tabs-session"),
            "Tab enters the group at the selected tab"
        );
        arrow(&mut rt, Key::Right);
        assert_eq!(rt.state.active, Tab::Settings, "Right moves to Settings");
        arrow(&mut rt, Key::Left);
        assert_eq!(rt.state.active, Tab::Session, "Left moves back to Session");
    }

    #[test]
    fn tabs_roles_names_and_selected_state() {
        let mut rt = rt_with(view_with_tag);
        let tree = rt.accessibility_json();
        let bar = find_a11y(&tree, "tabs").expect("tablist");
        assert_eq!(
            bar["role"], "tab-list",
            "Rune names the ARIA tablist role tab-list"
        );
        let (s, g) = (
            find_a11y(&tree, "tabs-session").expect("tab"),
            find_a11y(&tree, "tabs-settings").expect("tab"),
        );
        assert_eq!(
            (s["role"].clone(), s["name"].clone()),
            ("tab".into(), "Session".into())
        );
        assert_eq!(
            (g["role"].clone(), g["name"].clone()),
            ("tab".into(), "Settings".into())
        );
        assert!(
            has_state(s, "selected") && !has_state(g, "selected"),
            "{s} {g}"
        );
        click(&mut rt, "tabs-settings");
        let tree = rt.accessibility_json();
        let (s, g) = (
            find_a11y(&tree, "tabs-session").unwrap(),
            find_a11y(&tree, "tabs-settings").unwrap(),
        );
        assert!(!has_state(s, "selected") && has_state(g, "selected"));
    }
}
