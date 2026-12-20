//! Buttons: the pill button (start / end session), the outlined secondary button and the plain square button.
//! Bulma 0.7.5 values of plan section 9.3 and `06-visual-style.md` section 6.1.

use rune::{El, Tx, el, row, text};

use crate::fonts::{self, Role};
use crate::theme::T;

/// Horizontal padding plus border of a Bulma 0.7.5 button, in em of its font: `padding-left/right: 0.75em` and a 1 px
/// border (button.sass).
const BUTTON_PAD_X_EM: f32 = 0.75;
/// An icon inside a button is `1.5em` square, and when it is the only child its side margins are
/// `calc(-0.375em - 1px)` (button.sass, `.icon:first-child:last-child`).
const BUTTON_ICON_EM: f32 = 1.5;
const BUTTON_ICON_ONLY_MARGIN_EM: f32 = 0.375;
/// Gap between the leading icon and the label (Bulma 0.7.5 button.sass: `.icon:first-child:not(:last-child)` has
/// `margin-right: 0.1875em`).
const ICON_GAP_EM: f32 = 0.1875;
/// The icon of a button in the box Bulma 0.7.5 gives it (button.sass): `.button .icon` is `1.5em` square whatever its
/// own size class says (`.icon.is-small` is 1 rem only outside a button), the glyph stands in the middle of it, and the
/// side that meets the padding has `margin: calc(-0.375em - 1px)`. `leading` says which side that is: the first icon
/// of a button has it at the left, the last at the right. The other side's `0.1875em` is the gap of the row.
fn icon_box(icon: El, font_px: f32, leading: bool) -> El {
    let b = el()
        .size(BUTTON_ICON_EM * font_px, BUTTON_ICON_EM * font_px)
        .center()
        .child(icon);
    let pull = BUTTON_ICON_ONLY_MARGIN_EM * font_px + T.control.border;
    if leading { b.ml(-pull) } else { b.mr(-pull) }
}

/// Focus ring width in em of the control's own font: `0 0 0 0.125em` (06 section 5).
const RING_EM: f32 = 0.125;

/// Which pill button to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillVariant {
    /// Large, `success` fill ("Start session").
    Success,
    /// Normal size, `secondary` fill ("End session").
    Secondary,
}

/// Common to every button: key, role, accessible name, keyboard focus, focus ring, press or disabled.
fn finish<S: 'static>(
    base: El,
    key: &str,
    name: &str,
    tooltip: Option<&str>,
    enabled: bool,
    font_px: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    finish_with(base, key, name, tooltip, enabled, true, font_px, on_press)
}

/// [`finish`], where `dim` says whether a disabled button is dimmed as a whole (a button that draws its own disabled
/// look is not).
#[allow(clippy::too_many_arguments)]
fn finish_with<S: 'static>(
    base: El,
    key: &str,
    name: &str,
    tooltip: Option<&str>,
    enabled: bool,
    dim: bool,
    font_px: f32,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut b = base
        .key(key.to_string())
        .role("button")
        .label(name)
        .focus_ring(RING_EM * font_px, 0.0, T.colors.focus_ring.color())
        .disabled(!enabled);
    if let Some(t) = tooltip {
        b = b.help(t);
    }
    if enabled {
        b.focusable(true).press_on_return().on_press(on_press)
    } else if dim {
        b.focusable(false).layer_opacity(T.control.disabled_opacity)
    } else {
        b.focusable(false)
    }
}

/// Leading icon (optional) followed by the label.
fn content(
    icon: Option<(String, El)>,
    label: &str,
    role: Role,
    color: rune::Color,
    font_px: f32,
) -> El {
    let mut r = row()
        .items_center()
        .justify_center()
        .gap(ICON_GAP_EM * font_px);
    if let Some((key, i)) = icon {
        r = r.child(icon_box(i, font_px, true).key(key));
    }
    r.child(
        text(label.to_string())
            .font(fonts::style(role))
            .color(color)
            .nowrap(),
    )
}

