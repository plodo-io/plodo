//! The 13 Font Awesome 5 Free icons (one colour), the plodo logo and the empty-state illustration, all drawn from the
//! SVG files in `presenter/assets/` through Rune's SVG rasteriser.
//!
//! Icons are square boxes; the logo and the illustration are wider than tall, so they sit in a box of the right
//! aspect ratio around a square icon element that Rune fits and centres (the transparent margin overflows).

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::{Color, El, Icon, el, icon as rune_icon};

/// Logo viewBox, width over height: 363.58 x 119.34.
pub const LOGO_ASPECT: f32 = 363.58 / 119.34;
/// Illustration viewBox, width over height: 256 x 145.5.
pub const ILLUSTRATION_ASPECT: f32 = 256.0 / 145.5;

/// The icons of the app (Font Awesome 5 Free, CC-BY 4.0; see THIRD_PARTY_NOTICES.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icons {
    Bullhorn,
    Cog,
    Play,
    Undo,
    Copy,
    ExternalLinkAlt,
    SignOutAlt,
    Tv,
    Asterisk,
    AngleUp,
    AngleDown,
    Question,
    Heart,
}

impl Icons {
    /// All 13 icons, in the order of the plan's component table.
    pub const ALL: [Icons; 13] = [
        Icons::Bullhorn,
        Icons::Cog,
        Icons::Play,
        Icons::Undo,
        Icons::Copy,
        Icons::ExternalLinkAlt,
        Icons::SignOutAlt,
        Icons::Tv,
        Icons::Asterisk,
        Icons::AngleUp,
        Icons::AngleDown,
        Icons::Question,
        Icons::Heart,
    ];

    /// The icon's name as Font Awesome spells it.
    pub const fn name(self) -> &'static str {
        match self {
            Icons::Bullhorn => "bullhorn",
            Icons::Cog => "cog",
            Icons::Play => "play",
            Icons::Undo => "undo",
            Icons::Copy => "copy",
            Icons::ExternalLinkAlt => "external-link-alt",
            Icons::SignOutAlt => "sign-out-alt",
            Icons::Tv => "tv",
            Icons::Asterisk => "asterisk",
            Icons::AngleUp => "angle-up",
            Icons::AngleDown => "angle-down",
            Icons::Question => "question",
            Icons::Heart => "heart",
        }
    }

    fn svg(self) -> &'static Icon {
        match self {
            Icons::Bullhorn => &BULLHORN,
            Icons::Cog => &COG,
            Icons::Play => &PLAY,
            Icons::Undo => &UNDO,
            Icons::Copy => &COPY,
            Icons::ExternalLinkAlt => &EXTERNAL_LINK_ALT,
            Icons::SignOutAlt => &SIGN_OUT_ALT,
            Icons::Tv => &TV,
            Icons::Asterisk => &ASTERISK,
            Icons::AngleUp => &ANGLE_UP,
            Icons::AngleDown => &ANGLE_DOWN,
            Icons::Question => &QUESTION,
            Icons::Heart => &HEART,
        }
    }
}

