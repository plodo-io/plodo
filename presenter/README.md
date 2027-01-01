# plodo presenter (Rust workspace)

The plodo presenter app, written in Rust.
This folder is the Cargo virtual workspace; the crates are under `crates/`, the developer task
runner under `xtask/`, and experiments under `spikes/` (their own workspace).

## Crates

- `plodo-core`: pure logic (state machine, app state, stats, timeline, motion, layout, backoff, jwt, emoji). No UI, no network.
- `plodo-api`: wire contract (REST and SSE client, config, contract tests against the mock).
- `plodo-mock`: axum mock of the backend API (REST and SSE), used by tests and development.
- `plodo-ui`: Rune views (start, session, recap, settings, the first-run tour), theme tokens, components and the overlay. Depends on `plodo-core` only.
- `plodo-app`: the shell, a library and a thin binary. Entry point, tray, windows, overlay wiring, network thread, preferences, updater.

## Build and test

- The toolchain is pinned in `rust-toolchain.toml`.
- Help: `cargo xtask --help`.
- Leave `CARGO_TARGET_DIR` unset: each worktree builds into its own `presenter/target/`.

## Checks

- `cargo xtask ci` is the acceptance command, and CI runs it: locally, run only what covers your change (`CLAUDE.md`). It runs,
  in order, and stops at the first failure:
  `cargo fmt --check`, clippy with `-D warnings` (all targets), `cargo test --workspace`, a check of the app with the features it
  ships with, the store build (its clippy and tests, no updater linked or in the binary), the Rune check, the Rune pin check
  (`cargo xtask pins`), `cargo deny check licenses` (install with `cargo install cargo-deny --locked`) and `cargo xtask notices --check`.
- The Rune check reads the members from `cargo metadata`: only `plodo-ui` and `plodo-app` may have a `rune*` package in
  their normal dependency tree, and `plodo-api` must not depend on `plodo-mock` (normal dependency).
- `cargo xtask assets --check` verifies the vendored assets; CI runs it beside `ci`.

## Known limits

- Windows and macOS are the supported platforms; Linux is best effort, and on GNOME Wayland the tray needs the AppIndicator extension and the overlay may ignore the display you chose.
- The overlay cannot be shown above an application in exclusive full-screen mode on Windows.
- Without graphics acceleration (virtual machines, remote desktop), the celebration overlay may be reduced.
- Reduce motion: when the OS setting is on, votes fade a static emoji in and out without a glow, and there is no override.
- There is no automatic update on Linux.
- What is unverified or open: the [issues](https://github.com/plodo-io/plodo/issues).

