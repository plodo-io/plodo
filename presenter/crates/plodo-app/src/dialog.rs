//! The updater's message boxes. Rune's macOS ones come from `osascript` with a folder for an icon, so there the same
//! kind of alert is built here with plodo's icon. Elsewhere Rune's own are used. Both block: call off the UI thread.

/// Splits a text into the bold heading and the rest, at the first empty line.
#[must_use]
pub fn split(text: &str) -> (&str, &str) {
    text.split_once("\n\n").unwrap_or((text, ""))
}

/// A box with one button.
pub fn alert(error: bool, text: &str) {
    let (title, message) = split(text);
    #[cfg(target_os = "macos")]
    {
        let _ = error;
        mac::show(title, message, "OK", "");
    }
    #[cfg(not(target_os = "macos"))]
    rune_update::dialog::alert(
        if error {
            rune_update::dialog::Kind::Error
        } else {
            rune_update::dialog::Kind::Info
        },
        title,
        message,
    );
}

/// A box with two buttons: true when `primary` was chosen.
#[must_use]
pub fn confirm(title: &str, message: &str, primary: &str, cancel: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        mac::show(title, message, primary, cancel)
    }
    #[cfg(not(target_os = "macos"))]
    {
        rune_update::dialog::confirm(title, message, primary, cancel)
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// JavaScript for Automation. The texts arrive as arguments, never as part of the program.
    const SCRIPT: &str = r"
ObjC.import('AppKit');
function run(argv) {
  const [title, message, icon, primary, cancel] = argv;
  const alert = $.NSAlert.alloc.init;
  alert.messageText = title;
  alert.informativeText = message;
  if (icon) alert.icon = $.NSImage.alloc.initWithContentsOfFile(icon);
  alert.addButtonWithTitle(primary);
  if (cancel) alert.addButtonWithTitle(cancel).keyEquivalent = '\u001b';
  $.NSApplication.sharedApplication.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
  $.NSApp.activateIgnoringOtherApps(true);
  return alert.runModal == $.NSAlertFirstButtonReturn ? 'primary' : 'cancel';
}
";

    /// The icon of the bundle that `exe` is in (`Contents/MacOS/plodo`).
    pub(super) fn icon_of(exe: &Path) -> Option<PathBuf> {
        let icon = exe.parent()?.parent()?.join("Resources/plodo.icns");
        icon.is_file().then_some(icon)
    }

    pub(super) fn show(title: &str, message: &str, primary: &str, cancel: &str) -> bool {
        // Tests and CI have nobody to answer.
        if cfg!(test) || std::env::var_os("CI").is_some() {
            return false;
        }
        let icon = std::env::current_exe()
            .ok()
            .and_then(|exe| icon_of(&exe))
            .unwrap_or_default();
        Command::new("/usr/bin/osascript")
            .args(["-l", "JavaScript", "-e", SCRIPT, "--", title, message])
            .arg(icon)
            .args([primary, cancel])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "primary")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_splits_into_heading_and_rest() {
        assert_eq!(
            split("Up to date\n\nAll good."),
            ("Up to date", "All good.")
        );
        assert_eq!(split("One line."), ("One line.", ""));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_icon_is_the_bundles_own() {
        let dir = std::env::temp_dir().join(format!("plodo-dialog-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Contents/Resources")).unwrap();
        std::fs::write(dir.join("Contents/Resources/plodo.icns"), b"x").unwrap();
        let found = mac::icon_of(&dir.join("Contents/MacOS/plodo"));
        assert_eq!(found, Some(dir.join("Contents/Resources/plodo.icns")));
        assert_eq!(mac::icon_of(&dir.join("elsewhere/plodo")), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
