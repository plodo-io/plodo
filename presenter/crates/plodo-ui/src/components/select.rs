//! Display select: the picker of the screen that shows the celebration.
//!
//! Rune at the pinned rev has no element-local state (`Cx` offers none; rune-kit's `Select` keeps its
//! open state in a model the app owns), so the open/closed state is an argument, as for the dropdown.

use std::rc::Rc;

use rune::{Align, El, HasPopup, Key, KeyEvent, Side, Tx, col, row, text};

use super::dropdown::{focus_ring, with_menu_shadow};
use super::icon::SELECT_ARROW_BOX;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};
use plodo_core::app::strings;

/// Gap between the select and its list.
pub const GAP: f32 = 4.0;

/// Bulma 0.7.5 select.sass: `.select select { padding-right: 2.5em }` leaves this much room at the right for the arrow.
const ARROW_AREA: f32 = 2.5 * rem(1.0);
/// The arrow is `.select::after` (`%arrow`, mixins.sass): a `0.5em` box (`box-sizing: border-box`), `right: 1.125em` of the
/// select's outer edge, `top: 50%` with `margin-top: -0.375em`. Its centre is `1.125em + 0.25em` from the right edge
/// of the select; see `ARROW_LIFT` for the height.
const ARROW_BOX: f32 = 0.5 * rem(1.0);
/// Distance of the arrow's centre from the outer right edge of the select.
const ARROW_CENTRE_FROM_RIGHT: f32 = 1.125 * rem(1.0) + ARROW_BOX / 2.0;
/// How far above the middle of the select the arrow's centre stands: the box's top is at `50% - 0.375em`, so its centre
/// is at `50% - 0.375em + 0.25em`.
const ARROW_LIFT: f32 = (0.375 - 0.25) * rem(1.0);
/// Right margin of the arrow element, from the padding edge (inside the 1 px border): the drawn element is
/// `SELECT_ARROW_BOX` wide and centred on the arrow's centre.
const ARROW_RIGHT: f32 = ARROW_CENTRE_FROM_RIGHT - 1.0 - SELECT_ARROW_BOX / 2.0;
// OPEN: the placeholder colour is not in the theme (Bulma uses `$grey-light` for `::placeholder`, which is `colors.switch_off`).
const PLACEHOLDER: crate::theme::Rgba = T.colors.switch_off;
// OPEN: Rune at this rev has no hover-border setter; the hover border `#B5B5B5` (`T.control.hover_border`) is not drawn.
// OPEN: the minimum width of the open list (the plan gives none for the select); same as the dropdown menu.
const LIST_MIN_WIDTH_REM: f32 = 12.0;
/// Bulma 0.7.5 dropdown.sass `.dropdown-item`: `padding: 0.375rem 1rem`, as in the dropdown.
const ITEM_PAD_Y_REM: f32 = 0.375;
const ITEM_PAD_X_REM: f32 = 1.0;

/// A closed select, plus its list when `open`.
///
/// - `key`: key of the whole component; the trigger is `{key}-trigger`, the list `{key}-list`, option `i` is `{key}-opt{i}`.
/// - `name`: the accessible name of the trigger (plan 9.7: "Celebration screen").
/// - `labels`: one text per display, for example "Primary (2560x1440)".
/// - `chosen`: the index shown, or `None` to show `strings::SCREEN_PLACEHOLDER`.
/// - `chevron`: the arrow, ready made (`icon::select_arrow`, secondary colour, `SELECT_ARROW_BOX` square).
/// - `open`: whether the app state says the list is open.
/// - `on_toggle`: runs on a press, Enter or Space on the trigger, and on Down while closed: the caller flips `open`.
/// - `on_close`: runs on Escape and on a press outside the list.
/// - `on_choose`: runs with the index of the chosen display; the caller closes the list in the same step.
#[allow(clippy::too_many_arguments)]
pub fn select<S: 'static>(
    key: &str,
    name: &str,
    labels: &[String],
    chosen: Option<usize>,
    chevron: El,
    open: bool,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
    on_choose: impl Fn(&mut S, &mut Tx, usize) + 'static,
) -> El {
    let mut open_list = None;
    let root = select_with(
        key,
        name,
        labels,
        chosen,
        chevron,
        open,
        on_toggle,
        on_close,
        on_choose,
        |list| open_list = Some(list),
    );
    match open_list {
        Some(list) => root.child(list),
        None => root,
    }
}

