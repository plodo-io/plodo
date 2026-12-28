//! The three screens (Setup, Session, Settings) inside the common shell: tab bar, scrollable content, footer.
//!
//! Every state change goes through the `Dispatch` function the app passes in; a screen never calls
//! `plodo_core::app::apply`, never touches the clipboard and never opens a URL itself: links are `Intent::OpenLink`.

use std::cell::Cell;

use plodo_core::app::{Copied, Intent, Link, Route, State, display, strings};
use rune::tok::TextStyle;
use rune::{Color, Cx, El, LiveRegion, ScrollSpec, Transition, Tx, col, el, row, text};

use crate::components::button::outlined_button;
use crate::components::emoji::decoration;
use crate::components::footer::{self, footer};
use crate::components::glass;
use crate::components::icon::{Icons, icon, logo, select_arrow};
use crate::components::pill::status_pill;
use crate::components::select::select_with;
use crate::components::tabs::{self, Tab, tab_bar};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

pub mod recap;
pub mod session;
pub mod settings;
pub mod setup;
#[cfg(test)]
mod tests;
pub mod tour;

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
    if let Some(n) = s.notice() {
        live = live.child(
            row()
                .w_full()
                .items_center()
                .gap(rem(0.5))
                .px(T.space.section)
                .pt(rem(0.5))
                .child(
                    text(n.text.clone())
                        .key("notice-text")
                        .font(fonts::style(Role::Body))
                        .color(T.colors.danger.color())
                        .wrap()
                        .grow(1.0),
                )
                .child(
                    outlined_button(
                        "notice-dismiss",
                        NOTICE_DISMISS,
                        None,
                        true,
                        go(dispatch, Intent::DismissNotice),
                    )
                    .help(strings::DISMISS_TOOLTIP),
                ),
        );
    }
    live
}

/// Height of the scrolling content's visible area, less the screen's own padding: the window less the two floating bars.
pub(crate) fn content_height(cx: &Cx<State>) -> f32 {
    let top = tabs::BAR_TOP + tabs::BAR_HEIGHT + rem(0.5);
    let bottom = footer::FOOTER_HEIGHT + footer::FOOTER_MARGIN + rem(0.5);
    (cx.window_size().1 - top - bottom - 2.0 * T.space.section).max(0.0)
}

/// The small pill that says what went to the clipboard, or thanks: it slides up above the footer and fades away again.
fn copied_notice(what: Copied, n: u32, bottom: f32) -> El {
    let words = match what {
        Copied::Code => strings::COPIED_CODE,
        Copied::Qr => strings::COPIED_QR,
        Copied::Recap => strings::COPIED_RECAP,
        Copied::InstallId => strings::COPIED_INSTALL_ID,
        Copied::Thanks => strings::THANKS,
    };
    // Drawn, not written: on Linux there may be no emoji font.
    let emoji = (what == Copied::Thanks)
        .then(|| decoration(strings::THANKS_EMOJI, rem(1.0)))
        .flatten();
    row()
        .key("copied-layer")
        .pin(Some(0.0), None, Some(0.0), Some(bottom))
        .justify_center()
        .raise()
        .child(
            row()
                // A new key per copy, so that copying again is seen.
                .key(format!("copied{n}"))
                .px(rem(1.0))
                .py(rem(0.375))
                .gap(rem(0.4))
                .items_center()
                .radius(T.radius.pill)
                .fill(T.colors.success.color())
                .transition(Transition::offset(0.0, 10.0).combined(Transition::opacity()))
                .live_region(LiveRegion::Polite)
                .child(
                    text(words)
                        .font(fonts::style(Role::Body))
                        .color(Color::WHITE)
                        .nowrap(),
                )
                .children(emoji),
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
    let mut b = el()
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
        .child(icon(Icons::Thumbtack, ICON_PX, colour));
    if on {
        b = b.fill(glass::ink((0, 0, 205, 34), (195, 211, 255, 60)));
    }
    b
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
    let screen = match s.route {
        Route::Setup => match &s.recap {
            Some(r) => recap::view(r, cx, dispatch),
            None => setup::view(s, cx, dispatch),
        },
        Route::Session => session::view(s, cx, dispatch),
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
                .padding(T.space.section)
                .child(notice(s, dispatch))
                .child(screen),
        );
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
        .child(footer("footer", logo(LOGO_PX), pill, reduced));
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
    let mut window = window.child(bar_top).child(content).child(bar_bottom);
    if let Some((what, n)) = s.copied() {
        window = window.child(copied_notice(what, n, footer::FOOTER_HEIGHT + rem(0.75)));
    }
    for overlay in LIFTED.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        window = window.child(overlay);
    }
    window
}