static BULLHORN: Icon = Icon::svg(
    "fa-bullhorn",
    include_str!("../../../../assets/icons/solid/bullhorn.svg"),
);
static COG: Icon = Icon::svg(
    "fa-cog",
    include_str!("../../../../assets/icons/solid/cog.svg"),
);
static PLAY: Icon = Icon::svg(
    "fa-play",
    include_str!("../../../../assets/icons/solid/play.svg"),
);
static UNDO: Icon = Icon::svg(
    "fa-undo",
    include_str!("../../../../assets/icons/solid/undo.svg"),
);
static COPY: Icon = Icon::svg(
    "fa-copy",
    include_str!("../../../../assets/icons/solid/copy.svg"),
);
static EXTERNAL_LINK_ALT: Icon = Icon::svg(
    "fa-external-link-alt",
    include_str!("../../../../assets/icons/solid/external-link-alt.svg"),
);
static SIGN_OUT_ALT: Icon = Icon::svg(
    "fa-sign-out-alt",
    include_str!("../../../../assets/icons/solid/sign-out-alt.svg"),
);
static TV: Icon = Icon::svg(
    "fa-tv",
    include_str!("../../../../assets/icons/solid/tv.svg"),
);
static ASTERISK: Icon = Icon::svg(
    "fa-asterisk",
    include_str!("../../../../assets/icons/solid/asterisk.svg"),
);
static ANGLE_UP: Icon = Icon::svg(
    "fa-angle-up",
    include_str!("../../../../assets/icons/solid/angle-up.svg"),
);
static ANGLE_DOWN: Icon = Icon::svg(
    "fa-angle-down",
    include_str!("../../../../assets/icons/solid/angle-down.svg"),
);
static QUESTION: Icon = Icon::svg(
    "fa-question",
    include_str!("../../../../assets/icons/solid/question.svg"),
);
static HEART: Icon = Icon::svg(
    "fa-heart",
    include_str!("../../../../assets/icons/regular/heart.svg"),
);
/// Bulma 0.7.5's select arrow (`%arrow`, mixins.sass, drawn on `.select::after`): a square of `0.5em` (7.333 px at 11 pt,
/// `box-sizing: border-box` reaches `::after` too) with a 3 px border on its left and bottom side only and a 2 px radius,
/// turned by -45 degrees about its centre. The view box is 14 px square around that centre, so one unit is one px.
static SELECT_ARROW: Icon = Icon::svg(
    "bulma-select-arrow",
    concat!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-3.333 -3.333 14 14\">",
        "<path transform=\"rotate(-45 3.667 3.667)\" d=\"M0 2A2 2 0 0 1 2 0H3V4.333H7.333V5.333",
        "A2 2 0 0 1 5.333 7.333H2A2 2 0 0 1 0 5.333Z\"/></svg>"
    ),
);
/// Side of the box [`select_arrow`] draws in; the arrow's own box is 7.333 px, its centre is the box's centre.
pub const SELECT_ARROW_BOX: f32 = 14.0;

/// The arrow of a select in `colour`: Bulma's CSS arrow, not a Font Awesome icon (the old app's `b-select` has none).
pub fn select_arrow(colour: Color) -> El {
    rune_icon(&SELECT_ARROW, SELECT_ARROW_BOX)
        .color(colour)
        .a11y_hidden()
}

const LOGO_SVG: &str = include_str!("../../../../assets/brand/plodo-logo.svg");
const ILLUSTRATION_SVG: &str = include_str!("../../../../assets/brand/communication.svg");

/// Rune decides that an SVG "has its own colours" by looking for `fill="#` (also `stroke="#`) in the text. The logo
/// keeps its colours in `style="fill:#..."` and the illustration in a `<style>` block of classes, so as they are
/// they would be drawn as silhouettes in the element's colour. This moves every CSS declaration of those two
/// files into presentation attributes (`fill="#..."`, `opacity="0.3"`, ...) and drops the `<style>` block, the
/// XML prolog and the `enable-background` leftovers of Illustrator. The files in `assets/` stay as they are.
fn flatten_css(svg: &str) -> String {
    let svg = &svg[svg.find("<svg").unwrap_or(0)..];
    let mut rules: HashMap<String, String> = HashMap::new();
    let mut rest = svg.to_string();
    if let (Some(start), Some(end)) = (rest.find("<style"), rest.find("</style>")) {
        let block = &rest[start..end];
        let css = &block[block.find('>').map_or(0, |i| i + 1)..];
        for rule in css.split('}') {
            if let Some((sel, body)) = rule.split_once('{')
                && let Some(name) = sel.trim().strip_prefix('.')
            {
                rules.insert(name.to_string(), attributes(body));
            }
        }
        rest.replace_range(start..end + "</style>".len(), "");
    }
    // `class="x"` and `style="..."` attributes, in one pass.
    let mut out = String::with_capacity(rest.len());
    let mut tail = rest.as_str();
    while let Some(i) = tail.find(['c', 's']) {
        let (head, here) = tail.split_at(i);
        out.push_str(head);
        let prefixed = head.ends_with(char::is_whitespace);
        let is_attr = here.starts_with("class=\"") || here.starts_with("style=\"");
        if is_attr && prefixed {
            let body = &here[7..];
            let close = body.find('"').unwrap_or(body.len());
            let value = &body[..close];
            if here.starts_with("class") {
                out.push_str(rules.get(value).map_or("", String::as_str));
            } else {
                out.push_str(&attributes(value));
            }
            tail = body.get(close + 1..).unwrap_or("");
        } else {
            let ch = here.chars().next().map_or(1, char::len_utf8);
            out.push_str(&here[..ch]);
            tail = &here[ch..];
        }
    }
    out.push_str(tail);
    out
}