/// [`select`], but the open list is handed to `place` instead of being a child of the returned trigger row: the
/// caller mounts it where it draws above its siblings and is not clipped (an anchored overlay draws in tree order).
#[allow(clippy::too_many_arguments)]
pub fn select_with<S: 'static>(
    key: &str,
    name: &str,
    labels: &[String],
    chosen: Option<usize>,
    chevron: El,
    open: bool,
    on_toggle: impl Fn(&mut S, &mut Tx) + 'static,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
    on_choose: impl Fn(&mut S, &mut Tx, usize) + 'static,
    place: impl FnOnce(El),
) -> El {
    let trigger_key = format!("{key}-trigger");
    let shown = chosen.and_then(|i| labels.get(i)).map(String::as_str);
    let on_toggle = Rc::new(on_toggle);
    let toggle_key = Rc::clone(&on_toggle);

    let font_px = fonts::style(Role::Body).size;
    let label = text(shown.unwrap_or(strings::SCREEN_PLACEHOLDER))
        .key(format!("{key}-text"))
        .font(fonts::style(Role::Body))
        .color(if shown.is_some() {
            T.colors.text_strong.color()
        } else {
            PLACEHOLDER.color()
        })
        .a11y_hidden();
    let trigger = row()
        .key(trigger_key.clone())
        .role("combobox")
        .label(name)
        .a11y_value(shown.unwrap_or(strings::SCREEN_PLACEHOLDER))
        .has_popup(HasPopup::Listbox)
        .expanded(open)
        .focusable(true)
        .h(T.control.height(font_px))
        .pl(T.control.pad_x(font_px))
        .center_y()
        .fill(T.colors.surface.color())
        .border(T.control.border, T.colors.border.color())
        .border_layout()
        .radius(T.radius.control)
        .on_press(move |s: &mut S, tx: &mut Tx| on_toggle(s, tx))
        .on_key(move |s: &mut S, ev: &KeyEvent, tx: &mut Tx| {
            if !open && matches!(ev.key, Key::Down) {
                toggle_key(s, tx);
                true
            } else {
                false
            }
        })
        .child(label)
        .child(
            chevron
                .key(format!("{key}-arrow"))
                .a11y_hidden()
                .ml(ARROW_AREA - ARROW_RIGHT - SELECT_ARROW_BOX)
                .mr(ARROW_RIGHT)
                .mb(2.0 * ARROW_LIFT),
        );
    let trigger = focus_ring(trigger);

    if open {
        place(list(
            key,
            &trigger_key,
            name,
            labels,
            chosen,
            on_close,
            on_choose,
        ));
    }
    row().key(key).child(trigger)
}

fn list<S: 'static>(
    key: &str,
    trigger_key: &str,
    name: &str,
    labels: &[String],
    chosen: Option<usize>,
    on_close: impl Fn(&mut S, &mut Tx) + 'static,
    on_choose: impl Fn(&mut S, &mut Tx, usize) + 'static,
) -> El {
    let on_choose = Rc::new(on_choose);
    let mut menu = col()
        .key(format!("{key}-list"))
        .role("listbox")
        .label(name)
        .min_w(rem(LIST_MIN_WIDTH_REM))
        .py(rem(0.5))
        .fill(T.colors.surface.color())
        .radius(T.radius.control)
        .anchored(trigger_key, Side::Bottom, Align::End, GAP)
        .focus_group()
        .focus_return(trigger_key)
        .modal_tx(true, on_close);
    menu = with_menu_shadow(menu);
    let start = chosen.filter(|i| *i < labels.len()).unwrap_or(0);
    for (i, l) in labels.iter().enumerate() {
        let choose = Rc::clone(&on_choose);
        let mut item = row()
            .key(format!("{key}-opt{i}"))
            .role("option")
            .label(l.clone())
            .checked(chosen == Some(i))
            .focusable(true)
            .px(rem(ITEM_PAD_X_REM))
            .py(rem(ITEM_PAD_Y_REM))
            .center_y()
            .hover(T.colors.footer.color())
            .on_press(move |s: &mut S, tx: &mut Tx| choose(s, tx, i))
            .child(
                text(l.clone())
                    .font(fonts::style(Role::Body))
                    .color(T.colors.text.color())
                    .a11y_hidden(),
            );
        if i == start {
            item = item.autofocus();
        }
        menu = menu.child(focus_ring(item));
    }
    menu
}

