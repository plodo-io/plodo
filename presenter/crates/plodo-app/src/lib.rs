//! plodo: the tray app as a library, so that test files can start it in process.

#![forbid(unsafe_code)]

pub mod app;
mod dialog;
pub mod effects;
pub mod log;
pub mod net;
pub mod overlay_wire;
pub mod persist;
mod pin;
pub mod qr;
pub mod scenes;
mod screen_names;
pub mod tray;
pub mod update;
pub mod view;
#[cfg(windows)]
pub mod win;

pub use app::{CONTENT, Install, build_app, run};

/// The licence texts of everything in this binary (`cargo xtask notices`). Embedded so that every copy of the app carries them,
/// whatever it was packaged as.
pub const THIRD_PARTY_LICENSES: &str = include_str!("../../../THIRD_PARTY_LICENSES.txt");
