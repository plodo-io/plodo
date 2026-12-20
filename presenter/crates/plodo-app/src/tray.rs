//! The tray menu as a model, and the decision what a tray click does (B17).
//!
//! Both are pure functions: the Rune tray and window are driven from their results in `main.rs`.

use rune::{TrayError, TrayIcon, TrayItem};

/// The macOS menu-bar template image (black on transparent), 1x and 2x; other systems do not embed them.
#[cfg(target_os = "macos")]
const TEMPLATE_1X_PNG: &[u8] = include_bytes!("../assets/tray-template.png");
#[cfg(target_os = "macos")]
const TEMPLATE_2X_PNG: &[u8] = include_bytes!("../assets/tray-template@2x.png");
/// Height of the macOS menu bar's icon slot, in points.
#[cfg(target_os = "macos")]
const MENU_BAR_POINTS: f32 = 22.0;

/// Id of the item that shows or hides the window.
pub const ID_TOGGLE: &str = "toggle";
/// Id of the update item.
pub const ID_UPDATE: &str = "update";
/// Id of the disabled version item.
pub const ID_VERSION: &str = "version";
/// Id of the quit item.
pub const ID_QUIT: &str = "quit";

/// What the update machinery is doing, as far as the menu cares (made from `update::UpdateState`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateMenuState {
    /// Nothing known or nothing to do.
    #[default]
    Idle,
    /// A check runs.
    Checking,
    /// The last check found nothing newer.
    UpToDate,
    /// A newer version is offered.
    Available(String),
    /// A download runs; the percentage when the size is known.
    Downloading(Option<u8>),
    /// A newer version is staged; a restart installs it.
    Ready(String),
    /// The last check or download failed (B18: the item can be picked again).
    Failed,
}

/// One line of the tray menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    /// A line that can be picked (when `enabled`).
    Action {
        /// Id that comes back when it is picked.
        id: &'static str,
        /// Text shown.
        label: String,
        /// Whether it can be picked.
        enabled: bool,
    },
    /// A separator line.
    Separator,
}

fn action(id: &'static str, label: impl Into<String>, enabled: bool) -> MenuItem {
    MenuItem::Action {
        id,
        label: label.into(),
        enabled,
    }
}

/// The tray menu for an update state: Toggle plodo; the update item; the disabled version item;
/// a separator; Quit.
#[must_use]
pub fn menu_items(update: &UpdateMenuState, version: &str) -> Vec<MenuItem> {
    let update_item = match update {
        UpdateMenuState::Idle | UpdateMenuState::UpToDate => {
            action(ID_UPDATE, "Check for updates", true)
        }
        UpdateMenuState::Checking => action(ID_UPDATE, "Checking for updates...", false),
        UpdateMenuState::Available(v) => action(ID_UPDATE, format!("Update to v{v}"), true),
        UpdateMenuState::Downloading(Some(p)) => {
            action(ID_UPDATE, format!("Downloading update... {p}%"), false)
        }
        UpdateMenuState::Downloading(None) => action(ID_UPDATE, "Downloading update...", false),
        UpdateMenuState::Ready(v) => action(ID_UPDATE, format!("Restart to update to v{v}"), true),
        UpdateMenuState::Failed => action(ID_UPDATE, "Update failed - check again", true),
    };
    vec![
        action(ID_TOGGLE, "Toggle plodo", true),
        update_item,
        action(ID_VERSION, format!("plodo v{version}"), false),
        MenuItem::Separator,
        action(ID_QUIT, "Quit", true),
    ]
}

/// The tray icon: on macOS the black template image (1x and 2x; the menu bar tints it for light and dark),
/// elsewhere the coloured icon `colour_png`. The macOS branch could not be compiled or run on Linux.
///
/// # Errors
/// A PNG that Rune cannot decode.
#[cfg(target_os = "macos")]
pub fn icon(colour_png: &[u8]) -> Result<TrayIcon, TrayError> {
    let _ = colour_png;
    Ok(TrayIcon::from_png(TEMPLATE_1X_PNG)?
        .with_representation(TrayIcon::from_png(TEMPLATE_2X_PNG)?)
        .point_size(MENU_BAR_POINTS, MENU_BAR_POINTS)
        .template(true))
}

/// The tray icon: the coloured icon `colour_png` (the macOS template image is used on macOS only).
///
/// # Errors
/// A PNG that Rune cannot decode.
#[cfg(not(target_os = "macos"))]
pub fn icon(colour_png: &[u8]) -> Result<TrayIcon, TrayError> {
    TrayIcon::from_png(colour_png)
}

/// The Rune tray items for a menu model.
#[must_use]
pub fn to_rune(items: &[MenuItem]) -> Vec<TrayItem> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Action { id, label, enabled } => {
                TrayItem::action(*id, label.as_str()).enabled(*enabled)
            }
            MenuItem::Separator => TrayItem::Separator,
        })
        .collect()
}

/// What the shell knows when the tray is clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleInput {
    /// Whether the window exists yet (the first frame has been drawn).
    pub window_exists: bool,
    /// Whether the window is shown.
    pub visible: bool,
    /// The tray icon's rectangle `[x, y, w, h]`, if the OS tells.
    pub tray_rect: Option<[i32; 4]>,
}

