//! "Stay on top": the main window above every other window, just below the celebration overlay. macOS only; Rune's own
//! always-on-top stops at the floating level, which a slideshow can be above.

use std::sync::atomic::{AtomicBool, Ordering};

static PINNED: AtomicBool = AtomicBool::new(false);

/// Whether the window is to stay on top.
#[must_use]
pub fn is_pinned() -> bool {
    PINNED.load(Ordering::Acquire)
}

/// Follows the model's switch. Called after every change of the model.
pub fn set(on: bool) {
    if PINNED.swap(on, Ordering::AcqRel) != on {
        refresh();
    }
}

/// Applies the switch to the window, which may not have existed when it was set. A window that already has the
/// settings is left alone, so a focus change does not take it off its Space for a moment.
pub fn refresh() {
    apply(false);
}

/// Sets the window up anew, even when it has the settings: after the Dock icon changed, or a pinned window opened.
pub fn reapply() {
    apply(true);
}

#[cfg(target_os = "macos")]
fn apply(anew: bool) {
    use objc2::{ClassType, MainThreadMarker, runtime::NSObjectProtocol};
    use objc2_app_kit::{
        NSApplication, NSNormalWindowLevel, NSPanel, NSWindowCollectionBehavior as Behavior,
    };

    // Off the main thread there is no window to reach (tests).
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // The overlay is at Rune's `AboveOverlays`, level 27.
    const PINNED_LEVEL: isize = 26;
    let (level, behavior) = if is_pinned() {
        (
            PINNED_LEVEL,
            // Every Space, full-screen ones included.
            Behavior::CanJoinAllSpaces
                | Behavior::FullScreenAuxiliary
                | Behavior::CanJoinAllApplications,
        )
    } else {
        (NSNormalWindowLevel, Behavior::Default)
    };
    for window in NSApplication::sharedApplication(mtm).windows() {
        // The overlay is a panel; the status item's window has no title.
        if !window.isKindOfClass(NSPanel::class())
            && window.title().to_string() == crate::view::APP_NAME
        {
            if anew {
                // Cleared first: AppKit ignores a value it already has, and places the window only on a change.
                window.setCollectionBehavior(Behavior::Default);
            } else if window.level() == level && window.collectionBehavior() == behavior {
                continue;
            }
            window.setLevel(level);
            window.setCollectionBehavior(behavior);
        }
    }
}

/// Elsewhere there is no button, so nothing to apply.
#[cfg(not(target_os = "macos"))]
fn apply(_anew: bool) {}
