//! Tests of the tokens against the table in plan section 9.1 (values typed out again here on purpose).

use rune::tok::Family;
use rune::{Env, Runtime, Tx, col, el, text};

use crate::fonts::{self, Role};
use crate::theme::{ROOT_PX, T, rem};

const EPS: f32 = 0.001;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn theme_rem() {
    assert!(close(ROOT_PX, 14.667));
    assert!(close(rem(1.0), 14.667));
    assert!(close(rem(2.0), 29.334));
    assert!(close(rem(0.5), 7.3335));
    assert!(close(rem(0.0), 0.0));
}

#[test]
fn theme_colors_match_plan_table() {
    // (name, expected 0xRRGGBB, actual)
    let rows: [(&str, u32, u32); 16] = [
        ("primary", 0x1B1464, T.colors.primary.hex()),
        ("secondary", 0x2E3192, T.colors.secondary.hex()),
        ("success", 0x22D56D, T.colors.success.hex()),
        ("danger", 0xF02B5C, T.colors.danger.hex()),
        ("highlight", 0x97F2F1, T.colors.highlight.hex()),
        ("lightblue", 0xE5E3F9, T.colors.lightblue.hex()),
        (
            "lightblue_darker",
            0xD1CEF5,
            T.colors.lightblue_darker.hex(),
        ),
        ("bg", 0xFAFAFA, T.colors.bg.hex()),
        ("surface", 0xFFFFFF, T.colors.surface.hex()),
        ("footer", 0xF5F5F5, T.colors.footer.hex()),
        ("switch_off", 0xB5B5B5, T.colors.switch_off.hex()),
        ("text", 0x4A4A4A, T.colors.text.hex()),
        ("text_strong", 0x363636, T.colors.text_strong.hex()),
        ("border", 0xDBDBDB, T.colors.border.hex()),
        ("muted", 0x7A7A7A, T.colors.muted.hex()),
        ("footnote", 0xB5B5B5, T.colors.footnote.hex()),
    ];
    for (name, want, got) in rows {
        assert_eq!(want, got, "color.{name}");
    }
    // alpha colours: (r, g, b, a8)
    let f = T.colors.focus_ring;
    assert_eq!((f.r, f.g, f.b, f.a), (46, 49, 146, 64)); // .25
    let g = T.colors.switch_glow;
    assert_eq!((g.r, g.g, g.b, g.a), (27, 20, 100, 204)); // .8
    assert_eq!((T.colors.surface.a, T.colors.primary.a), (255, 255));
}

#[test]
fn theme_color_conversion_is_srgb_decode() {
    let c = T.colors.surface.color();
    assert!(close(c.r, 1.0) && close(c.g, 1.0) && close(c.b, 1.0) && close(c.a, 1.0));
    let p = T.colors.primary.color(); // 0x1B = 27 -> linear ~0.0103
    assert!(
        close(p.r, 0.0103) || (p.r - 0.0103).abs() < 0.001,
        "{}",
        p.r
    );
    assert!(p.b > p.r && p.a == 1.0);
}

#[test]
fn theme_sizes_space_radius_control() {
    assert!(close(T.space.section, 14.667));
    assert!(close(T.space.card_padding, 14.667));
    assert!(close(T.space.card_gap, 0.8 * 14.667)); // 11.73
    assert!(close(T.space.footer_y, 0.5 * 14.667));
    assert!(close(T.space.footer_x, 14.667));
    assert!(close(T.space.tabs_top, 14.667));
    assert!(close(T.radius.control, 4.0));
    assert!(std::hint::black_box(T.radius.pill) >= 999.0);
    assert!(close(T.control.height(14.667), 33.0)); // 2.25em
    assert!((T.control.height(1.5 * 14.667) - 49.5).abs() < 0.02); // large button, plan: 49.5
    assert!(close(T.control.border, 1.0));
    assert!(close(T.control.pad_y(16.0), 5.0)); // 0.375em - 1px
    assert!(close(T.control.pad_x(16.0), 9.0)); // 0.625em - 1px
    assert_eq!(T.control.hover_border.hex(), 0xB5B5B5);
    assert!(close(T.control.disabled_opacity, 0.5));
}

