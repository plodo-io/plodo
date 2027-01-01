//! The three screens (Setup, Session, Settings) inside the common shell: tab bar, scrollable content, footer.
//!
//! Every state change goes through the `Dispatch` function the app passes in; a screen never calls
//! `plodo_core::app::apply`, never touches the clipboard and never opens a URL itself: links are `Intent::OpenLink`.

use std::cell::Cell;

use plodo_core::app::{
    Copied, Intent, Link, Route, State, UpdateOffer, UpdateStage, display, strings,
};
use plodo_core::layout::glow_rgb;
use rune::tok::TextStyle;
use rune::{
    Color, Cursor, Cx, El, LiveRegion, Pixels, ScrollSpec, Spring, SpringPair, SurfaceFit,
    Transition, Tx, col, el, row, text,
};

use crate::components::emoji::decoration;
use crate::components::feel;
use crate::components::footer::{self, footer};
use crate::components::glass;
use crate::components::icon::{Icons, icon, logo, select_arrow};
use crate::components::pill::status_pill;
use crate::components::select::select_with;
use crate::components::tabs::{self, Tab, tab_bar};
use crate::fonts::{self, Role};
use crate::overlay::glow::{self, Side};
use crate::theme::{T, rem};

pub mod join;
mod motion;
pub mod recap;
pub mod session;
pub mod settings;
pub mod setup;
#[cfg(test)]
mod tests;
pub mod tour;

pub use motion::{View, view_of};

/// What a screen calls to change the state. The app passes its own; it applies the intent and carries out the
/// effects.
pub type Dispatch = fn(&mut State, Intent, &mut Tx);

// OPEN: the old app showed no notice line; the plan adds one. The label of its dismiss button has no source text.
/// Label of the notice's dismiss button.
pub const NOTICE_DISMISS: &str = "Dismiss";

/// Size of the small icons in tabs, rows and buttons (Bulma 0.7.5 icon.sass: `.icon.is-small` is 1 rem square).
const ICON_PX: f32 = rem(1.0);
/// Width of the logo in the footer.
const LOGO_PX: f32 = 50.0;

thread_local! {
    /// Key of the display select whose list is open, if any.
    // Not in `State`: whether the list is open is view state, not app state (project decision), so it lives here, per
    // UI thread. `root` clears it when the screen shown has no such select.
    static OPEN_SELECT: Cell<Option<&'static str>> = const { Cell::new(None) };
}

thread_local! {
    /// Overlays (menus) built by the screen during this `root` call, to be mounted at the window root.
    // An anchored overlay draws in tree order, so inside the screen later siblings and the footer would paint over it,
    // and the scroll box around the screen would clip it: `root` mounts these last, outside both.
    static LIFTED: std::cell::RefCell<Vec<El>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Hands an anchored overlay built inside a screen to `root`, which mounts it above the whole window.
pub(crate) fn lift(overlay: El) {
    LIFTED.with(|l| l.borrow_mut().push(overlay));
}

fn select_is_open(key: &'static str) -> bool {
    OPEN_SELECT.with(|c| c.get() == Some(key))
}

fn set_select_open(key: Option<&'static str>) {
    OPEN_SELECT.with(|c| c.set(key));
}

/// The text of a screen in the body face and colour.
pub(crate) fn body(t: impl Into<String>) -> El {
    text(t.into())
        .font(fonts::style(Role::Body))
        .color(T.colors.text.color())
}

/// A press handler that sends `intent` to `dispatch`.
pub(crate) fn go(dispatch: Dispatch, intent: Intent) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s: &mut State, tx: &mut Tx| dispatch(s, intent.clone(), tx)
}

