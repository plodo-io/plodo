//! The integration tests of plodo-api, in one binary: each one more is another to link, and for macOS to scan.

mod common;
mod contract_rest;
mod contract_sse;
mod driver;
mod e2e_stub;
mod live;
mod soak;
mod telemetry;