/// What a tray click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleAction {
    /// Hide the shown window.
    Hide,
    /// Place the window next to `anchor` (the tray rectangle; `None`: centre of the work area) and
    /// show it. Also the answer before the window exists: the request waits for the window.
    Open {
        /// The tray rectangle to place the window by.
        anchor: Option<[i32; 4]>,
    },
}

/// The tray click decision. Total: every input has an answer, nothing can fail (B17).
#[must_use]
pub fn toggle(input: ToggleInput) -> ToggleAction {
    if input.window_exists && input.visible {
        ToggleAction::Hide
    } else {
        ToggleAction::Open {
            anchor: input.tray_rect,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_decodes_the_embedded_png() {
        let png = include_bytes!("../assets/tray.png");
        assert!(super::icon(png).is_ok());
        // macOS ignores the coloured PNG and uses the embedded template images.
        #[cfg(not(target_os = "macos"))]
        assert!(super::icon(b"not a png").is_err());
    }

    #[test]
    fn menu_has_the_five_lines() {
        let items = menu_items(&UpdateMenuState::Idle, "2.0.0");
        let ids: Vec<Option<&str>> = items
            .iter()
            .map(|i| match i {
                MenuItem::Action { id, .. } => Some(*id),
                MenuItem::Separator => None,
            })
            .collect();
        assert_eq!(
            ids,
            [
                Some(ID_TOGGLE),
                Some(ID_UPDATE),
                Some(ID_VERSION),
                None,
                Some(ID_QUIT)
            ]
        );
        assert_eq!(items[0], action(ID_TOGGLE, "Toggle plodo", true));
        assert_eq!(items[1], action(ID_UPDATE, "Check for updates", true));
        assert_eq!(items[4], action(ID_QUIT, "Quit", true));
    }

    #[test]
    fn menu_version_item_is_disabled_in_every_state() {
        let states = [
            UpdateMenuState::Idle,
            UpdateMenuState::Checking,
            UpdateMenuState::Available("2.1.0".into()),
            UpdateMenuState::Ready("2.1.0".into()),
            UpdateMenuState::UpToDate,
            UpdateMenuState::Downloading(Some(40)),
            UpdateMenuState::Failed,
        ];
        for state in states {
            let items = menu_items(&state, "2.0.0");
            assert_eq!(items[2], action(ID_VERSION, "plodo v2.0.0", false));
        }
    }

    #[test]
    fn menu_update_item_follows_the_update_state() {
        let item = |s: UpdateMenuState| menu_items(&s, "2.0.0").swap_remove(1);
        assert_eq!(
            item(UpdateMenuState::Checking),
            action(ID_UPDATE, "Checking for updates...", false)
        );
        assert_eq!(
            item(UpdateMenuState::Available("2.1.0".into())),
            action(ID_UPDATE, "Update to v2.1.0", true)
        );
        assert_eq!(
            item(UpdateMenuState::Ready("2.1.0".into())),
            action(ID_UPDATE, "Restart to update to v2.1.0", true)
        );
    }

    #[test]
    fn menu_converts_to_rune_items() {
        let model = menu_items(&UpdateMenuState::Idle, "2.0.0");
        let rune = to_rune(&model);
        assert_eq!(rune.len(), model.len());
        assert!(matches!(rune[3], TrayItem::Separator));
        assert!(matches!(
            &rune[2],
            TrayItem::Action { id, enabled: false, .. } if id == ID_VERSION
        ));
    }

    #[test]
    fn b17_toggle_answers_every_combination() {
        let rect = Some([1700, 0, 24, 24]);
        for window_exists in [false, true] {
            for visible in [false, true] {
                for tray_rect in [None, rect] {
                    let got = toggle(ToggleInput {
                        window_exists,
                        visible,
                        tray_rect,
                    });
                    let want = if window_exists && visible {
                        ToggleAction::Hide
                    } else {
                        ToggleAction::Open { anchor: tray_rect }
                    };
                    assert_eq!(got, want, "{window_exists} {visible} {tray_rect:?}");
                }
            }
        }
    }

    #[test]
    fn b17_click_before_the_window_exists_opens() {
        let got = toggle(ToggleInput {
            window_exists: false,
            visible: false,
            tray_rect: None,
        });
        assert_eq!(got, ToggleAction::Open { anchor: None });
    }

    #[test]
    fn b18_menu_follows_update_state() {
        let cases = [
            (UpdateMenuState::Idle, "Check for updates", true),
            (UpdateMenuState::Checking, "Checking for updates...", false),
            (UpdateMenuState::UpToDate, "Check for updates", true),
            (
                UpdateMenuState::Available("2.1.0".into()),
                "Update to v2.1.0",
                true,
            ),
            (
                UpdateMenuState::Downloading(Some(40)),
                "Downloading update... 40%",
                false,
            ),
            (
                UpdateMenuState::Downloading(None),
                "Downloading update...",
                false,
            ),
            (
                UpdateMenuState::Ready("2.1.0".into()),
                "Restart to update to v2.1.0",
                true,
            ),
            // The old app left the item disabled after an error; a failed state can be picked.
            (UpdateMenuState::Failed, "Update failed - check again", true),
        ];
        for (state, label, enabled) in cases {
            let items = menu_items(&state, "2.0.0");
            assert_eq!(items[1], action(ID_UPDATE, label, enabled), "{state:?}");
            // The version item is always there and never pickable.
            assert_eq!(items[2], action(ID_VERSION, "plodo v2.0.0", false));
        }
    }
}
