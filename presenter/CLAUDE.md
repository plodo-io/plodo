# plodo presenter (Rust): instructions for coding agents

The tray app that shows the audience's emoji reactions floating over the slides. macOS and Windows; Linux is best effort.
The repository's rules (`../CLAUDE.md`) apply here too. The crates and what each holds: `README.md`. The backend is `../web`;
`plodo-mock` is a stub that speaks the same contract: use it for development and tests.

## Commands (from `presenter/`)
```sh
cargo test -p <crate> && cargo clippy -p <crate> && cargo fmt   # the inner loop: only the crates you changed
cargo xtask ci          # everything CI checks: fmt, clippy -D warnings, tests, Rune check, pins, cargo deny, notices --check
cargo xtask notices     # after a dependency change (ci runs it with --check)
cargo xtask assets --check    # the vendored assets; `cargo xtask --help` lists the rest

cargo run -p plodo-mock -- --demo-votes 2     # the stub; prints PLODO_API=... PLODO_STREAM=...
PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app

# against the real web app, locally
(cd ../web && npm run dev -- --host 127.0.0.1)
PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream cargo run -p plodo-app

# screens without a display
cargo run -p plodo-app -- --list-scenes
cargo run -p plodo-app -- --snap out.png --scene setup-3 --scale 1 --size 382x674
ci/render-scenes.sh OUT_DIR                   # every scene, light and dark (needs target/debug/plodo)
```
- `cargo xtask ci` is the full suite: CI runs it, you do not have to before a push (the inner loop rule).
- Tools must pass Rune flags as `--out=<file>`: a bare `--out` is taken by Rune's own parser.
- Environment switches: `PLODO_SHOW_WINDOW=1` opens the window at launch, `PLODO_APPEARANCE=light|dark`,
  `PLODO_EMOJI=twemoji|native`, `PLODO_UI_ZOOM=<k>`. In debug builds `PLODO_UPDATE_FEED=<url>` and
  `PLODO_UPDATE_PUBKEY=<64 hex>` point the updater at a local manifest (`../docs/presenter/RELEASING.md`, "Try an update on
  one machine").
- Each rebuilt binary triggers a keychain prompt on macOS: decline it.

## Checking your work
- The tests check behaviour (state machine, flows through the real runtime, accessibility, overlay motion, persistence), not
  pixels or layout numbers. So look at the screens too: render them (above), or take the artifacts `screens-<os>` of the
  `presenter` run, which CI renders on a pull request (Linux) and on `master` (macOS).
- Everything must work on macOS, Windows and Linux. Check the CI results and renders of the other platforms, not only that the
  tests pass on yours.
- Driving the live app from the shell (what worked): `screencapture -x f.png` needs Screen Recording for the terminal;
  synthesized clicks via a small Swift `CGEvent` helper need Accessibility (`osascript` System Events hangs). The tray icon
  cannot be found in a crowded menu bar: ask the owner to click it.

## Two variants
- The default build updates itself from GitHub. A **store build** (`--no-default-features`: feature `self-update` off) has no
  updater and does not link `rune-update`. Anything about updating, installing or downloading goes behind that feature.
  `cargo xtask ci` tests both.
- Microsoft Store: `packaging/msix/` and `cargo xtask msix`. Mac App Store: `cargo xtask macapp`, `ci/sign-mac-store.sh` and
  `packaging/macos/`. That one is sandboxed: keep to public APIs, and never enable Rune's `apple-private-apis` or
  `macos-background-cursor`.

## CI and releases (`../docs/presenter/RELEASING.md`)
- One workflow, `presenter.yml`: pull requests test on Linux and Windows; a merge to `master` builds, tests on macOS and signs;
  publishing waits for the owner's approval on that run. There are no nightly runs.
- macOS runners are scarce: no macOS job on pull requests, and a merge takes two (`build-mac`, `sign-mac`). Do not add more.
- Signing safety: never put Apple secrets in a job that runs cargo or rune. The jobs that hold signing or store credentials
  (`sign-mac`, `sign-exe`, `sign-setup`, `mac-store`, `store`) must never run cargo, npm or rune code; `cargo test -p xtask`
  checks part of this. macOS builds are signed ad hoc unless `MAC_SIGNING` is set; Windows builds are signed only once the
  Azure Artifact Signing variables are set.

## Traps
- Rune shows a change at once, without transitions, when no input in that window caused it (a timer, another thread,
  `AppHandle::update`) and on a window's first frame. Call `tx.animated()` for the former; headless tests do not catch it.
- Rune is pinned to one git rev (`Cargo.toml`, and `spikes/Cargo.toml` must match); `cargo xtask pins` enforces it.
- An Intel macOS build without `MACOSX_DEPLOYMENT_TARGET` (12 or later) links Swift libraries from `@rpath` and dies in dyld at
  start. The release workflow sets it, and `cargo xtask macapp` refuses such a binary.
- Text files are LF on every platform (`../.gitattributes`): the asset checksums depend on it.
- `.cargo/config.toml` only defines the `xtask` alias. Leave `CARGO_TARGET_DIR` unset.
- `spikes/` is its own workspace of old experiments, kept for their evidence. It no longer loads (`p4-update` depends on the
  removed `plodo-legacy`): do not build on it or copy from it.
- The look of the app (colours, components, alerts, the connection dot) is decided in `../docs/DESIGN.md`; how reactions are
  sampled and drawn in `../docs/presenter/REACTIONS.md`.