/// Pill button of `variant`; `key` names it, `label` is its text and accessible name, `icon` the leading element.
///
/// A disabled button (`enabled == false`) is dimmed to 50 % and runs nothing.
pub fn pill_button<S: 'static>(
    key: &str,
    variant: PillVariant,
    label: &str,
    icon: Option<El>,
    enabled: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let (role, fill) = match variant {
        PillVariant::Success => (Role::ButtonLarge, T.colors.success),
        PillVariant::Secondary => (Role::Body, T.colors.secondary),
    };
    let font_px = fonts::style(role).size;
    // A disabled button keeps its shape and loses its colour: Apple's tertiary fill and a secondary label, not a dimmed
    // brand colour that reads as broken.
    let (fill, label_color) = if enabled {
        // A tinted fill under a white label: the dark appearance lifts the brand colours as text and icons, which would
        // leave white on pale lavender, so the fill is its own darker indigo there.
        let fill = match (variant, crate::theme::dark()) {
            (PillVariant::Secondary, true) => rune::Color::srgba_u8(84, 88, 224, 255),
            _ => fill.color(),
        };
        (fill, rune::Color::WHITE)
    } else {
        (
            rune::Color::srgba_u8(120, 120, 128, 46),
            T.colors.footnote.color(),
        )
    };
    let base = row()
        .h(T.control.height(font_px))
        .px(font_px + T.control.border)
        .fill(fill)
        .border(T.control.border, fill)
        .border_layout()
        .radius(T.radius.pill)
        .items_center()
        .justify_center()
        .child(content(
            icon.map(|i| (format!("{key}-icon"), i)),
            label,
            role,
            label_color,
            font_px,
        ));
    finish_with(base, key, label, None, enabled, false, font_px, on_press)
}

/// Outlined secondary button ("Open issue"); `label` is text and accessible name, `icon` the trailing icon.
pub fn outlined_button<S: 'static>(
    key: &str,
    label: &str,
    icon: Option<El>,
    enabled: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let font_px = fonts::style(Role::Body).size;
    let sec = T.colors.secondary.color();
    let mut inner = row()
        .items_center()
        .justify_center()
        .gap(ICON_GAP_EM * font_px);
    inner = inner.child(
        text(label.to_string())
            .font(fonts::style(Role::Body))
            .color(sec)
            .nowrap(),
    );
    if let Some(i) = icon {
        inner = inner.child(icon_box(i, font_px, false).key(format!("{key}-icon")));
    }
    let base = row()
        .h(T.control.height(font_px))
        .px(T.control.pad_x(font_px) + T.control.border)
        .fill(T.colors.surface.color())
        .border(T.control.border, sec)
        .border_layout()
        .radius(T.radius.pill)
        .items_center()
        .justify_center()
        .child(inner);
    finish(base, key, label, None, enabled, font_px, on_press)
}

/// What a plain large button holds: it decides the width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    /// A Twemoji picture of this side in px: `i.twa.twa-30px`, `margin: 0 0.1em 0 0.2em` (twemoji-amazing.scss), so
    /// the content is `side + 0.3em` wide and the button adds `0.75em + 1px` on both sides.
    Emoji(f32),
    /// An icon alone: `1.5em` square with `calc(-0.375em - 1px)` side margins, so the button is `2.25em` wide: square.
    Icon,
}

impl Face {
    /// Width of a large-button face of this kind with the button's font size `font_px`.
    fn width(self, font_px: f32) -> f32 {
        let pad = 2.0 * (BUTTON_PAD_X_EM * font_px + T.control.border);
        match self {
            // Every option tile is the same square, whether it holds an emoji or a question mark.
            Face::Emoji(_) => T.control.height(font_px),
            Face::Icon => {
                pad + BUTTON_ICON_EM * font_px
                    - 2.0 * (BUTTON_ICON_ONLY_MARGIN_EM * font_px + T.control.border)
            }
        }
    }
}

