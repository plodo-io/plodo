# Task queue — plodo presenter migration

Small tasks for Sonnet (`S`) and Haiku (`H`) subagents. Backlog ids are in `../PROGRESS.md`. Plan = `../00-migration-plan.md`;
"plan 465–496" means read only those lines. Each task becomes a full brief in `batch-NN.md` when its batch is written
(batch-01 to batch-12 are written; `batch-06.md` holds the queue's batches 06 and 07, `batch-08.md` holds 08 and 09, `batch-10.md` holds batch 10 as waves 10a and 10b, `batch-11.md` holds batch 11 as waves 11a and 11b, `batch-12.md` holds the closing round as waves 12a and 12b and the PM's final verification). All paths under `presenter/` are relative to the worktree `/srv/dev/worktrees/plodo/slot-1`.

Every brief repeats the environment block and the report rule from `batch-01.md` ("Common rules").

Order: batches run one after another; tasks inside a batch run in parallel and touch disjoint files.
**Brief files from batch 06 on (PROGRESS.md D16):** two batches per file, as two waves of at most four briefs:
`batch-06.md` = wave 06a (batch 06 below) and wave 06b (batch 07 below); `batch-08.md` = batches 08 and 09. Between
two waves of one file the PM only runs `cargo xtask ci`, reads the reports and commits.
Batches 08–11 are Rune-dependent (07–10 before the re-cut of 2026-12-20); T04 (RUNE-L0) passed on 2026-12-20, so they are enabled. They stay last and are built at risk before the M0a gate
(PROGRESS.md, working rule 4).

**Disk budget (PROGRESS.md D9), for every task that builds Rune (batches 08–11).** One debug build of Rune is 3.3 GB of
target dir, `cargo check` alone 162 MB. The PM dispatches such a batch only with 15 GB or more free on `/srv/dev`. The brief
asks for `cargo check` unless a headless run is needed, never for `--release`. The spikes share one workspace and one
`target/` (T56). Dependencies are built without debug info. The report ends with `df -h /srv/dev` and `du -sh` of the
target. After the batch is committed the PM runs `cargo clean` in `presenter/spikes/`.
**Disk plan from batch 08 on (PROGRESS.md D24):** 21 GB free on 2026-12-20. 08a: at most +6 GB in `spikes/target`, cleaned
after the wave. Before 08b the PM runs `cargo clean` in `presenter/` (5.5 GB). 08b: at most +10 GB. After 08b about 16 GB
are free; batches 10 and 11 need 3–5 GB more, so the owner frees space that is not plodo's before batch 10, or allows a
lower floor (Owner review 53). Rune features are set only in `presenter/Cargo.toml`, so every member builds one Rune (D23).
**Disk rule for batches 10 and 11 (PROGRESS.md D28, replaces the last sentence above):** a whole-workspace
`cargo xtask ci` leaves 11.5 GB in `presenter/target`; 26 GB are free after cleaning. Each wave starts from a cleaned
`presenter/target` with 20 GB or more free; the PM warms the target once before the dispatch; every brief lists the
cargo commands it may run (always `-p <its crate>`); `cargo xtask ci` is the PM's, once, after the wave, followed by
`cargo clean` in `presenter/`. Four briefs per wave are fine under this rule; under 20 GB a wave is sent in two halves.
**Formatting (PROGRESS.md D30, working rule 7):** after every wave the PM runs `cargo fmt --all` in `presenter/` before
`cargo xtask ci`; every brief ends with `rustfmt --edition 2024` on its own files.

## Batch 01 — foundations (briefs: `batch-01.md`; done 2026-12-20, T04 outcome A)

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T01 | H | Workspace skeleton | `presenter/{Cargo.toml,rust-toolchain.toml,.gitignore,deny.toml,README.md,.cargo/config.toml,xtask/}` | `cargo metadata --no-deps --format-version 1 >/dev/null && cargo xtask --help` | plan 352–390, 208–221 |
| T02 | S | `plodo-core` types: emoji, format, backoff, jwt, session data | `presenter/crates/plodo-core/` | `cargo test -p plodo-core && cargo clippy -p plodo-core --all-targets -- -D warnings` | plan 352–390, 461, 465–496, 584–599 |
| T03 | S | `plodo-mock` stub server: REST, SSE, JWT, errors | `presenter/crates/plodo-mock/` | `cargo test -p plodo-mock && crates/plodo-mock/smoke.sh` | 03 lines 16–253, 386–404; plan 439–463 |
| T04 | S | Rune on Linux: check, headless snap, mirror, findings | `presenter/spikes/rune-linux-check/`, `../09-spike-results.md` | commands in the brief; result table written | plan 131–133, 208–221, 344–348, 167–198; `05-rune-research.md` |

