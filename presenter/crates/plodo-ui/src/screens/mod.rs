//! The three screens (Setup, Session, Settings) inside the common shell: tab bar, scrollable content, footer.
//!
//! Every state change goes through the `Dispatch` function the app passes in; a screen never calls
//! `plodo_core::app::apply`, never touches the clipboard and never opens a URL itself, except plain external links
//! (PayPal, the site, GitHub), which use Rune's link element.

use std::cell::Cell;

use plodo_core::app::{Intent, Route, State, display};
use rune::tok::{Family, TextStyle};
use rune::{Color, Cx, El, LiveRegion, ScrollSpec, Tx, col, row, text};

use crate::components::button::outlined_button;
use crate::components::emoji::emoji_inline;
use crate::components::footer::footer;
use crate::components::icon::{Icons, icon, logo, select_arrow};
use crate::components::pill::status_pill;
use crate::components::select::select_with;
use crate::components::tabs::{Tab, tab_bar};
use crate::fonts::{self, Role};
use crate::theme::{LINE_HEIGHT_TITLE, T, rem};

pub mod session;
pub mod settings;
pub mod setup;
#[cfg(test)]
mod tests;

/// What a screen calls to change the state. The app passes its own; it applies the intent and carries out the
/// effects.
pub type Dispatch = fn(&mut State, Intent, &mut Tx);

// OPEN: the old app showed no notice line; the plan adds one. The label of its dismiss button has no source text.
/// Label of the notice's dismiss button.
pub const NOTICE_DISMISS: &str = "Dismiss";

/// Size of the small icons in tabs, rows and buttons (Bulma 0.7.5 icon.sass: `.icon.is-small` is 1 rem square).
const ICON_PX: f32 = rem(1.0);
/// Space under the tab bar (Bulma 0.7.5 tabs.sass `.tabs:not(:last-child)` extends `%block`: `margin-bottom:
/// $block-spacing`, which `plodo.scss:65` sets to 1 rem). The tab bar is not the last child of `#app`. It lives
/// in the top padding of the scrolling content so that the `content` box starts under the tab bar.
const TABS_MARGIN: f32 = rem(1.0);
/// Width of the logo in the footer.
const LOGO_PX: f32 = 50.0;
/// Space between the two items of a Bulma `level` side (`$level-item-spacing`).
const LEVEL_GAP: f32 = rem(0.5);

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

/// A heading: `size_rem` bold in the strong text colour (`title is-5` is 1.25 rem, `title is-6` 1 rem).
pub(crate) fn heading(t: &str, size_rem: f32) -> El {
    let px = crate::theme::type_px(rem(size_rem), 0.0);
    let style = TextStyle::new(px, 700.0)
        .family(Family::Named(fonts::QUICKSAND))
        .lh(px * LINE_HEIGHT_TITLE);
    text(t.to_string())
        .font(style)
        .color(T.colors.text_strong.color())
        .wrap()
}

/// A Bulma `level is-mobile`: item(s) at the left, item(s) at the right, 1 rem below.
pub(crate) fn level(left: El, right: El) -> El {
    row()
        .w_full()
        .items_center()
        .justify_between()
        .mb(rem(1.0))
        .child(left)
        .child(right)
}

/// The left side of a `level`: a small icon and a label.
pub(crate) fn level_label(icon_el: El, label: &str, colour: Color, bold: bool) -> El {
    let mut style = fonts::style(Role::Body);
    if bold {
        style.weight = 700.0;
    }
    row()
        .items_center()
        .gap(LEVEL_GAP)
        .child(icon_el)
        .child(text(label.to_string()).font(style).color(colour))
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
    Link(&'a str, &'a str, &'a str),
    /// An emoji that stands inside the text.
    Emoji(&'a str),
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
            Seg::Link(key, label, url) => units.push(
                text(label.to_string())
                    .key(key.to_string())
                    .font(style)
                    .color(link_colour)
                    .nowrap()
                    .href(url)
                    .label(label)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(LINK_RING_EM * style.size, 0.0, T.colors.focus_ring.color()),
            ),
            Seg::Emoji(e) => units.push(
                emoji_inline(e, style.size * 1.1)
                    .unwrap_or_else(|| text(e.to_string()).font(style).color(colour)),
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
                .child(outlined_button(
                    "notice-dismiss",
                    NOTICE_DISMISS,
                    None,
                    true,
                    go(dispatch, Intent::DismissNotice),
                )),
        );
    }
    live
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
    let id = s.session().map(|x| x.id.clone());
    let tabs = tab_bar(
        "tabs",
        active,
        icon(Icons::Bullhorn, ICON_PX, T.colors.secondary.color()),
        icon(Icons::Cog, ICON_PX, T.colors.secondary.color()),
        id.as_deref(),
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
        Route::Setup => setup::view(s, cx, dispatch),
        Route::Session => session::view(s, cx, dispatch),
        Route::Settings => settings::view(s, cx, dispatch),
    };
    let content = col()
        .key("content")
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .key("screen")
                .w_full()
                .padding(T.space.section)
                .pt(TABS_MARGIN + T.space.section)
                .child(screen),
        );
    let pill = status_pill(
        "pill",
        s.pill(),
        // `has-text-primary` (`SessionHealth.vue:9`).
        icon(Icons::Undo, ICON_PX, T.colors.primary.color()),
        go(dispatch, Intent::Reconnect),
    );
    let mut window = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(T.colors.bg.color())
        .child(tabs)
        .child(notice(s, dispatch))
        .child(content)
        .child(footer("footer", logo(LOGO_PX), pill));
    for overlay in LIFTED.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        window = window.child(overlay);
    }
    window
}
