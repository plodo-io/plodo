//! The join QR code on screen: dark on white with its quiet zone, in light and dark alike, so that a phone reads it.

use std::cell::RefCell;

use qrcode::{Color, EcLevel, QrCode};
use rune::{El, Pixels, SurfaceFit, el};

/// Pixels per module, and the quiet zone round the code in modules (ISO/IEC 18004 asks for four; the white card round
/// the bitmap adds to these two).
const MODULE: usize = 8;
const QUIET: usize = 2;

/// The bitmap of the code of `url`: its side and its RGBA bytes.
#[must_use]
pub fn bitmap(url: &str) -> Option<(u32, Vec<u8>)> {
    let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::M).ok()?;
    let n = code.width();
    let side = (n + 2 * QUIET) * MODULE;
    let mut data = vec![255u8; side * side * 4];
    for y in 0..n {
        for x in 0..n {
            if code[(x, y)] != Color::Dark {
                continue;
            }
            for py in (y + QUIET) * MODULE..(y + QUIET + 1) * MODULE {
                for px in (x + QUIET) * MODULE..(x + QUIET + 1) * MODULE {
                    data[(py * side + px) * 4..][..3].copy_from_slice(&[17, 17, 20]);
                }
            }
        }
    }
    Some((u32::try_from(side).ok()?, data))
}

thread_local! {
    /// The last code drawn: the screen is built often and the code changes once a session.
    static LAST: RefCell<Option<(String, Pixels)>> = const { RefCell::new(None) };
}

fn pixels(url: &str) -> Option<Pixels> {
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        if last.as_ref().is_none_or(|(u, _)| u != url) {
            let (side, data) = bitmap(url)?;
            *last = Some((url.to_string(), Pixels::from_rgba(side, side, data)));
        }
        last.as_ref().map(|(_, p)| p.clone())
    })
}

/// The code of `url`, `size` points square, on a white card with `pad` points round it.
pub fn qr_card(url: &str, size: f32, pad: f32) -> El {
    let mut card = el()
        .size(size + 2.0 * pad, size + 2.0 * pad)
        .items_center()
        .justify_center()
        .radius(pad.max(4.0) * 1.2)
        .fill(rune::Color::WHITE)
        .a11y_hidden();
    if let Some(p) = pixels(url) {
        card = card.child(el().size(size, size).pixels_fit(&p, SurfaceFit::Stretch));
    }
    card
}
