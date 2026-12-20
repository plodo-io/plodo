# plodo presenter (Rust rewrite): pick-up notes for Claude on a new machine

You have no memory of earlier sessions. Everything you need is in the repo. Read this file, then
`docs/migration/HANDOVER.md` (one page), then `docs/migration/gate-runbook.md` (what to run on this Mac).

## What this is
A cross-platform Rust rewrite of the old Electron/Node app (`presenter-app/`, `client-app/`; backend in `api/`).
UI framework: **Rune** (pinned git rev in `presenter/Cargo.toml`, enforced by `cargo xtask pins`), **GPUI as fallback**
if the M0a gate fails. Main targets: macOS and Windows; Linux best-effort. Pre-1.0 churn is acceptable.
Plan: `docs/migration/00-migration-plan.md`. Backlog and decisions: `docs/migration/PROGRESS.md` (rows, D-decisions,
"Owner review" list). Task briefs that were used: `docs/migration/tasks/`.

## State on 2026-12-20
Written and verified on **Linux, headless, CPU painter, against a stub backend only** (`cargo xtask ci` green).
**Never run on macOS or Windows.** No macOS code path has ever been compiled. The first job on this Mac is the
**M0a gate** (spikes P1 to P4: overlay above a slideshow/click-through, shell/tray, sprites frame rate, update):
follow `docs/migration/gate-runbook.md`, write results into `docs/migration/09-spike-results.md`.
If a spike fails, the decision rule in the plan and runbook decides Rune vs GPUI; the owner (Lars) decides Q1 (may a
failed gate switch to GPUI without a new review round).

## Layout (`presenter/`)
`plodo-core` pure logic (no Rune/tokio) · `plodo-api` REST+SSE client · `plodo-mock` stub backend (the real API is
offline; use it) · `plodo-legacy` hand-over from the old install · `plodo-ui` Rune screens/theme/overlay ·
`plodo-app` shell (tray, windows, overlay, net thread, updater; lib + thin binary) · `xtask` (ci, bug-table, assets,
drift, pins, manifest, ...) · `spikes/` own workspace (p1-overlay, p2-shell, p3-sprites, p4-update, frame-check,
electron-baseline). Reference screenshots and review sheets: `snapshots/`. Assets and licences: `assets/`.

## Commands
`cd presenter && cargo xtask ci` (fmt, clippy -D warnings, tests, rune/pins/deny). Also `cargo xtask bug-table`,
`assets --check`, `drift`, `--help`. Stub: `cargo run -p plodo-mock -- --demo-votes 2` prints `PLODO_API=... PLODO_STREAM=...`;
app: `PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app`. Scenes headless:
`cargo run -p plodo-app -- --list-scenes`, `-- --snap out.png --scene setup-3 --scale 1 --size 382x674`.
Tools must pass Rune flags as `--out=<file>` (a bare `--out` is taken by Rune's own parser).
Expect snapshot tests to differ on macOS (font smoothing, GPU painter): do not loosen tolerances or invent offsets;
record differences. `cargo deny` and `actionlint` may not be installed: install or skip and say so.

## Mac-specific traps
- Host paths: a few tests fall back to `/srv/dev/tmp` when `TMPDIR` is unset (`xtask/src/{compat_yaml,assets}.rs`,
  `plodo-legacy`, `plodo-mock/smoke.sh`). macOS sets `TMPDIR`, so normally fine; if not, set `TMPDIR`.
- `.cargo/config.toml` only defines the `xtask` alias. The Linux host's sccache/`/srv/dev` settings are not in the repo.
- `crates/plodo-app/src/tray.rs` macOS branch (template tray icon) and the update spike's `make_platform` were
  **never compiled**: expect first-compile errors there; fix them.
- Windows needs `x86_64-w64-mingw32-gcc` only for cross-checking from Linux; not relevant on the Mac.

## Rules the owner set (keep following them)
- Do NOT modify `/api`, `/client-app`, `/presenter-app`. The four `/api` defects are recorded (API-F1..F4) for the owner.
- Do not invent product wording or layout numbers: derive from the old CSS/Vue (`client-app/`, `docs/migration/06-visual-style.md`).
- Report honestly what is verified vs not; record anything unverified in `PROGRESS.md`.
- Commit/push only when the owner asks. Keep this file and `PROGRESS.md` current: they are the only memory.

## Open owner decisions (do not decide for them)
Commit/merge policy, Q1/Q4/Q5/Q11, update signing key (`PUBLIC_KEY_HEX` empty in `crates/plodo-app/src/update.rs`),
brand licence (AGPL?), Twemoji/Font Awesome wording, review of the snapshots. Full list: `HANDOVER.md` section 3.

## First CI run
The push of 2026-12-20 started the three workflows (`.github/workflows/presenter-*.yml`) for the first time, including
Windows and macOS runner jobs. Before anything else run `gh run list -b rust-presenter` and read the results (`gh run view
<id> --log-failed`): they are the first real compile of the macOS and Windows code. The repo `plodo-io/plodo` was
archived and was unarchived by the owner on 2026-12-20 to receive this branch; ask before changing that.