/// Plain large button (option slot, reset): `content` is the element in the middle (emoji or icon), `face` says
/// which, `name` is the accessible name, `tooltip` the optional hover text.
pub fn square_button<S: 'static>(
    key: &str,
    name: &str,
    tooltip: Option<&str>,
    face: Face,
    content: El,
    enabled: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let font_px = fonts::style(Role::ButtonLarge).size;
    let content = match face {
        Face::Emoji(_) | Face::Icon => content,
    };
    let base = el()
        .size(face.width(font_px), T.control.height(font_px))
        .fill(T.colors.surface.color())
        .border(T.control.border, T.colors.border.color())
        .hover_border(T.control.hover_border.color())
        .radius(T.radius.tile)
        .items_center()
        .justify_center()
        .child(content);
    finish(base, key, name, tooltip, enabled, font_px, on_press)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    #[derive(Default)]
    struct St {
        presses: u32,
    }

    fn stand_in(w: f32, h: f32) -> El {
        el().size(w, h).fill(T.colors.primary.color())
    }

    fn rt_with(view: fn(&St, &mut Cx<St>) -> El) -> Runtime<St> {
        let mut rt = Runtime::new(St::default(), view, (382.0, 400.0), Env::new(true, 1.0));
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

    fn near(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    fn view(_: &St, _: &mut Cx<St>) -> El {
        let bump = |s: &mut St, _: &mut Tx| s.presses += 1;
        rune::col()
            .gap(10.0)
            .child(pill_button(
                "start",
                PillVariant::Success,
                "Start session",
                Some(stand_in(14.0, 14.0)),
                true,
                bump,
            ))
            .child(pill_button(
                "end",
                PillVariant::Secondary,
                "End session",
                Some(stand_in(14.0, 14.0)),
                true,
                bump,
            ))
            .child(pill_button(
                "off",
                PillVariant::Success,
                "Start session",
                None,
                false,
                bump,
            ))
            .child(outlined_button(
                "issue",
                "Open issue",
                Some(stand_in(14.0, 14.0)),
                true,
                bump,
            ))
            .child(square_button(
                "slot",
                "Start over",
                Some("Start over"),
                Face::Emoji(30.0),
                stand_in(30.0, 30.0),
                true,
                bump,
            ))
            .child(square_button(
                "slot-off",
                "Choose reaction 1",
                None,
                Face::Icon,
                stand_in(22.0, 22.0),
                false,
                bump,
            ))
    }

    #[test]
    fn button_sizes_follow_tokens() {
        let rt = rt_with(view);
        let large = rect(&rt, "start");
        assert!(
            near(
                large[3],
                T.control.height(fonts::style(Role::ButtonLarge).size),
                1.0
            ),
            "large pill height {}",
            large[3]
        );
        let normal = rect(&rt, "end");
        assert!(
            near(
                normal[3],
                T.control.height(fonts::style(Role::Body).size),
                1.0
            ),
            "normal pill height {}",
            normal[3]
        );
        // Every option tile is the same square, with an emoji in it or not (the old app's emoji button was wider).
        let em = fonts::style(Role::ButtonLarge).size;
        let sq = rect(&rt, "slot");
        assert!(
            near(sq[2], 2.25 * em, 0.5) && near(sq[3], 2.25 * em, 0.5),
            "emoji button {}x{}",
            sq[2],
            sq[3]
        );
        // an icon alone: 2 x (0.75em + 1) + 1.5em - 2 x (0.375em + 1) = 2.25em: a square (ref. screenshot: 49x49).
        let ic = rect(&rt, "slot-off");
        assert!(
            near(ic[2], 2.25 * em, 0.5) && near(ic[3], 2.25 * em, 0.5),
            "icon button {}x{}",
            ic[2],
            ic[3]
        );
        let issue = rect(&rt, "issue");
        assert!(
            near(
                issue[3],
                T.control.height(fonts::style(Role::Body).size),
                1.0
            ),
            "outlined height {}",
            issue[3]
        );
    }

    #[test]
    fn button_press_runs_handler_and_disabled_does_not() {
        let mut rt = rt_with(view);
        click(&mut rt, "start");
        click(&mut rt, "end");
        click(&mut rt, "issue");
        click(&mut rt, "slot");
        assert_eq!(rt.state.presses, 4);
        click(&mut rt, "off");
        click(&mut rt, "slot-off");
        assert_eq!(rt.state.presses, 4, "disabled buttons run nothing");
    }

    #[test]
    fn button_keyboard_focus_and_activation() {
        use rune::{Key, KeyEvent, Mods};
        let mut rt = rt_with(view);
        let press = |rt: &mut Runtime<St>, key: Key| {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(1.0 / 60.0);
        };
        press(&mut rt, Key::Tab);
        let focused = |rt: &Runtime<St>| {
            rt.elements()
                .into_iter()
                .find(|e| e.focused)
                .and_then(|e| e.key)
        };
        assert_eq!(focused(&rt).as_deref(), Some("start"));
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.presses, 1, "Enter activates");
        press(&mut rt, Key::Tab);
        assert_eq!(
            focused(&rt).as_deref(),
            Some("end"),
            "Tab goes in visual order"
        );
        press(&mut rt, Key::Tab);
        assert_eq!(
            focused(&rt).as_deref(),
            Some("issue"),
            "the disabled pill is skipped"
        );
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
    fn button_role_name_tooltip_and_disabled_state() {
        let rt = rt_with(view);
        let tree = rt.accessibility_json();
        let find =
            |key: &str| find_a11y(&tree, key).unwrap_or_else(|| panic!("no a11y node {key}"));
        let start = find("start");
        assert_eq!(start["role"], "button");
        assert_eq!(start["name"], "Start session");
        let reset = find("slot");
        assert_eq!(reset["role"], "button");
        assert_eq!(reset["name"], "Start over");
        let info = |k: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(k))
                .unwrap()
        };
        assert_eq!(info("slot").help.as_deref(), Some("Start over"), "tooltip");
        assert!(info("start").help.is_none());
        assert!(info("start").focusable && info("slot").focusable);
        assert!(
            !info("off").focusable && !info("slot-off").focusable,
            "disabled is not focusable"
        );
        for k in ["off", "slot-off"] {
            assert!(
                has_state(find(k), "disabled"),
                "{k} reports disabled: {}",
                find(k)
            );
        }
        assert!(!has_state(start, "disabled"));
    }
}
