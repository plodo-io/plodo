//! The view of the main window: the screens of plodo-ui, with the app's own `dispatch`.

use plodo_core::app::State;
use rune::Cx;
use rune::El;

/// The app's name: window title and tray tooltip.
pub const APP_NAME: &str = "plodo";

/// The view of the main window. On macOS the tab bar is the drag region; its tabs are centred,
/// well right of the traffic lights (inset 16, 8).
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    plodo_ui::screens::root(s, cx, crate::effects::dispatch)
}

#[cfg(test)]
mod tests {
    use crate::app::{CONTENT, build_app};
    use crate::scenes::SCENES;
    use rune::Env;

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