/// The display select of the session and settings screens, with its list when open.
///
/// `key` names it (`{key}-trigger`, `{key}-list`, `{key}-opt{i}`); `name` is its accessible name.
pub(crate) fn display_select(s: &State, key: &'static str, name: &str, dispatch: Dispatch) -> El {
    let entries = display::labels(s.displays());
    let labels: Vec<String> = entries.iter().map(|(_, l)| l.clone()).collect();
    let keys: Vec<display::DisplayKey> = entries.into_iter().map(|(k, _)| k).collect();
    let chosen = s
        .chosen_display()
        .and_then(|c| keys.iter().position(|k| k == c));
    select_with(
        key,
        name,
        &labels,
        chosen,
        select_arrow(T.colors.secondary.color()),
        select_is_open(key),
        move |_: &mut State, _: &mut Tx| {
            set_select_open(if select_is_open(key) { None } else { Some(key) });
        },
        |_: &mut State, _: &mut Tx| set_select_open(None),
        move |st: &mut State, tx: &mut Tx, i: usize| {
            if let Some(k) = keys.get(i) {
                dispatch(st, Intent::ChooseDisplay(k.clone()), tx);
            }
            set_select_open(None);
        },
        lift,
    )
}

/// Focus ring width of a link in em of its font: `0 0 0 0.125em` (06 section 5).
const LINK_RING_EM: f32 = 0.125;

/// One piece of a paragraph made of words, links and inline emoji.
#[derive(Clone, Copy)]
pub(crate) enum Seg<'a> {
    /// Plain words.
    Words(&'a str),
    /// A link: key, text and target.
    Link(&'a str, &'a str, Link),
}

/// A paragraph as a wrapping row of words, links and emoji, `style` and `colour` for the words, `link_colour` for the
/// links. A piece of punctuation that follows a link without a space stays glued to it.
pub(crate) fn flow(
    key: &str,
    segs: &[Seg],
    style: TextStyle,
    colour: Color,
    link_colour: Color,
    centred: bool,
    dispatch: Dispatch,
) -> El {
    let mut units: Vec<El> = Vec::new();
    for seg in segs {
        match *seg {
            Seg::Words(w) => {
                let glue = !w.starts_with(char::is_whitespace);
                for (n, word) in w.split_whitespace().enumerate() {
                    let t = text(word.to_string()).font(style).color(colour).nowrap();
                    let punct = word.chars().all(|c| c.is_ascii_punctuation());
                    match units.pop() {
                        Some(prev) if n == 0 && glue && punct => {
                            units.push(row().child(prev).child(t));
                        }
                        Some(prev) => {
                            units.push(prev);
                            units.push(t);
                        }
                        None => units.push(t),
                    }
                }
            }
            Seg::Link(key, label, link) => units.push(
                text(label.to_string())
                    .key(key.to_string())
                    .font(style)
                    .color(link_colour)
                    .nowrap()
                    // The address is for the context menu and assistive technology; a press goes through `dispatch`.
                    .href(link.url())
                    .cursor(Cursor::Pointer)
                    .on_press(go(dispatch, Intent::OpenLink(link)))
                    .label(label)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(LINK_RING_EM * style.size, 0.0, T.colors.focus_ring.color()),
            ),
        }
    }
    let mut r = row()
        .key(key.to_string())
        .w_full()
        .flex_wrap()
        .items_center()
        .gaps(0.0, rem(0.25));
    if centred {
        r = r.justify_center();
    }
    for u in units {
        r = r.child(u);
    }
    r
}

