//! plodo: the tray app as a library, so that test files can start it in process.

#![forbid(unsafe_code)]

pub mod app;
#[cfg(feature = "self-update")]
mod dialog;
pub mod early;
pub mod effects;
mod join_window;
pub mod log;
pub mod net;
pub mod overlay_wire;
pub mod persist;
mod pin;
pub mod qr;
pub mod scenes;
mod screen_names;
pub mod tray;
#[cfg(feature = "self-update")]
pub mod update;
pub mod usage;
pub mod view;
#[cfg(all(windows, feature = "self-update"))]
pub mod win;

pub use app::{CONTENT, Install, build_app, run};

/// The licence texts of everything in this binary (`cargo xtask notices`). Embedded so that every copy of the app carries them,
/// whatever it was packaged as.
pub const THIRD_PARTY_LICENSES: &str = include_str!("../../../THIRD_PARTY_LICENSES.txt");