## Batch 02 — core logic, stub faults, REST client (briefs: `batch-02.md`; done 2026-12-20, `cargo xtask ci` green)

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T05 | S | Session state machine `step()` with effects; tests named for B2, B9, B11, B12, B14, B19, M3, F10 | `plodo-core/src/machine.rs` (+ one `pub mod` line already present) | `cargo test -p plodo-core machine` | plan 392–434, 465–496 |
| T06 | S | T02b: count-format boundary rule (B3, decided in PROGRESS.md under table G) in `plodo-core/src/format.rs`; then stats ring buffer (2 Hz, 120 samples), rate, trend, sparkline series; four goldens; B4, B21 | `plodo-core/src/stats.rs` | `cargo test -p plodo-core stats` | plan 726–744; `presenter-app/src/components/SmileyCounter.vue` 60–130 |
| T08 | S | Stub faults and control API (`/__stub/*`): forced status, close stream, silence, raw event bytes, split chunks, token lifetime; two listeners; `--demo-votes` | `plodo-mock/src/control.rs`, `plodo-mock/tests/faults.rs`, README section | `cargo test -p plodo-mock --test faults` | plan 805–807; 03 lines 182–253 |
| T10 | S | `plodo-api` REST client, ProblemDetails, config and env overrides; REST contract tests; M11, F16, B12 | `presenter/crates/plodo-api/` (creates the crate, declares `stream` and `driver` modules as stubs) | `cargo test -p plodo-api --test contract_rest` | plan 439–463, 805; 03 lines 77–113, 215–253 |

## Batch 03 — stream client, particles, app model, licence check (briefs: `batch-03.md`; done 2026-12-20, `cargo xtask ci` and `cargo deny check licenses` pass)

Re-cut on 2026-12-20 after batch 02. T20 came forward (it needs only T05 and T06; T22, T40 and T32 wait for it). T12 moved
back. T54 (licence check targets) is new and rides in T15's brief.
Exclusive: T11 has all of `plodo-api` and may add to `plodo-mock`. `plodo-core` is shared by T07 and T20, file by file.

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T11 | S | SSE client: ONE connection per call with header auth, event mapping, end reasons, optional read timeout (off by default); no reconnect loop (PROGRESS.md D1); synthetic fixture; B10, B13, B14 | `plodo-api/` (whole crate, exclusive), additions to `plodo-mock/` | `cargo test -p plodo-api --test contract_sse` (five runs) | plan 439–463, 805–807, 1141–1155 |
| T07 | S | Particle model: closed form, seeded spawn, cull, cap 400; JS-loop oracle; B5, B6, B7 | `plodo-core/src/particles.rs` | `cargo test -p plodo-core particles` | plan 513–545; `presenter-app/src/views/CelebrationScreen.vue` 1–90 |
| T20 | S | Rune-free app model: State, Route, SetupDraft, intents, reducers, notices, strings, display choice and labels, tray placement, overlay degradation rule; B8, B15 | `plodo-core/src/app/`, one addition in `stats.rs` (D7) | `cargo test -p plodo-core app` | plan 312–316, 392–411, 603–626, 746–757, 280–282 |
| T15 | H | `manual-test-matrix.md`; "Known limits" section in `presenter/README.md`; with it T54: `[graph] targets` in `deny.toml` (D4) | `docs/migration/manual-test-matrix.md`, `presenter/README.md`, `presenter/deny.toml` | `cargo deny check licenses`; PM review against plan 829–832, 786–793 | plan 829–832, 603–640, 786–793 |

## Batch 04 — workspace tooling, gate documents, disk hygiene (briefs: `batch-04.md`; done 2026-12-20, `cargo xtask ci` with five steps, bug table 26 ids)

Exclusive: T09 has `presenter/Cargo.toml`, every crate manifest, `Cargo.lock`, `xtask/` and `presenter/target`; no other
task of this batch builds or touches a crate. T28, T29 and T53 each write one document. T55 (new, PROGRESS.md D12) rides
in T53's brief. T09 and T29 run on Sonnet (D10). T29 keeps the plan's line numbers (D11).

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T09 | S | Consolidate `[workspace.dependencies]` and lints; dependencies without debug info (D9); `xtask ci` (fmt, clippy, tests, no-Rune check, deny); `xtask bug-table` listing the tests per §6.2 id; module files and dispatch for the later `xtask` subcommands (`assets`, `compat-yaml`, `drift`, `record-sse`, `manifest`) so that each later task edits only its own file | `presenter/Cargo.toml`, crate manifests, `xtask/` | `cargo xtask ci && cargo xtask bug-table` | plan 923–946; PROGRESS.md section G |
| T28 | S | Gate runbook for the operator: preparation (with R5-1), P1–P4 step by step, result tables, T2 and T3 arithmetic sheet | `docs/migration/gate-runbook.md` | PM review: every criterion of plan 977–994 has a row | plan 167–198, 967–994; review-round-5 lines 77–132 |
| T29 | S | Apply review round 5 findings 1–7 to the plan without moving a line; add §24 revision log at the end | `docs/migration/00-migration-plan.md` | heading line numbers unchanged; PM diff review: only the seven findings | review-round-5 lines 73–147; plan lines named there |
| T53 | H | Release-protection checklist for the owner (with R5-5); with it T55: clean the Rune spike target after writing the rebuild note into `09-spike-results.md` §L0, and a report-only survey of stale target dirs | `docs/migration/release-protection-checklist.md`, `docs/migration/09-spike-results.md` (one note), `presenter/spikes/rune-linux-check/target` (deleted by `cargo clean`), `/srv/dev/tmp/plodo-disk-survey.txt` | PM review against plan 938–945; `df` before and after | plan 923–946; review-round-5 lines 116–125 |

