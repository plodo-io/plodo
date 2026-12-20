//! The view of the main window: the screens of plodo-ui, with the app's own `dispatch`.

use plodo_core::app::State;
use std::cell::Cell;

use rune::Cx;
use rune::El;

/// The app's name: window title and tray tooltip.
pub const APP_NAME: &str = "plodo";

/// The view of the main window. On macOS the tab bar is the drag region; its tabs are centred,
/// well right of the traffic lights (inset 16, 8).
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    // Rune reports `window_size` in the points of the view as last zoomed, so the real width is that times the zoom set
    // last. Without this the zoom would feed back into its own input and flip between two values.
    let (reported, _) = cx.window_size();
    let k = zoom_for(reported * LAST_ZOOM.with(Cell::get));
    LAST_ZOOM.with(|z| z.set(k));
    cx.zoom(k);
    plodo_ui::screens::root(s, cx, crate::effects::dispatch)
}

thread_local! {
    /// The zoom the last run of the main view set (the view runs on one thread).
    static LAST_ZOOM: Cell<f32> = const { Cell::new(1.0) };
}

/// The window width at which the UI is drawn at the old app's size (zoom 1.0): the content width of the old window on
/// Windows and Linux; on macOS the plan's 400 pt, so the default 354 pt window gets zoom 0.885, the 13 pt system body.
pub const ZOOM_REF_WIDTH: f32 = if cfg!(target_os = "macos") {
    400.0
} else {
    382.0
};
/// The UI scale stays within these zoom values however far the window is resized.
const ZOOM_RANGE: (f32, f32) = (0.75, 1.75);

/// The page zoom for a window `width` points wide: the UI scales with the window instead of having one fixed size.
#[must_use]
pub fn zoom_for(width: f32) -> f32 {
    if width.is_finite() && width > 0.0 {
        (width / ZOOM_REF_WIDTH).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{CONTENT, build_app};
    use crate::scenes::SCENES;
    use rune::Env;

    #[test]
    fn view_zoom_follows_the_window_width_within_its_range() {
        use super::{ZOOM_REF_WIDTH, zoom_for};
        assert!((zoom_for(ZOOM_REF_WIDTH) - 1.0).abs() < 1e-6);
        assert!(zoom_for(ZOOM_REF_WIDTH * 1.2) > zoom_for(ZOOM_REF_WIDTH));
        assert_eq!(zoom_for(10.0), 0.75);
        assert_eq!(zoom_for(10_000.0), 1.75);
        assert_eq!(zoom_for(f32::NAN), 1.0);
        assert_eq!(zoom_for(0.0), 1.0);
    }

    #[test]
    fn view_every_scene_builds_at_both_content_sizes() {
        for size in [(382.0, 674.0), (400.0, 715.0), CONTENT] {
            for (name, pose) in SCENES {
                let mut rt = build_app().headless_runtime(size, Env::new(true, 1.0));
                pose(&mut rt.state);
                rt.frame(0.0);
                rt.frame(1.0 / 60.0);
                assert!(rt.find("root").is_some(), "scene {name} at {size:?}");
            }
        }
    }
}
