//! The 14 Font Awesome 5 Free icons (one colour), and the plodo logo, all drawn from the
//! SVG files in `presenter/assets/` through Rune's SVG rasteriser.
//!
//! Icons are square boxes; the logo is wider than tall, so it sits in a box of the right
//! aspect ratio around a square icon element that Rune fits and centres (the transparent margin overflows).

use std::collections::HashMap;
use std::sync::OnceLock;

use rune::{Color, El, Icon, el, icon as rune_icon};

/// Logo viewBox, width over height: 363.58 x 119.34.
pub const LOGO_ASPECT: f32 = 363.58 / 119.34;

/// The icons of the app: Font Awesome 5 Free (CC-BY 4.0; see THIRD_PARTY_NOTICES.md), except the thumbtack and the share
/// mark, which are plodo's own drawings.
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
    Qrcode,
    Thumbtack,
    Share,
}

impl Icons {
    /// All 16 icons, in the order of the plan's component table.
    pub const ALL: [Icons; 16] = [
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
        Icons::Qrcode,
        Icons::Thumbtack,
        Icons::Share,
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
            Icons::Qrcode => "qrcode",
            Icons::Thumbtack => "thumbtack",
            Icons::Share => "share",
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
            Icons::Qrcode => &QRCODE,
            Icons::Thumbtack => &THUMBTACK,
            Icons::Share => &SHARE,
        }
    }
}

/// The menu bar and tray icon, the artwork of `assets/brand/tray-template.svg` in the element's colour.
static TRAY_MARK: Icon = Icon::svg(
    "plodo-tray-mark",
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="15.52" y="10" width="7.84" height="44" rx="3.92" fill="currentColor"/><path fill="currentColor" fill-rule="evenodd" d="M15.52,26.48a16.48,16.48,0,1,0,32.96,0a16.48,16.48,0,1,0,-32.96,0Z M23.36,26.48a8.64,8.64,0,1,0,17.28,0a8.64,8.64,0,1,0,-17.28,0Z"/></svg>"##,
);

/// The tray mark, `size_px` square.
pub fn tray_mark(size_px: f32, colour: Color) -> El {
    rune_icon(&TRAY_MARK, size_px).color(colour).a11y_hidden()
}

static THUMBTACK: Icon = Icon::svg(
    "plodo-thumbtack",
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M7 2h10v2h-2v6l3 3v2h-5v6l-1 3-1-3v-6H6v-2l3-3V4H7z"/></svg>"##,
);
static SHARE: Icon = Icon::svg(
    "plodo-share",
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M12 15V3M7.5 7.5L12 3l4.5 4.5M8 11H6a2 2 0 0 0-2 2v6a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-6a2 2 0 0 0-2-2h-2"/></svg>"##,
);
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
static QRCODE: Icon = Icon::svg(
    "fa-qrcode",
    include_str!("../../../../assets/icons/solid/qrcode.svg"),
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
/// The same logo for dark surfaces, the word in white and the ".io" in white at 60 %: the dark navy of the stems is
/// invisible on a dark window.
const LOGO_DARK_SVG: &str = include_str!("../../../../assets/brand/plodo-logo-dark.svg");

/// Rune decides that an SVG "has its own colours" by looking for `fill="#` (also `stroke="#`) in the text. The logo
/// keeps its colours in `style="fill:#..."` and others in a `<style>` block of classes, so as they are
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

/// The colour SVGs (logo, dark logo) after [`flatten_css`], built once; the text is leaked once because `Icon` wants
/// `&'static str`.
fn colour_svgs() -> &'static (Icon, Icon) {
    static SVGS: OnceLock<(Icon, Icon)> = OnceLock::new();
    SVGS.get_or_init(|| {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        (
            Icon::svg("plodo-logo", leak(flatten_css(LOGO_SVG))),
            Icon::svg("plodo-logo-dark", leak(flatten_css(LOGO_DARK_SVG))),
        )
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

/// The plodo logo, `width_px` wide (height follows 363.58:119.34), in its own colours: the artwork's, or on a dark surface the
/// same artwork with its blues lifted.
pub fn logo(width_px: f32) -> El {
    let svgs = colour_svgs();
    wide(
        if crate::theme::dark() {
            &svgs.1
        } else {
            &svgs.0
        },
        width_px,
        LOGO_ASPECT,
    )
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn icon_flatten_css_moves_every_colour_into_attributes() {
        for (svg, colours) in [(LOGO_SVG, 3), (LOGO_DARK_SVG, 3)] {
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
    }
}
