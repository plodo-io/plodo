//! Switch: the small Buefy switch of the "Show celebration" row.

use rune::{Cx, El, Spring, Tx, el};

use super::dropdown::focus_ring_with;
use crate::theme::{T, rem};

/// One `em` of the switch: Buefy's `is-small` sets the font size to `$size-small`.
// OPEN: `$size-small` is 0.75 rem in Bulma 0.7.5; 06 §6.3 does not say which `em` the 2.75 em track is measured in.
pub const EM: f32 = rem(0.75);
/// Track width, `2.75em` (plan 9.3).
pub const TRACK_W: f32 = 2.75 * EM;
/// Track padding, `0.2em`.
pub const PAD: f32 = 0.2 * EM;
/// Track height, `width / 2 + padding` = `1.575em`.
pub const TRACK_H: f32 = 1.575 * EM;
/// Thumb diameter, `(width - 2 * padding) / 2` = `1.175em`.
pub const THUMB: f32 = 1.175 * EM;
/// The empty `.control-label` span after the track: `padding-left: 0.5em` (Buefy 0.8.17 `_switch.scss`), so the track
/// ends `0.5em` before the right edge of its `level-item`.
const LABEL_PAD: f32 = 0.5 * EM;
// OPEN: Rune has no focus-only blurred shadow; the glow `0 0 0.5em` is drawn as a focus ring of this width in the glow colour.
const GLOW_RING: f32 = 0.25 * EM;

/// Left edge of the thumb inside the track, for `on`.
pub fn thumb_x(on: bool) -> f32 {
    if on { TRACK_W - PAD - THUMB } else { PAD }
}