## Batch 05 — driver, persistence model, legacy shim, compat YAML (briefs: `batch-05.md`; done 2026-12-20, `cargo xtask ci` passes)

Exclusive: T21 has `plodo-api` and `plodo-core/src/machine.rs`; T22 has `plodo-core/src/persist.rs` (same crate as T21's
one-event change: file-disjoint, save only what compiles); T14 creates `plodo-legacy`; T13 has `xtask/` (rule from here
on: at most one task per batch adds a dependency to `xtask`). Nobody edits `presenter/Cargo.toml` during a batch; the
PM moves shared dependencies to the workspace table afterwards. Cuts made when the briefs were written: PROGRESS.md D15.

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T21 | S | Net driver: its own input type (every `NetCmd`, the two timer effects, a restored session's token) in, machine events out through a trait; no Rune, no backoff of its own. The retry timer with the reconnect timing under a paused tokio clock and a fake transport (D1); stream connect 401/403 (D2) through the new `Event::StreamRefused` | `plodo-api/src/driver.rs`, `plodo-api/tests/driver.rs`, `plodo-core/src/machine.rs` (one event) | `cargo test -p plodo-api driver`; `cargo test -p plodo-api --test driver` (five runs) | plan 324–337, 392–434 |
| T22 | S | Prefs schema, credential-store trait with memory and file fakes, old electron-store import parser | `plodo-core/src/persist.rs` | `cargo test -p plodo-core persist` | plan 318–322, 916 |
| T14 | S | Legacy NSIS argument shim as a pure function, marker-file rule, run sequence behind a trait, portable re-exec helper. No Win32 code (D15): the Desktop-link lookup for Windows comes with T27 and T47 | `presenter/crates/plodo-legacy/` (new crate, moved in with one `mv`) | `cargo test -p plodo-legacy` | plan 899–912, 242 |
| T13 | S | Compat YAML generator (`latest.yml`, `latest-mac.yml`) and the AppController-shaped parse test | `presenter/xtask/src/compat_yaml.rs` | `cargo test -p xtask compat_yaml` | plan 865–886, 842–853; `api/plodo.Backend.API/Controllers/AppController.cs` (read only) |

## Batch 06 — end to end, soak, loop breaker, Electron baseline (wave 06a of `batch-06.md`; done 2026-12-20)

Exclusive (PROGRESS.md D20): `plodo-api` is split by file. T19 alone changes `src/` and may add to `plodo-mock`; T18 has
`Cargo.toml` (feature `live`), its own test files, and `xtask` (the wave's one task that may add an `xtask` dependency).
T47 has `plodo-legacy`. T23 has `spikes/electron-baseline/` (a Node project, never a workspace member).
The live test is compiled, never run here. Dispatch floor: 15 GB free on `/srv/dev`.
Results: T19 raised the marker question (decided in D22, fix task T57 in batch 09); T47 left the Windows side of `LoopEnv`
open (T27 tries, the rest is T58); T23's app was never started (no display: the operator's first step).

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T18 | S | End to end against the stub (create, join, 10 votes, 10 events, delete, terminate) through the driver and a real machine; the same run behind `--features live` for QA (ignored, compiled only); `xtask record-sse` writing the raw stream bytes | `plodo-api/tests/{e2e_stub.rs,live.rs,common/}`, `plodo-api/Cargo.toml`, `xtask/src/record_sse.rs`, `xtask/Cargo.toml` | `cargo test -p plodo-api --test e2e_stub` (five runs); `cargo test -p plodo-api --features live --no-run`; `cargo test -p xtask record_sse` | plan 806–807, 812; 03 lines 77–253 |
| T19 | S | Soak: silent gaps of 5, 10, 20 min under a paused clock with a fake transport; read timeout as a setting reachable from the driver, helper for 80 % of a measured idle limit (proactive reconnect = that timeout, D20); recovery under 5 s and the gap marker against the stub; reports the marker question, decides nothing | `plodo-api/src/{stream.rs,driver.rs}`, `plodo-api/tests/soak.rs`, additions to `plodo-mock/` | `cargo test -p plodo-api --test soak` (five runs) | plan 1002, 1058; PROGRESS.md D1, D3 |
| T47 | S | Loop-breaker decision logic over an abstract file tree (rename `app-update.yml`, re-target links that point into the old folder, re-create the Start-menu link); the function for T14's "after a successful install" hook and for every start; one try of `cargo check -p plodo-legacy --target x86_64-pc-windows-gnu` (D15) | `plodo-legacy/` (new file `src/loop_breaker.rs`) | `cargo test -p plodo-legacy loop_breaker` | plan 899–913, 242 |
| T23 | S | Electron 8.2.5 baseline app (the old overlay flags, the original Two.js loop fed by a timer, sprite counts 100–400, rAF timestamps in the file format fixed in `batch-06.md`), README for the operator | `presenter/spikes/electron-baseline/` | `npm ci`; `npm test`; `npx electron --version`. No display here: the start check is the human's | plan 969–973, 179; `presenter-app/src/windows/CelebrationWindow.js`, `background.js`, `views/CelebrationScreen.vue` |

## Batch 07 — assets, drift guard, spikes workspace, CI (wave 06b of `batch-06.md`, D16; done 2026-12-20, `cargo xtask ci` passes)

Dispatched after `cargo xtask ci` passed on 06a, with 15 GB free. `xtask` is split by file: T12 has `Cargo.toml`,
`assets.rs` and the help lines in `main.rs` (T17's too); T17 has `drift.rs` and adds no dependency. T56 (D9) is the only
task of batch 06 that compiles Rune: `cargo check` only. T12 runs on Sonnet (D19). `.NET` builds only on a copy of
`api/` (D20).
Results: T12 has three OPEN points (Owner review 44–46); T17 found four defects in `api/` (D25, rows API-F1 to API-F4, the
owner's); T16's workflows have guarded placeholder steps until T33, T34 and T36.

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T12 | S | Vendor assets and notices (Twemoji from `jdecked/twemoji`: 10 SVG, 8 PNG at 144 px; Quicksand, Courier Prime; 13 Font Awesome SVG; logo, illustration); checksum manifest; `xtask assets --check`, `--update-manifest`, `--render` | `presenter/assets/` (D8: not under `crates/`), `presenter/THIRD_PARTY_NOTICES.md`, `xtask/src/assets.rs`, `xtask/Cargo.toml` | `cargo xtask assets --check`; `cargo deny check licenses` | plan 584–599, 686, 699, 720–722, 1060 |
| T17 | S | .NET 8 SDK under `/srv/dev/cache/dotnet`; `contract/export-swagger.sh` builds a **copy** of `api/` in `/srv/dev/tmp`; checked-in `swagger.snapshot.json`; `xtask drift` (offline table check) and `xtask drift --fresh <file>`; then `SseContract.Tests` (time-boxed, may be dropped) | `presenter/contract/`, `xtask/src/drift.rs` | `cargo xtask drift`; `dotnet test presenter/contract/SseContract.Tests`; `git status --short --ignored api/` prints nothing | plan 806–807; 03 lines 16–253 |
| T56 | H | Spikes workspace: `presenter/spikes/Cargo.toml` with the Rune pin in one place, `[profile.dev.package."*"] debug = false`, explicit members `rune-linux-check` (moved in: its lock file moves up, its toolchain file goes), `p1-overlay`, `p2-shell`, `p3-sprites`, `p4-update`, `frame-check` as empty crates; one shared `spikes/target` | `presenter/spikes/` (not `electron-baseline/`, `rune-linux-check/src` or `evidence/`) | in `presenter/spikes`: `cargo check --workspace`; `du -sh target` and `df -h /srv/dev` in the report | — (the brief is a list of steps) |
| T16 | S | Workflows `presenter-ci.yml`, `presenter-contract.yml`, `presenter-nightly.yml`: steps for crates that do not exist yet are guarded by `hashFiles`, the live run by a repository variable; actions pinned by SHA; `actionlint` from a downloaded binary | `.github/workflows/presenter-*.yml`, `/srv/dev/cache/actionlint` | `actionlint .github/workflows/presenter-*.yml`; `cargo xtask ci` | plan 923–946, 812 |

## Batch 08 — gate spikes (wave 08a of `batch-08.md`; done 2026-12-20)

Each task has one member crate of the workspace `presenter/spikes/` and does not edit `spikes/Cargo.toml`: a dependency
is added with `cargo add -p <member>`, and when two agents hit the lock file at once the second retries. All four share
`spikes/target`. `cargo check -p <member>` is the acceptance. One debug build of Rune is shared (D23): T26 makes it with
`cargo test -p p3-sprites`, T24 may run one headless snap, T27 one `cargo test --lib`; T25 only checks. All Sonnet.
Results (PROGRESS.md D26, Owner review 54–58): T24: no raw-handle accessor, so P1.7 has two ways, not three; T25: three
differences from the plan's sketch; T26: the output file is `--out=<file>`; T27: Windows traits written without
`unsafe`, macOS branch never compiled, Public Desktop a stand-in, `release.sh` never run.

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T24 | S | P1 overlay spike | `presenter/spikes/p1-overlay/` | `cargo check` | plan 284–310, 979 |
| T25 | S | P2 tray and shell spike | `presenter/spikes/p2-shell/` | `cargo check` | plan 223–282, 980 |
| T26 | S | P3 sprite spike with per-frame timestamps in the file format of `batch-06.md` (`# plodo-frames v1 …`, the one T23's baseline writes); headless test that sprite positions equal `pose()`; `frame-check` that applies the P3.1 pass rule to a timestamp file of either app (refresh rate as an argument) | `presenter/spikes/p3-sprites/`, `presenter/spikes/frame-check/` | `cargo test -p p3-sprites`; `cargo test -p frame-check` | plan 547–582, 981 |
| T27 | S | P4 spike app: entry code with `product_spec()` (R5-2, R5-3), minimal shim (`plodo-legacy` of T14), the Windows side of `LegacyEnv` and `LoopEnv` as far as rune-update's helpers go (D23; one check for `x86_64-pc-windows-gnu`), update wiring, release script for the scratch repo (never run here) | `presenter/spikes/p4-update/` | `cargo check`; `cargo test -p p4-update --lib` (folder, empty scheme, publisher); `bash -n release.sh` | plan 223–278, 842–853, 888–897, 982; review-round-5 lines 89–104 |

## Batch 09 — UI foundation, app shell, manifest, marker rule (wave 08b of `batch-08.md`; done 2026-12-20, `cargo xtask ci` passes; `presenter/target` reached 11.5 GB)

Dispatched after 08a is reviewed, `presenter/spikes` and `presenter/` are cleaned, and with 15 GB free. The PM enabled the
Rune lines of `presenter/Cargo.toml` (D23); T30 and T40 add no Rune feature of their own. `plodo-app` does not depend on
`plodo-ui` in this wave (the PM joins them afterwards). `plodo-core` is shared file by file: T57 `machine.rs`, T52
`channel.rs` and one line in `lib.rs`. `xtask`: T52 alone. All Sonnet.
Results: T30: the card radius has no token (Owner review 59); T40: placeholder tray icon (T60), `win.rs` reads the
channel from the version string and `dispatch` drops the effects (both T59); T52 and T57 as briefed. The join of
`plodo-app` and `plodo-ui` was not made: it waits until wave 11a (D27).

| task | model | goal | files | acceptance | read |
|---|---|---|---|---|---|
| T30 | S | `plodo-ui` crate, `theme.rs` tokens, fonts embedded from `presenter/assets/fonts/` | `presenter/crates/plodo-ui/` (creates the crate, empty module files for components, screens and overlay) | `cargo test -p plodo-ui theme` | plan 659–702 |
| T40 | S | `plodo-app` `main()` shell per §4.2, title bar per OS, tray menu model, total toggle function (B17), six scenes, headless entry, empty module files for T41–T45 | `presenter/crates/plodo-app/` (creates the crate) | `cargo test -p plodo-app`; `plodo --list-scenes` | plan 223–282, 750 |
| T52 | S | `latest.json` writing, signing and verification in rune-update's format, without Rune, with test keys and tamper tests; the channel rule as pure code (R5-4, D23) | `xtask/src/manifest.rs`, `xtask/Cargo.toml`, `plodo-core/src/channel.rs` | `cargo test -p xtask manifest`; `cargo test -p plodo-core channel` | plan 842–863, 888–897; review-round-5 lines 106–114; `rune-src/crates/rune-update/src` |
| T57 | S | Marker rule D22: a stream ended by the client's read timeout sets no marker and reconnects at once; the marker comes if that connect fails | `plodo-core/src/machine.rs`, `plodo-api/src/driver.rs`, `plodo-api/tests/soak.rs` | `cargo test -p plodo-core machine`; `cargo test -p plodo-api --test soak` (five runs) | PROGRESS.md D22 |

## Batch 10 — components, app library and effects, screens, overlay view, persistence, logging (briefs: `batch-10.md`; done 2026-12-20: the first CI after 10b failed only at `fmt`, fixed with `cargo fmt --all`, re-run by the PM)

Re-cut on 2026-12-20 after batch 08 (PROGRESS.md D27–D29). Two waves of four, all Sonnet. `plodo-app` does not depend
on `plodo-ui` in this batch. Components take values, handler closures and ready elements (no app state); screens get
the app's dispatch as a function pointer. Tests compare boxes, colours and accessibility nodes: no PNG golden yet.
Exclusive: **10a** `plodo-ui/src/components/` by file (T31a, T31b, T31c), all of `plodo-app` (T59). **10b**
`plodo-ui/src/screens/` (T32), `plodo-ui/src/overlay.rs` and `src/overlay/` (T36), `plodo-app/src/persist.rs` (T41),
`plodo-app/src/log.rs` (T43). T59 leaves an `install` function in each module file and calls it from `app.rs`, so the
module tasks of 10b and 11a never edit `app.rs`.

Results (PROGRESS.md D30, Owner review 63–69): T31a to T31c: 20 measured values are private constants marked `OPEN:`,
the pill has its own texts (T37 moves it to `Pill::label()`); T59: `effects::dispatch`, handlers per group; T32: 39
strings compared, three texts without a source, the open flag of the display select is a thread-local (kept, one fix in
T37); T36: `Celebration` with its own sprite list; T41: worker thread and `FallbackStore`, `flush()` not called yet
(T62); T43: log file and panic hook.

| task | model | wave | goal | files | acceptance | read |
|---|---|---|---|---|---|---|
| T31a | S | 10a | Tab bar, pill, outlined and square buttons, status pill, footer | `plodo-ui/src/components/{tabs,button,pill,footer}.rs` | `cargo test -p plodo-ui --lib components::tabs` (and `button`, `pill`, `footer`) | plan 704–724, 764–793; `06-visual-style.md` |
| T31b | S | 10a | Option dropdown, display select, switch, button group; keyboard (arrows, Enter, Escape) | `plodo-ui/src/components/{dropdown,select,switch,group}.rs` | `cargo test -p plodo-ui --lib components::dropdown` (and `select`, `switch`, `group`) | plan 704–724, 764–793 |
| T31c | S | 10a | Stat card, sparkline, emoji, the 13 icons, logo and illustration; card radius settled (Owner review 59) | `plodo-ui/src/components/{stat_card,sparkline,emoji,icon}.rs` | `cargo test -p plodo-ui --lib components::stat_card` (and `sparkline`, `emoji`, `icon`) | plan 584–599, 704–744 |
| T59 | S | 10a | `plodo-app` as library plus thin binary; `dispatch` with an effect router (clipboard and browser carried out, the rest by registered handlers); `win.rs` on `plodo-core::channel` | `plodo-app/` (whole crate) | `cargo test -p plodo-app`; `cargo run -p plodo-app -- --list-scenes` | plan 392–436, 324–337 |
| T32 | S | 10b | Screens Setup, Session, Settings in the common shell; copy verbatim; the `Dispatch` type | `plodo-ui/src/screens/` | `cargo test -p plodo-ui --lib screens` (string test against the Vue files included) | plan 746–757, 764–793; `presenter-app/src/views/*.vue` |
| T36 | S | 10b | Overlay view and poll on `Live` values, `wake_after` loop, nothing armed when empty; in-process trace test | `plodo-ui/src/overlay.rs`, `plodo-ui/src/overlay/` | `cargo test -p plodo-ui --lib overlay` | plan 513–599; `spikes/p3-sprites/src/lib.rs` |
| T41 | S | 10b | `persist.rs` on Rune prefs and credentials (options stay `{emoji, count}`, D18); handlers for the two save effects; what is restored at start | `plodo-app/src/persist.rs` | `cargo test -p plodo-app --lib persist` | plan 318–322 |
| T43 | S | 10b | Logging to a file and panic recovery; no token in the log | `plodo-app/src/log.rs`, the marked line in `win.rs` | `cargo test -p plodo-app --lib log` | plan 120 |

## Batch 11 — the view in the app, network, overlay wire, UI follow-ups; then updates, snapshots, tree and flow tests (briefs: `batch-11.md`; 11a done 2026-12-20, `cargo xtask ci` passes; 11b reported 2026-12-20, its CI runs after wave 12a)

Re-cut on 2026-12-20 after batch 10 (PROGRESS.md D31, replaces D29's cut). Two waves of four, all Sonnet. Before 11a
the PM adds `plodo-ui` to `[workspace.dependencies]` and to `plodo-app` (D27). Every call between two tasks goes from
wave 11b back to 11a: T62 defines the tray hooks T44 calls, T45 writes `overlay_wire::attach` and T33 adds the one
call in `run()` at the line T62 marks. `build_app()` runs no installer, so a test that needs the network or the
overlay calls `net::start` or `overlay_wire::attach` itself.
Exclusive: **11a** `plodo-app/src/{app,view}.rs` (T62); `plodo-app/src/net.rs`, `plodo-app/Cargo.toml` (T42);
`plodo-app/src/overlay_wire.rs`, `plodo-app/tests/overlay_trace.rs` (T45); in `plodo-ui`: `src/overlay.rs`,
`src/overlay/`, `src/components/pill.rs`, `src/screens/` (T37). **11b** `plodo-app/src/{update,tray}.rs`,
`plodo-api/src/latest.rs` and one line of its `lib.rs` (T44); `plodo-app/src/scenes.rs`, `tests/snapshots.rs`,
`presenter/snapshots/`, the marked line in `app.rs` (T33); `tests/tree.rs` (T34); `tests/flows.rs` (T35). In 11b a
dependency of `plodo-app` is added with `cargo add -p plodo-app` only (T44, T33; the second retries).

| task | model | wave | goal | files | acceptance | read |
|---|---|---|---|---|---|---|
| T62 | S | 11a | The real view in the app: `screens::root` with `effects::dispatch`, fonts, the half-second sample tick, `persist::flush()` on every quit path, tray hooks (`set_tray_update_action`, `set_tray_menu`), the marked line for the overlay | `plodo-app/src/{app,view}.rs` | `cargo test -p plodo-app --lib app`; `--lib view`; `--test cli` | plan 223–282, 746–757; `plodo-ui/src/screens/mod.rs` |
| T42 | S | 11a | `net.rs`: the `plodo-net` thread with the driver, registered for the net and timer effects; events come back through `AppHandle::update`; a restored session sends `Restore` before `Connect` (D21); `net::start` for tests | `plodo-app/src/net.rs`, `plodo-app/Cargo.toml` | `cargo test -p plodo-app --lib net` (one flow against the stub) | plan 324–337; `plodo-api/src/driver.rs` |
| T45 | S | 11a | Overlay wire: `spec()`, `attach(&mut App<State>)`, handler for the overlay effects behind a trait with a fake, display picker (`DisplayKey` to Rune's display), capabilities reported back; in-process trace through the app's overlay against `pose()` | `plodo-app/src/overlay_wire.rs`, `plodo-app/tests/overlay_trace.rs` | `cargo test -p plodo-app --lib overlay_wire`; `cargo test -p plodo-app --test overlay_trace` | plan 284–316, 626, 811; `spikes/p1-overlay/src/main.rs` |
| T37 | S | 11a | `plodo-ui` follow-ups: reduce-motion variant of the overlay (static fade, 600 ms at most); pill text from `Pill::label()` (D30); the select's open flag closed when its screen is not shown | `plodo-ui/src/overlay.rs`, `src/overlay/`, `src/components/pill.rs`, `src/screens/` | `cargo test -p plodo-ui --lib overlay`; `--lib components::pill`; `--lib screens` | plan 786–793; PROGRESS.md D30 |
| T44 | S | 11b | `update.rs`: update state as pure code, tray menu from it (B18), check with `rune-update` and the build's channel, a manifest of `xtask manifest` checked by the real verifier (D23), silent check after 30 s, never during a session, fallback updater against `/v1/app/latest` | `plodo-app/src/{update,tray}.rs`, `plodo-api/src/latest.rs` | `cargo test -p plodo-app --lib update`; `--lib tray`; `cargo test -p plodo-api latest` | plan 888–897; `spikes/p4-update/src/updater.rs` |
| T33 | S | 11b | Scenes as plan §9.6 poses them; the `attach` call in `run()`; snapshot harness at both sizes with the boxes and flat-colour metric, `*.boxes.json`, side-by-side sheet, contact sheet of the overlay | `plodo-app/src/scenes.rs`, `plodo-app/tests/snapshots.rs`, `presenter/snapshots/`, one line in `app.rs` | `cargo test -p plodo-app --test snapshots` | plan 759–761, 815–827 |
| T34 | S | 11b | `--tree` assertions for every row of the §9.7 table; the overlay has no accessible node | `plodo-app/tests/tree.rs` | `cargo test -p plodo-app --test tree` | plan 764–793 |
| T35 | S | 11b | Headless flow tests with a fake net, one flow against the stub, one session by keyboard only | `plodo-app/tests/flows.rs` | `cargo test -p plodo-app --test flows` | plan 808 |

Results (PROGRESS.md D33, Owner review 72–78). **11a:** all four done, CI green. T62: the view, fonts, sample tick,
`flush()` on both quit paths, tray hooks; the net thread is not told to stop at quit (T65). T45: `CPU_PAINTER_CAP` is
never applied, because Rune cannot tell the app which painter it uses. T37: the pill's text may move the logo at
"in 10s" and "in 100s" (T64). **11b:** T35 done (7 flows pass, no defect). T44 done (tests pass; `rune-update` accepts
the manifests of `xtask manifest`; `PUBLIC_KEY_HEX` is empty until the owner makes a key, so the API fallback is used;
the macOS and Windows `make_platform` were not compiled here). T34 done with two known gaps (19 tests pass): the three
text links are not focusable; the link row was read as "all on Settings" (the PM's brief was wrong). **T33 partial:**
stopped at the disk floor; the `attach` line is in; the last edits to `tests/snapshots.rs` (34 known differences) and
`scenes.rs` were never compiled, the sheets never written, `scenes.rs:131` trips clippy, the overlay's scene is not
wired. Its box differences are real UI defects (T64).

## Batch 12 — the closing round (briefs: `batch-12.md`; PROGRESS.md D34, D35; **done 2026-12-20**: `cargo xtask ci` passed after wave 12a and after wave 12b; bug table 26 ids, 25 with tests, 1 waived, 0 missing)

Two waves of four. **A file is never in two tasks of one wave**; where two tasks need one file, the order is fixed:
`tests/snapshots.rs`: T33b, then T64. `tests/tree.rs`, `tests/flows.rs`, `plodo-ui/src/screens/`: T63, then T64.
`tests/cli.rs` and the overlay's scene: T33b wires it, then T16b tests it. `xtask`: `assets.rs` T60, then
`bug_table.rs` T16b. `assets/manifest.json`: T60, then T66. Disk rule D28 (cleaned and warmed target, 19 GB or more at
dispatch, a list of allowed cargo commands in every brief, stop under 12 GB); after each wave `cargo fmt --all`, then
`cargo xtask ci`. The CI after 12a is also the CI of wave 11b.
Decisions in the briefs (D34): colour follows the tokens, geometry follows the screenshots; the Reconnect button shows
whenever a session exists; the four links keep the old app's places, all focusable, Open issue gets the role `link`.

| task | model | wave | goal | files | acceptance | read |
|---|---|---|---|---|---|---|
| T33b | S | 12a | Finish T33: compile, fix clippy at `scenes.rs:131`, `.scenes(OVERLAY_SCENES)` in `overlay_wire::spec()`, the `reference-colour` checks become information, an honest `KNOWN_DIFFERENCES` grouped by cause, the review sheets | `plodo-app/src/scenes.rs`, `tests/snapshots.rs`, `presenter/snapshots/`, one line in `src/overlay_wire.rs` | `cargo test -p plodo-app --test snapshots` (and `-- --ignored sheets`); `--test cli`; `--test overlay_trace`; clippy | `batch-11.md` 579–637; plan 759–761, 815–827 |
| T63 | S | 12a | The three text links take focus, show the ring and open with Enter; Open issue gets the role `link`; the link rows of `tree.rs` corrected, `KNOWN_GAPS` empty; `flows.rs` only where the new Tab stops break it | `plodo-ui/src/screens/`, `plodo-app/tests/{tree,flows}.rs` | `cargo test -p plodo-ui --lib screens`; `cargo test -p plodo-app --test tree`; `--test flows` | plan 764–793; `SetupScreen.vue` 27–29, `SettingsScreen.vue` 30, 44 |
| T65 | S | 12a | `net::shutdown()` on both quit paths, after the flush, once; `Event::Reconnect` reconnects from an open or connecting stream (B9, plan line 110) | `plodo-app/src/app.rs`, `plodo-core/src/machine.rs`, `plodo-core/src/app/tests.rs` | `cargo test -p plodo-core`; `cargo test -p plodo-app --lib app` | plan 110, 392–436, 479; `plodo-api/src/driver.rs` 277 |
| T60 | H | 12a | Tray icon: `assets/brand/tray-icon.svg` (white "p" on `#1B1464`), rendered by `cargo xtask assets --render` into `plodo-app/assets/tray.png`, checksums in the manifest, `--check` compares the two | `xtask/src/assets.rs`, `presenter/assets/brand/`, `assets/manifest.json`, `plodo-app/assets/tray.png` | `cargo test -p xtask assets`; `cargo xtask assets --check` | `06-visual-style.md` 392 |
| T64 | S (Opus for a second run if more than five boxes are left) | 12b | UI fidelity: every cause in `KNOWN_DIFFERENCES` fixed from the old app's CSS and confirmed on the screenshot (tab bar, slot row, Setup's vertical positions, id row, select, switch, cards, sparkline); the Reconnect add-on for Connecting, Connected and Reconnecting; the pill's text never moves the logo; `tree_reconnect` and `flow_reconnect` follow | `plodo-ui/src/` (all), `plodo-app/tests/{snapshots,tree,flows}.rs`, `presenter/snapshots/` | `cargo test -p plodo-ui --lib`; `cargo test -p plodo-app --test snapshots`; `--test tree`; `--test flows` | `06-visual-style.md` §3–§6; plan 704–757; the Vue files |
| T16b | S | 12b | The four guarded steps of `presenter-ci.yml` get their commands; `cli_overlay_trace_equals_pose` (the built binary's `--window plodo-celebration --scene overlay-burst --trace` against `pose()`); the B18 waiver leaves `xtask bug-table` | `.github/workflows/presenter-ci.yml`, `plodo-app/tests/cli.rs`, `xtask/src/bug_table.rs` | `actionlint`; `cargo test -p plodo-app --test cli`; `cargo xtask bug-table` (26 ids, 2 waived, 0 missing) | plan 811, 815–827 |
| T61 | H | 12b | `gate-runbook.md` takes in what the spikes showed: `--out=<file>` (Owner review 56), P1.7 has two ways (54), what "too slow" prints (25), the tray and reopen facts (55), first-run notes (49, 57) | `docs/migration/gate-runbook.md` | PM review | the spikes' READMEs |
| T66 | H | 12b | Copyright lines of Twemoji and Font Awesome (and the two fonts) copied from the upstream licence files at the pinned commits; local licence copies compared (Owner review 45). Needs HTTPS GET of public files | `presenter/THIRD_PARTY_NOTICES.md`, `presenter/assets/licenses/`, `assets/manifest.json` | `cargo xtask assets --check` | `assets/manifest.json` |

Then the PM's final verification (list at the end of `batch-12.md`; it replaces the list at the end of `batch-11.md`).

**Result (2026-12-20).** All eight tasks done, plus T67 (S, wave 12b, not in the table: the `app_tick` test's premise
corrected in `plodo-app`; the scene pre-feeds the sample clock). The PM's final verification is recorded in PROGRESS.md
D37. What the tasks left: T64: 9 entries in `KNOWN_DIFFERENCES` and 3 unchecked visual gaps (Owner review 81, 82);
T16b: the pin check in CI is an `echo`+`grep`, the overlay's `poll` clock follows wall time (85); T61: placeholders and
one contradiction, closed by the PM (86); T66: attribution wording for the owner (45); T60: no macOS template image (60).

## Queue closed (2026-12-20)

No task is queued. **Batch 13, not written, optional, needs no human** (PROGRESS.md table Q): FU-clock (S), FU-visual
(S), FU-state-clock (H), FU-pin-check (H), FU-tray-template's here half (H). One wave; `plodo-ui/src/` and
`tests/snapshots.rs` belong to FU-visual alone, `xtask/src/assets.rs` to FU-tray-template, `xtask` `ci` and the
workflow to FU-pin-check, `overlay_wire.rs` and `tests/cli.rs` to FU-clock, `plodo-core/src/app/` to FU-state-clock.
Disk rule D28 holds (26 GB free, both targets removed: the first build is cold). The owner's list is in `HANDOVER.md`.

## Not yet broken down (waits for a human result)

- `PKG-bundle`, `CI-release`, `CI-vendor`: after the gate decision (bundle formats and signing route depend on P4 and Q4).
- `PKG-remove`: after the legacy inventory (S5a-inv). `PKG-import`, file half (where the old settings file is per OS): with it; the parser is done (T22).
- `OV-nogpu`: after S2b gives the thresholds.
- T58, `PKG-loop-win`: what T27 could not write of the Windows side of `LoopEnv` and `LegacyEnv` (shortcut files, known
  folders). Needs a Windows runner or PC to compile and run; cut after T27's report and after the owner has pushed.
- `M7-fix`, `M8-readme`, M9 items: at their milestone.
