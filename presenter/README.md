# plodo presenter (Rust workspace)

The Rust rewrite of the plodo presenter app (previously Electron/Vue in `presenter-app/`).
This folder is the Cargo virtual workspace; the crates are under `crates/`, the developer task
runner under `xtask/`, and the Rune spike under `spikes/` (its own workspace, not a member).

## Crates (plan 5.1)

- `plodo-core`: pure logic (session, stats, particles, backoff, jwt, emoji). No UI, no network.
- `plodo-api`: wire contract (REST and SSE client, config, contract tests against the mock).
- `plodo-mock`: axum mock of the backend API (REST and SSE), used by tests and development.
- `plodo-ui`: Rune views, theme tokens and components. Depends on `plodo-core` only.
- `plodo-app`: binary. Entry point, tray, overlay wiring, network thread, preferences, updater.

## Build and test

- Toolchain: Rust 1.99.1, pinned in `rust-toolchain.toml`.
- Full check: `cargo xtask ci` (fmt check, clippy with `-D warnings`, tests for the workspace).
- Help: `cargo xtask --help`.
- Leave `CARGO_TARGET_DIR` unset: each worktree builds into its own `presenter/target/`.

## Checks

- `cargo xtask ci` is the acceptance command. It runs, in order, and stops at the first failure with its exit code:
  `cargo fmt --check`, clippy with `-D warnings` (all targets), `cargo test --workspace`, the Rune check, and
  `cargo deny check licenses` (install with `cargo install cargo-deny --locked`).
- The Rune check reads the members from `cargo metadata`: only `plodo-ui` and `plodo-app` may have a `rune*` package in
  their normal dependency tree, and `plodo-api` must not depend on `plodo-mock` (normal dependency).
- `cargo xtask bug-table` lists, for each id of the bug table (B1 to B21, M2, M3, M5, M6, M11), the test functions
  named `<id>_*` in `crates/`. An id with neither a test nor a waiver prints `MISSING` and the command exits 1.
- `cargo xtask --help` lists all subcommands; the ones not built yet exit with code 2.

## Known limits

- White text on the green #22D56D does not meet WCAG AA contrast for small text; this comes from the original design and is not fixed in 2.0.
- Windows and macOS are the supported platforms; Linux is best effort, and on GNOME Wayland the tray needs the AppIndicator extension and the overlay may ignore the display you chose.
- The overlay cannot be shown above an application in exclusive full-screen mode on Windows.
- Without graphics acceleration (virtual machines, remote desktop), the celebration overlay may be reduced or switched off.
- Reduce motion: when the OS setting is on, votes fade a static emoji in and out, and there is no override.
- There is no automatic update on Linux in 2.0.0.

