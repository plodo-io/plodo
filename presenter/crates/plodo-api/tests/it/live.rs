//! The same scripted run against a real server (QA by default): for the owner, never in CI's blocking path.
//!
//! Endpoints: `PLODO_API` and `PLODO_STREAM` when set, else the QA defaults of `Endpoints::defaults(true)`
//! (independent of the build profile, so that a `--release` run does not reach production).
//!
//! Run: `cargo test -p plodo-api --features live -- --ignored --nocapture`
#![cfg(feature = "live")]

use crate::common;

use std::time::Duration;

use plodo_api::config::Endpoints;

/// Real network: allow each step this long.
const STEP: Duration = Duration::from_secs(30);

fn endpoints() -> Endpoints {
    Endpoints::resolve(true, |k| std::env::var(k).ok())
        .unwrap_or_else(|e| panic!("live test setup: {e}"))
}

#[tokio::test]
#[ignore = "talks to the real QA server; run with --features live -- --ignored"]
async fn live_scripted_run_create_join_ten_votes_end() {
    let ep = endpoints();
    eprintln!("live run: api {} stream {}", ep.api, ep.stream);
    if let Err(msg) = common::scripted_run(&ep, STEP).await {
        panic!("live run against {} failed: {msg}", ep.api);
    }
}
