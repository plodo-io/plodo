//! Twemoji for the eight palette emoji (bundled PNG, decoded once) and the two that only appear inside text (SVG).

use std::sync::OnceLock;

use plodo_core::emoji::{PALETTE, VS16};
use rune::{El, Icon, Image, ImageCache, Pixels, el, icon};

/// The eight palette bitmaps (144 px), in `PALETTE` order.
static PNGS: [&[u8]; 8] = [
    include_bytes!("../../../../assets/twemoji/png144/1f600.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f621.png"),
    include_bytes!("../../../../assets/twemoji/png144/2764.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f44d.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f44e.png"),
    include_bytes!("../../../../assets/twemoji/png144/2615.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f4a9.png"),
    include_bytes!("../../../../assets/twemoji/png144/1f985.png"),
];

/// The two emoji that appear inside text and have no PNG (Settings "get involved" paragraph): muscle, star.
static MUSCLE: Icon = Icon::svg(
    "twemoji-1f4aa",
    include_str!("../../../../assets/twemoji/svg/1f4aa.svg"),
);
static STAR: Icon = Icon::svg(
    "twemoji-2b50",
    include_str!("../../../../assets/twemoji/svg/2b50.svg"),
);
/// The heart in text has no U+FE0F; it uses the palette bitmap, so it needs no SVG entry.
const MUSCLE_ID: &str = "\u{1F4AA}";
const STAR_ID: &str = "\u{2B50}";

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
            // Eight 144 px PNG files: a few milliseconds, once per process.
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

/// The palette emoji `id` (the option id as the vote carries it) drawn `size_px` square; `None` for an unknown id.
pub fn emoji(id: &str, size_px: f32) -> Option<El> {
    let i = index_of(id)?;
    Some(
        el().size(size_px, size_px)
            .pixels(decoded().images[i].pixels())
            .role("img")
            .label(PALETTE[i].name),
    )
}

/// The decoded 144 px bitmap of palette emoji `id` (shared, the same object on every call); `None` for an unknown id.
pub fn emoji_pixels(id: &str) -> Option<&'static Pixels> {
    index_of(id).map(|i| decoded().images[i].pixels())
}

/// An emoji that appears inside text, as the character(s) the text holds (U+FE0F is ignored), `size_px` square.
/// Covers the eight palette emoji (bitmap) and muscle and star (SVG); `None` for anything else.
pub fn emoji_inline(text: &str, size_px: f32) -> Option<El> {
    let bare: String = text.chars().filter(|c| *c != VS16).collect();
    if let Some(i) = PALETTE
        .iter()
        .position(|e| e.id.chars().filter(|c| *c != VS16).eq(bare.chars()))
    {
        return emoji(PALETTE[i].id, size_px);
    }
    let (svg, name) = match bare.as_str() {
        MUSCLE_ID => (&MUSCLE, "Muscle"),
        STAR_ID => (&STAR, "Star"),
        _ => return None,
    };
    Some(icon(svg, size_px).role("img").label(name))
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
    fn emoji_pixels_are_144px_and_not_empty() {
        for e in PALETTE {
            let p = emoji_pixels(e.id).expect(e.name);
            assert_eq!(p.size(), (144, 144), "{}", e.name);
            let (w, h, rgba) = p.to_rgba().expect("decoded");
            assert_eq!((w, h), (144, 144), "{}", e.name);
            let opaque = rgba.chunks(4).filter(|px| px[3] > 0).count();
            assert!(opaque > 1000, "{}: {opaque} visible pixels", e.name);
        }
    }

    #[test]
    fn emoji_unknown_id_gives_none() {
        assert!(emoji("\u{1F680}", 30.0).is_none());
        assert!(emoji("", 30.0).is_none());
        assert!(emoji_pixels("x").is_none());
    }

    #[test]
    fn emoji_pixels_are_shared_between_calls() {
        let id = PALETTE[3].id;
        let (a, b) = (emoji_pixels(id).unwrap(), emoji_pixels(id).unwrap());
        assert!(std::ptr::eq(a, b), "same object");
    }

    #[test]
    fn emoji_inline_covers_text_emoji_with_and_without_fe0f() {
        for text in [
            "\u{1F4AA}",
            "\u{2B50}",
            "\u{2764}",
            "\u{2764}\u{FE0F}",
            "\u{1F600}",
        ] {
            let rt = laid_out(move || emoji_inline(text, 16.0).unwrap().key("e"));
            let r = rt
                .elements()
                .into_iter()
                .find(|x| x.key.as_deref() == Some("e"))
                .expect("laid out")
                .rect;
            assert_eq!((r[2], r[3]), (16.0, 16.0), "{text:?}");
        }
        assert!(emoji_inline("\u{1F680}", 16.0).is_none());
    }
}
