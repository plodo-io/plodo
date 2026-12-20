//! The view of the main window: the screens of plodo-ui, with the app's own `dispatch`.

use plodo_core::app::State;
use rune::Cx;
use rune::El;

/// The app's name: window title and tray tooltip.
pub const APP_NAME: &str = "plodo";

/// The view of the main window. On macOS the tab bar is the drag region; its tabs are centred,
/// well right of the traffic lights (inset 16, 8).
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.zoom(ui_zoom());
    plodo_ui::screens::root(s, cx, crate::effects::dispatch)
}

/// The UI scale against the old app, a constant of the platform and not of the window or the display: the view is laid
/// out at the old size and drawn at this zoom. 1.0 on Windows and Linux; on macOS 13 / 14.667, so the old 11 pt body is
/// drawn as the 13 pt system body (D39). The display's own scale (Retina, Windows 125 % to 200 %) is Rune's, and applies
/// on top of this: sizes here are logical points, never device pixels.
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

pub const UI_ZOOM: f32 = if cfg!(target_os = "macos") {
    13.0 / 14.667
} else {
    1.0
};

#[cfg(test)]
mod tests {
    use crate::app::{CONTENT, build_app};
    use crate::scenes::SCENES;
    use rune::Env;

    #[test]
    fn view_zoom_is_a_platform_constant() {
        use super::UI_ZOOM;
        assert!((0.5..=1.0).contains(&UI_ZOOM));
        assert_eq!(UI_ZOOM == 1.0, !cfg!(target_os = "macos"));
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