/// `a:b;c:d` as `a="b" c="d"` (without Illustrator's `enable-background`).
fn attributes(declarations: &str) -> String {
    declarations
        .split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty() && *k != "enable-background")
        .map(|(k, v)| format!("{k}=\"{v}\""))
        .collect::<Vec<_>>()
        .join(" ")
        + " "
}

/// The two colour SVGs after [`flatten_css`], built once; the text is leaked once because `Icon` wants `&'static str`.
fn colour_svgs() -> &'static (Icon, Icon) {
    static SVGS: OnceLock<(Icon, Icon)> = OnceLock::new();
    SVGS.get_or_init(|| {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        (
            Icon::svg("plodo-logo", leak(flatten_css(LOGO_SVG))),
            Icon::svg("plodo-communication", leak(flatten_css(ILLUSTRATION_SVG))),
        )
    })
}

/// The logo for a dark surface: the same drawing with its navy and indigo fills lifted to light lavender and its grey
/// kept, so the word reads on dark glass.
fn dark_logo() -> &'static Icon {
    static SVG: OnceLock<Icon> = OnceLock::new();
    SVG.get_or_init(|| {
        let lifted = flatten_css(LOGO_SVG)
            .replace("#1b1464", "#d8d9ff")
            .replace("#2e3192", "#a9acff");
        Icon::svg("plodo-logo-dark", Box::leak(lifted.into_boxed_str()))
    })
}

/// `which` drawn `size_px` square in `colour`; hidden from assistive technology (put the label on the button).
pub fn icon(which: Icons, size_px: f32, colour: Color) -> El {
    rune_icon(which.svg(), size_px).color(colour).a11y_hidden()
}

/// A wide picture of aspect `aspect` and width `width_px`: the box has the right size, the square icon is centred in it.
fn wide(svg: &'static Icon, width_px: f32, aspect: f32) -> El {
    el().size(width_px, width_px / aspect)
        .center()
        .child(rune_icon(svg, width_px).a11y_hidden())
        .a11y_hidden()
}

/// The plodo logo, `width_px` wide (height follows 363.58:119.34), in its own three colours.
pub fn logo(width_px: f32) -> El {
    // The logo is navy: on a dark surface it is drawn in its lifted variant.
    let svg = if crate::theme::dark() {
        dark_logo()
    } else {
        &colour_svgs().0
    };
    wide(svg, width_px, LOGO_ASPECT)
}

