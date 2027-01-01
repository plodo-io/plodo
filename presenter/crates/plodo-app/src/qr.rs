//! The join QR code as a picture for the presenter's slides: "Copy QR code" puts it on the clipboard, and it is pasted into
//! Keynote, PowerPoint or anything else that takes a picture.
//!
//! Branded, and still a QR code first: the plodo blues, rounded modules, the square logo in the middle (error correction level H
//! tolerates it, and a test reads the picture back with an independent decoder), on a white card with the four-module quiet zone
//! the standard asks for.

use std::cell::RefCell;

pub use plodo_ui::components::qr::{Picture, render};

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
    use plodo_ui::components::qr::demultiply;
    use tiny_skia::Pixmap;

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
