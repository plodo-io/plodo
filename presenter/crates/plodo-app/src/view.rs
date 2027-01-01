//! The view of the main window: the screens of plodo-ui, with the app's own `dispatch`.

use plodo_core::app::State;
use plodo_core::app::placement::Os;
use rune::Cx;
use rune::El;
use std::sync::atomic::{AtomicU32, Ordering};

/// The app's name: window title and tray tooltip.
pub const APP_NAME: &str = "plodo";

/// The view of the main window. On macOS the tab bar is the drag region; its tabs are centred,
/// well right of the traffic lights (inset 16, 8).
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.zoom(ui_zoom() * f32::from_bits(FIT.load(Ordering::Relaxed)));
    plodo_ui::screens::root(s, cx, crate::effects::dispatch)
}

/// `placement::fit` of the screen the window last opened on, as bits.
static FIT: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Draws the window by this much of its usual size, for a screen too short for it.
pub(crate) fn set_fit(k: f32) {
    FIT.store(k.to_bits(), Ordering::Relaxed);
}

/// The environment variable that overrides [`UI_ZOOM`] (tests and tooling: the parity test draws at 1.0 to compare with
/// the old app's screenshots).
pub const ZOOM_ENV: &str = "PLODO_UI_ZOOM";

/// The zoom in force: [`ZOOM_ENV`] when it holds a number from 0.5 to 2, else [`UI_ZOOM`].
#[must_use]
pub fn ui_zoom() -> f32 {
    static ZOOM: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *ZOOM.get_or_init(|| {
        std::env::var(ZOOM_ENV)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|k| (0.5..=2.0).contains(k))
            .unwrap_or(UI_ZOOM)
    })
}

/// The window's content size in logical points, and the zoom the view is drawn at, by platform. The view is laid out at
/// about 400x715 (plan 4.2) and drawn at 13 / 14.667 on macOS and Windows, so the 11 pt body of the old app is drawn at the
/// size of the system's own text (D39) and the window is 354x634. Linux is drawn at 1.0 in 382x674. The display's scale
/// (Retina, Windows 125 % to 200 %) is Rune's and applies on top: these are logical points, never device pixels.
#[must_use]
pub const fn sizing(os: Os) -> ((f32, f32), f32) {
    match os {
        Os::MacOs | Os::Windows => ((354.0, 634.0), 13.0 / 14.667),
        Os::Linux => ((382.0, 674.0), 1.0),
    }
}

pub const UI_ZOOM: f32 = sizing(crate::app::OS).1;

#[cfg(test)]
mod tests {
    use crate::app::{CONTENT, build_app};
    use crate::scenes::SCENES;
    use plodo_core::app::placement::Os;
    use rune::Env;

    #[test]
    fn view_windows_is_sized_like_the_mac() {
        assert_eq!(super::sizing(Os::Windows), super::sizing(Os::MacOs));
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
