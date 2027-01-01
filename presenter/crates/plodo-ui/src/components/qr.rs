//! The join QR code: on screen and as the picture "Copy QR" puts on the clipboard, one drawing for both.
//!
//! Branded, and still a QR code first: the plodo blues, rounded modules, the square logo in the middle (error correction level H
//! tolerates it, and `plodo-app`'s tests read the picture back with an independent decoder), on a white card with the
//! four-module quiet zone the standard asks for.

use std::cell::RefCell;

use qrcode::{Color, EcLevel, QrCode};
use rune::{El, Pixels, SurfaceFit, el};
use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, PixmapPaint,
    Point, Shader, SpreadMode, Transform,
};

/// The logo in the middle: the square plodo icon (the app icon's source).
const LOGO_PNG: &[u8] = include_bytes!("../../../../packaging/plodo-1024.png");

/// The longest side of the picture in px: sharp on a full-screen slide, small enough to paste at once.
const TARGET_PX: u32 = 1200;
/// Quiet zone around the code, in modules (ISO/IEC 18004 asks for four).
const QUIET: u32 = 4;
/// Side of the logo badge as a share of the code's modules: under 4 % of the area, well inside what level H restores.
const BADGE_SHARE: f32 = 0.21;

/// The plodo blues of the logo (`#1b1464` to `#2e3192`).
const NAVY: (u8, u8, u8) = (0x1b, 0x14, 0x64);
const BLUE: (u8, u8, u8) = (0x2e, 0x31, 0x92);

/// A picture, straight (not premultiplied) RGBA, row by row.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Draws the QR code of `url`.
pub fn render(url: &str) -> Result<Picture, String> {
    let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::H)
        .map_err(|e| format!("could not encode the link: {e}"))?;
    let n = u32::try_from(code.width()).map_err(|_| "code too large".to_string())?;
    let cells = n + 2 * QUIET;
    let m = (TARGET_PX / cells).max(4);
    let size = m * cells;
    let mf = m as f32;

    let mut pix = Pixmap::new(size, size).ok_or("could not allocate the picture")?;

    // The white card, rounded: outside the corners the picture is transparent.
    let mut white = Paint::default();
    white.set_color_rgba8(255, 255, 255, 255);
    white.anti_alias = true;
    let card = rounded_rect(0.0, 0.0, size as f32, size as f32, size as f32 * 0.07);
    pix.fill_path(
        &card,
        &white,
        FillRule::Winding,
        Transform::identity(),
        None,
    );

    let ink = Paint {
        anti_alias: true,
        shader: LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(size as f32, size as f32),
            vec![
                GradientStop::new(
                    0.0,
                    tiny_skia::Color::from_rgba8(NAVY.0, NAVY.1, NAVY.2, 255),
                ),
                GradientStop::new(
                    1.0,
                    tiny_skia::Color::from_rgba8(BLUE.0, BLUE.1, BLUE.2, 255),
                ),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Shader::SolidColor(tiny_skia::Color::from_rgba8(
            NAVY.0, NAVY.1, NAVY.2, 255,
        ))),
        ..Paint::default()
    };

    let origin = QUIET as f32 * mf;
    let dark = |x: u32, y: u32| code[(x as usize, y as usize)] == Color::Dark;
    let in_finder =
        |x: u32, y: u32| (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7);
    let badge = (n as f32 * BADGE_SHARE).ceil().max(5.0);
    let (b0, b1) = (
        ((n as f32 - badge) / 2.0).floor(),
        ((n as f32 + badge) / 2.0).ceil(),
    );
    let under_badge = |x: u32, y: u32| {
        let (fx, fy) = (x as f32, y as f32);
        fx >= b0 - 0.5 && fx < b1 + 0.5 && fy >= b0 - 0.5 && fy < b1 + 0.5
    };

    // The data modules: softly rounded squares. Touching, with mild corners and finder patterns that keep their square geometry: a
    // strict decoder (the test's) reads it, which a gap between the modules or round finders break.
    let mut dots = PathBuilder::new();
    for y in 0..n {
        for x in 0..n {
            if in_finder(x, y) || under_badge(x, y) || !dark(x, y) {
                continue;
            }
            push_rounded_rect(
                &mut dots,
                origin + x as f32 * mf,
                origin + y as f32 * mf,
                mf,
                mf,
                mf * 0.28,
            );
        }
    }
    if let Some(path) = dots.finish() {
        pix.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
    }

    // The three finder patterns: a ring and a centre with softened corners.
    for (fx, fy) in [(0, 0), (n - 7, 0), (0, n - 7)] {
        let (x, y) = (origin + fx as f32 * mf, origin + fy as f32 * mf);
        let mut ring = PathBuilder::new();
        push_rounded_rect(&mut ring, x, y, 7.0 * mf, 7.0 * mf, 0.8 * mf);
        push_rounded_rect(&mut ring, x + mf, y + mf, 5.0 * mf, 5.0 * mf, 0.3 * mf);
        if let Some(path) = ring.finish() {
            pix.fill_path(&path, &ink, FillRule::EvenOdd, Transform::identity(), None);
        }
        let mut core = PathBuilder::new();
        push_rounded_rect(
            &mut core,
            x + 2.0 * mf,
            y + 2.0 * mf,
            3.0 * mf,
            3.0 * mf,
            0.4 * mf,
        );
        if let Some(path) = core.finish() {
            pix.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
        }
    }

    // The logo on a white badge.
    let side = (b1 - b0) * mf;
    let (bx, by) = (origin + b0 * mf, origin + b0 * mf);
    let badge_path = rounded_rect(bx, by, side, side, side * 0.22);
    pix.fill_path(
        &badge_path,
        &white,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    let logo = Pixmap::decode_png(LOGO_PNG).map_err(|e| format!("logo: {e}"))?;
    let inner = side * 0.82;
    let scale = inner / logo.width() as f32;
    let offset = (side - inner) / 2.0;
    pix.draw_pixmap(
        0,
        0,
        logo.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..PixmapPaint::default()
        },
        Transform::from_row(scale, 0.0, 0.0, scale, bx + offset, by + offset),
        None,
    );

    Ok(Picture {
        width: size,
        height: size,
        rgba: demultiply(pix.data()),
    })
}

