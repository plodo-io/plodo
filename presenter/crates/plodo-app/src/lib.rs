//! plodo: the tray app as a library, so that test files can start it in process.

#![forbid(unsafe_code)]

pub mod app;
pub mod effects;
pub mod log;
pub mod net;
pub mod overlay_wire;
pub mod persist;
pub mod qr;
pub mod scenes;
pub mod tray;
pub mod update;
pub mod view;
#[cfg(windows)]
pub mod win;

pub use app::{CONTENT, Install, build_app, run};
