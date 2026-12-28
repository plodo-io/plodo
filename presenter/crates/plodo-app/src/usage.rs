//! Usage data: the ID of this installation, and the way from the app model to the sender (`plodo_api::telemetry`).
//!
//! The model decides what is counted and when; it knows neither random numbers nor the network. So the ID is made here, on a yes,
//! and given to the model, which shows and saves it; and the sender is told the ID the model holds, so that both always agree.
//! Neither the ID nor an event is ever logged.

use std::cell::RefCell;

use plodo_api::telemetry::{About, Channel, InstallId, Usage};
use plodo_core::app::{AppEvent, Intent, Share, State, apply};

use crate::persist::unix_now;

thread_local! {
    /// The sender's queue; none in a headless run or without a network.
    static USAGE: RefCell<Option<Usage>> = const { RefCell::new(None) };
}

/// Sets where the events go. UI thread only (the one that calls `dispatch`), like the handlers of the effects.
pub fn register(usage: Usage) {
    USAGE.with(|u| *u.borrow_mut() = Some(usage));
}

fn with_sender(f: impl FnOnce(&Usage)) {
    USAGE.with(|u| u.borrow().as_ref().map(f));
}

/// After every change of the model and before its effects: a yes gets its ID, in time for the saving, and the sender follows the
/// answer, in time for a session's creation.
pub(crate) fn follow(s: &mut State) {
    if s.share == Share::Yes && s.install_id().is_none() {
        let id = InstallId::random().expose().to_owned();
        apply(s, Intent::InstallId(Some(id)));
    }
    with_sender(|u| u.share_as(s.install_id().and_then(InstallId::parse)));
}

/// Hands an event to the sender. It never waits, and nobody hears of a failure.
pub(crate) fn record(event: &AppEvent) {
    with_sender(|u| u.record(event.clone(), unix_now()));
}

/// Drops what waits, and gives up what is being sent.
pub(crate) fn forget() {
    with_sender(|u| u.share_as(None));
}

/// What every request says about this copy of the app.
pub(crate) fn about() -> About {
    About {
        os: if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(windows) {
            "windows"
        } else {
            "linux"
        },
        os_version: os_version(),
        channel: if cfg!(feature = "self-update") {
            Channel::Direct
        } else {
            Channel::Store
        },
    }
}

/// The version of macOS.
#[cfg(target_os = "macos")]
fn os_version() -> String {
    let v = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
    format!("{}.{}", v.majorVersion, v.minorVersion)
}

/// The version of Windows. Windows 11 still calls itself 10.0 and differs only in its build number.
#[cfg(windows)]
fn os_version() -> String {
    let read = || {
        let key = windows_registry::LOCAL_MACHINE
            .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .ok()?;
        let build = key.get_string("CurrentBuildNumber").ok()?;
        let major = key.get_u32("CurrentMajorVersionNumber").ok()?;
        let minor = key.get_u32("CurrentMinorVersionNumber").ok()?;
        Some(windows_version(major, minor, build.trim().parse().ok()?))
    };
    read().unwrap_or_else(|| UNKNOWN.to_owned())
}

/// The version of the Linux kernel: distributions count each in their own way, and some not at all.
#[cfg(not(any(target_os = "macos", windows)))]
fn os_version() -> String {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    major_minor(&release)
}

/// Said when the system does not tell its version.
#[cfg(any(test, not(target_os = "macos")))]
const UNKNOWN: &str = "0.0";

/// `major.minor` of Windows, with the 11 people know it by.
#[cfg(any(test, windows))]
fn windows_version(major: u32, minor: u32, build: u32) -> String {
    let major = if major == 10 && build >= 22_000 {
        11
    } else {
        major
    };
    format!("{major}.{minor}")
}

/// The first two numbers of a version, and nothing else of it.
#[cfg(any(test, not(any(target_os = "macos", windows))))]
fn major_minor(version: &str) -> String {
    let mut parts = version.trim().split('.').map(|part| {
        let digits = part.len() - part.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        part[..digits].parse::<u16>().ok()
    });
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), minor) => format!("{major}.{}", minor.unwrap_or(0)),
        _ => UNKNOWN.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_two_numbers_and_nothing_else() {
        for (text, want) in [
            ("6.8.0-45-generic\n", "6.8"),
            ("5.15.167.4-microsoft-standard-WSL2", "5.15"),
            ("6.12-rc3", "6.12"),
            ("7", "7.0"),
            ("6-lars.home", "6.0"),
            ("lars-laptop", UNKNOWN),
            ("", UNKNOWN),
        ] {
            assert_eq!(major_minor(text), want, "{text:?}");
        }
        assert_eq!(windows_version(10, 0, 19_045), "10.0");
        assert_eq!(windows_version(10, 0, 26_100), "11.0");
    }

    #[test]
    fn a_store_build_says_so() {
        let want = if cfg!(feature = "self-update") {
            Channel::Direct
        } else {
            Channel::Store
        };
        assert_eq!(about().channel, want);
        assert_ne!(about().os_version, UNKNOWN);
    }
}
