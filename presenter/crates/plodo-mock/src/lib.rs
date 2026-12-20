//! plodo-mock: a local stand-in for the plodo backend API (REST + SSE).
//!
//! It shares no types with the Rust client on purpose: the wire contract in
//! `docs/migration/03-api-contract.md` is the only thing both sides agree on.
//! State is in memory. See the crate README for the known differences.

mod auth;
mod config;
mod control;
mod demo;
mod handlers;
mod server;
mod state;

pub use config::{AppInfo, Config, DEFAULT_KEEPALIVE_TEXT, StreamAuth};
pub use control::{ConnectFault, Control, LoggedRequest, RestBody, RestFault, RestRoute};
pub use server::{MockHandle, start};
