//! The name the user knows a screen by ("Built-in Retina Display", "DELL U2720Q"). Rune reports `Monitor #<model>` on
//! macOS and `\\.\DISPLAYn` on Windows, so both ask the OS. On Linux Rune's own name, the connector ("HDMI-1"), is used.

/// One screen as AppKit reports it: points, with `y` growing upwards from the bottom of the menu-bar screen.
#[cfg(any(target_os = "macos", test))]
pub(crate) struct Screen {
    name: String,
    origin: (f64, f64),
    height: f64,
    scale: f64,
}

/// The name of the screen whose top-left corner is `position` in Rune's terms: desktop points measured downwards from
/// the menu-bar screen (the first of the list), times that screen's own scale.
#[cfg(any(target_os = "macos", test))]
fn name_at(screens: &[Screen], position: (i32, i32)) -> Option<String> {
    let main_height = screens.first()?.height;
    let near =
        |points: f64, scale: f64, pixels: i32| (points * scale - f64::from(pixels)).abs() < 1.0;
    screens
        .iter()
        .find(|s| {
            let top = main_height - (s.origin.1 + s.height);
            near(s.origin.0, s.scale, position.0) && near(top, s.scale, position.1)
        })
        .map(|s| s.name.clone())
        .filter(|name| !name.is_empty())
}

/// The name of the screen Rune calls `name` with its top-left corner at `position`, or `None` if nothing better than a
/// number is known.
#[cfg(target_os = "macos")]
#[must_use]
pub fn of(_name: Option<&str>, position: (i32, i32)) -> Option<String> {
    name_at(&screens(), position)
}

/// Windows: the monitor's own name, found by the device name Rune has (`\\.\DISPLAY1`).
#[cfg(windows)]
#[must_use]
pub fn of(name: Option<&str>, _position: (i32, i32)) -> Option<String> {
    display_info::DisplayInfo::all()
        .ok()?
        .into_iter()
        .find(|d| Some(d.name.as_str()) == name)
        .map(|d| d.friendly_name)
        .filter(|n| !n.trim().is_empty())
}

/// Linux: the connector name Rune has already.
#[cfg(not(any(target_os = "macos", windows)))]
#[must_use]
pub fn of(name: Option<&str>, _position: (i32, i32)) -> Option<String> {
    name.filter(|n| !n.trim().is_empty()).map(str::to_string)
}

#[cfg(target_os = "macos")]
fn screens() -> Vec<Screen> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;

    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    NSScreen::screens(mtm)
        .iter()
        .map(|s| {
            let frame = s.frame();
            Screen {
                name: s.localizedName().to_string(),
                origin: (frame.origin.x, frame.origin.y),
                height: frame.size.height,
                scale: s.backingScaleFactor(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(name: &str, origin: (f64, f64), height: f64, scale: f64) -> Screen {
        Screen {
            name: name.into(),
            origin,
            height,
            scale,
        }
    }

    #[test]
    fn a_screen_is_found_by_its_top_left_corner() {
        let screens = [
            screen("Laptop", (0.0, 0.0), 1117.0, 2.0),
            // To the right, its bottom level with the laptop's: the top is 323 points higher.
            screen("Projector", (1728.0, 0.0), 1440.0, 1.0),
        ];
        assert_eq!(name_at(&screens, (0, 0)).as_deref(), Some("Laptop"));
        assert_eq!(
            name_at(&screens, (1728, -323)).as_deref(),
            Some("Projector")
        );
        assert_eq!(name_at(&screens, (5000, 0)), None);
        assert_eq!(name_at(&[], (0, 0)), None);
    }
}
