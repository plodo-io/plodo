//! The second window with the join code: a frameless, rounded card that floats above a slideshow, can be dragged and
//! resized, and reads the app's own state, so it needs nothing handed to it.

use std::sync::Mutex;

use plodo_core::app::{Intent, State, strings};
use plodo_ui::components::glint;
use plodo_ui::screens::join;
use rune::{
    Cx, El, MacWindowOptions, SharedWindowSpec, Tx, WindowHandle, WindowOptions, WindowPlacement,
};

use crate::effects::dispatch;

const KEY: &str = "join";
const SIZE: (f32, f32) = (360.0, 440.0);
const MIN_SIZE: (f32, f32) = (220.0, 270.0);
/// macOS: below the celebration (27), above a slideshow.
const LEVEL: isize = 26;
/// macOS: every Space, full-screen ones included (`CanJoinAllSpaces | FullScreenAuxiliary`).
const EVERY_SPACE: usize = 1 | 1 << 8;

static WINDOW: Mutex<Option<WindowHandle>> = Mutex::new(None);
/// Where it was last, so that it opens there again.
static PLACED: Mutex<Option<WindowPlacement>> = Mutex::new(None);

/// Opens or closes the window. Does nothing in a headless run or a test.
pub(crate) fn set(show: bool) {
    let open = WINDOW.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(window) = open {
        window.close();
    }
    if !show {
        return;
    }
    let Some(app) = crate::app::handle() else {
        return;
    };
    let window = app.open_shared_window(spec());
    *WINDOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(window);
}

fn spec() -> SharedWindowSpec<State> {
    let spec = SharedWindowSpec::new(KEY, strings::JOIN_WINDOW_TITLE, SIZE, view)
        .options(
            WindowOptions::default()
                .borderless(true)
                .transparent(true)
                .resizable(true)
                .always_on_top(true)
                .visible(true),
        )
        .macos_window(
            MacWindowOptions::default()
                .level(LEVEL)
                .collection_behavior(EVERY_SPACE)
                .corner_radius(join::RADIUS)
                .shadow(true)
                // A press or a drag must not take the focus off the slideshow.
                .nonactivating_panel(true),
        )
        .min_size(MIN_SIZE)
        .poll(poll)
        .on_close(closed)
        .on_placement(placed);
    match *PLACED.lock().unwrap_or_else(|e| e.into_inner()) {
        Some(placement) => spec.window_placement(placement),
        None => spec.centered(),
    }
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    join::join_window(s, cx, dispatch)
}

/// The shine across the card.
fn poll(_: &mut State, t: f64, tx: &mut Tx) -> bool {
    glint::card_poll(t, tx)
}

fn closed(s: &mut State, tx: &mut Tx) {
    tx.animated();
    dispatch(s, Intent::JoinWindowClosed, tx);
}

fn placed(_: &mut State, placement: WindowPlacement, _: &mut Tx) -> bool {
    *PLACED.lock().unwrap_or_else(|e| e.into_inner()) = Some(placement);
    false
}