/// The switch.
///
/// - `key`: element key; the thumb is `{key}-thumb`.
/// - `cx`: the view's context; under reduced motion the thumb and the track colour snap.
/// - `name`: accessible name, for example "Show celebration".
/// - `tooltip`: the tooltip text, for example `strings::SESSION_CELEBRATE_TOOLTIP`.
/// - `on`: the current value, from the app state.
/// - `enabled`: when false the switch is dimmed, reported as disabled and its handler never runs.
/// - `on_toggle`: runs with the new value on a press, Space or Enter.
pub fn switch<S: 'static>(
    key: &str,
    cx: &Cx<S>,
    name: &str,
    tooltip: &str,
    on: bool,
    enabled: bool,
    on_toggle: impl Fn(&mut S, &mut Tx, bool) + 'static,
) -> El {
    let spring = if cx.is_reduced_motion() {
        Spring::NONE
    } else {
        // Critically damped, settles in the theme's duration.
        Spring::new(T.motion.switch_thumb, 0.0)
    };
    let thumb = el()
        .key(format!("{key}-thumb"))
        .size(THUMB, THUMB)
        .absolute(thumb_x(on), PAD)
        .radius(T.radius.pill)
        .fill(T.colors.footer.color())
        .a11y_hidden();
    let mut track = el()
        .key(key)
        .role("switch")
        .label(name)
        .help(tooltip)
        .checked(on)
        .size(TRACK_W, TRACK_H)
        .mr(LABEL_PAD)
        .radius(T.radius.pill)
        .fill(if on {
            T.colors.primary.color()
        } else {
            T.colors.switch_off.color()
        })
        .motion(spring)
        .child(thumb);
    if enabled {
        track = track
            .focusable(true)
            .press_on_return()
            .on_press(move |s: &mut S, tx: &mut Tx| on_toggle(s, tx, !on));
        track = focus_ring_with(track, GLOW_RING, T.colors.switch_glow.color());
    } else {
        track = track.disabled(true).opacity(T.control.disabled_opacity);
    }
    track
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime, col};

    use super::*;

    #[derive(Default)]
    struct St {
        on: bool,
        enabled: bool,
        toggles: u32,
    }

    fn view(s: &St, cx: &mut Cx<St>) -> El {
        col().w_full().h_full().child(switch(
            "sw",
            cx,
            "Show celebration",
            "Toggle celebration on screen",
            s.on,
            s.enabled,
            |s: &mut St, _: &mut Tx, v| {
                s.on = v;
                s.toggles += 1;
            },
        ))
    }

    fn rt(on: bool, enabled: bool, reduced: bool) -> Runtime<St> {
        let mut rt = Runtime::new(
            St {
                on,
                enabled,
                toggles: 0,
            },
            view,
            T.window.win_linux,
            Env::new(true, 1.0),
        );
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.0);
        rt
    }

    fn info(rt: &Runtime<St>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("element {key}"))
    }

    fn press(rt: &mut Runtime<St>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.0);
    }

    /// The `toggled` part of the switch's node in the accessibility tree (`Debug` text of the node).
    fn toggled(rt: &Runtime<St>) -> String {
        let tree = rt.accessibility_tree();
        let node = tree
            .nodes
            .iter()
            .map(|(_, n)| format!("{n:?}"))
            .find(|d| d.contains("Show celebration") && d.contains("Switch"))
            .expect("switch node in the accessibility tree");
        let at = node.find("toggled").expect("toggled state present");
        node[at..].chars().take(24).collect()
    }

    #[test]
    fn track_and_thumb_sizes_from_tokens() {
        let rt = rt(false, true, false);
        let t = info(&rt, "sw");
        assert!((t.rect[2] - 2.75 * EM).abs() < 0.01);
        assert!((t.rect[3] - 1.575 * EM).abs() < 0.01);
        let th = info(&rt, "sw-thumb");
        assert!((th.rect[2] - 1.175 * EM).abs() < 0.01);
        assert!(
            (th.rect[0] - (t.rect[0] + PAD)).abs() < 0.01,
            "off: thumb at the left padding"
        );
        assert_eq!(t.role, "switch");
        assert_eq!(t.accessible_name.as_deref(), Some("Show celebration"));
        assert_eq!(t.help.as_deref(), Some("Toggle celebration on screen"));
        assert!(
            (TRACK_H - (TRACK_W / 2.0 + PAD)).abs() < 0.01,
            "height = width/2 + padding"
        );
        assert!((THUMB - (TRACK_W - 2.0 * PAD) / 2.0).abs() < 0.01);
    }

    #[test]
    fn press_toggles_and_reports_checked() {
        let mut rt = rt(false, true, true);
        rt.click("sw");
        assert!(rt.state.on);
        assert_eq!(rt.state.toggles, 1);
        assert!(
            toggled(&rt).contains("True"),
            "reports checked: {}",
            toggled(&rt)
        );
        rt.click("sw");
        assert!(
            !toggled(&rt).contains("True"),
            "reports unchecked: {}",
            toggled(&rt)
        );
    }

    #[test]
    fn space_and_enter_toggle() {
        let mut rt = rt(false, true, true);
        press(&mut rt, Key::Tab);
        assert!(info(&rt, "sw").focused);
        press(&mut rt, Key::Text(" ".into()));
        assert!(rt.state.on);
        press(&mut rt, Key::Enter);
        assert!(!rt.state.on);
        assert_eq!(rt.state.toggles, 2);
    }

    #[test]
    fn reduced_motion_thumb_snaps_in_next_frame() {
        let mut rt = rt(false, true, true);
        rt.update(|s, _| s.on = true);
        rt.frame(1.0 / 60.0);
        let t = info(&rt, "sw");
        let th = info(&rt, "sw-thumb");
        let end = t.rect[0] + thumb_x(true);
        assert!(
            (th.rect[0] - end).abs() < 0.01,
            "thumb {} end {}",
            th.rect[0],
            end
        );
    }

    #[test]
    fn full_motion_thumb_is_still_travelling_after_one_frame() {
        let mut rt = rt(false, true, false);
        rt.update(|s, _| s.on = true);
        rt.frame(1.0 / 60.0);
        let t = info(&rt, "sw");
        let th = info(&rt, "sw-thumb");
        let start = t.rect[0] + thumb_x(false);
        let end = t.rect[0] + thumb_x(true);
        assert!(
            th.rect[0] > start && th.rect[0] < end - 0.01,
            "mid-flight: {} in ({start}, {end})",
            th.rect[0]
        );
        rt.frame(1.0);
        let th = info(&rt, "sw-thumb");
        assert!((th.rect[0] - end).abs() < 0.01, "settled");
    }

    #[test]
    fn disabled_does_not_run_handler_and_says_so() {
        let mut rt = rt(false, false, true);
        assert!(info(&rt, "sw").disabled);
        let _ = rt.try_click("sw");
        press(&mut rt, Key::Tab);
        press(&mut rt, Key::Text(" ".into()));
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.toggles, 0);
        assert!(!rt.state.on);
    }
}