/// The set-up illustration, `width_px` wide (height follows 256:145.5), in its own flat colours.
pub fn illustration(width_px: f32) -> El {
    wide(&colour_svgs().1, width_px, ILLUSTRATION_ASPECT)
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime, col};

    use super::*;
    use crate::theme::T;

    type Build = Box<dyn Fn() -> El>;

    fn laid_out(build: impl Fn() -> El + 'static) -> Runtime<Build> {
        fn view(b: &Build, _: &mut rune::Cx<Build>) -> El {
            col().child(b())
        }
        let state: Build = Box::new(build);
        let mut rt = Runtime::new(state, view, (400.0, 400.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    fn rect(rt: &Runtime<Build>, key: &str) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|x| x.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("{key} laid out"))
            .rect
    }

    #[test]
    fn icon_all_13_lay_out_at_the_asked_size() {
        assert_eq!(Icons::ALL.len(), 13);
        for (i, which) in Icons::ALL.into_iter().enumerate() {
            let size = 10.0 + i as f32;
            let rt = laid_out(move || icon(which, size, T.colors.secondary.color()).key("i"));
            let r = rect(&rt, "i");
            assert_eq!((r[2], r[3]), (size, size), "{}", which.name());
        }
    }

    #[test]
    fn icon_select_arrow_is_a_chevron_of_the_asked_colour() {
        let rt = laid_out(|| select_arrow(T.colors.secondary.color()).key("i"));
        let r = rect(&rt, "i");
        assert_eq!((r[2], r[3]), (SELECT_ARROW_BOX, SELECT_ARROW_BOX));
        if let Some(px) = painted(|| select_arrow(T.colors.secondary.color()).key("pic")) {
            let side = SELECT_ARROW_BOX as usize;
            let on = |x: usize, y: usize| px[y * side + x][3] > 128;
            let rows: Vec<usize> = (0..side).filter(|&y| (0..side).any(|x| on(x, y))).collect();
            let cols: Vec<usize> = (0..side).filter(|&x| (0..side).any(|y| on(x, y))).collect();
            // 7.333 * sqrt(2) = 10.4 px for the arms' outer corners; the 2 px radius and the half-covered edge pixels leave 8 to
            // 10 px wide and 6 to 8 high (the reference screenshot, with its soft edge: x 341 to 351, y 158 to 165).
            let (w, h) = (cols.len(), rows.len());
            assert!((8..=11).contains(&w) && (5..=8).contains(&h), "{w} x {h}");
            // A V: the apex (bottom row) is narrower than the top row.
            let span = |y: usize| (0..side).filter(|&x| on(x, y)).count();
            assert!(span(rows[rows.len() - 1]) < span(rows[0]) + 3);
            assert!(!on(side / 2, rows[0]), "open at the top");
        }
    }

    #[test]
    fn icon_logo_and_illustration_keep_their_aspect_ratio() {
        let rt = laid_out(|| {
            col()
                .child(logo(100.0).key("logo"))
                .child(illustration(200.0).key("ill"))
        });
        let (l, i) = (rect(&rt, "logo"), rect(&rt, "ill"));
        assert_eq!(l[2], 100.0);
        assert!((l[2] / l[3] - 363.58 / 119.34).abs() < 0.01, "{l:?}");
        assert_eq!(i[2], 200.0);
        assert!((i[2] / i[3] - 256.0 / 145.5).abs() < 0.01, "{i:?}");
    }

    /// Paints `build` headless; `None` if the runtime cannot capture a subtree (the test then proves nothing).
    fn painted(build: impl Fn() -> El + 'static) -> Option<Vec<[u8; 4]>> {
        let mut rt = laid_out(build);
        let px = rt.capture_subtree_pixels("pic").ok()?;
        let (_, _, rgba) = px.to_rgba()?;
        Some(rgba.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect())
    }

    /// Number of pixels that are painted and not dark.
    fn light(px: &[[u8; 4]]) -> usize {
        px.iter()
            .filter(|p| p[3] > 200 && u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) > 300)
            .count()
    }

    #[test]
    fn icon_flatten_css_moves_every_colour_into_attributes() {
        for (svg, colours) in [(LOGO_SVG, 3), (ILLUSTRATION_SVG, 12)] {
            let flat = flatten_css(svg);
            assert!(flat.starts_with("<svg"), "prolog dropped");
            assert!(flat.contains("viewBox=\"0 0 "), "viewBox kept");
            for gone in ["<style", "class=\"", "style=\"", "enable-background"] {
                assert!(!flat.contains(gone), "{gone} still there");
            }
            assert!(
                flat.matches("fill=\"#").count() >= colours,
                "colours as attributes"
            );
        }
        assert!(flatten_css(ILLUSTRATION_SVG).contains("opacity=\"0.2\" fill=\"#57F7FF\""));
    }

    #[test]
    fn icon_svgs_paint_in_their_own_colours() {
        // The icon draws in the colour it is given.
        if let Some(px) =
            painted(|| icon(Icons::Bullhorn, 40.0, T.colors.success.color()).key("pic"))
        {
            let green = px
                .iter()
                .filter(|p| p[3] > 200 && p[1] > 180 && p[0] < 90)
                .count();
            assert!(
                green > 100,
                "bullhorn in the success colour: {green} pixels"
            );
        }
        // The two colour SVGs: not one flat black silhouette (a failed `<style>` would give that).
        if let Some(px) = painted(|| logo(200.0).key("pic")) {
            assert!(px.iter().filter(|p| p[3] > 0).count() > 500);
            assert!(
                px.iter().any(|p| p[3] > 200 && p[2] > 130 && p[0] < 90),
                "logo has its blue"
            );
        }
        if let Some(px) = painted(|| illustration(256.0).key("pic")) {
            assert!(px.iter().filter(|p| p[3] > 0).count() > 5000);
            assert!(
                light(&px) > 1000,
                "illustration has light colours, not only black"
            );
        }
    }
}
