//! Option dropdown: the menu of not-yet-chosen reactions that hangs under an empty option slot.

use std::rc::Rc;

use rune::{Align, El, Shadow, Side, Tx, col, row};

use crate::theme::{T, rem};

/// Gap between the trigger and the menu (plan 9.3: "4 px below trigger").
pub const GAP: f32 = 4.0;
/// Menu minimum width in rem (plan 9.3).
pub const MIN_WIDTH_REM: f32 = 12.0;

/// Bulma 0.7.5 dropdown.sass `.dropdown-item`: `padding: 0.375rem 1rem`.
const ITEM_PAD_Y_REM: f32 = 0.375;
const ITEM_PAD_X_REM: f32 = 1.0;
// OPEN: `0.125em` of the 11 pt body text: the width of the ring of plan 9.7 (the theme has only its colour).
const RING_WIDTH_REM: f32 = 0.125;

/// One row of the menu.
pub struct DropdownRow {
    /// The row's emoji, ready made (its size is the caller's; 06 §6.7 shows one emoji per row).
    pub icon: El,
    /// The accessible name of the row, for example "Smile".
    pub name: String,
}

/// The theme's shadow layers as Rune box shadows.
pub(crate) fn shadows(layers: &[crate::theme::Shadow]) -> Vec<Shadow> {
    layers
        .iter()
        .map(|s| Shadow {
            x: s.dx,
            y: s.dy,
            blur: s.blur,
            spread: s.spread,
            color: s.color.color(),
            inset: false,
        })
        .collect()
}

/// Applies the theme's menu shadow to `e`.
pub(crate) fn with_menu_shadow(mut e: El) -> El {
    for s in shadows(&T.shadows.menu) {
        e = e.box_shadow(s);
    }
    e
}

/// The keyboard focus ring of plan 9.7 (the same `0 0 0 0.125em` ring for every control).
pub(crate) fn focus_ring(e: El) -> El {
    focus_ring_with(e, rem(RING_WIDTH_REM), T.colors.focus_ring.color())
}

/// A keyboard focus ring of `width` px in `color`, hugging the element.
pub(crate) fn focus_ring_with(e: El, width: f32, color: rune::Color) -> El {
    e.focus_ring(width, 0.0, color)
}

/// The open menu of an option picker, or nothing when `open` is false.
///
/// - `key`: the element key of the menu itself (rows are `{key}-row0`, `{key}-row1`, ...).
/// - `trigger_key`: the key of the trigger element the menu hangs 4 px under; focus returns to it on close.
/// - `label`: the accessible name of the menu.
/// - `open`: whether the app state says the menu is open.
/// - `rows`: one entry per remaining emoji.
/// - `on_choose`: runs with the index of the chosen row; the caller closes the menu in the same step.
/// - `on_close`: runs on Escape and on a press outside the menu.
///
/// Keyboard: the first row has focus when the menu opens; Up and Down move, Enter and Space choose.
/// The caller marks the trigger with `has_popup(HasPopup::Menu)` and `expanded(open)`.
pub fn dropdown<S: 'static>(
    key: &str,
    trigger_key: &str,
    label: &str,
    open: bool,
    rows: Vec<DropdownRow>,
    on_choose: impl Fn(&mut S, &mut Tx, usize) + 'static,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    if !open {
        // Nothing is mounted: no key, no role, out of flow.
        return rune::el().absolute(0.0, 0.0).a11y_hidden();
    }
    let on_choose = Rc::new(on_choose);
    let on_close = Rc::new(on_close);
    let mut menu = col()
        .key(key)
        .role("menu")
        .label(label)
        .min_w(rem(MIN_WIDTH_REM))
        .py(rem(0.5))
        .fill(T.colors.surface.color())
        .radius(T.radius.control)
        .anchored(trigger_key, Side::Bottom, Align::Start, GAP)
        .focus_group()
        .focus_return(trigger_key)
        .modal_tx(true, move |s: &mut S, tx: &mut Tx| on_close(s, tx));
    menu = with_menu_shadow(menu);
    for (i, r) in rows.into_iter().enumerate() {
        let choose = Rc::clone(&on_choose);
        let mut item = row()
            .key(format!("{key}-row{i}"))
            .role("menuitem")
            .label(r.name)
            .focusable(true)
            .px(rem(ITEM_PAD_X_REM))
            .py(rem(ITEM_PAD_Y_REM))
            .center_y()
            .hover(T.colors.footer.color())
            .on_press(move |s: &mut S, tx: &mut Tx| choose(s, tx, i))
            .child(r.icon.a11y_hidden());
        if i == 0 {
            item = item.autofocus();
        }
        menu = menu.child(focus_ring(item));
    }
    menu
}

