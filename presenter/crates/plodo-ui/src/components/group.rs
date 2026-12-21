//! Button group: the session id, the copy button, the copy-QR-code button and the open-in-browser button, joined.

use rune::{El, Tx, row, text};

use super::dropdown::focus_ring;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};
use plodo_core::app::strings;

/// Bulma 0.7.5 button.sass: `padding-left` and `padding-right` are `$button-padding-horizontal` = `0.75em`, outside the
/// 1 px border.
const BUTTON_PAD_X_EM: f32 = 0.75;

/// The button group's height in px: a control at body size (`2.25em`).
pub fn height() -> f32 {
    T.control.height(rem(1.0))
}

/// The first button holds the id text; the two others hold an icon alone and are joined to their left neighbour.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Id,
    Icon,
}

fn button<S: 'static>(
    key: String,
    name: String,
    tooltip: &str,
    corners: [f32; 4],
    kind: Kind,
    content: El,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let mut b = row()
        .key(key)
        .role("button")
        .label(name)
        .help(tooltip)
        .focusable(true)
        .h(height())
        .px(BUTTON_PAD_X_EM * rem(1.0))
        .center()
        .fill(T.colors.surface.color())
        .border(T.control.border, T.colors.border.color())
        .border_layout()
        .corners(corners)
        .on_press(move |s: &mut S, tx: &mut Tx| on_press(s, tx))
        .child(content);
    if kind == Kind::Icon {
        // A button with an icon alone: padding 2 x 0.75em, border 2 x 1 px, the icon `1.5em` wide with side margins of
        // `calc(-0.375em - 1px)` (button.sass), which comes to `2.25em`: a square.
        b = b.w(height());
        // Neighbours share one border line: overlap by the border width.
        b = b.ml(-T.control.border);
    }
    focus_ring(b)
}

/// The three joined buttons of the "Session ID" row.
///
/// - `key`: key of the group; the buttons are `{key}-id`, `{key}-copy`, `{key}-qr` and `{key}-open`.
/// - `id`: the session id, shown in the mono face, bold, secondary colour.
/// - `copy_icon`: the copy icon, ready made (secondary colour; the caller sizes it).
/// - `qr_icon`: the QR-code icon, ready made (secondary colour).
/// - `open_icon`: the external-link icon, ready made (blue-grey `#6A75A0`).
/// - `on_id`: runs when the id is pressed; the old app copies the id, so the caller passes its copy action.
/// - `on_copy`: runs when the copy icon is pressed.
/// - `on_qr`: runs when the QR icon is pressed (copies the join QR code as a picture).
/// - `on_open`: runs when the open icon is pressed.
///
/// Tooltips are `strings::SESSION_COPY_TOOLTIP` (id and copy), `strings::SESSION_QR_TOOLTIP` and `strings::SESSION_OPEN_TOOLTIP`.
#[allow(clippy::too_many_arguments)]
pub fn button_group<S: 'static>(
    key: &str,
    id: &str,
    copy_icon: El,
    qr_icon: El,
    open_icon: El,
    on_id: impl Fn(&mut S, &mut Tx) + 'static,
    on_copy: impl Fn(&mut S, &mut Tx) + 'static,
    on_qr: impl Fn(&mut S, &mut Tx) + 'static,
    on_open: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let r = T.radius.control;
    let id_text = text(id)
        .font(fonts::style(Role::MonoId))
        .color(T.colors.secondary.color())
        .a11y_hidden();
    let copy_name = format!("Copy session ID {id}");
    row()
        .key(key)
        .child(button(
            format!("{key}-id"),
            copy_name.clone(),
            strings::SESSION_COPY_TOOLTIP,
            [r, 0.0, 0.0, r],
            Kind::Id,
            id_text,
            on_id,
        ))
        .child(button(
            format!("{key}-copy"),
            copy_name,
            strings::SESSION_COPY_TOOLTIP,
            [0.0, 0.0, 0.0, 0.0],
            Kind::Icon,
            copy_icon.a11y_hidden(),
            on_copy,
        ))
        .child(button(
            format!("{key}-qr"),
            "Copy QR code for the join page".to_string(),
            strings::SESSION_QR_TOOLTIP,
            [0.0, 0.0, 0.0, 0.0],
            Kind::Icon,
            qr_icon.a11y_hidden(),
            on_qr,
        ))
        .child(button(
            format!("{key}-open"),
            "Open session in browser".to_string(),
            strings::SESSION_OPEN_TOOLTIP,
            [0.0, r, r, 0.0],
            Kind::Icon,
            open_icon.a11y_hidden(),
            on_open,
        ))
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime, col, el};

    use super::*;

    #[derive(Default)]
    struct St {
        id: u32,
        copy: u32,
        qr: u32,
        open: u32,
    }

    fn view(_: &St, _: &mut Cx<St>) -> El {
        col().w_full().h_full().child(button_group(
            "grp",
            "ZIT-JH7",
            el().size(14.0, 14.0).fill(T.colors.secondary.color()),
            el().size(14.0, 14.0).fill(T.colors.secondary.color()),
            el().size(14.0, 14.0).fill(T.colors.muted.color()),
            |s: &mut St, _: &mut Tx| s.id += 1,
            |s: &mut St, _: &mut Tx| s.copy += 1,
            |s: &mut St, _: &mut Tx| s.qr += 1,
            |s: &mut St, _: &mut Tx| s.open += 1,
        ))
    }

    fn rt() -> Runtime<St> {
        let mut rt = Runtime::new(St::default(), view, T.window.win_linux, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn info(rt: &Runtime<St>, key: &str) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
            .unwrap_or_else(|| panic!("element {key}"))
    }

    #[test]
    fn names_and_tooltips() {
        let rt = rt();
        let a = info(&rt, "grp-id");
        assert_eq!(
            a.accessible_name.as_deref(),
            Some("Copy session ID ZIT-JH7")
        );
        assert_eq!(a.help.as_deref(), Some(strings::SESSION_COPY_TOOLTIP));
        assert_eq!(
            info(&rt, "grp-copy").help.as_deref(),
            Some(strings::SESSION_COPY_TOOLTIP)
        );
        let q = info(&rt, "grp-qr");
        assert_eq!(
            q.accessible_name.as_deref(),
            Some("Copy QR code for the join page")
        );
        assert_eq!(q.help.as_deref(), Some(strings::SESSION_QR_TOOLTIP));
        let o = info(&rt, "grp-open");
        assert_eq!(
            o.accessible_name.as_deref(),
            Some("Open session in browser")
        );
        assert_eq!(o.help.as_deref(), Some(strings::SESSION_OPEN_TOOLTIP));
    }

    #[test]
    fn each_button_runs_its_own_handler() {
        let mut rt = rt();
        rt.click("grp-id");
        let n = |rt: &Runtime<St>| (rt.state.id, rt.state.copy, rt.state.qr, rt.state.open);
        assert_eq!(n(&rt), (1, 0, 0, 0));
        rt.click("grp-copy");
        assert_eq!(n(&rt), (1, 1, 0, 0));
        rt.click("grp-qr");
        assert_eq!(n(&rt), (1, 1, 1, 0));
        rt.click("grp-open");
        assert_eq!(n(&rt), (1, 1, 1, 1));
    }
}
