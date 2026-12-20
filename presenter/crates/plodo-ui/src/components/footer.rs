//! Footer band: logo at the left, status pill at the right (`MainLayout.vue:7-20`, 06 section 6.9).

use rune::{El, el, row};

use super::{glass, glint};
use crate::theme::T;

/// Logo width in px (`<img width="50px">`).
const LOGO_W: f32 = 50.0;
/// Height of the footer band in px, and its gap to the window's edges (none: it is a regular footer, edge to edge).
pub const FOOTER_HEIGHT: f32 = 40.0;
pub const FOOTER_MARGIN: f32 = 0.0;

/// The footer: a regular full-width band at the bottom edge with a hairline on top, logo at the left and the status pill
/// at the right (HIG: a bottom bar holds only a little information about the window's content, never a critical
/// action). `key` names the band; `logo` is the ready logo element (scaled to 50 px wide by the footer); `pill` is the
/// status pill element built by `pill::status_pill`. `reduced` is kept for the caller's symmetry with the glass bars: the
/// band is nearly opaque and needs no fallback. The caller pins it to the bottom.
pub fn footer(key: &str, logo: El, pill: El, _reduced: bool) -> El {
    row()
        .key(key.to_string())
        .w_full()
        .h(FOOTER_HEIGHT)
        .px(T.space.footer_x)
        .items_center()
        .justify_between()
        .fill(glass::ink((246, 246, 248, 238), (28, 28, 30, 238)))
        .child(el().key(format!("{key}-logo")).w(LOGO_W).child(glint::over(
            logo,
            LOGO_W,
            LOGO_W / crate::components::icon::LOGO_ASPECT,
        )))
        .child(el().key(format!("{key}-pill")).child(pill))
        .child(
            el().key(format!("{key}-hairline"))
                .pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(1.0)
                .fill(glass::ink((60, 60, 90, 36), (255, 255, 255, 30))),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, Tx};

    const WIN: (f32, f32) = (382.0, 100.0);

    fn view(_: &(), _: &mut Cx<()>) -> El {
        let logo = el()
            .key("logo")
            .w_full()
            .h(16.0)
            .fill(T.colors.primary.color());
        let pill = el()
            .key("pill")
            .size(70.0, 22.0)
            .fill(T.colors.success.color());
        rune::col().child(footer("footer", logo, pill, false))
    }

    fn rect(rt: &Runtime<()>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap()
            .rect
    }

    #[test]
    fn footer_band_logo_left_pill_right() {
        let mut rt = Runtime::new((), view, WIN, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let band = rect(&rt, "footer");
        assert_eq!((band[0], band[2]), (0.0, WIN.0), "full width");
        let (logo, pill) = (rect(&rt, "logo"), rect(&rt, "pill"));
        let eps = 0.75;
        assert!(
            (logo[0] - T.space.footer_x).abs() < eps,
            "logo at the left padding: {}",
            logo[0]
        );
        assert!((logo[2] - 50.0).abs() < eps, "logo 50 px wide: {}", logo[2]);
        assert!(
            (pill[0] + pill[2] - (WIN.0 - T.space.footer_x)).abs() < eps,
            "pill at the right padding"
        );
        let want_h = FOOTER_HEIGHT;
        assert!(
            (band[3] - want_h).abs() < eps,
            "band height {} wants {want_h}",
            band[3]
        );
    }

    #[test]
    fn footer_is_a_flush_full_width_band_with_a_hairline() {
        let mut rt = Runtime::new((), view, WIN, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let band = rect(&rt, "footer");
        assert_eq!((band[0], band[2]), (0.0, WIN.0), "edge to edge");
        let line = rect(&rt, "footer-hairline");
        assert!(
            (line[1] - band[1]).abs() < 0.01 && (line[3] - 1.0).abs() < 0.01,
            "a 1 px line on top"
        );
    }

    use plodo_core::machine::Pill;

    use crate::components::pill::status_pill;

    struct Real {
        pill: Pill,
    }

    fn real_view(s: &Real, _: &mut Cx<Real>) -> El {
        let logo = el()
            .key("logo")
            .w_full()
            .h(16.0)
            .fill(T.colors.primary.color());
        let pill = status_pill(
            "pill",
            s.pill,
            el().size(14.667, 14.667).fill(T.colors.primary.color()),
            |_: &mut Real, _: &mut Tx| {},
        );
        rune::col().child(footer("footer", logo, pill, false))
    }

    fn rect_real(rt: &Runtime<Real>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element {key}"))
            .rect
    }

    #[test]
    fn footer_logo_does_not_move_with_pill_text() {
        for win in [(382.0, 100.0), (400.0, 100.0)] {
            let mut logo_at: Option<[f32; 4]> = None;
            for pill in [
                Pill::Ready,
                Pill::Connecting,
                Pill::Connected,
                Pill::Reconnecting { in_secs: 5 },
                Pill::Reconnecting { in_secs: 10 },
                Pill::Reconnecting { in_secs: 100 },
            ] {
                let mut rt = Runtime::new(Real { pill }, real_view, win, Env::new(true, 1.0));
                rt.frame(0.0);
                rt.settle_all();
                rt.frame(1.0 / 60.0);
                let logo = rect_real(&rt, "logo");
                let group = rect_real(&rt, "pill-group");
                let eps = 0.1;
                assert!(
                    (logo[2] - 50.0).abs() < eps,
                    "{pill:?} at {win:?}: logo squeezed to {}",
                    logo[2]
                );
                assert!(
                    logo_at.is_none_or(|l| l == logo),
                    "{pill:?} at {win:?}: logo moved to {logo:?}, was {logo_at:?}"
                );
                logo_at = Some(logo);
                assert!(
                    (group[0] + group[2] - (win.0 - T.space.footer_x)).abs() < eps,
                    "{pill:?} at {win:?}: the pill stays at the right padding, so it grows to the left"
                );
                assert!(
                    logo[0] + logo[2] <= group[0],
                    "{pill:?} at {win:?}: pill overlaps the logo"
                );
            }
        }
    }
}