#[cfg(test)]
mod tests {
    use rune::{Env, HasPopup, Key, KeyEvent, Mods, Runtime, col, el};

    use super::*;

    #[derive(Default)]
    struct St {
        open: bool,
        chosen: Option<usize>,
        closed: u32,
    }

    fn view(s: &St, _: &mut rune::Cx<St>) -> El {
        let rows = (0..3)
            .map(|i| DropdownRow {
                icon: el().size(30.0, 30.0).fill(T.colors.primary.color()),
                name: format!("Emoji {i}"),
            })
            .collect();
        col()
            .w_full()
            .h_full()
            .child(
                el().key("trigger")
                    .role("button")
                    .size(70.0, 49.0)
                    .has_popup(HasPopup::Menu)
                    .expanded(s.open),
            )
            .child(dropdown(
                "menu",
                "trigger",
                "Choose reaction",
                s.open,
                rows,
                |s: &mut St, _: &mut Tx, i| {
                    s.chosen = Some(i);
                    s.open = false;
                },
                |s: &mut St, _: &mut Tx| {
                    s.open = false;
                    s.closed += 1;
                },
            ))
    }

    fn rt(open: bool) -> Runtime<St> {
        let mut rt = Runtime::new(
            St {
                open,
                ..St::default()
            },
            view,
            T.window.win_linux,
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt
    }

    fn press(rt: &mut Runtime<St>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(0.0);
    }

    fn info(rt: &Runtime<St>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("element {key}"))
    }

    #[test]
    fn absent_when_closed() {
        let rt = rt(false);
        assert!(rt.find("menu").is_none());
        assert!(rt.find("menu-row0").is_none());
    }

    #[test]
    fn menu_size_and_position_from_tokens() {
        let rt = rt(true);
        let t = info(&rt, "trigger").rect;
        let m = info(&rt, "menu");
        assert!(
            m.rect[2] >= rem(MIN_WIDTH_REM) - 0.01,
            "min width 12 rem, got {}",
            m.rect[2]
        );
        assert!(
            (m.rect[1] - (t[1] + t[3] + GAP)).abs() < 0.01,
            "menu 4 px under its trigger: menu y {} trigger bottom {}",
            m.rect[1],
            t[1] + t[3]
        );
        assert_eq!(m.role, "menu");
        assert!((m.radius - T.radius.control).abs() < 0.01);
        let row0 = info(&rt, "menu-row0");
        assert_eq!(row0.role, "menuitem");
        assert_eq!(row0.accessible_name.as_deref(), Some("Emoji 0"));
    }

    #[test]
    fn down_down_enter_chooses_row_two() {
        let mut rt = rt(true);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.chosen, Some(2));
        assert!(!rt.state.open);
    }

    #[test]
    fn space_chooses_the_focused_row() {
        let mut rt = rt(true);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.chosen, Some(1));
    }

    #[test]
    fn escape_runs_close_handler() {
        let mut rt = rt(true);
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.closed, 1);
        assert_eq!(rt.state.chosen, None);
        assert!(rt.find("menu").is_none());
    }

    #[test]
    fn press_outside_closes() {
        let mut rt = rt(true);
        rt.pointer_move(370.0, 660.0);
        rt.pointer_down(370.0, 660.0);
        rt.pointer_up(370.0, 660.0);
        rt.frame(0.0);
        assert_eq!(rt.state.closed, 1);
        assert_eq!(rt.state.chosen, None);
    }

    #[test]
    fn click_on_row_chooses_it() {
        let mut rt = rt(true);
        rt.click("menu-row1");
        assert_eq!(rt.state.chosen, Some(1));
    }
}
