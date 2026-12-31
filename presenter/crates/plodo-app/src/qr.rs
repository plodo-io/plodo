//! The join QR code as a picture for the presenter's slides: "Copy QR code" puts it on the clipboard, and it is pasted into
//! Keynote, PowerPoint or anything else that takes a picture.
//!
//! Branded, and still a QR code first: the plodo blues, rounded modules, the square logo in the middle (error correction level H
//! tolerates it, and a test reads the picture back with an independent decoder), on a white card with the four-module quiet zone
//! the standard asks for.

use std::cell::RefCell;

use qrcode::{Color, EcLevel, QrCode};
use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, PixmapPaint,
    Point, Shader, SpreadMode, Transform,
};

/// The logo in the middle: the square plodo icon (the app icon's source).
const LOGO_PNG: &[u8] = include_bytes!("../../../packaging/plodo-1024.png");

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

fn demultiply(premultiplied: &[u8]) -> Vec<u8> {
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

type Sink = Box<dyn Fn(&Picture)>;

thread_local! {
    /// Tests put a sink here so that no real clipboard is touched; the product never sets it.
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// Routes pictures of this thread to `sink` instead of the clipboard (tests).
pub fn set_sink(sink: Option<Sink>) {
    SINK.with(|s| *s.borrow_mut() = sink);
}

/// Renders the QR code of `url` and puts it on the clipboard as a picture.
pub fn copy_to_clipboard(url: &str) -> Result<(), String> {
    put(render(url)?)
}

/// Puts `picture` on the clipboard.
pub fn put(picture: Picture) -> Result<(), String> {
    let routed = SINK.with(|s| {
        s.borrow().as_ref().map(|sink| {
            sink(&picture);
        })
    });
    if routed.is_some() {
        return Ok(());
    }
    arboard::Clipboard::new()
        .and_then(|mut c| {
            c.set_image(arboard::ImageData {
                width: picture.width as usize,
                height: picture.height as usize,
                bytes: picture.rgba.into(),
            })
        })
        .map_err(|e| format!("clipboard: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads the picture back with an independent decoder: what a phone camera would see, on white where it is transparent.
    fn read_back(p: &Picture) -> Vec<String> {
        let mut grey = Vec::with_capacity((p.width * p.height) as usize);
        for px in p.rgba.as_chunks::<4>().0 {
            let a = u32::from(px[3]);
            let on_white = |c: u8| (u32::from(c) * a + 255 * (255 - a)) / 255;
            grey.push(
                u8::try_from(
                    (on_white(px[0]) * 30 + on_white(px[1]) * 59 + on_white(px[2]) * 11) / 100,
                )
                .unwrap_or(255),
            );
        }
        let mut img = rqrr::PreparedImage::prepare_from_greyscale(
            p.width as usize,
            p.height as usize,
            |x, y| grey[y * p.width as usize + x],
        );
        img.detect_grids()
            .into_iter()
            .filter_map(|g| g.decode().ok().map(|(_, text)| text))
            .collect()
    }

    #[test]
    #[ignore = "writes the picture for a look: QR_OUT=/path.png cargo test -p plodo-app --lib dump -- --ignored"]
    fn dump() {
        let p = render("https://www.plodo.io/start/ZIT-JH7").unwrap();
        let mut pm = Pixmap::new(p.width, p.height).unwrap();
        for (d, s) in pm
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(p.rgba.as_chunks::<4>().0)
        {
            let a = u32::from(s[3]);
            for i in 0..3 {
                d[i] = u8::try_from(u32::from(s[i]) * a / 255).unwrap_or(255);
            }
            d[3] = s[3];
        }
        pm.save_png(std::env::var("QR_OUT").unwrap()).unwrap();
    }

    #[test]
    fn the_picture_reads_back_as_the_join_link() {
        for url in [
            "https://www.plodo.io/start/ZIT-JH7",
            "https://www.plodo.io/start/A2C-9ZX",
            "http://127.0.0.1:5173/start/ZIT-JH7",
        ] {
            let p = render(url).unwrap();
            assert_eq!(read_back(&p), [url], "{url}");
        }
    }

    #[test]
    fn the_code_on_screen_reads_back_as_the_join_link() {
        let url = "https://www.plodo.io/start/ZIT-JH7";
        let (side, rgba) = plodo_ui::components::qr::bitmap(url).unwrap();
        let p = Picture {
            width: side,
            height: side,
            rgba,
        };
        assert_eq!(read_back(&p), [url]);
    }

    /// `SHOT=/path.png cargo test -p plodo-app --lib screenshot_code -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the code in a rendered screen"]
    fn screenshot_code() {
        let pm = Pixmap::load_png(std::env::var("SHOT").unwrap()).unwrap();
        let p = Picture {
            width: pm.width(),
            height: pm.height(),
            rgba: demultiply(pm.data()),
        };
        println!("decoded: {:?}", read_back(&p));
    }

    #[test]
    fn the_picture_is_a_big_square_card_with_rounded_transparent_corners() {
        let p = render("https://www.plodo.io/start/ZIT-JH7").unwrap();
        assert_eq!(p.width, p.height);
        assert!(p.width >= 1000 && p.width <= 1300, "{}", p.width);
        assert_eq!(p.rgba.len(), (p.width * p.height * 4) as usize);
        assert_eq!(p.rgba[3], 0, "the corner outside the card is transparent");
        let mid = ((p.height / 2) * p.width + 4) as usize * 4;
        assert_eq!(
            &p.rgba[mid..mid + 4],
            &[255, 255, 255, 255],
            "the quiet zone is white"
        );
    }

    #[test]
    fn the_logo_sits_in_the_middle_and_the_code_is_in_the_brand_blue() {
        let p = render("https://www.plodo.io/start/ZIT-JH7").unwrap();
        let at = |x: u32, y: u32| {
            let i = ((y * p.width + x) * 4) as usize;
            [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2]]
        };
        // Some pixel in the badge is not white and not the code's ink: the logo's own colours are there.
        let c = p.width / 2;
        let mut seen_non_white = false;
        for d in 0..40 {
            seen_non_white |= at(c + d, c) != [255, 255, 255];
        }
        assert!(seen_non_white, "the badge holds the logo");
        // Every dark pixel of the code is blue-ish navy, never grey or black.
        let dark: Vec<_> = p
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| {
                px[3] == 255 && u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]) < 200
            })
            .collect();
        assert!(!dark.is_empty());
        assert!(
            dark.iter().all(|px| px[2] > px[0] && px[2] >= px[1]),
            "ink is blue"
        );
    }

    #[test]
    #[ignore = "puts a picture on the real clipboard: cargo test -p plodo-app --lib real_clipboard -- --ignored"]
    fn real_clipboard() {
        copy_to_clipboard("https://www.plodo.io/start/ZIT-JH7").unwrap();
    }

    #[test]
    fn a_picture_goes_to_the_sink_of_the_thread() {
        use std::rc::Rc;
        let got = Rc::new(RefCell::new(None));
        let g = got.clone();
        set_sink(Some(Box::new(move |p| {
            *g.borrow_mut() = Some((p.width, p.height))
        })));
        copy_to_clipboard("https://www.plodo.io/start/ZIT-JH7").unwrap();
        set_sink(None);
        assert!(got.borrow().is_some());
    }
}