#[test]
fn theme_shadows_tabs_motion_window() {
    let m = T.shadows.menu;
    assert_eq!(
        (m[0].dx, m[0].dy, m[0].blur, m[0].spread),
        (0.0, 2.0, 3.0, 0.0)
    );
    assert_eq!(
        (m[0].color.r, m[0].color.g, m[0].color.b, m[0].color.a),
        (10, 10, 10, 26)
    ); // .1
    assert_eq!((m[1].dy, m[1].blur, m[1].spread), (0.0, 0.0, 1.0));
    assert_eq!(m[1].color.a, 26);
    let c = T.shadows.card;
    assert!(close(c[0].dy, 7.3335) && close(c[0].blur, 14.667) && close(c[0].spread, -1.833375));
    assert_eq!(
        (c[0].color.r, c[0].color.g, c[0].color.b, c[0].color.a),
        (27, 20, 100, 26)
    ); // .10
    assert_eq!((c[1].blur, c[1].spread, c[1].color.a), (0.0, 1.0, 5)); // .02
    assert!(close(T.tab.line, 1.0) && T.tab.line_color.hex() == 0xDBDBDB);
    assert!(close(T.tab.pad_y_em, 0.5) && close(T.tab.pad_x_em, 1.0));
    assert_eq!(T.tab.text.hex(), 0x4A4A4A);
    assert!(close(T.tab.active_line, 1.0) && T.tab.active_color.hex() == 0x2E3192);
    assert!(close(T.motion.control, 0.086) && close(T.motion.switch_thumb, 0.15));
    assert_eq!(T.window.win_linux, (382.0, 674.0));
    assert_eq!(T.window.macos, (400.0, 715.0));
}

#[test]
fn theme_type_scale() {
    // (role, size px, weight): the old app's sizes; macOS scales text to its 13 pt body, with a floor for small text.
    #[cfg(target_os = "macos")]
    let rows = [
        (Role::Body, 13.0, 400.0),
        (Role::Title, 26.0, 700.0),
        (Role::Subtitle, 16.25, 400.0),
        (Role::Title5, 16.25, 700.0),
        (Role::Heading, 10.5, 400.0),
        (Role::Tag, 10.5, 400.0),
        (Role::SessionTag, 10.2669, 400.0),
        (Role::ButtonLarge, 19.5, 400.0),
        (Role::MonoId, 13.0, 700.0),
    ];
    #[cfg(not(target_os = "macos"))]
    let rows = [
        (Role::Body, 14.667, 400.0),
        (Role::Title, 29.334, 700.0),
        (Role::Subtitle, 18.33375, 400.0),
        (Role::Title5, 18.33375, 700.0),
        (Role::Heading, 11.0, 400.0),
        (Role::Tag, 11.00025, 400.0),
        (Role::SessionTag, 10.2669, 400.0),
        (Role::ButtonLarge, 22.0005, 400.0),
        (Role::MonoId, 14.667, 700.0),
    ];
    for (role, size, weight) in rows {
        let s = fonts::style(role);
        assert!(close(s.size, size), "{role:?} size {}", s.size);
        assert!(close(s.weight, weight), "{role:?} weight");
        assert!(matches!(s.family, Family::Named(_)), "{role:?} family");
    }
    let (body, title) = (fonts::style(Role::Body), fonts::style(Role::Title));
    assert!(close(body.line_height, body.size * 1.5));
    assert!(close(title.line_height, title.size * 1.125));
    assert!(close(fonts::style(Role::Heading).tracking, 1.0));
    assert_eq!(fonts::style(Role::Body).family, Family::Named("Quicksand"));
    assert_eq!(
        fonts::style(Role::MonoId).family,
        Family::Named("Courier Prime")
    );
}