#[must_use]
pub fn demultiply(premultiplied: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premultiplied.len());
    for px in premultiplied.as_chunks::<4>().0 {
        let a = u32::from(px[3]);
        for c in &px[..3] {
            let straight = (u32::from(*c) * 255 + a / 2).checked_div(a).unwrap_or(0);
            out.push(u8::try_from(straight).unwrap_or(255));
        }
        out.push(px[3]);
    }
    out
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let mut b = PathBuilder::new();
    push_rounded_rect(&mut b, x, y, w, h, r);
    b.finish().expect("a rounded rectangle is a path")
}

/// Four cubic corners (the usual 0.5523 circle approximation).
fn push_rounded_rect(b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.552_284_8;
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
}

thread_local! {
    /// The last code drawn: the screen is built often and the code changes once a session.
    static LAST: RefCell<Option<(String, Pixels)>> = const { RefCell::new(None) };
}

fn pixels(url: &str) -> Option<Pixels> {
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        if last.as_ref().is_none_or(|(u, _)| u != url) {
            let p = render(url).ok()?;
            *last = Some((
                url.to_string(),
                Pixels::from_rgba(p.width, p.height, p.rgba),
            ));
        }
        last.as_ref().map(|(_, p)| p.clone())
    })
}

/// The code of `url` as a picture that fills the room it is given and stays square.
#[must_use]
pub fn qr_picture(url: &str) -> El {
    let mut e = el().a11y_hidden();
    if let Some(p) = pixels(url) {
        e = e.pixels_fit(&p, SurfaceFit::Fit);
    }
    e
}

/// The code of `url` on its white card, `size + 2 * pad` points square.
#[must_use]
pub fn qr_card(url: &str, size: f32, pad: f32) -> El {
    let side = size + 2.0 * pad;
    qr_picture(url).size(side, side)
}