/// The notice line: the text of `State::notice()` and a button that dismisses it. The container is always mounted,
/// so that assistive technology announces the text when it appears.
fn notice(s: &State, dispatch: Dispatch) -> El {
    let mut live = col()
        .key("notice")
        .w_full()
        .live_region(LiveRegion::Assertive);
    if let Some(update) = s.update_shown() {
        live = live.pb(rem(1.0)).child(update_line(update, dispatch));
    }
    if let Some(alert) = s.alert() {
        // Room under it, so that the screen's first card does not crowd the words. The glow goes by the line, not by this.
        live = live.pb(rem(1.0)).child(
            row()
                .key("notice-line")
                .w_full()
                .items_center()
                .gap(rem(0.6))
                .px(rem(1.0))
                .py(rem(0.5))
                // It comes in as a toast's does.
                .children(
                    decoration(strings::NOTICE_EMOJI, TOAST_EMOJI)
                        .map(|e| pop_in(e, "notice-emoji")),
                )
                .child(
                    text(alert.to_string())
                        .key("notice-text")
                        .font(fonts::style(Role::Body))
                        .color(T.colors.text.color())
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(dismiss(dispatch, Intent::DismissNotice)),
        );
    }
    live
}

/// The quiet × that puts a line away.
fn dismiss(dispatch: Dispatch, intent: Intent) -> El {
    feel::quiet(el())
        .key("notice-dismiss")
        .px(rem(0.4))
        .py(rem(0.35))
        .radius(T.radius.control)
        .role("button")
        .label(NOTICE_DISMISS)
        .help(strings::DISMISS_TOOLTIP)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(go(dispatch, intent))
        .child(
            text("\u{00D7}")
                .font(fonts::style(Role::Body))
                .color(T.colors.muted.color())
                .nowrap()
                .a11y_hidden(),
        )
}

/// A newer version, in the design of an alert: the words, one press that takes it, and the ×. While it downloads there
/// is nothing to press.
fn update_line(update: &UpdateOffer, dispatch: Dispatch) -> El {
    let v = &update.version;
    let (words, action) = match update.stage {
        UpdateStage::Ready => (format!("plodo {v} is ready"), Some(strings::UPDATE_NOW)),
        UpdateStage::Download => (
            format!("plodo {v} is ready"),
            Some(strings::UPDATE_DOWNLOAD),
        ),
        UpdateStage::Restart => (format!("plodo {v} is ready"), Some(strings::UPDATE_RESTART)),
        UpdateStage::Downloading(p) => (format!("Downloading plodo {v}\u{2026} {p}%"), None),
    };
    let line = row()
        .key("notice-line")
        .w_full()
        .items_center()
        .gap(rem(0.6))
        .px(rem(1.0))
        .py(rem(0.5))
        .children(decoration(strings::UPDATE_EMOJI, TOAST_EMOJI).map(|e| pop_in(e, "update-emoji")))
        .child(
            text(words)
                .key("update-text")
                .font(fonts::style(Role::Body))
                .color(T.colors.text.color())
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        );
    let Some(action) = action else {
        return line;
    };
    line.child(
        feel::quiet(el())
            .key("update-take")
            .px(rem(0.4))
            .py(rem(0.35))
            .radius(T.radius.control)
            .role("button")
            .label(action)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
            .on_press(go(dispatch, Intent::TakeUpdate))
            .child(
                text(action)
                    .font(fonts::style(Role::Strong))
                    .color(T.colors.secondary.color())
                    .nowrap()
                    .a11y_hidden(),
            ),
    )
    .child(dismiss(dispatch, Intent::DismissUpdate))
}

/// Size of the emoji of a toast and of the notice line.
const TOAST_EMOJI: f32 = rem(1.25);

/// How far the glow under a toast reaches up from the bottom edge: a little past the footer.
const GLOW_DEPTH: f32 = 88.0;

/// How far the glow of a notice reaches in from the left and right edges.
const NOTICE_GLOW_DEPTH: f32 = 56.0;

/// The emoji and the words of a toast.
fn toast_says(what: Copied) -> (&'static str, &'static str) {
    match what {
        Copied::Code => (strings::COPIED_EMOJI, strings::COPIED_CODE),
        Copied::Qr => (strings::COPIED_EMOJI, strings::COPIED_QR),
        Copied::Link => (strings::COPIED_EMOJI, strings::COPIED_LINK),
        Copied::RecapPicture => (strings::COPIED_EMOJI, strings::COPIED_PICTURE),
        Copied::InstallId => (strings::COPIED_EMOJI, strings::COPIED_INSTALL_ID),
        Copied::Thanks => (strings::THANKS_EMOJI, strings::THANKS),
        Copied::ConnectedAgain => (strings::CONNECTED_AGAIN_EMOJI, strings::CONNECTED_AGAIN),
        Copied::SlowStart => (strings::SLOW_START_EMOJI, strings::SLOW_START),
    }
}

/// The colour of the glow of something that went wrong.
fn wrong_rgb() -> (u8, u8, u8) {
    let c = T.colors.danger.resolved();
    (c.r, c.g, c.b)
}

/// Bands made so far, by colour.
type Bands = Vec<((u8, u8, u8), Side, Pixels)>;

/// The band of the glow in `rgb`: the overlay's own edge glow, along the whole of one edge.
fn glow_band(rgb: (u8, u8, u8), side: Side) -> Pixels {
    thread_local! {
        static BANDS: std::cell::RefCell<Bands> = const { std::cell::RefCell::new(Vec::new()) };
    }
    BANDS.with(|b| {
        let mut bands = b.borrow_mut();
        if let Some((.., band)) = bands.iter().find(|(c, s, _)| *c == rgb && *s == side) {
            return band.clone();
        }
        let band = glow::band(&[rgb], side, glow::RIM, glow::BLOOM);
        bands.push((rgb, side, band.clone()));
        band
    })
}

/// The light at the window's bottom edge while a toast is up, behind the footer: a reaction glows where it comes in, here as
/// over the slides. It is only light: nothing to press, and it moves nothing.
fn toast_glow(what: Copied) -> El {
    light("toast-glow", glow_rgb(toast_says(what).0), Side::Bottom)
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .w_full()
        .h(GLOW_DEPTH)
}

/// The light at the window's left and right edges beside a notice, three times as tall, so that it reaches as far above and
/// below as the notice is high: the same glow as a toast's, turned to the sides. It lies on the window, not in the scrolling
/// content, which would cut it off; `notice` is where the notice stands in the window now.
fn notice_glow(notice: [f32; 4], rgb: (u8, u8, u8)) -> [El; 2] {
    let [_, y, _, height] = notice;
    let edge = |key: &str, side: Side| light(key, rgb, side).w(NOTICE_GLOW_DEPTH).h(3.0 * height);
    [
        edge("notice-glow-left", Side::Left).pin(Some(0.0), Some(y - height), None, None),
        edge("notice-glow-right", Side::Right).pin(None, Some(y - height), Some(0.0), None),
    ]
}

/// A band of glow that fades in and out; it is only light.
fn light(key: &str, rgb: (u8, u8, u8), side: Side) -> El {
    el().key(key.to_string())
        .inert()
        .a11y_hidden()
        .pixels_fit(&glow_band(rgb, side), SurfaceFit::Stretch)
        .transition(Transition::opacity().springs(SpringPair::new(
            Spring::new(0.5, 0.0),
            Spring::new(0.7, 0.0),
        )))
}

/// The emoji of a toast or a notice rises into place like a reaction.
fn pop_in(emoji: El, key: &str) -> El {
    let bouncy = Spring::new(0.55, 0.45);
    emoji.key(key.to_string()).transition(
        Transition::offset(0.0, 26.0)
            .combined(Transition::opacity())
            .springs(SpringPair::new(bouncy, bouncy)),
    )
}

/// A toast is a reaction: an emoji that rises into the footer with a few quiet words beside it, says what went to the
/// clipboard (or thanks), and floats off. No fill and no border: it is nothing to press. The container is always mounted, so
/// that assistive technology announces the words when they appear.
fn toast(shown: Option<(Copied, u32)>) -> El {
    let slot = row().key("toast").live_region(LiveRegion::Polite);
    let Some((what, n)) = shown else {
        return slot;
    };
    let (picture, words) = toast_says(what);
    let picture = decoration(picture, TOAST_EMOJI).map(|e| pop_in(e, "toast-emoji"));
    slot.child(
        row()
            // A new key per toast, so that copying again is seen.
            .key(format!("toast{n}"))
            .items_center()
            .gap(rem(0.4))
            .transition(Transition::asymmetric(
                Transition::opacity(),
                Transition::offset(0.0, -10.0).combined(Transition::opacity()),
            ))
            .children(picture)
            .child(
                text(words)
                    .key("toast-words")
                    .font(fonts::style(Role::Body))
                    // Not a grey: it stands in the glow.
                    .color(T.colors.text.color())
                    .nowrap(),
            ),
    )
}

/// Label of the pin button.
pub const STAY_ON_TOP: &str = "Stay on top";

/// The "stay on top" toggle, at the right end of the tab bar: accent blue and filled when on.
fn pin_button(on: bool, dispatch: Dispatch) -> El {
    const SIZE: f32 = 26.0;
    let colour = if on {
        T.colors.primary.color()
    } else {
        T.colors.muted.color()
    };
    let b = el()
        .key("pin")
        .pin(
            None,
            Some(tabs::BAR_TOP + (tabs::BAR_HEIGHT - SIZE) / 2.0),
            Some(8.0),
            None,
        )
        .size(SIZE, SIZE)
        .items_center()
        .justify_center()
        .radius(T.radius.pill)
        .role("switch")
        .label(STAY_ON_TOP)
        .help(strings::PIN_TOOLTIP)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
        .on_press(go(dispatch, Intent::SetPinned(!on)))
        // Tilted when it is stuck in.
        .child(
            el().key("pin-icon")
                .rotate(if on { std::f32::consts::FRAC_PI_4 } else { 0.0 })
                .child(icon(Icons::Thumbtack, ICON_PX, colour)),
        );
    if on {
        feel::filled(b.fill(glass::ink((0, 0, 205, 34), (195, 211, 255, 60))))
    } else {
        feel::quiet(b)
    }
}

/// The whole window: tab bar, notice line, the scrollable screen of `s.route`, footer.
///
/// `dispatch` is called for every state change, inside a handler.
pub fn root(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let active = if s.route == Route::Settings {
        Tab::Settings
    } else {
        Tab::Session
    };
    // A list left open by a screen that is gone must not open again with the next one.
    let shown = match s.route {
        Route::Session if s.session().is_some() => Some("session-select"),
        Route::Settings => Some("settings-select"),
        _ => None,
    };
    if OPEN_SELECT
        .with(|c| c.get())
        .is_some_and(|k| Some(k) != shown)
    {
        set_select_open(None);
    }
    if s.route != Route::Setup {
        setup::rest();
    }
    let reduced = cx.system_reduced_transparency();
    glass::set_reduced(reduced);
    crate::components::glint::set_reduced(cx.is_reduced_motion());
    // `PLODO_APPEARANCE=light` or `=dark` overrides the system (tests and screenshots); anything else follows it.
    let dark = match std::env::var("PLODO_APPEARANCE").as_deref() {
        Ok("dark") => true,
        Ok("light") => false,
        _ => cx.system_dark(),
    };
    crate::theme::set_dark(dark);
    // The tour takes the whole window: no tabs, no footer.
    if let Some(t) = s.tour {
        set_select_open(None);
        let mut window = glass::window_surface(
            col().key("root").w_full().h_full(),
            T.colors.bg.color(),
            reduced,
        );
        if let Some(veil) = glass::veil(reduced) {
            window = window.child(veil);
        }
        return window.child(tour::view(s, t, dispatch));
    }
    let tabs = tab_bar(
        "tabs",
        active,
        icon(Icons::Bullhorn, ICON_PX, T.colors.secondary.color()),
        icon(Icons::Cog, ICON_PX, T.colors.secondary.color()),
        // The session screen shows the code itself; on Settings it stays in reach in the tabs.
        s.session()
            .filter(|_| s.route == Route::Settings)
            .map(|x| x.id.as_str()),
        reduced,
        move |st: &mut State, tx: &mut Tx| {
            set_select_open(None);
            dispatch(st, Intent::GoTab(Route::Session), tx);
        },
        move |st: &mut State, tx: &mut Tx| {
            set_select_open(None);
            dispatch(st, Intent::GoTab(Route::Settings), tx);
        },
    );
    LIFTED.with(|l| l.borrow_mut().clear());
    let now = view_of(s);
    if now != View::Live {
        motion::rest();
    }
    let before = motion::show(now);
    let (view_key, arrival) = motion::screen(now, before);
    let screen = match s.route {
        Route::Setup => match &s.recap {
            Some(r) => {
                // Only as the talk ends, not on coming back to it.
                let ending = matches!(before, Some(View::Waiting | View::Live));
                recap::view(r, cx, dispatch, ending)
            }
            None => setup::view(s, dispatch),
        },
        Route::Session => session::view(s, cx, dispatch, before == Some(View::Waiting)),
        Route::Settings => settings::view(s, cx, dispatch),
    };
    // The content scrolls between the two floating glass bars and is clipped at their edges: a native material blurs the
    // desktop behind the window, not the app's own content, so content running under a bar would show through it.
    let top_inset = tabs::BAR_TOP + tabs::BAR_HEIGHT + rem(0.5);
    let bottom_inset = footer::FOOTER_HEIGHT + footer::FOOTER_MARGIN + rem(0.5);
    let content = col()
        .key("content")
        .pin(Some(0.0), Some(top_inset), Some(0.0), Some(bottom_inset))
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("screen")
                .w_full()
                // At least the window between the bars, so that a screen can fill what an alert leaves of it.
                .min_h(cx.window_size().1 - top_inset - bottom_inset)
                .padding(T.space.section)
                .child(notice(s, dispatch))
                .child(
                    col()
                        .key(view_key)
                        .w_full()
                        .grow(1.0)
                        .transition(arrival)
                        .child(screen),
                ),
        );
    // As over the slides, there is no glow with reduced motion; and none with reduced transparency.
    let glowing = s
        .copied()
        .filter(|_| !reduced && !cx.is_reduced_motion())
        .map(|(what, _)| what);
    let pill = status_pill(
        "pill",
        s.pill(),
        // `has-text-primary` (`SessionHealth.vue:9`).
        icon(Icons::Undo, ICON_PX, T.colors.primary.color()),
        go(dispatch, Intent::Reconnect),
    );
    // The bars come first in the tree, so that the keyboard visits the tabs first and the footer last, and are raised
    // so that they still paint over the content scrolling under them.
    let bar_top = el()
        .key("bar-top")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .raise()
        .child(tabs);
    let bar_bottom = el()
        .key("bar-bottom")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .raise()
        .child(footer(
            "footer",
            logo(LOGO_PX),
            toast(s.copied()),
            pill,
            reduced,
        ));
    // macOS only for now: elsewhere the shell cannot pin the window.
    let bar_top = if cfg!(target_os = "macos") {
        bar_top.child(pin_button(s.pinned, dispatch))
    } else {
        bar_top
    };
    let mut window = glass::window_surface(
        col().key("root").w_full().h_full(),
        T.colors.bg.color(),
        reduced,
    );
    if let Some(veil) = glass::veil(reduced) {
        window = window.child(veil);
    }
    // Before the bars and the content: it shines from behind them.
    window = window.children(glowing.map(toast_glow));
    let lit = if s.alert().is_some() {
        Some(wrong_rgb())
    } else {
        s.update_shown().map(|_| {
            let c = T.colors.secondary.resolved();
            (c.r, c.g, c.b)
        })
    };
    if let Some(rgb) = lit
        && !reduced
        && !cx.is_reduced_motion()
        && let Some(rect) = cx.window_layout("notice-line")
    {
        for edge in notice_glow(rect, rgb) {
            window = window.child(edge);
        }
    }
    let mut window = window.child(bar_top).child(content).child(bar_bottom);
    for overlay in LIFTED.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        window = window.child(overlay);
    }
    window
}