#[test]
fn theme_fonts_parse_with_expected_family() {
    let files: [(&str, &'static [u8], &str); 4] = [
        ("Quicksand-Regular", fonts::QUICKSAND_REGULAR, "Quicksand"),
        ("Quicksand-Bold", fonts::QUICKSAND_BOLD, "Quicksand"),
        (
            "CourierPrime-Regular",
            fonts::COURIER_PRIME_REGULAR,
            "Courier Prime",
        ),
        (
            "CourierPrime-Bold",
            fonts::COURIER_PRIME_BOLD,
            "Courier Prime",
        ),
    ];
    let _rt = Runtime::new(
        (),
        |_: &(), _: &mut rune::Cx<()>| el(),
        (10.0, 10.0),
        Env::new(true, 1.0),
    );
    let mut tx = Tx::default();
    for (name, bytes, family) in files {
        assert!(bytes.len() > 50_000, "{name} embedded");
        let got = tx.add_static_font(bytes);
        assert!(
            got.iter().any(|f| f == family),
            "{name}: registered {got:?}"
        );
    }
    let all = fonts::register(&mut tx);
    assert_eq!(all.len(), 4);
    assert_eq!((fonts::QUICKSAND, fonts::COURIER_PRIME), fonts::FAMILIES);
}

/// Draws "plodo" in `family` over a primary box; returns (box rect, glyph quad rects).
fn draw(family: Family) -> ([f32; 4], Vec<[f32; 4]>) {
    use rune::tok::TextStyle;
    fn view(_: &(), _: &mut rune::Cx<()>) -> rune::El {
        col()
            .w_full()
            .h_full()
            .fill(T.colors.bg.color())
            .child(
                el().key("box")
                    .size(120.0, 80.0)
                    .fill(T.colors.primary.color()),
            )
            .child(
                text("plodo")
                    .key("label")
                    .font(STYLE.with(|s| s.get()))
                    .color(T.colors.secondary.color()),
            )
    }
    thread_local!(static STYLE: std::cell::Cell<TextStyle> = const { std::cell::Cell::new(TextStyle::new(29.0, 700.0)) });
    STYLE.with(|s| s.set(fonts::style(Role::Title).family(family)));
    let mut rt = Runtime::new((), view, T.window.win_linux, Env::new(true, 1.0));
    let mut tx = Tx::default();
    assert_eq!(fonts::register(&mut tx).len(), 4);
    rt.frame(0.0);
    assert!(rt.find("box").is_some(), "box laid out");
    assert!(rt.find("label").is_some(), "label laid out");
    // Instance fills are 8-bit sRGB scaled to 0..1.
    let near = |a: [f32; 4], c: crate::theme::Rgba| {
        let want = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0);
        (0..3).all(|k| (a[k] - want[k]).abs() < 0.01) && a[3] > 0.99
    };
    let boxes: Vec<_> = rt
        .instances()
        .iter()
        .filter(|i| near(i.fill, T.colors.primary))
        .collect();
    assert_eq!(boxes.len(), 1, "one primary-coloured box");
    let glyphs = rt
        .instances()
        .iter()
        .filter(|i| near(i.fill, T.colors.secondary))
        .map(|i| i.rect)
        .collect();
    (boxes[0].rect, glyphs)
}

#[test]
fn theme_headless_draws_text_and_primary_box() {
    let (b, quicksand) = draw(Family::Named(fonts::QUICKSAND));
    assert_eq!(b, [0.0, 0.0, 120.0, 80.0]);
    assert_eq!(quicksand.len(), 5, "one glyph quad per letter of 'plodo'");
    let (_, sans) = draw(Family::Sans);
    let extent = |g: &[[f32; 4]]| g.iter().map(|r| r[0] + r[2]).fold(0.0, f32::max);
    assert!(
        (extent(&quicksand) - extent(&sans)).abs() > 0.5 || quicksand != sans,
        "Quicksand shapes differently from the default sans"
    );
}
