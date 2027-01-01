//! Twemoji for the eight palette emoji and the few others the screens draw (bundled PNG, decoded once).

use std::sync::OnceLock;

use plodo_core::emoji::PALETTE;
use rune::tok::TextStyle;
use rune::{El, Image, ImageCache, Pixels, el, text};

/// Emoji the screens draw that are no reactions: nobody can pick them.
const EXTRA: [&str; 7] = [
    "\u{1F64C}",
    "\u{1F4CA}",
    "\u{1F3B2}",
    "\u{1F512}",
    "\u{1F4CB}",
    "\u{1F615}",
    "\u{1F381}",
];

/// The bitmaps (144 px): the palette in `PALETTE` order, then `EXTRA`.
static PNGS: [&[u8]; PALETTE.len() + EXTRA.len()] = [
    include_bytes!("../../../../assets/twemoji/png144/1f44d.png"),
    include_bytes!("../../../../assets/twemoji/png144/2764.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f44f.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f389.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f602.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f92f.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f914.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f44e.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f64c.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f4ca.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f3b2.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f512.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f4cb.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f615.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f381.png"),
];

/// Decoded bitmaps, made once. The `ImageCache` is kept alive next to the images it decoded.
struct Decoded {
    _cache: ImageCache,
    images: Vec<Image>,
}

fn decoded() -> &'static Decoded {
    static DECODED: OnceLock<Decoded> = OnceLock::new();
    DECODED.get_or_init(|| {
        // The waker is a no-op: every image is waited for below, so no frame is ever missing.
        let cache = ImageCache::new(std::sync::Arc::new(|| {}));
        let images: Vec<Image> = PNGS.iter().map(|b| cache.load(*b)).collect();
        for image in &images {
            // Fourteen 144 px PNG files: a few milliseconds, once per process.
            let _ = image.wait();
        }
        Decoded {
            _cache: cache,
            images,
        }
    })
}

fn index_of(id: &str) -> Option<usize> {
    PALETTE.iter().position(|e| e.id == id)
}

/// Whether emoji are drawn by the platform's own colour-emoji font (Apple Color Emoji, Segoe UI Emoji) and not as the
/// bundled Twemoji bitmaps. Linux may have no emoji font installed, so it keeps Twemoji. `PLODO_EMOJI=twemoji` or
/// `=native` overrides, for comparing the two.
pub fn native() -> bool {
    static NATIVE: OnceLock<bool> = OnceLock::new();
    *NATIVE.get_or_init(|| match std::env::var("PLODO_EMOJI").as_deref() {
        Ok("twemoji") => false,
        Ok("native") => true,
        _ => cfg!(any(target_os = "macos", target_os = "windows")),
    })
}

/// Share of the box a native emoji's font size takes: the colour-emoji glyphs are about 1.2 em wide and tall.
const NATIVE_FONT_SHARE: f32 = 1.1;

/// The emoji `id` as a native glyph centred in a `size_px` square.
fn native_glyph(id: &str, size_px: f32) -> El {
    el().size(size_px, size_px)
        .items_center()
        .justify_center()
        .child(
            text(id.to_string())
                .font(TextStyle::new(size_px * NATIVE_FONT_SHARE, 400.0))
                .nowrap()
                .a11y_hidden(),
        )
}

/// The palette emoji `id` (the option id as the vote carries it) drawn `size_px` square; `None` for an unknown id.
pub fn emoji(id: &str, size_px: f32) -> Option<El> {
    let i = index_of(id)?;
    Some(drawn(id, i, size_px).role("img").label(PALETTE[i].name))
}

/// An emoji as decoration, `size_px` square and silent to assistive technology: one of the palette or of `EXTRA`; `None`
/// for any other.
pub fn decoration(id: &str, size_px: f32) -> Option<El> {
    let i = index_of(id).or_else(|| {
        let extra = EXTRA.iter().position(|e| *e == id)?;
        Some(PALETTE.len() + extra)
    })?;
    Some(drawn(id, i, size_px).a11y_hidden())
}

/// The emoji `id`, whose bitmap is number `i`.
fn drawn(id: &str, i: usize, size_px: f32) -> El {
    if native() {
        native_glyph(id, size_px)
    } else {
        el().size(size_px, size_px)
            .pixels(decoded().images[i].pixels())
    }
}

/// The decoded 144 px bitmap of palette emoji `id` (shared, the same object on every call); `None` for an unknown id.
pub fn emoji_pixels(id: &str) -> Option<&'static Pixels> {
    index_of(id).map(|i| decoded().images[i].pixels())
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime, col};

    use super::*;

    type Build = Box<dyn Fn() -> El>;

    fn laid_out(build: impl Fn() -> El + 'static) -> Runtime<Build> {
        fn view(b: &Build, _: &mut rune::Cx<Build>) -> El {
            col().child(b())
        }
        let state: Build = Box::new(build);
        let mut rt = Runtime::new(state, view, (200.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn emoji_all_palette_ids_give_an_element_of_the_asked_size() {
        for (i, e) in PALETTE.iter().enumerate() {
            let size = 20.0 + i as f32;
            let rt = laid_out(move || emoji(PALETTE[i].id, size).unwrap().key("e"));
            let r = rt
                .elements()
                .into_iter()
                .find(|x| x.key.as_deref() == Some("e"));
            let r = r.unwrap_or_else(|| panic!("{} laid out", e.name)).rect;
            assert_eq!((r[2], r[3]), (size, size), "{}", e.name);
            assert_eq!(
                rt.elements()
                    .iter()
                    .find(|x| x.key.as_deref() == Some("e"))
                    .and_then(|x| x.accessible_name.clone())
                    .as_deref(),
                Some(e.name)
            );
        }
    }

    #[test]
    fn decoration_draws_the_palette_and_the_extra_emoji() {
        for id in PALETTE.iter().map(|e| e.id).chain(EXTRA) {
            assert!(decoration(id, 20.0).is_some(), "{id}");
        }
        assert!(decoration("\u{1F680}", 20.0).is_none());
        // The extra ones are no reactions.
        assert!(EXTRA.iter().all(|id| emoji(id, 20.0).is_none()));
        assert_eq!(decoded().images.len(), PALETTE.len() + EXTRA.len());
    }

    #[test]
    fn emoji_unknown_id_gives_none() {
        assert!(emoji("\u{1F680}", 30.0).is_none());
        assert!(emoji("", 30.0).is_none());
        assert!(emoji_pixels("x").is_none());
    }
}