#[cfg(test)]
mod tests {
    use rune::{Env, KeyEvent, Mods, Runtime, el};

    use super::*;

    #[derive(Default)]
    struct St {
        open: bool,
        chosen: Option<usize>,
        picks: Vec<usize>,
    }

    fn view(s: &St, _: &mut rune::Cx<St>) -> El {
        let labels = vec![
            "Primary (2560x1440)".to_string(),
            "External 1: (1920x1080)".to_string(),
        ];
        col().w_full().h_full().child(select(
            "sel",
            "Celebration screen",
            &labels,
            s.chosen,
            el().size(10.0, 10.0).fill(T.colors.secondary.color()),
            s.open,
            |s: &mut St, _: &mut Tx| s.open = !s.open,
            |s: &mut St, _: &mut Tx| s.open = false,
            |s: &mut St, _: &mut Tx, i| {
                s.chosen = Some(i);
                s.picks.push(i);
                s.open = false;
            },
        ))
    }

    fn rt(chosen: Option<usize>) -> Runtime<St> {
        let mut rt = Runtime::new(
            St {
                chosen,
                ..St::default()
            },
            view,
            T.window.win_linux,
            Env::new(true, 1.0),
        );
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

    #[test]
    fn placeholder_when_nothing_chosen() {
        let rt = rt(None);
        let t = info(&rt, "sel-text");
        assert_eq!(t.text.as_deref(), Some(strings::SCREEN_PLACEHOLDER));
        let trig = info(&rt, "sel-trigger");
        assert_eq!(trig.role, "combobox");
        assert_eq!(trig.accessible_name.as_deref(), Some("Celebration screen"));
    }

    #[test]
    fn label_when_chosen_and_size_from_tokens() {
        let rt = rt(Some(0));
        assert_eq!(
            info(&rt, "sel-text").text.as_deref(),
            Some("Primary (2560x1440)")
        );
        let trig = info(&rt, "sel-trigger");
        assert!(
            (trig.rect[3] - T.control.height(fonts::style(Role::Body).size)).abs() < 0.01,
            "height {}",
            trig.rect[3]
        );
        assert!((trig.radius - T.radius.control).abs() < 0.01);
    }

    #[test]
    fn choosing_runs_handler_with_index() {
        let mut rt = rt(None);
        rt.click("sel-trigger");
        assert!(rt.state.open);
        assert!(rt.find("sel-list").is_some());
        rt.click("sel-opt1");
        assert_eq!(rt.state.picks, vec![1]);
        assert_eq!(
            info(&rt, "sel-text").text.as_deref(),
            Some("External 1: (1920x1080)")
        );
        assert!(rt.find("sel-list").is_none());
    }

    #[test]
    fn keyboard_down_enter_and_escape() {
        let mut rt = rt(Some(0));
        rt.update(|s, _| s.open = true);
        rt.frame(0.0);
        press(&mut rt, Key::Down);
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.picks, vec![1]);
        rt.update(|s, _| s.open = true);
        rt.frame(0.0);
        press(&mut rt, Key::Escape);
        assert!(!rt.state.open);
        assert_eq!(rt.state.picks, vec![1]);
    }

    #[test]
    fn down_on_trigger_opens_the_list() {
        let mut rt = rt(None);
        press(&mut rt, Key::Tab);
        assert!(info(&rt, "sel-trigger").focused, "Tab focuses the trigger");
        press(&mut rt, Key::Down);
        assert!(rt.state.open);
    }
}
