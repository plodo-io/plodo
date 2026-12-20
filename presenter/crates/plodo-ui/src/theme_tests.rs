//! Tests of the tokens against the table in plan section 9.1 (values typed out again here on purpose).

use rune::{Env, Runtime, Tx, el};

use crate::fonts::{self};
use crate::theme::T;

const EPS: f32 = 0.001;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < EPS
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
