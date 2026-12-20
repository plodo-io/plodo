# plodo presenter (Rust rewrite): pick-up notes for Claude on a new machine

You have no memory of earlier sessions. Everything you need is in the repo. Read this file, then
`docs/migration/HANDOVER.md` (one page), then `docs/migration/gate-runbook.md` (what to run on this Mac).

## What this is
A cross-platform Rust rewrite of the old Electron/Node app. The old app, the Vue 2 client and the .NET API were removed from the tree
after the rewrite went live (2026-12-20); they are in git history (`git show fa21846:presenter-app/...`, `client-app/`, `api/`). The new
backend is `../web` (Cloudflare Worker).
UI framework: **Rune** (pinned git rev in `presenter/Cargo.toml`, enforced by `cargo xtask pins`), **GPUI as fallback**
if the M0a gate fails. Main targets: macOS and Windows; Linux best-effort. Pre-1.0 churn is acceptable.
Plan: `docs/migration/00-migration-plan.md`. Backlog and decisions: `docs/migration/PROGRESS.md` (rows, D-decisions,
"Owner review" list). Task briefs that were used: `docs/migration/tasks/`.

## State on 2026-12-20 (after the first Mac session)
Written on Linux (headless, CPU painter, stub backend), then **run live on macOS (Apple Silicon) against the stub**:
`cargo xtask ci` is green on the Mac except `cargo deny` (not installed). Tray, window, setup, session, settings, the
celebration overlay (above other apps, click-through) and reconnect all work; details and what was NOT tested are in
`PROGRESS.md` Owner review 87 to 91 and D39. **Never run on Windows**; CI's Windows job fails to start the `plodo-app` test
binary (`STATUS_ENTRYPOINT_NOT_FOUND`, cause unknown). The **M0a gate** (spikes P1 to P4: overlay above Keynote/PowerPoint,
shell/tray, sprites frame rate, update) is still to do: `docs/migration/gate-runbook.md`, results into
`docs/migration/09-spike-results.md`. If a spike fails, the plan's rule decides Rune vs GPUI; Lars decides Q1.
The UI is drawn at a per-platform zoom (`view::UI_ZOOM`, macOS 13/14.667, elsewhere 1.0) and the OS display scale is Rune's (D39); the window is fixed-size; the reference-screenshot
parity test is `#[ignore]`d on macOS (Owner review 91). `crates/plodo-app/build.rs` embeds a Windows manifest (comctl32 v6)
to fix the Windows test-binary load failure: UNVERIFIED until the next CI run (Owner review 87).

Driving the live app from the shell (what worked): `screencapture -x f.png` needs Screen Recording for the terminal;
synthesized clicks via a small Swift `CGEvent` helper need Accessibility (`osascript` System Events hangs). The tray
icon cannot be found in a crowded menu bar: ask the owner to click it. There is no flag to show the window at launch.

## UI (2026-12-20, D40)
Liquid Glass look: native glass bars on macOS, in-window fallback elsewhere; grouped lists; native emoji (Twemoji on Linux);
motion in `plodo_core::motion`; dark colours mapped from the light tokens. Environment switches: `PLODO_SHOW_WINDOW=1` opens
the window at launch (no tray click needed), `PLODO_APPEARANCE=light|dark`, `PLODO_EMOJI=twemoji|native`,
`PLODO_UI_ZOOM=<k>`. Each rebuilt binary triggers a keychain prompt on macOS: decline it (see PROGRESS Owner review 95).
Live driving worked with `screencapture` and small Swift CGEvent helpers (click, scroll, key). The reference-screenshot
parity test is `#[ignore]`d (the references are the old look). Not verified: Windows, Reduce Transparency, light live.

## Layout (`presenter/`)
`plodo-core` pure logic (no Rune/tokio) · `plodo-api` REST+SSE client · `plodo-mock` stub backend (the real API is
offline; use it) · `plodo-legacy` hand-over from the old install · `plodo-ui` Rune screens/theme/overlay ·
`plodo-app` shell (tray, windows, overlay, net thread, updater; lib + thin binary) · `xtask` (ci, bug-table, assets,
drift, pins, manifest, ...) · `spikes/` own workspace (p1-overlay, p2-shell, p3-sprites, p4-update, frame-check,
electron-baseline). Assets and licences: `assets/`.

## Commands
`cd presenter && cargo xtask ci` (fmt, clippy -D warnings, tests, rune/pins/deny). Also `cargo xtask bug-table`,
`assets --check`, `drift`, `--help`. Stub: `cargo run -p plodo-mock -- --demo-votes 2` prints `PLODO_API=... PLODO_STREAM=...`;
app: `PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app`. Scenes headless:
`cargo run -p plodo-app -- --list-scenes`, `-- --snap out.png --scene setup-3 --scale 1 --size 382x674`.
Tools must pass Rune flags as `--out=<file>` (a bare `--out` is taken by Rune's own parser).
The test suite checks behaviour (state machine, flows through the real runtime, accessibility, overlay motion), not pixels or
layout numbers. To look at the screens, CI renders every scene to PNG (light and dark) and uploads them as the artifacts
`screens-<os>` of the `presenter-ci` run; locally: `ci/render-scenes.sh OUT_DIR`. `cargo deny` and `actionlint` may not be installed: install or skip and say so.

## Mac-specific traps
- Host paths: a few tests fall back to `/srv/dev/tmp` when `TMPDIR` is unset (`xtask/src/{compat_yaml,assets}.rs`,
  `plodo-legacy`, `plodo-mock/smoke.sh`). macOS sets `TMPDIR`, so normally fine; if not, set `TMPDIR`.
- `.cargo/config.toml` only defines the `xtask` alias. The Linux host's sccache/`/srv/dev` settings are not in the repo.
- `crates/plodo-app/src/tray.rs` macOS branch (template tray icon) and the update spike's `make_platform` were
  **never compiled**: expect first-compile errors there; fix them.
- Windows needs `x86_64-w64-mingw32-gcc` only for cross-checking from Linux; not relevant on the Mac.

## Rules the owner set (keep following them)
- The four defects found in the old .NET API are recorded (API-F1..F4) in the docs; the old code itself is gone (see above).
- Do not invent product wording or layout numbers: derive from the old CSS/Vue (in git history, `client-app/`; summarised in `docs/migration/06-visual-style.md`). The test that compared the
  strings with the old Vue files was removed with them: it passed at the time of the rewrite.
- Report honestly what is verified vs not; record anything unverified in `PROGRESS.md`.
- Commit/push only when the owner asks. Keep this file and `PROGRESS.md` current: they are the only memory.

## Open owner decisions (do not decide for them)
Commit/merge policy, Q1/Q4/Q5/Q11, update signing key (`PUBLIC_KEY_HEX` empty in `crates/plodo-app/src/update.rs`),
brand licence (AGPL?), Twemoji/Font Awesome wording. Full list: `HANDOVER.md` section 3.

## CI
The first run (2026-12-20, run 50618593112) compiled macOS and Windows and failed on tests only; macOS and Ubuntu are fixed in
commit 9911cd3 (not yet confirmed green on CI: push and read `gh run list -b rust-presenter`, `gh run view <id> --log-failed`).
Windows still fails to start the `plodo-app` lib test binary (Owner review 87). The repo `plodo-io/plodo` was archived and
was unarchived by the owner on 2026-12-20 to receive this branch; ask before changing that.
