# PROGRESS — plodo presenter, Electron → Rust (Rune primary, GPUI fallback)

Plan: `00-migration-plan.md` (line ranges below refer to it). Task queue: `tasks/queue.md`. Ready briefs: `tasks/batch-NN.md`.
Last update: 2026-12-20, **after batch 12: the agent loop is closed.** Batches 01 to 12 are done; `cargo xtask ci`
passed after waves 12a and 12b (D36). Everything was verified on Linux, headless, only. **Start with `HANDOVER.md`**
(one page: what is built, what is not verified, what the owner does next, how to run things).
Choices made without the owner are listed in "Owner review" below; the items that need the owner are marked **owner** there.
**Not committed:** `presenter/` and `.github/workflows/` are untracked on `rust-presenter` in the worktree
`/srv/dev/worktrees/plodo/slot-1` (`git status` on 2026-12-20: `?? .github/workflows/`, `?? presenter/`). Twelve batches of
work exist only as files there. The commit waits for the owner's word (Owner review 52). A first push starts three
workflows that have never run (`presenter-ci`, `presenter-contract`, `presenter-nightly`).
Open after the loop: 4 DO-HERE follow-ups for agents and one here half (table Q), the PARTIAL finals, the HUMAN-BLOCKED rows.

## How to read this file

- One line per item: `id | title | milestone | deps | class | owner | status | verification`.
- **Class**: `DO-HERE` = doable and verifiable on this Linux box (unit, integration, stub, headless). `PARTIAL` = code is written and
  checked here, final verification needs macOS or Windows (or a pushed CI run). `HUMAN-BLOCKED` = needs hardware, credentials, the
  real backend or an owner answer; the verification column says exactly what the human must do. **A HUMAN-BLOCKED row is never set to `done` by an agent.**
- **Owner**: `H` Haiku subagent, `S` Sonnet subagent, `PM` Fable (planning, review, merge), `HUMAN` the repo owner.
- **Status**: `todo`, `batch-NN` (brief ready in `tasks/batch-NN.md`), `queued` (task id in `tasks/queue.md`), `gated` (waits for the named item),
  `default` (plan default applied, the owner may override), `open-human`, `ongoing` (bookkeeping row that never closes before the
  end), `done` (with date and evidence).
- `Tnn` in deps or status is a task id from `tasks/queue.md`.

## Working rules (PM decisions, 2026-12-20)

1. **Where the work happens.** Worktree `/srv/dev/worktrees/plodo/slot-1`, branch `rust-presenter` (taken with `dev-worktree`). Rust
   workspace `presenter/` in it (§5.1), builds in `presenter/target`. `TMPDIR=/srv/dev/tmp`, `CARGO_TARGET_DIR` unset. `/api` and
   `/client-app` are read-only. The docs stay in `/home/lars/Repos/plodo/docs/migration` (untracked in the main checkout).
2. **The stub replaces G0 for development only.** `plodo-mock` (T03, T08) stands in for the backend. Rows that the plan ties to
   G0.3 get a stub-verified sub-row (`DO-HERE`) and keep their real-backend row open (`HUMAN-BLOCKED`).
3. **Order.** (a) Rune-independent crates and tools first: `plodo-core`, `plodo-mock`, `plodo-api`, release tooling, docs.
   (b) Gate material that needs no hardware: spike binaries, Electron baseline, gate runbook. (c) Rune-dependent UI and app code,
   headless-verified, only after RUNE-L0 passes.
4. **Deviation from the plan, on purpose:** §13 says nothing framework-specific is built before the M0a gate. The gate needs
   hardware and a person (Q11) and cannot run now. Group (c) is therefore built **at risk**, last, with every Rune call in thin
   modules and all UI logic in Rune-free code (T20–T22), so that a flip to GPUI loses only the view layer. The owner can veto (c)
   at any time; (a) and (b) do not depend on it.
5. **Rune on Linux (RUNE-L0, T04) decision rule.** Linux is tier 2: a Linux-only failure is never a trigger T1–T4 (§1.4, §4.0).
   - Pass (`cargo check` clean and a headless `--snap` gives a non-blank PNG at the pinned rev): group (c) is enabled.
   - Fails on a missing system library: environment finding, not a Rune defect. Record the package list; a human installs it (no sudo by agents).
   - Fails on a compile or runtime error in Rune itself: written into `09-spike-results.md` as a Linux-only defect (rule 1 of §4.0),
     then **one** retry at upstream `dev` HEAD and one at OpenCode's rev `631a7a3bb3` (rule 3, in-Rune alternatives). Still failing:
     group (c) is blocked on this box, groups (a) and (b) continue, spike binaries are written without a local run.
   - Repo or rev not fetchable, or licence no longer MIT: that is T5, on any OS. Stop all Rune-dependent work and escalate.
   - No outcome here flips to GPUI. The flip needs a tier-1 defect and the owner's answer to Q1.
   - **Result 2026-12-20: outcome A, pass** (`09-spike-results.md` §L0). Group (c) is enabled and stays last in the queue (batches 08–11 since the re-cut after batch 02).
     This box has no Vulkan loader, so Rune paints headless with its CPU painter: snapshots made here are CPU-rendered and pixel
     parity with GPU output on macOS and Windows is not established (TEST-snap and R9 stay PARTIAL).
6. **Commits.** Subagents do not commit. The PM reviews each batch, runs the acceptance commands again and commits on `rust-presenter`. Nothing is pushed without the owner.
7. **After every wave (since batch 10, D30):** `cargo fmt --all` in `presenter/`, then `cargo xtask ci`. Each agent formats its
   own files, but two agents in one crate still leave drift that only the whole-workspace run shows.

## PM decisions after batch 02 (2026-12-20)

- **D1. One owner for the retry timing.** The session machine (T05) owns the backoff and the retry timer (`StartRetryTimer`,
  `RetryTimerFired`). `plodo-api::stream` (T11) therefore opens ONE connection per call and reports how it ended; it has no
  loop of its own. Plan §5.1 puts a "reconnect loop" in `stream.rs`: with two loops there would be two backoffs. The timer
  itself, and the paused-clock test of the reconnect timing, move to the driver (T21).
- **D2. Stream connect answered 401 or 403 (default, built in T21).** The machine has no event for it today and would retry
  for ever. Default: the driver checks the token's `exp`; expired means the M3 path (drop the session with the notice
  "Session expired"); otherwise the normal backoff. T11 reports the status so that T21 can do this.
- **D3. Stream read timeout: off by default.** The real server sends nothing between votes (03 §4.6), so a timeout would
  cut a quiet but healthy stream and set the "votes may be missing" marker (B19) for nothing. T11 builds the timeout as a
  setting; its value, and the proactive reconnect, come from T19 and the S3 measurement.
- **D4. `cargo deny check licenses`.** It failed on `webpki-root-certs` (CDLA-Permissive-2.0), which reqwest's TLS stack pulls
  in only on targets we do not ship (checked: `cargo tree -i webpki-root-certs` is empty for the four targets below).
  Decision: `[graph] targets` in `deny.toml` = `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `x86_64-pc-windows-msvc`; the licence is NOT added to the allow list. Task T54 (batch-03, row CI-deny).
- **D5. REST request timeout: 15 s** (`plodo-api::rest::DEFAULT_TIMEOUT`), whole request, both calls. The plan names no
  value. Revisit with the S3 measurement against the deployed hosts. T11 turns the `// OPEN:` comment into this decision.
- **D6. Sparkline stays at 120 points at 2 Hz.** The old app plots every second animation frame of the last 60 s (about 900
  points at 30 samples/s, 1800 by the plan's count) into a 150 px wide line (`02-presenter-ui-and-animation.md` line 63,
  plan §9.4). The plan chose 120 on purpose and has S6 compare 120 against 240 on the reference picture. More than 150
  points cannot show on 150 px. No change now; the final number is fixed under S6-human.
- **D7. A restored session starts with rate 0.** `stats.rs` gives a first sample with a non-zero count the baseline 0, so
  after a restart the card would show rate = total for a minute. T20 adds a way to start the history at the restored count.
- **D8. Vendored assets go to `presenter/assets/`**, not `crates/plodo-ui/assets/` (plan §5.1): the workspace takes every
  folder under `crates/` as a crate, so a folder without a manifest breaks every build until T30 creates `plodo-ui`.

## PM decisions after batch 03 (2026-12-20)

- **D9. Disk budget for Rune builds.** Measured in T04: one debug build of Rune fills a target dir with 3.3 GB (4.1 GB with
  the test build); `cargo check` alone needs 162 MB. `/srv/dev` has 20 GB free. Rules, repeated in every brief that
  builds Rune:
  1. No Rune-building batch starts with less than 15 GB free on `/srv/dev`. The PM checks `df` before dispatch.
  2. The gate spikes (T24–T27) are members of ONE workspace `presenter/spikes/` with one `target/` (T56 creates it in
     batch 07). Four separate spike workspaces would cost about 16 GB.
  3. A brief asks for `cargo check` unless it needs a headless run; then one `cargo build` or `cargo test`, never both
     profiles (`--release` is not used on this box).
  4. Dependencies are built without debug info: `[profile.dev.package."*"] debug = false` in `presenter/Cargo.toml`
     (T09) and in the spikes workspace (T56).
  5. Every Rune-building brief reports `df -h /srv/dev` and `du -sh` of its target at the end. After the batch is
     committed the PM runs `cargo clean` in `presenter/spikes/`.
  Planned use: spikes workspace about 4 GB (batch 08), `presenter/target` with Rune about 8 GB (batches 09–11).
- **D10. T09 and T29 go to Sonnet** (the queue had Haiku). `cargo xtask ci` is the command every later batch is
  accepted with, and T29 edits the plan, whose line numbers every brief cites.
- **D11. T29 keeps the plan's line numbers.** Its edits stay inside existing lines and the new §24 goes to the end, so the
  line ranges in `queue.md` and in this file stay valid. Checked by comparing the heading line numbers before and after.
- **D12. Disk hygiene (T55, row DISK).** plodo holds 8.4 GB of `/srv/dev` (slot-1: `presenter/target` 4.4 GB, the Rune spike
  target 4.1 GB). T55 cleans the spike target (everything worth keeping is outside it) and T09 rebuilds
  `presenter/target` once after the profile change. The rest of the disk is not plodo's and is NOT touched by agents:
  `/srv/dev/tmp` 125 GB (`b9v` 38 GB, `b10b` 29 GB, `v8c`, `b7-verify`, `v8d`, `b5-verify`, `v2`: 5–7 GB each),
  worktrees of `software-factory` 41 GB and `daggry` 39 GB, `/srv/dev/cargo-targets/default` 4.2 GB (last written
  2026-11-08, from before the one-target-per-worktree rule). The owner decides about these.
- **D13. `terminate` carries a data line: checked in source.** T11's client (the `eventsource-stream` parser, and the SSE
  rules) delivers an event only when it has a `data:` line. `api/plodo.Backend.API/Controllers/SessionController.cs:57`
  sends `terminate` with one empty data string, so the line is there by the code. What the deployed server really
  sends is settled by the recording of M1-x4. If it sent none, the client would see a closed stream, not `Terminate`.
- **D14. What the Rune UI work (batches 08–11) proves on this box, and what it does not.** No GPU (CPU painter), no
  display server, no macOS, no Windows.
  - Proved here, headless: the code compiles (`cargo check`, Linux target only); layout and structure through `--tree`
    and the `*.boxes.json` files (positions and sizes at 382×674 and 400×715, roles, names, tooltips, focus order);
    behaviour through the in-process `Runtime` (`rt.frame`, `rt.find`): the session flows against the stub and one
    keyboard-only run; the overlay trace (sprite rects per frame equal `pose()`, no frame armed when empty); every
    string against the Vue templates; `--snap` PNGs from the CPU painter compared with the reference screenshots by
    the tolerance metric of §10.3 (boxes, flat colours, SSIM), which catches layout, colour, font-family and
    missing-element errors.
  - Not proved here: pixel parity with the GPU painters, font smoothing and gradient quality (goldens are made and
    locked on the `macos-15` runner, M3-x1); anything that is a window-system fact: transparency, click-through,
    always-on-top, tray, Dock, single instance, credential stores, display hot-plug, frame rate, idle presents,
    installers and updates. `cfg(windows)` and `cfg(target_os = "macos")` code is not even compiled here unless the
    target installs (`x86_64-pc-windows-gnu` is tried in T14); it is first built by the CI runners after the owner pushes.
  - Therefore: all UI logic stays in Rune-free code that is unit-tested (T20–T22), Rune calls sit in thin modules, each
    PARTIAL row names the hardware check that closes it, and no snapshot made here is ever a golden.

## PM decisions after batch 04 (2026-12-20)

- **D15. Batch 05 cuts.** (a) The event for decision D2 has a fixed name, `Event::StreamRefused { now, jitter }`, and the
  machine decides (expired token: drop the session; else as `StreamEnded`), so the rule is unit-tested in `plodo-core`.
  (b) The driver gets its own input type: `NetCmd` (plan §4.6) cannot carry the retry-timer effects or the token of a
  restored session. `NetCmd` itself stays as the plan has it. (c) The legacy shim lives in a new crate `plodo-legacy`
  (not in the plan's layout §5.1): it must run before any Rune code and be testable alone. (d) T14 writes no Win32
  code: the workspace forbids `unsafe`, and the Desktop-link lookup needs known-folder and shortcut APIs. It sits
  behind a trait; the Windows implementation comes with T27 and T47 (from Rune's `win_install` helpers), and with it
  the `cargo check --target x86_64-pc-windows-gnu` try that row S5a-loop names. (e) During a batch nobody edits
  `presenter/Cargo.toml`; the PM moves shared dependencies to `[workspace.dependencies]` after it.
- **D16. Fewer PM rounds: batches written in pairs.** Batches 05, 06 and 07 are all Rune-free. From now on the PM
  writes two batches per round into one brief file with two waves of at most four briefs: `batch-06.md` holds wave
  06a (the queue's batch 06) and wave 06b (the queue's batch 07); `batch-08.md` holds 08 (spikes) and 09 (UI
  foundation). Between two waves only a short check runs (`cargo xtask ci`, read the reports, commit); the full
  bookkeeping round (PROGRESS.md, queue, next briefs) comes once per file. Batch 05 could not be paired with 06: T47
  needs T14's crate, and T18 and T19 share `plodo-api` with T21. Rounds left: after 05, after 06a+06b, after 08+09,
  after 10, after 11 (five instead of seven); dispatches stay nine (05, 06a, 06b, 08, 09, 10a, 10b, 11a, 11b).
- **D17. Gate runbook: seven open questions** (T28). The runbook marks them `OPEN:` and tells the operator what to
  write meanwhile; none blocks agent work. They are rows 22–28 of "Owner review". Two of them (T3 "reuse" items and
  the overlay-module figure) are for the PM to prepare with `10-gpui-fallback-delta.md` before the gate decision.

## PM decisions after batch 05 (2026-12-20)

- **D18. Saved session options are `{emoji, count}`; the plan's `{id, count}` (§4.5) names the same data.** In the old
  app an option's `id` IS the emoji string (`VotingConfigurator.vue:74-81`, `store/index.js:34,43`: a vote's data is
  compared with `option.id`), and on the wire an option is nothing but its emoji text (`03-api-contract.md` §4.1 and
  line 259: `votingOptions: string[]`). There is no second identifier anywhere. `prefs.json` is a new file that only
  2.0 reads (the old store is not migrated, except `celebrate`), so the key name is free. Decision: the code of T22
  stands (`Session` is serialised as it is, key `emoji`); the plan's text is read as "the option's emoji and its
  count". No fix task. The `// OPEN:` at `persist.rs:27` is closed by this entry (reworded when T41 touches the file).
- **D19. T12 goes to Sonnet** (the queue had Haiku). It confirms a [U] item of the plan (the Twemoji fork and tag),
  makes licence statements that ship in the product (R12), and has to choose an SVG rasteriser that passes
  `cargo deny`. T56 stays on Haiku: its brief is a fixed list of steps.
- **D20. Cuts of batch 06.** (a) "Proactive reconnect" is not a second mechanism: it is the read timeout set below
  the server's idle limit (plan's example: 80 %); the stream ends, the machine reconnects after its first backoff
  step (D1 holds). T19 builds the setting and the helper, default stays off (D3), and reports what this does to the
  "votes may be missing" marker instead of deciding it. (b) In 06a `plodo-api` is split by file: T19 has `src/`,
  T18 has `Cargo.toml` (feature `live`) and its own test files. (c) The live test is compiled here and never run (no
  request leaves this box). (d) Three interfaces are fixed in `batch-06.md` so that tasks of one wave can name each
  other's commands: the baseline's timestamp file format (T23, read by T26), `cargo xtask drift [--fresh <file>]` with
  `presenter/contract/export-swagger.sh` (T17, called by T16), `cargo xtask assets --check` (T12). (e) .NET never
  builds inside `api/` (a build writes `bin/` and `obj/` there): T17 builds a copy under `/srv/dev/tmp`. (f) Steps
  of `presenter-ci.yml` for crates that do not exist yet are written now and guarded by `hashFiles(...)`.
  (g) New row SPK-WS for the spikes workspace (T56).
- **D21. Driver without credentials: kept as built (default).** The machine sends `EndSession` and `Connect` only
  while it has a session, and a restored session reaches the driver with its token (`DriverInput::Restore`), so a
  driver without id and token is a caller's error, not a user path. T21 answers `EndFailed { status: None }` to an
  `EndSession` (the machine leaves `Ending` and shows "Could not end the session") and `StreamEnded` to a `Connect`
  (the machine backs off and retries). Kept: both keep the machine out of a stuck state. T42 (wiring) gets a test
  that a restored session always sends `Restore` before `Connect`. Owner review 33.
- **Note on batch 05.** T21 ran `cargo fmt -p plodo-core` once, which may have reformatted T22's `persist.rs`.
  No effect: `cargo xtask ci` (fmt check included) passes on the result.

## PM decisions after batch 06 (2026-12-20)

- **D22. "Votes may be missing" marker and the client's own read timeout (question of T19).** Today the machine sets
  the marker on every `StreamEnded` and keeps it for the session (`machine.rs:417`); with the read timeout on
  (proactive reconnect, D20) every quiet session would carry it after the first timeout, and the marker would say
  nothing. Rule: (1) an end by the client's own read timeout sets no marker and reconnects at once, without a
  backoff step; (2) if that connect does not open, the ordinary path applies (marker, backoff); (3) every other end
  is unchanged; (4) once set, the marker stays until the session ends (B19, unchanged). The window in which a vote
  can be lost is then one connect, not one backoff step plus a connect. Not chosen: make-before-break (two streams
  at once: the server would deliver a vote twice, and the client has no id to drop the copy). The timeout stays
  off by default (D3), so no user sees a change until S3 sets a value. Fix task **T57** (wave 08b), row B19-idle;
  it comes before T42 wires the machine to the app. Owner review 42.
- **D23. Cuts of batch 08.** (a) The PM enabled the three Rune lines in `presenter/Cargo.toml` and added
  `plodo-legacy` to `[workspace.dependencies]` (the comment there said T30 would; two tasks of 08b need the lines at
  the same moment). Rune feature lists are set in that table only, so that every member builds one Rune.
  (b) T40 does not depend on `plodo-ui` in its wave; the PM joins the crates after 08b. (c) T52's channel rule
  lives in `plodo-core/src/channel.rs` (the queue had `plodo-app/src/channel.rs`): it is pure, and `plodo-app` is
  created by T40 in the same wave. The compile-time constant is passed in by T44. `xtask manifest` is written
  without Rune (the no-Rune check covers `xtask`); the check of its output against the real `rune-update` verifier
  moves to T44. (d) In 08a one debug build of Rune is shared: T26 builds it (`cargo test`), T24 may run one
  headless snap, T27 one lib test; T25 only checks. (e) T27 tries the Windows side of `LegacyEnv` and `LoopEnv`
  with rune-update's `win_install` helpers and one `cargo check --target x86_64-pc-windows-gnu`; what stays open
  goes to T58 (row PKG-loop-win), a task for a Windows runner. (f) `frame-check` takes the refresh rate as an
  argument: the timestamp file's header does not carry it.
- **D24. Disk plan for batches 08 to 11.** `/srv/dev` has 21 GB free (93 % used); plodo holds 6.1 GB in slot-1
  (`presenter/target` 5.5 GB), 1.4 GB of .NET caches, 0.7 GB of Rune source and mirror. Plan in `batch-08.md`:
  08a adds at most 6 GB to `spikes/target`, which the PM cleans after the wave; the PM cleans `presenter/target`
  before 08b (5.5 GB of old test binaries, rebuilt in minutes through sccache); 08b adds at most 10 GB. The floor
  of 15 GB holds for both waves. **After 08b about 16 GB are free, and batches 10 and 11 add 3–5 GB of test
  binaries that link Rune:** batch 10 can start at the floor, batch 11 not. plodo has nothing left to clean then
  except the .NET caches (1.4 GB). The space is in folders that are not plodo's (D12): the owner frees it, or
  allows a lower floor (Owner review 53). The reaper is active below 15 % free; it only touches free slots.
- **D25. Findings about `api/` (T17).** Four, recorded in `presenter/contract/README.md` and patched only in the
  build copy under `/srv/dev/tmp`: the API as it is in `api/` cannot start (no `AddApiVersioning`), the swagger XML
  file is not generated, `Program` is internal, and the stream's query auth reads `PathBase` instead of `Path`
  (the fix G0.3 already names). `api/` is read-only for this work: rows API-F1 to API-F4 in section B, owner's
  decision. The first two mean that what is deployed cannot be this revision as it stands: a fact for G0.2.
- **Note on batch 06.** T23's app was written and its unit test passes, but it has never been started (no display
  and no `xvfb-run` here). CI workflows exist and pass `actionlint`; steps for tests that do not exist yet are
  guarded and stay placeholders until T33, T34 and T36. Nothing was pushed, so no workflow has run.

## PM decisions after batch 08 (2026-12-20)

- **D26. Where Rune differs from the plan's sketch (T24, T25, T40): the source wins, the plan text stays.** (a) The
  tray is created in `main` before `run()`, as `examples/background` does, not in `App::on_ready`. (b) The window
  origin is computed inside `AppHandle::update`: `rune::displays()` answers on the UI thread only. (c) `on_reopen`
  gets no app handle, so the handle is kept in a `static OnceLock`. (d) `OverlayHandle` has no raw-handle accessor:
  the third way of P1.7 cannot be written (Owner review 54). (e) A bare `--out` is one of Rune's own flags: the
  spikes take `--out=<file>` (Owner review 56). All five go into the gate runbook with T61 (closing round).
- **D27. Cuts of batch 10.** (a) New task **T59** (wave 10a, row APP-effects): `plodo-app` becomes a library with a
  thin `main.rs`, so that the test files of T33 to T35 can start the app in process and the modules of T41 to T45
  are not dead code. It gets one `dispatch(state, intent, tx)` that applies the intent and hands every `AppEffect`
  to a handler registered per group; T59 leaves an `install` function in each module file and calls it from
  `app.rs`, so T41 to T45 each fill their own file and never edit `app.rs`. T40 dropped the
  effects; T59 also moves `win.rs` to `plodo-core::channel` (T40's OPEN). (b) Components (T31a to T31c) know
  nothing of the app state: they take values and handler closures, and an icon or emoji comes in as a ready
  element, so the three tasks do not wait for each other. (c) Screens (T32) get the app's dispatch as a plain
  function pointer `fn(&mut State, Intent, &mut Tx)`; `plodo-ui` never calls `apply` directly outside tests.
  (d) `plodo-app` does not depend on `plodo-ui` during batch 10: two agents change `plodo-ui` in each wave, and a
  half-written file there would stop every build of the app. The PM adds the two manifest lines before wave 11a.
  (e) T36 tests the overlay in process inside `plodo-ui` (`cargo test -p plodo-ui --lib overlay`): the plan's
  `--trace` run needs the built app with the overlay wired, which is T45; that half of TEST-motion and the contact
  sheet move to batch 11 (T45, T33). T36 moves to wave 10b, T37 to 11a. (f) Tests of batch 10 compare boxes,
  colours at points and accessibility nodes; no PNG golden is checked in before T33.
- **D28. Disk rule for batches 10 and 11 (replaces the end of D24).** Measured after 08b: `cargo xtask ci` on the
  whole workspace leaves 11.5 GB in `presenter/target`; `/srv/dev` has 26 GB free after `cargo clean` in
  `presenter/` and `presenter/spikes/`. One `target/` is shared by all agents of a wave. Rule per wave: (1) start
  from a cleaned `presenter/target` with 20 GB or more free; (2) the PM warms it once before the dispatch
  (`cargo test -p plodo-ui --lib --no-run && cargo test -p plodo-app --no-run`), so that four agents do not all
  wait on one cold build of Rune; (3) a brief names the cargo commands it may run, always `-p <its crate>`, never
  `--workspace`, `cargo xtask ci`, `--release` or `cargo doc`: the whole-workspace run is the PM's, once, after the
  wave; (4) the PM then runs `cargo clean` in `presenter/` (only plodo's folders are ever cleaned). Expected peak
  12 GB, so about 14 GB stay free. With this rule no wave of batch 10 needs fewer than four tasks. If a wave has
  to start with less than 20 GB free, it is sent as two half-waves of two briefs. Owner review 53 is no longer
  needed for batch 10.
- **D29. New tasks and the re-cut of batch 11.** T59 (above). **T60** (Haiku): the tray icon from the brand logo
  (row APP-trayicon; today a placeholder disc made by T40). **T61** (Haiku, documents only): the gate runbook takes
  in what the spikes showed (D26, the spikes' READMEs, Owner review 25). Batch 11 is now: **11a** T42, T44, T45,
  T37; **11b** T33, T34, T35, T60; closing round: T61 and, if the workflow steps then need a command, T16b. The
  guarded steps of `presenter-ci.yml` are switched on now that `plodo-app` exists, but each still only prints "not
  wired yet", so nothing breaks before T33, T34 and T36 give their commands.

## PM decisions after batch 10 (2026-12-20)

- **D30. What batch 10 left, and what is decided.** (a) **Formatting.** The first CI after 10b failed only at `fmt`.
  New step of the wave procedure (working rule 7): the PM runs `cargo fmt --all` before `cargo xtask ci`; every brief
  ends with `rustfmt --edition 2024 <its files>` (it formats, it does not only check). (b) **Pill text:
  `plodo_core::machine::Pill::label()` is the one source.** It is the plan's B9 ("Ready", "Connecting…" with U+2026,
  "Connected", "Reconnecting in Ns") and has a named test. `plodo-ui/src/components/pill.rs` carries its own four
  texts from `SessionHealth.vue` ("Connecting...", "Reconnecting" without seconds): they go, in T37. The accessible
  name stays the plan's §9.7 word without seconds, so a screen reader is not told every second. (c) **Open flag of
  the display select: it stays a thread-local in `plodo-ui/src/screens/mod.rs`.** It is view state of one UI
  thread, not app state: `State` is the Rune-free model that is saved, restored and posed by scenes, and nothing
  outside the view asks whether a list is open. One defect is fixed in T37: when the session ends while the list is
  open, the flag stays set and the list is open again on the next session; `root` clears it when the shown screen
  does not hold that select. No field in `State`. (d) **Quit path.** `persist::flush()` exists and nobody calls
  it: T62 calls it on every quit path. (e) T32's three texts without a source and the OPEN lists of T31a to T43 are
  in Owner review 63 to 69.
- **D31. Re-cut of batch 11 (replaces the batch 11 part of D29).** D29 gave `app.rs` and `view.rs` to T33 in wave
  11b, next to T34 and T35, whose tests need the real view: a dependency inside one wave. And `App::overlay` takes
  `&mut App`, so the overlay cannot be added from an `install(&Install)`. New cut: **11a** T62 (new: `app.rs`,
  `view.rs`), T42 (`net.rs`, `plodo-app/Cargo.toml`), T45 (`overlay_wire.rs`, `tests/overlay_trace.rs`), T37
  (`plodo-ui`: reduce motion, pill text, select flag). **11b** T44 (`update.rs`, `tray.rs`, one new file in
  `plodo-api`), T33 (`scenes.rs`, snapshots, one marked line in `app.rs`), T34 (`tests/tree.rs`), T35
  (`tests/flows.rs`). Every call across two tasks goes from the later wave to the earlier one: T62 defines the tray
  hooks that T44 calls; T45 writes `overlay_wire::attach(&mut App<State>)` and T33 puts the one call into `run()`
  at the line T62 marks; tests that need the overlay or the network call `attach` and `net::start` themselves,
  because `build_app()` runs no installer. T60 moves to the closing round (it would be a fifth brief).
- **D32. Closing round, after 11b (the last dispatch).** T60 (Haiku, tray icon), T61 (Haiku, gate runbook), T16b
  (Sonnet: the three guarded workflow steps get their commands, the built binary's `--window plodo-celebration
  --trace` run is checked against `pose()`, the B18 waiver leaves `xtask bug-table`), T63 (Sonnet, only if the
  reports of 11b name defects: the known gaps of T34, the ignored flows of T35, the net thread's shutdown at quit).
  Then the PM's final verification, listed at the end of `tasks/batch-11.md`.

## PM decisions after batch 11 (2026-12-20)

- **D33. What batch 11 left.** *11a (CI green):* T62, T42, T45, T37 done. Three notes: the net thread is not told to
  stop at quit (`net::shutdown()` exists, nobody calls it: T65); `CPU_PAINTER_CAP` is never applied, because Rune
  does not tell the app which painter runs (recorded, Owner review 75; the rule waits for S2b with OV-nogpu); the
  pill's text may move the logo at "in 10s" and "in 100s" (T64). *11b (CI not run yet):* T35: 7 flows pass, no
  defect. T44: tests pass, `rune-update` accepts the manifests of `xtask manifest`; `PUBLIC_KEY_HEX` is empty until
  the owner makes the release key (Owner review 73); `make_platform` for macOS and Windows not compiled here. T34:
  19 tests pass, two known gaps (links). **T33 is partial:** it stopped at the disk floor (12 GB) after the `attach`
  line; the last edits to `tests/snapshots.rs` and `scenes.rs` were never compiled; the `snapshots` test, the
  review sheets, clippy and the re-run of `cli` and `overlay_trace` are not done; `scenes.rs:131` trips
  `clippy::type_complexity`; `overlay_wire::spec()` lacks `.scenes(crate::scenes::OVERLAY_SCENES)`. What it did
  measure: about 30 boxes off from eight causes, mean difference 0.05 per channel, 15 to 16 % of the pixels off by
  more than 16. These are UI defects; no check was loosened.
- **D34. Four decisions on what the reference is.** (a) **Colour: the tokens, not the screenshots.** The tokens are
  the old app's SCSS values with file and line (`06-visual-style.md` §2.1; plan §9.1, §9.3). The screenshots show
  `#00D972` for `#22D56D`, `#240062` for `#1B1464`, `#39218F` for `#2E3192`: all three more saturated the same way,
  as a capture on a wide-gamut display saved without its profile gives (both PNG files have an `sRGB` chunk and no
  ICC profile). The `reference-colour` checks of the snapshot test become printed information (T33b). (b)
  **Geometry: the screenshots**, at 382×674, within the test's tolerances; every fix is derived from the old CSS
  and confirmed on the picture, no offset is invented (T64). (c) **Reconnect button: whenever a session exists**
  (plan line 110, B9 at line 479, and the screenshot). The briefs of T34 and T35 said "only when reconnecting":
  the PM's error; the pill, `tree_reconnect` and `flow_reconnect` follow it today. The machine also ignores
  `Event::Reconnect` while the stream is open, so the button would do nothing: T65 changes the machine (the driver
  already replaces an open stream on `Connect`), T64 the pill and the two tests. Row B9 is reopened for this one
  case. (d) **Links.** The plan's row lists the app's four links; it does not put all four on Settings (the PM's
  brief for T34 read it so). They stay where the old app has them: Open issue and GitHub on Settings, PayPal and
  plodo.io on Setup. All take focus; Open issue keeps its button look and gets the role `link` (T63).
- **D35. Batch 12 = the closing round, as two waves (replaces D32's single dispatch).** **12a:** T33b (finish T33),
  T63 (links), T65 (net stop at quit, Reconnect while connected), T60 (tray icon, Haiku). **12b:** T64 (UI
  fidelity, new row UI-fidelity), T16b (workflow commands, the binary's trace, the B18 waiver), T61 (gate runbook,
  Haiku), T66 (new, Haiku: copyright lines against upstream, Owner review 45; the one task that uses the network,
  GET of public licence files only). Order by file: `tests/snapshots.rs` T33b then T64; `tests/tree.rs`,
  `tests/flows.rs`, `plodo-ui/src/screens/` T63 then T64; the overlay's scene T33b then T16b (`tests/cli.rs`);
  `xtask` `assets.rs` T60, `bug_table.rs` T16b; `assets/manifest.json` T60 then T66. T63 of D32 (a catch-all) is
  now the links task. The CI after 12a is the CI of 11b too. If T64 leaves more than five boxes, its brief is sent
  once more to Opus. Then the PM's final verification (end of `tasks/batch-12.md`).

## PM decisions after batch 12 (2026-12-20): the loop is closed

- **D36. Result of the closing round.** Wave 12a (T33b, T63, T65, T60) and wave 12b (T64, T16b, T61, T66, and T67: the
  `app_tick` test's premise) are done. `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after both waves, on
  Linux, headless, with Rune's CPU painter. `cargo xtask bug-table`: 26 ids, 25 with tests, 1 waived (M6), 0 missing.
  `cargo xtask assets --check` and `cargo xtask drift`: ok. `actionlint` on the three workflows: clean.
- **D37. The PM's final verification (list at the end of `batch-12.md`).** 1: done, as in D36. 2: the named test
  targets ran inside the workspace test run of `cargo xtask ci`; the scenes were looked at on the review sheet
  `scenes-382x674.png`, not one `--snap` each (Owner review 83 is what the look found). 3: **partly.** For
  `x86_64-pc-windows-gnu`, `plodo-core`, `plodo-ui` and `plodo-legacy` check clean; `plodo-api` and `plodo-app` could
  not be checked (`aws-lc-sys` needs `x86_64-w64-mingw32-gcc`, absent: FU-win-check); the spikes' workspace check was
  not repeated in this round; both `target/` folders are removed. 4: sweep done, Owner review 80; `KNOWN_GAPS` is
  empty; `KNOWN_DIFFERENCES` has 9 entries, Owner review 81. 5: rows closed below, counts regenerated, `queue.md`
  closed; `git status` in the worktree shows `?? .github/workflows/` and `?? presenter/` only, and no change under
  `api/`, `client-app/`, `presenter-app/`. 6: the hand-over is its own file, `HANDOVER.md`.
- **D38. What is still open, by kind.** (a) Seven follow-ups (table Q): four DO-HERE for agents (FU-clock, FU-visual,
  FU-state-clock, FU-pin-check), one PARTIAL with its here half open (FU-tray-template), one HUMAN-BLOCKED
  (FU-win-check), one done (FU-runbook). (b) Every PARTIAL row: its final half needs macOS, Windows or a pushed CI
  run; seven have no here half because they wait for the gate or a milestone. (c) Every HUMAN-BLOCKED row. Nothing
  was verified on macOS or Windows, on a GPU, against the real backend, or in a pushed workflow.
- **D39. UI scale per platform, DPI from the OS (owner, 2026-12-20).** The owner asked for smaller text and window sizes aligned with macOS, and for a UI that scales with the OS display scale (DPI), not with the window. `plodo_app::view::UI_ZOOM` is a platform constant: `view` calls `cx.zoom(UI_ZOOM)`, 13/14.667 on macOS (the old 11 pt body drawn as the 13 pt system body) and 1.0 elsewhere. The view is laid out at the old size; the macOS window is 354x634 pt (the plan's 400x715 at that zoom), Windows and Linux 382x674. All sizes are logical points; the display's own scale (Retina, Windows 125 % to 200 %) is Rune's and applies on top. The window is not resizable. A width-driven zoom with a resizable window was tried and removed (it was not what the owner meant). Checked headless at scales 1, 1.25, 1.5, 2, 3: output sizes exact, layout unchanged to 0.6 px, text, emoji and chart sharp. Not checked: moving the window between displays of different scale, Windows at 125 % or 150 %. `ROOT_PX` and every `rem` are unchanged; the overlay window is not zoomed.
- **D40. Liquid Glass UI, native emoji, new reaction motion (owner, 2026-12-20, "Apple chief designer" brief; the old look is no longer the target).** (1) **Glass:** the tab bar (a segmented capsule) and the footer (a floating capsule) are glass; on macOS they are the real `SystemMaterial::Glass` (`NSGlassEffectView` on macOS 26) in a see-through window over a `Popover` window material with a pale veil; elsewhere an opaque window and the same look drawn in the window (translucent fill, hairline, shadow, `backdrop_blur`). The content layer stays plain: grouped inset lists (`components/list.rs`) and opaque rounded cards; popovers over the content are in-window frosted (a native material blurs the desktop behind the window, not the app's own content). The scroll area is inset between the two bars for the same reason. Windows 11 Acrylic (`windows-system-material`) is not enabled. (2) **Radii** are one system (control 10, tile 14, card 16, popover 16, pill). (3) **Emoji:** drawn by the platform's colour-emoji font on macOS and Windows, Twemoji on Linux (it may have no emoji font); `PLODO_EMOJI=twemoji|native` overrides. (4) **Motion:** `plodo_core::motion` (pop-in with overshoot, rise that slows, drift, sway that grows in, tilt, size 0.8 to 1.3, fade over the last 38 %); the old gravity model and its B5 to B7 tests stay in `plodo_core::particles` but the overlay no longer uses them. (5) **Dark appearance:** tokens map to dark values in `Rgba::color()` (`theme::in_dark`), glass colours have dark variants, the logo has a lifted SVG variant; `PLODO_APPEARANCE=light|dark` overrides the system (the snapshot harness pins light). (6) **Disabled buttons** keep their shape on Apple's neutral tertiary fill. (7) The trend arrow follows the unit. (8) The reference-parity test is `#[ignore]`d: the references are the old look.

## Owner review (invented or inferred, in force until the owner says otherwise)

Nothing here blocks work. Each line is a choice an agent or the PM made where the plan or the old app gave no answer.

| # | choice | where | made by |
|---|---|---|---|
| 1 | Notice texts: "Could not create the session", "Could not end the session", "Session expired" ("Session was closed" is the plan's) | `plodo-core/src/machine.rs:31-38` | T05 |
| 2 | Every counted vote gives a `Persist` effect, next to `Spawn` (counts survive a restart). The write may be debounced in T41 | `machine.rs:445` | T05 |
| 3 | Retry delay = backoff plus jitter, rounded UP to whole seconds, at least 1 s (so 1 s − 10 % still waits 1 s, and 64 s + 10 % waits 71 s) | `machine.rs:409` | T05 |
| 4 | New event `Event::DismissNotice` (the user closes the notice line); the plan has notices but no way to clear one | `machine.rs` | T05 |
| 5 | Count format: the tier follows the rounded value (9 995 → `10.0K`, 999 950 → `1.00M`), `M` is the top unit | rule under table G | PM |
| 6 | Sparkline: 120 points at 2 Hz against about 900–1800 in the old app (D6) | `plodo-core/src/stats.rs` | plan, kept by PM |
| 7 | Stats buffer: half-second slots, a vote in the newest slot replaces its sample, capacity 128 | `stats.rs:7-11` | T06 |
| 8 | Restored session: rate starts at 0, not at the total (D7) | T20 | PM |
| 9 | REST timeout 15 s (D5); stream read timeout off (D3) | `plodo-api/src/rest.rs:13`, T11 | T10, PM |
| 10 | Licence check covers four targets only; CDLA-Permissive-2.0 stays off the allow list (D4). Linux aarch64 is not covered | `presenter/deny.toml` | owner via PM |
| 11 | Stub guesses about the real server: keep-alive text `keep-alive` (none sent by default), a forced 503 has no body, `/v1/app/latest` gives a canned answer; plus the INFERRED list of T03 in `plodo-mock/README.md`. Settled only by G0.3 and S3 | `plodo-mock/src/{config,handlers}.rs` | T03, T08 |
| 12 | The machine owns the retry timing; the stream client has no loop (D1). Stream connect 401/403 with an expired token drops the session (D2) | T11, T21 | PM |
| 13 | Assets in `presenter/assets/` (D8) | T12 | PM |
| 14 | OPEN: stream connect timeout 10 s (TCP, TLS and response head). The plan names no value; revisit with S3 | `plodo-api/src/stream.rs:22` | T11 |
| 15 | INFERRED: the client needs `terminate` to arrive with a `data:` line; without one it sees a closed stream, not `Terminate`. Supported by the API source, settled by M1-x4 (D13) | `plodo-api/src/stream.rs:316`, `SessionController.cs:57` | T11, PM |
| 16 | OPEN: a saved display is found again by its exact key (name, position, size); if that fails, by name and size when exactly one display matches; else the primary display | `plodo-core/src/app/display.rs:72` | T20 |
| 17 | OPEN: new texts with no source in the old app: "votes may be missing" (stat card marker, B19) and "Celebration unavailable: …" with the list of what is missing (click-through, always-on-top, placement) | `app/strings.rs:96`, `app/overlay.rs:48` | T20 |
| 18 | OPEN: a vote event carries no time, so a vote is stamped with the time of the last sample (at most 0.5 s old) | `app/mod.rs:102` | T20 |
| 19 | OPEN: the Setup choices are empty again after a session ends (the old app rebuilt the screen on navigation) | `app/mod.rs:412` | T20 |
| 20 | T20 reported six OPEN points; five carry an `// OPEN:` marker in `plodo-core/src/app/` (rows 16–19, two texts in 17). The sixth is not marked in code: the PM names it from T20's report at the commit review | `plodo-core/src/app/` | PM |
| 21 | Disk budget for Rune builds, spikes in one workspace, dependencies without debug info (D9); T09 and T29 on Sonnet (D10) | `tasks/queue.md`, `tasks/batch-04.md` | PM |
| 22 | OPEN (gate, P1.1): macOS has no "150 %" setting under that name. Which scaled resolution counts there? | `gate-runbook.md:76` | T28 |
| 23 | OPEN (gate, P2.1): on macOS the plan asks only to write down what left and right click on the tray icon do. Is "recorded" a pass, or is there an expected behaviour? | `gate-runbook.md:138` | T28 |
| 24 | OPEN (gate, P3.3): no measurable rule for "Twemoji looks like the reference". Who judges, and what counts as a difference (colour, size, blur)? | `gate-runbook.md:192` | T28 |
| 25 | OPEN (gate, P3.4): what "detected as too slow" means in practice (a message, a printed value). Settled when the spike exists (T26) | `gate-runbook.md:200` | T28 |
| 26 | OPEN (gate): the baseline runs beside "every P1 slideshow case", read as P1.4 and P1.4a. Do P1.1–P1.3 also need a baseline run? The tables say "n/a" | `gate-runbook.md:282` | T28 |
| 27 | OPEN (gate, T3 sum): which items of `10-gpui-fallback-delta.md` §3 count as "reuse" and what each is worth | `gate-runbook.md:354` | T28; PM prepares |
| 28 | OPEN (gate, T3 sum): who picks the overlay-module figure inside 5–7 days ("the figure the P1 findings support") | `gate-runbook.md:355` | T28; PM prepares |
| 29 | Three bug ids have no test on purpose, by waiver in `cargo xtask bug-table`: B17 (by construction, reviewed in T40), B18 (test exists since T44; the waiver goes with T16b, batch-12), M6 (not applicable) **Update 2026-12-20 (T16b):** the B18 waiver is gone and `cargo xtask bug-table` reports 26 ids, 25 with tests, 1 waived (M6), 0 missing; B17 now counts as tested. | `presenter/xtask/src/bug_table.rs` | PM, T09 |
| 30 | New crate `plodo-legacy` for the shim and the loop breaker; the driver's own input type; event `StreamRefused` (D15) | `tasks/batch-05.md` | PM |
| 31 | The other projects' space on `/srv/dev` (D12, survey in `/srv/dev/tmp/plodo-disk-survey.txt`) is the owner's to clean; agents delete nothing there | `/srv/dev` | PM |
| 32 | Saved session options are written as `{emoji, count}`, the plan says `{id, count}`: same data, the old app's option id is the emoji (D18). No schema version in `prefs.json`, by design | `plodo-core/src/persist.rs:27` | T22, PM |
| 33 | Driver without session id and token: `EndSession` is answered `EndFailed` without status, `Connect` is answered `StreamEnded` (D21) | `plodo-api/src/driver.rs:273` | T21, PM |
| 34 | OPEN: `window: placement` in the prefs holds position and size in physical pixels only; the plan names no fields | `persist.rs:17` | T22 |
| 35 | INFERRED: the old app's saved settings. The location of the vuex-electron store file was not found per OS (plan [U], line 916), and no real file was available: the parser accepts `celebrate` at the top level or under a `vuex` key, from `presenter-app/src/store/index.js`. Settled with a real file from a 1.0.1 install (S5a-inv); if not found, 2.0 starts clean | `persist.rs:205,417` | T22 |
| 36 | OPEN: the hand-over marker's file name (`legacy-handover.marker`) and format (header line `plodo-legacy-handover 1`) are ours; the plan names neither | `plodo-legacy/src/lib.rs:27` | T14 |
| 37 | OPEN: only `/S` (upper case) counts as the old silent flag (plan line 905); a lower-case `/s` is not silent. To be seen in P4.4 with the real 0.7.3 updater | `plodo-legacy/src/lib.rs:16` | T14 |
| 38 | OPEN: a legacy argument given twice counts once; `--updated=...` and other spellings do not make a legacy call | `plodo-legacy/src/lib.rs:38` | T14 |
| 39 | `cargo xtask compat-yaml` refuses a `--version` that is not semver (added by T13; the plan does not ask for it) | `xtask/src/compat_yaml.rs` | T13 |
| 40 | T12 on Sonnet (D19); the cuts of batch 06 (D20): proactive reconnect = read timeout below the idle limit, live test compiled but never run here, .NET builds only on a copy of `api/` | `tasks/batch-06.md` | PM |
| 41 | The PM has T14's OPEN list only as far as it is marked in code (rows 36–38). Any further point of T14's report is added at the commit review | `plodo-legacy/src/lib.rs` | PM |

| 42 | The marker rule for a stream the client ended itself: no marker, reconnect at once; marker only if that connect fails (D22). Built by T57 | `plodo-core/src/machine.rs:417`, `plodo-api/tests/soak.rs:375` | T19 (question), PM |
| 43 | OPEN: an `app-update.yml.disabled` already lies next to a live `app-update.yml` (old app reinstalled): the old `.disabled` is kept and the live file is renamed to the first free `.disabled.N`. The plan is silent | `plodo-legacy/src/loop_breaker.rs:184` | T47 |
| 44 | OPEN: the two font families are pinned by a commit of their upstream repositories, not by a release tag (none fits) | `presenter/assets/manifest.json` | T12 |
| 45 | OPEN, **before any release**: the copyright lines for Font Awesome and Twemoji in the notices were written from memory, not copied from the upstream files. To be checked against upstream (no network use was planned for it) **Update 2026-12-20 (T66):** checked against the upstream files. Left for the **owner**: the attribution sentences for Twemoji and Font Awesome are not the wording of the upstream LICENSE files; keep ours or take theirs. | `presenter/THIRD_PARTY_NOTICES.md` | T12 |
| 46 | OPEN, **owner**: the brand files (logo, illustration) are listed under the project's AGPL licence. Only the owner can confirm that they are his to license so | `presenter/assets/brand/`, `THIRD_PARTY_NOTICES.md` | T12 |
| 47 | **owner**: four findings about `api/`, which agents must not change (D25, rows API-F1 to API-F4): the API cannot start without `AddApiVersioning`; the swagger XML file is not generated; `Program` is internal; query auth reads `PathBase`. The drift guard and the SSE contract tests run on a patched copy | `presenter/contract/README.md:35-41`, `contract/prepare-api-copy.sh` | T17 |
| 48 | The PM enabled the Rune lines and added `plodo-legacy` in `presenter/Cargo.toml`; the channel rule goes to `plodo-core`; `xtask manifest` is written without Rune and checked against the real verifier in T44 (D23) | `presenter/Cargo.toml`, `tasks/batch-08.md` | PM |
| 49 | The Electron baseline has never been started: no display here. Its first start is the operator's (10 minutes, runbook) | `presenter/spikes/electron-baseline/README.md` | T23 |
| 50 | The three workflows have guarded placeholder steps for tests that come with T33, T34 and T36; no workflow has run, because nothing is pushed **Update 2026-12-20 (T16b):** the guarded steps have their commands; still no workflow has run. | `.github/workflows/presenter-*.yml` | T16 |
| 51 | The Windows side of the loop breaker and of the Desktop-link lookup (shortcut files, known folders) is not written: T27 tries it with rune-update's helpers, the rest is T58 on a Windows runner (D23) | `plodo-legacy/src/loop_breaker.rs:20` | T47, PM |
| 52 | **owner**: nothing is committed. `presenter/` and `.github/workflows/` are untracked files in the worktree: ten batches of work by now. Say the word and the PM commits batch by batch on `rust-presenter` (no push). Nothing waits for it, but nothing protects the work either | worktree `slot-1` | PM |
| 53 | Disk, no longer a question for batch 10: 26 GB are free after cleaning both targets, and each wave starts from a cleaned target (D28). Still true: the space of other projects (D12: `/srv/dev/cargo-targets/default` 4.2 GB, `/srv/dev/tmp/b*` and `v*`, 125 GB) is the owner's to free; it would make the cleaning between waves unnecessary | `/srv/dev` | PM |
| 54 | Gate, P1.7: the third way to get topmost back (raw window handle) cannot be tried. `OverlayHandle` has no raw-handle accessor at the pinned rev. P1.7 is judged on `hide`+`show` and `set_macos_level` alone | `presenter/spikes/p1-overlay/`, `gate-runbook.md` (T61) | T24 |
| 55 | Shell, three differences from the plan's sketch, kept as Rune has them: tray created in `main` before `run()`; window origin computed inside `AppHandle::update`; `on_reopen` reads the app handle from a `static` (D26) | `spikes/p2-shell/`, `plodo-app/src/main.rs` | T25, T40 |
| 56 | The spikes and `frame-check` take their output file as `--out=<file>`: a bare `--out` is Rune's own flag. The runbook's commands must be written so (T61) | `spikes/p3-sprites/README.md` | T26 |
| 57 | P4 spike: the macOS branch has never been compiled (no target here) and `release.sh` has never been run (`bash -n` only). Both are first done by the operator or a macOS runner | `spikes/p4-update/` | T27 |
| 58 | OPEN: the Public Desktop folder is taken as `%PUBLIC%\Desktop`; rune-update has no helper for the known folder. Wrong on a PC where that folder was moved. Settled in T58 on Windows | `spikes/p4-update/src/win.rs`, `plodo-app/src/win.rs` | T27 |
| 59 | OPEN: the stat card's corner radius has no token (the plan says "measure", 0–2 px). T31c took 2 px: `06-visual-style.md` says 4 px, Bulma 0.7.5 gives a card none, the screenshot shows near-square corners. The owner's eye decides in S6-human | `plodo-ui/src/components/stat_card.rs:19` | T30, T31c |
| 60 | The tray icon is a placeholder disc: the brand folder holds only SVG. T60 (batch-12) draws a white "p" on `#1B1464` from the logo's shapes and renders it; a black template image for the macOS menu bar is not made. OPEN in `origin_for`: the window size used for the placement is the content size, without the OS frame **Update 2026-12-20 (T60):** the icon is drawn and rendered; the template image is still not made (FU-tray-template). | `plodo-app/assets/tray.png`, `plodo-app/src/main.rs` | T40 |
| 61 | `plodo-app` becomes a library with a thin binary; one `dispatch` routes effects to registered handlers; screens get the dispatch as a function pointer; components take ready elements for icons (D27) | `tasks/batch-10.md` | PM |
| 62 | Disk rule for batches 10 and 11: cleaned target and 20 GB free at the start of a wave, target warmed by the PM, a list of allowed cargo commands in every brief, whole-workspace run only by the PM (D28) | `tasks/batch-10.md` | PM |
| 63 | The open flag of the display select is a thread-local in `plodo-ui`, not a field of `State` (D30): view state of one UI thread. T37 closes it when its screen is not shown | `plodo-ui/src/screens/mod.rs:44-49` | T32, PM |
| 64 | OPEN: texts with no source in the old app: the notice's button "Dismiss", the heading "Credits" over the attributions, the label "Reactions"; the attribution wording is that of `THIRD_PARTY_NOTICES.md` | `plodo-ui/src/screens/mod.rs:35`, `screens/settings.rs:16`, `screens/` | T32 |
| 65 | The pill shows `Pill::label()` of `plodo-core` (plan B9: "Connecting…", "Reconnecting in Ns"), not the old app's "Connecting..."; its accessible name has no seconds (D30). Until T37 the UI still has its own texts. OPEN: both not-connected states take the danger fill (the old app has one such state) | `plodo-core/src/machine.rs:92`, `plodo-ui/src/components/pill.rs:11-19` | T31a, PM |
| 66 | Saving: writes go through a worker thread with a minimum interval; when the OS credential store fails the token is kept in memory (`FallbackStore`) and the session does not survive a restart. The real OS store has never been touched here. `flush()` is called by nobody until T62 | `plodo-app/src/persist.rs:104,328,439` | T41 |
| 67 | OPEN: log file `logs/plodo.log` under the data folder, 1 MiB limit (the plan says only "file logging"); a token is recognised as three base64url parts of 8 or more characters joined by dots; after a recovered panic the user sees Rune's built-in fallback screen ("Reload", "Copy details"), which has no "Report issue" link | `plodo-app/src/log.rs:19,27,163` | T43 |
| 68 | The overlay keeps its own list of sprites (model, two `Live` values and a key each) and applies the cap of 400 and the cull itself, with `plodo-core`'s `pose()` as the only motion source. The `overlay-burst` scene has no burst until T33 | `plodo-ui/src/overlay.rs:20-36`, `plodo-app/src/scenes.rs:76` | T36, T40 |
| 69 | OPEN: 20 measured values of the components are private constants, not theme tokens (Bulma 0.7.5 paddings and icon gaps, square button width 70 px, select arrow area, switch track unit, sparkline height 50 px, `.subtitle-unit` size). Not drawn at this Rune rev: the select's hover border; the switch's focus glow is a ring. All are for the owner's eye in S6-human | `plodo-ui/src/components/*.rs` (`grep -n 'OPEN:'`) | T31a, T31b, T31c |
| 70 | Batch 11 is cut anew: T62 joins the view first, T33 keeps scenes and snapshots, T60 moves to the closing round; the tray hooks and the overlay's `attach` line are the two seams between the waves (D31, D32) | `tasks/batch-11.md` | PM |
| 71 | OPEN until batch-12: the net thread is not told to stop at quit (the process ends); the net stop comes with T65; `Check for updates` works since T44; the binary's own `--trace` run is unchecked until T16b **Closed 2026-12-20:** T65 stops the net thread at quit; T16b checks the binary's `--trace`. | `plodo-app/src/app.rs:190` | PM |
| 72 | Colour follows the theme tokens (the old app's SCSS), not the screenshots, whose three brand colours are shifted by the capture (`#00D972`, `#240062`, `#39218F`); geometry follows the screenshots (D34). If the owner knows the screenshots to be right, three tokens change | `plodo-ui/src/theme.rs`, `presenter/snapshots/README.md` | PM |
| 73 | **owner**: the update signing key. `PUBLIC_KEY_HEX` is empty, so a signed `latest.json` cannot be checked and updates go through the API fallback only. The owner makes the Ed25519 key pair (`cargo xtask manifest` has the command), keeps the private half in the protected release environment and gives the public half for the constant | `plodo-app/src/update.rs:50,1076` | T44 |
| 74 | `make_platform` of the updater for macOS and Windows has never been compiled: the Windows one is checked by the PM with `--target x86_64-pc-windows-gnu`, the macOS one first on a runner **Update 2026-12-20:** the Windows check failed before reaching our code: `aws-lc-sys` needs `x86_64-w64-mingw32-gcc`, absent here. `plodo-core`, `plodo-ui` and `plodo-legacy` check clean for Windows; `plodo-api` and `plodo-app` are unchecked for Windows and macOS (FU-win-check). | `plodo-app/src/update.rs` | T44 |
| 75 | The lower sprite cap for the CPU painter (`CPU_PAINTER_CAP`, 100) is never applied: Rune does not tell the app which painter runs at the pinned rev, so `cap_for` always gets "unknown" and takes 400. Settled with S2b and OV-nogpu (a question for upstream) | `plodo-app/src/overlay_wire.rs:182` | T45 |
| 76 | The Reconnect button shows whenever a session exists and reconnects also from an open stream (plan line 110, B9); batch 11 built "only while reconnecting" from a wrong brief. Changed in batch-12 (T65, T64) **Done 2026-12-20** (T65, T64). | `plodo-core/src/machine.rs:469`, `plodo-ui/src/components/pill.rs` | PM |
| 77 | The four links keep the old app's places (Open issue and GitHub on Settings, PayPal and plodo.io on Setup); Open issue looks like a button and has the role `link`, as the plan's table says. Rune names four roles its own way in the tree (tab-list, combo-box, menu-item, default-button): accepted, the test maps them | `plodo-ui/src/screens/`, `plodo-app/tests/tree.rs` | T34, PM |
| 78 | The `*.boxes.json` files (rectangles measured in the two screenshots) are INFERRED: measured by an agent, flat edges exactly, text boxes by estimate. T64 may correct an estimate with proof. The owner's look at the side-by-side sheets (M3-x1) is the acceptance | `presenter/snapshots/reference/` | T33 |
| 79 | T66 fetches the upstream licence files (public, GET only) to settle row 45; it is the only task of the project that uses the network beyond cargo | `tasks/batch-12.md` | PM |
| 80 | Sweep of 2026-12-20 (`// OPEN:` 43 lines, `INFERRED:` 5, `#[ignore]` 2 in `presenter/crates` and `xtask`). All have a row above except these five, recorded here: the switch thumb slide of about 150 ms is unverified (`theme.rs:177`); the overlay's fade is a linear in-and-out curve under the plan's 600 ms cap (`plodo-ui/src/overlay.rs:31`); `Display.size` is taken as physical pixels, on macOS Rune may report points (`overlay_wire.rs:240`, seen first in P1.5); the column headings RATE and TOTAL are the template's (`stat_card.rs:37`); the ring width `0.125em`, the select's placeholder colour and the open list's minimum width (`dropdown.rs:17`, `select.rs:23,26`; part of row 69). The two `#[ignore]` are meant: the live test against the real server (`plodo-api/tests/live.rs:24`, M1-x3) and the sheet writer (`plodo-app/tests/snapshots.rs:568`) | as named | PM |
| 81 | `KNOWN_DIFFERENCES` keeps 9 entries after T64. Seven (`setup-3`: tabs, content, slot0 to slot2, reset, start) are 2.3 to 2.9 px off for one reason: the screenshot of Setup has its top 2.3 px cut off (the tab bar is 52.3 px by the old CSS, 50 px in that picture, 51 px in the other); no offset was added to hit a number. Two (`session-live`: select trigger and its text) are 10.7 and 12.0 px off: the select is narrower than in the screenshot. The first reason needs the owner's eye, the second is a UI difference still to fix (FU-visual) | `plodo-app/tests/snapshots.rs:38` | T64 |
| 82 | Three visual gaps that no test checked (T64's report): the play icon of Start session was 16 px where the old app has 22 px; the trend arrow lacked the old `margin-left: -1rem`; the select's chevron was not compared. **Fixed 2026-12-20 (FU-visual)**, each from the old CSS and Buefy's sources: play glyph 22 px in the `1.5em` icon box of a button (new box `setup-start-icon`, ink equal to the screenshot's); the arrow takes no room (`.trend`, unit test; no reference picture has one, so its look is unchecked); the select arrow is Bulma's CSS arrow drawn as SVG (new box `session-select-arrow`). Side effect, open: Start is 205.1 px wide against the screenshot's 200 px (the ink agrees; Rune's label box is wider), so its x edges are 2.5 px off inside the existing `setup-start` entry | `plodo-ui/src/components/{button,stat_card,select,icon}.rs`, `snapshots.rs:38` | T64, FU-visual |
| 83 | Seen by the PM on `snapshots/review/scenes-382x674.png` (2026-12-20), checked against the old CSS 2026-12-20 (FU-visual): in `setup-empty` the third placeholder slot wraps under the first two and lies under the Start session button; in `session-reconnecting` the "votes may be missing" lines make the third card run under the footer; on Settings the Credits text is cut by the footer (it may scroll). Row FU-visual; the owner's look at the sheets (M3-x1) decides. Result: the wrapped third slot was a bug (the slot row was not as wide as its container; fixed, tests added); the third card under the footer and the cut Credits are the scroll view of `MainLayout.vue` (`overflow-y: auto`), not overlaps: nothing changed, a test checks the scroll range reaches the last line | `presenter/snapshots/review/` | PM |
| 84 | T67 (wave 12b): the `app_tick` test had a wrong premise and was corrected (the scene pre-feeds the sample clock). Left as is: `Intent::Sample` can step `state.clock` backwards after a scene is posed. Harmless (only posed scenes), logged as FU-state-clock | `plodo-app/src/scenes.rs`, `plodo-core/src/app/mod.rs` | T67 |
| 85 | The overlay's `poll` clock follows wall time, not the trace's t: a trace run is right today because the scene fixes its seed and start, but the two clocks are not one. FU-clock | `plodo-app/src/overlay_wire.rs` | T16b |
| 86 | Gate runbook, closing round: the PM filled every command placeholder from the spikes' READMEs and removed the third way of "If P1 fails" (it contradicted row 54). **owner:** P1.4a step 4 named "raw AppKit calls" as the last route before "OS limit"; that route cannot be tried at this Rune rev, so the runbook now says: write the defect, the owner decides whether it is an OS limit or a Rune defect | `gate-runbook.md` 3.1 | PM |
| 87 | First run on macOS (Apple Silicon, 2026-12-20), live, against `plodo-mock --demo-votes 2`: the first CI run (`presenter-ci`) failed on all three OSes for test reasons, not compile errors (macOS: the tray test asserted a bad PNG is rejected, but the macOS branch ignores its input; Ubuntu: `/srv/dev/tmp` fallbacks; a log-sink test race). Fixed in commit 9911cd3. The macOS-only code (`tray.rs`, the update spike's `make_platform`) compiled. **Still open:** Windows: the `plodo-app` lib test binary dies at load with `STATUS_ENTRYPOINT_NOT_FOUND` (0xc0000139); not reproduced, cause unknown (candidates: a DLL import the runner lacks, or a missing app manifest) | CI run 50618593112 | PM |
| 88 | Live on macOS, verified by screenshots and synthesized clicks: tray opens the window; Setup (three slot pickers, reset, Start); Session (votes, sparklines, trend arrows, End session, session resumes after an app restart); Settings; the celebration overlay draws above other apps and the menu bar and clicks pass through it; celebration off stops it; copy session ID fills the clipboard; Escape closes a menu; the footer reconnect state with backoff ("Reconnecting in 2s", then 16s) and "votes may be missing" on every card. **Not tested:** the tray menu items (Toggle, Update, Quit: the tray icon was not findable in a crowded menu bar), open-in-browser, unselecting a chosen slot, Credits scroll, window resize (the window is not resizable now), click-outside to close a menu, a second display, Keynote/PowerPoint (gate P1) | this session | PM |
| 89 | Two menus painted under later siblings (the third slot's emoji picker under Start and the footnote, cut off by the footer; the Screen select under the "Show celebration" switch). Cause: an anchored overlay draws in tree order and was mounted inside the screen. Fix: `screens::lift` hands open menus to `root`, which mounts them last (`dropdown`/`select_with`); `select` keeps its old shape. Checked live for both | `plodo-ui/src/screens/mod.rs`, `components/select.rs` | PM |
| 90 | **Open, for the owner:** (a) FIXED: the trend arrow touched the rate digits because a margin setter in `stat_card.rs` replaced the one before it, dropping 17 px between the emoji and the RATE column (7 px against 24 px in the old screenshot). The gap now matches the screenshot (RATE at x 101 against 100). No scene uses a trend, so no test saw it; the arrow itself still follows the old CSS. (b) the Screen select shows physical pixels (`Primary (2940x1912)` on a 1470x956 pt screen): this is B15 and intended. (c) the emoji picker is a wide white box with only an emoji at its left edge, and its first row touches the tab divider when eight emoji are listed; not compared with the old `b-dropdown` | `stat_card.rs`, `dropdown.rs` | owner |
| 91 | UI zoom (D39): the macOS window is 354x634 at zoom 0.886. The reference-parity test draws at zoom 1.0 through the `PLODO_UI_ZOOM` override (`view::ZOOM_ENV`) on every platform, so it still compares with the old app's 11 pt screenshots and passes on macOS with the same 9 known differences. Earlier CI failures of that test on Linux and Windows (select 11.7 px narrower, End session 2.4 px) came from the abandoned width-driven zoom, not from the current code. Open on Windows: `snapshots_same_scene_twice_gives_the_same_picture` failed once (two runs differ), probably also the zoom feedback; recheck on the next CI run | `presenter/crates/plodo-app/src/view.rs` | owner |
| 92 | Windows CI, first full run of `plodo-app` tests (run 50633679516): they start now (the manifest fix of Owner review 87 worked), but the two snapshot tests that read pixels failed: the headless render came out mostly blank ("nothing drawn" in the title, subtitle, illustration and footer boxes, the slot fill as background grey) and two renders of one scene differed. Believed cause: the runner has only a software Direct3D adapter and Rune picks the GPU path for the headless snapshot. Tried, UNVERIFIED on Windows: the snapshot harness sets `RUNE_CPU_FIRST=only` on Windows (the CPU painter, as on Linux); on macOS the same tests pass with that variable set. Check on the next CI run; if it still fails, the headless Windows render needs a look on a Windows machine | `presenter/crates/plodo-app/tests/snapshots.rs` | PM |
| 93 | D40, what is verified and what is not. **Verified live on macOS 27 (Apple M2), against the stub:** real Liquid Glass bars and window material in dark appearance (the system switched to dark at about 16:00; the light look was checked live earlier in the session, before the glass was final), the session, setup, picker and Settings screens, native emoji in slots, cards, picker and overlay, the new motion with tilt, content scrolling clipped between the bars, the sparkline and logo in dark. **Verified headless (the fallback look of Windows and Linux):** light and dark, Twemoji. **Not verified:** Windows (no machine: in-window fallback only; Acrylic off), Reduce Transparency and Increase Contrast live, light appearance live with the final glass, hover and pressed states, Linux. The snapshot suite checks that no label overlaps another or leaves the window at six window sizes | `presenter/crates/plodo-ui`, `plodo-app/tests/snapshots.rs` | PM |
| 94 | Overlay cost measured (release build, Apple M2, 8 cores; see `09-spike-results.md`): idle with the overlay hidden 0 % CPU; the live window alone 4.5 % and 114 MB; with the overlay animating about 16 % and 152 MB at about 25 emoji in flight, so the overlay adds about 11 % of a core and 38 MB while emoji fly. The fixed part is Rune's per-frame loop on a full-screen surface (about 8 %), not the sprites (about 0.03 % each) and not the area; Rune presents at the display rate whatever the overlay does (updating the live values at 20 or 30 Hz changed nothing) and ignores frame caps for overlays. What saves resources: the adaptive limit (`plodo_core::throttle`), and the overlay hides itself 3 s after the last frame (idle memory 38 MB instead of 60) and comes back with the next spawn. A smaller overlay window would save memory (94, 69, 52 MB at 100, 65, 40 % of the width) but the particles start relative to the whole screen | `plodo-app/src/overlay_wire.rs` | owner |
| 95 | Development quirk: every rebuilt `plodo` binary has a new code signature, so macOS asks for the login keychain password the first time it reads the stored session token. The session flow of this day was driven by declining that prompt (never by entering the password or choosing Always Allow); the app then starts without the saved token | none | PM |

## Counts

See the end of the file (`## Counts per class`), regenerated with the command given there.

---

## A. Owner questions (§16, lines 1112–1128)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| Q1 | May a fired trigger T1–T4 switch to GPUI without a new round? Then Slint, Tauri or stop? | M0a | — | HUMAN-BLOCKED | HUMAN | open-human | Owner writes yes/no. Needed before the gate decision, not before gate start |
| Q2 | Schedule Linux milestone M9? | M9 | — | DO-HERE | PM | default | Default: not scheduled, code stays portable |
| Q3 | Mac App Store and Microsoft Store listings still wanted? | M6 | — | HUMAN-BLOCKED | HUMAN | open-human | Owner answers. Until then: direct download only, MSIX built but not submitted |
| Q4 | Signing assets valid (Key Vault cert, Developer ID team BDGTWK6TNS, notary key)? Who has write access, which old tokens exist? | M0a | — | HUMAN-BLOCKED | HUMAN | open-human | Owner answers; "not yet" is valid and moves S5b to M6 |
| Q5 | Are prod and QA meant to run? Which revision is deployed? Who redeploys? | G0 | — | HUMAN-BLOCKED | HUMAN | open-human | Owner answers G0.1 in writing |
| Q6 | Any §6.2 bug that must stay bug-compatible? | M1 | — | DO-HERE | PM | default | Default: fix all as listed |
| Q7 | Fixed-size window and light theme only acceptable? | M3 | — | DO-HERE | PM | default | Default: yes |
| Q8 | Automatic update check at launch (notify only)? | M6 | — | DO-HERE | PM | default | Default: automatic, notify only, never during a session |
| Q9 | Backend recommendations §6.3 later? | — | — | DO-HERE | PM | default | Default: tracked separately, `/api` untouched |
| Q10 | Legacy hand-over wanted? Second release approver? May `larsbaunwall/plodo-beta` be created? | M7 | P4.4, M7 | HUMAN-BLOCKED | HUMAN | open-human | Owner names the second approver (or accepts a 24 h timer) and creates or approves the beta repo. Hand-over default: wanted if P4.4 and M7 show it is safe |
| Q11 | Gate hardware: Apple Silicon Mac and Windows 11 PC with external displays, PowerPoint, Keynote, a no-GPU Windows VM, and a person at the screens | M0a | — | HUMAN-BLOCKED | HUMAN | open-human | Owner provides machines (or remote access) and an operator. An Intel Mac is wanted for S5a-rest and M7 |

## B. Gate G0, backend (lines 954–965)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| G0.1 | Confirm that prod and QA are meant to run and that Azure is paid | G0 | Q5 | HUMAN-BLOCKED | HUMAN | open-human | Written answer from the owner |
| G0.2 | Identify the deployed revision per host | G0 | G0.1 | HUMAN-BLOCKED | HUMAN | open-human | Owner (Azure access) records the revision per host in `09-spike-results.md` |
| G0.3 | Redeploy QA at net8 plus the `Request.Path` fix; both round trips pass | G0 | G0.2, API-F1, API-F2 | HUMAN-BLOCKED | HUMAN | open-human | Note 2026-12-20 (T17): `api/` as it is does not start (API-F1, API-F2), so the redeploy needs those two fixes too. Owner approves and deploys; `/health` 200; create → join → vote → SSE → delete with header auth and with query auth. The fix touches `/api`, which agents must not modify |
| G0.4 | Decide prod: now or with 2.0, and under which rule | G0 | G0.3 | HUMAN-BLOCKED | HUMAN | open-human | Owner records the decision; M8 depends on it |
| API-F1 | Finding: `Program.cs` never calls `AddApiVersioning`, so the API in `api/` does not start (Lamar: no registration for `IApiVersionDescriptionProvider`) | G0 | — | HUMAN-BLOCKED | HUMAN | open-human | Owner decides and fixes in `api/` (agents must not). The patch that works is in `presenter/contract/prepare-api-copy.sh` |
| API-F2 | Finding: the swagger setup includes `plodo.Backend.API.xml`, which the csproj does not generate: start throws FileNotFound | G0 | — | HUMAN-BLOCKED | HUMAN | open-human | Owner: `GenerateDocumentationFile` in the csproj (as the build copy has it) |
| API-F3 | Finding: `Program` is internal, so a test host (`WebApplicationFactory<Program>`) cannot reach it | — | — | HUMAN-BLOCKED | HUMAN | open-human | Owner: `public partial class Program { }` if `SseContract.Tests` is to run on the unpatched API; else the copy's patch stays |
| API-F4 | Finding: query auth for `/session-stream` tests `Request.PathBase` (always empty) instead of `Request.Path`, so `?access_token=` is never read. This is the fix G0.3 names; a known-finding test documents it | G0 | — | HUMAN-BLOCKED | HUMAN | open-human | Owner fixes with G0.3. The Rust client sends the header only (B13) and does not depend on it |
| G0-STUB | Local stub server speaking the 03 wire contract (replaces G0 for development) | M1 | T01 | DO-HERE | S | done 2026-12-20 (T03): 10 integration tests, smoke.sh; INFERRED points in the crate README | `cargo test -p plodo-mock`; `crates/plodo-mock/smoke.sh` round trip with curl |
| G0-STUB2 | Stub fault injection, two listeners (REST and stream on different ports), demo vote generator | M1 | T03 | DO-HERE | S | done 2026-12-20 (T08): 23 tests in the crate (13 in `faults`); `/__stub/*` control API, `--stream-port`, `--demo-votes`; INFERRED points in Owner review 11 | `cargo test -p plodo-mock --test faults` |

## C. M0a proof gate (lines 967–994) and its preparation

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| RUNE-L0 | Pinned Rune rev on Linux: `cargo check`, headless `--snap` and `--tree`, local mirror, licence check | M0a | — | DO-HERE | S | done 2026-12-20 (T04): outcome A, CPU painter (no Vulkan here) | Commands and results in `09-spike-results.md` §L0; decision rule 5 above |
| RUNE-MIRROR | Push the mirror to `larsbaunwall/rune-mirror` (R1, §4.1) | M0a | RUNE-L0 | HUMAN-BLOCKED | HUMAN | open-human | Owner creates the GitHub repo and pushes `/srv/dev/repos/rune-mirror.git` (347 MB, made by T04 on 2026-12-20) |
| SPK-WS | Spikes workspace `presenter/spikes/` with one `target/`: Rune pin in one place, `rune-linux-check` moved in, empty members for P1–P4 and `frame-check` (D9 rule 2) | M0a | RUNE-L0 | DO-HERE | H | done 2026-12-20 (T56): six members, one `target/` (155 MB after `cargo check`); the five new members are empty crates | In `presenter/spikes`: `cargo check --workspace`; `du -sh target` |
| PREP-1 | Scratch GitHub repo for P4, publishing normal releases | M0a | Q11 | HUMAN-BLOCKED | HUMAN | open-human | Owner creates the scratch repo and gives a token scoped to it |
| PREP-2 | Windows VM snapshots with 1.0.1 and 0.7.3 installed, Desktop shortcut and taskbar pin (with the R5-1 procedure) | M0a | Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator follows `gate-runbook.md` (T28): install with networking off, end from Task Manager, edit `app-update.yml`, check the version, then snapshot |
| PREP-3 | Electron 8.2.5 baseline app: overlay window flags, Two.js loop, sprite count 100–400, rAF timestamps to a file | M0a | — | PARTIAL | S | here half done 2026-12-20 (T23): app, README and unit test written; never started (no display, no `xvfb-run`): the first start is the operator's (Owner review 49) | Here: `npm ci` and a start under `xvfb-run` that writes the timestamp file. Human: the 10-minute start check on the gate Mac and PC |
| PREP-4 | Gate runbook and result tables for the operator | M0a | — | DO-HERE | S | done 2026-12-20 (T28): `gate-runbook.md`, 402 lines, 22 criterion ids; seven OPEN questions in Owner review 22–28 | PM review against lines 967–994; every criterion has a row |
| SPK-P1 | Spike binary: `App::overlay` full screen, click-through, no keys, level, display target | M0a | RUNE-L0 | PARTIAL | S | here half done 2026-12-20 (T24): spike written, `cargo check` passes; the third way of P1.7 (raw handle) cannot be built: `OverlayHandle` has no raw-handle accessor (Owner review 54) | Here: `cargo check` (and a headless snap if possible). Final: P1.x on hardware |
| P1.1 | Overlay per-pixel transparent at 100 % and 150 % | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator runs the spike on Mac and PC, records a screenshot per case |
| P1.2 | Click-through and hover under the overlay | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator clicks a button under the overlay on both OSes |
| P1.3 | No activation, not in alt-tab, taskbar or Dock | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator checks with PowerPoint and Keynote in focus |
| P1.4 | Above a running slideshow wherever the Electron baseline is | M0a | SPK-P1, PREP-3, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator runs spike and baseline side by side; advance by click and key, switch away and back |
| P1.4a | macOS: above a slideshow in its own full-screen Space (absolute) | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, Keynote and PowerPoint full screen on the Mac |
| P1.5 | Overlay on the external display while presenter view is on the built-in one | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| P1.6 | `capabilities()` reports what was observed | M0a | SPK-P1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator copies the spike's printed report next to the observations |
| P1.7 | One documented way to get topmost back | M0a | P1.4 | HUMAN-BLOCKED | HUMAN | open-human | Operator tries `hide`+`show`, then `set_macos_level`. The raw-handle way does not exist at this Rune rev (T24, Owner review 54): if the first two fail, P1.7 fails |
| SPK-P2 | Spike binary: tray with four-item menu, keep_running, accessory, close hides, on_reopen, single_instance | M0a | RUNE-L0 | PARTIAL | S | here half done 2026-12-20 (T25): spike written, `cargo check` passes; three differences between the plan's sketch and Rune (D26, Owner review 55) | Here: `cargo check`. Final: P2.x on hardware |
| P2.1 | Tray icon and menu; left click Activate, right click menu | M0a | SPK-P2, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes; macOS behaviour written down |
| P2.2 | `Tray::rect()` returns a rectangle; window opens anchored to it | M0a | SPK-P2, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| P2.3 | Close hides, app keeps running, Quit exits cleanly | M0a | SPK-P2, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| P2.4 | No Dock icon on macOS | M0a | SPK-P2, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, Mac |
| P2.5 | Second launch raises the first instance (installed exe on Windows, bundled `.app` on macOS) | M0a | SPK-P2, SPK-P4, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| SPK-P3 | Spike binary: §7.3 sprite view on `Live` values, counts 100–400, timestamp per drawn frame, `surface_stats` log | M0a | RUNE-L0, T12 | PARTIAL | S | here half done 2026-12-20 (T26): spike, headless position test, `frame-check`; the output file is given as `--out=<file>` (Owner review 56) | Here: `cargo check`, headless trace of positions. Final: P3.x on hardware |
| P3.1 | `N_rune` and `N_base` under the one protocol (T2 input) | M0a | SPK-P3, PREP-3, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator runs seven counts per app per machine; `tools/frame-check` (T26) turns the timestamp files into pass/fail |
| P3.2 | Zero presents when idle over 10 s | M0a | SPK-P3, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator reads the totals delta the spike prints |
| P3.3 | Twemoji looks like the reference at 72 pt | M0a | SPK-P3, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator compares with `artwork/screenshots/Session.png` |
| P3.4 | Windows VM without GPU: app starts, overlay ≥ 30 frames/s with 50 sprites at 1080p or detected as too slow | M0a | SPK-P3, PREP-2 | HUMAN-BLOCKED | HUMAN | open-human | Operator on the VM |
| SPK-P4 | Spike app with the §4.2 entry code (`product_spec()` in installer and update entry, minimal argument shim), bundle and update wiring | M0a | RUNE-L0, R5-2, R5-3 | PARTIAL | S | here half done 2026-12-20 (T27): entry code with `product_spec()`, shim, update wiring, Windows `LegacyEnv` and `LoopEnv` without `unsafe`; the macOS branch was never compiled and `release.sh` never run (Owner review 57) | Here: `cargo check`, unit test of the shim's argument mapping. Final: P4.x on hardware |
| P4.1 | Install: `win-setup` into `…\Programs\plodo-presenter`, old folder untouched, no `plodo://` key; dmg opens | M0a | SPK-P4, PREP-2 | HUMAN-BLOCKED | HUMAN | open-human | Operator on the VM snapshots and the Mac |
| P4.2 | Publish N and N+1 with a signed `latest.json` | M0a | SPK-P4, PREP-1 | HUMAN-BLOCKED | HUMAN | open-human | Operator runs the release script against the scratch repo |
| P4.3 | N finds, verifies, applies and relaunches as N+1; flipped byte refused; no `plodo` class key after the update | M0a | P4.2 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| P4.4 | Legacy hand-over, Rune-dependent half: 1.0.1 manual and 0.7.3 unattended; plus R5-6 Desktop link rule | M0a | P4.2, PREP-2 | HUMAN-BLOCKED | HUMAN | open-human | Operator on the two VM snapshots, records downloads and the exact arguments |
| P4.5 | Signed output (only with Q4 credentials) | M0a | Q4 | HUMAN-BLOCKED | HUMAN | open-human | Owner supplies credentials; otherwise "not run", stays in M6 |
| GATE | Gate decision recorded (go, go with notes, owner's call, flip) | M0a | P1–P4, Q1 | HUMAN-BLOCKED | HUMAN | open-human | Owner signs the decision in `09-spike-results.md`; the PM prepares the T3 sums `R` and `G` |
| T-RULES | T1–T5 trigger bookkeeping: every defect written with what, where, which build | M0a | — | DO-HERE | PM | ongoing (table exists since T04, empty; T5 checked 2026-12-20: repo fetchable, MIT) | `09-spike-results.md` has a "Defects" table; T5 is checked by T04 and by each nightly canary |

## D. M0b spikes (lines 996–1009)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| S1b | Slideshow depth: clicker, browser full screen, Teams or Zoom share, re-assert topmost, unplug display | M0b | GATE | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes, one row per case |
| S2b | No-GPU thresholds on the Windows VM at 1080p and 4K | M0b | GATE | HUMAN-BLOCKED | HUMAN | open-human | Operator on the VM; §8.1 thresholds written down |
| S3-local | SSE and REST client against the stub: silent gaps of 5, 10 and 20 minutes (paused clock), drop, 401, recovery under 5 s, gap marker | M0b | T11, T08 | DO-HERE | S | done 2026-12-20 (T19): `soak.rs` (gaps of 5, 10, 20 min under a paused clock, drop, recovery, gap marker); read timeout reachable from the driver, 80 % helper; marker rule D22 follows in T57 | `cargo test -p plodo-api --test soak` |
| S3 | SSE and REST against the deployed hosts: header against query auth, idle-close time, keep-alive bytes | M0b | G0.3 | HUMAN-BLOCKED | HUMAN | open-human | After G0.3 the owner runs `cargo test -p plodo-api --features live -- --ignored` and the soak binary against QA; timeouts are then set from the measurement |
| S5a-msix | `msix` bundle | M0b | GATE | HUMAN-BLOCKED | HUMAN | open-human | Operator on Windows: `rune bundle --format msix`, install by sideload |
| S5a-univ | Universal macOS binary by `lipo` and `--bin-path` | M0b | GATE | HUMAN-BLOCKED | HUMAN | open-human | Operator on the Mac |
| S5a-inv | Full legacy inventory of 1.0.1 and 0.7.3 installs, including what the old uninstaller removes | M0b | PREP-2 | HUMAN-BLOCKED | HUMAN | open-human | Operator on the VM snapshots, written to `09-spike-results.md` |
| S5a-loop | Loop breaker and full argument shim, first version (§11.6) | M0b | T14 | PARTIAL | S | shim half done 2026-12-20 (T14); loop-breaker logic done 2026-12-20 (T47; Owner review 43); the Windows side (shortcut files, known folders) is open: PKG-loop-win | Here: unit tests of the decision logic, `cargo check --target x86_64-pc-windows-gnu` if the target installs. Final: the no-loop pass rule on the VMs |
| S5a-beta | Beta channel: beta.1 → beta.2 through `StaticJsonFeed` with identity "beta"; a stable build refuses it | M0b | T52, Q10 | PARTIAL | S | rule done 2026-12-20 (T52); manifest identity against a local server with the real verifier written (T44); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20) | Here: manifest identity test against a local HTTP server. Final: real cycle from a scratch `-beta` repo on both OSes |
| S5a-macarch | Which zip 1.0.1 picks on Apple Silicon and Intel | M0b | PREP-1, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator on both Macs with `app-update.yml` pointed at the scratch repo |
| S5b | Signing and notarization | M0b/M6 | Q4 | HUMAN-BLOCKED | HUMAN | open-human | Owner supplies Key Vault and Apple credentials; signed N → N+1 |
| S6-auto | Look, automated half: Setup scene with tokens and Quicksand, `--snap` against `start-session.png`, boxes, flat colours, SSIM | M0b | RUNE-L0, T30–T33 | DO-HERE | S | done 2026-12-20 (T33 harness, T33b compile and sheets, T64 fixes): `--test snapshots` passes in the final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b; 9 entries left in `KNOWN_DIFFERENCES`, all with their reason (Owner review 81); 3 visual gaps are not checked by the test (Owner review 82, row FU-visual) | `cargo test -p plodo-app --test snapshots` with the §10.3 metric |
| S6-human | Look, human half: reviewer cannot tell the layout apart at 1×; thresholds, mono font, sparkline points and font smoothing fixed | M0b | S6-auto | HUMAN-BLOCKED | HUMAN | open-human | Owner reviews the side-by-side sheet that T33 produces and signs the thresholds |
| M0-exit | Gate decision recorded, `09-spike-results.md` reviewed, Rune rev re-pinned | M0b | GATE | HUMAN-BLOCKED | HUMAN | open-human | Owner review |

## E. M1 core and contract (line 1011; §5, §6, §7.2, §9.4, §10.1)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| WS | Workspace skeleton `presenter/`: manifest, toolchain 1.99.1, xtask, deny config, README | M1 | — | DO-HERE | H | done 2026-12-20 (T01) | `cargo metadata --no-deps` and `cargo xtask --help` in `presenter/` |
| CORE-types | `plodo-core`: Session, VoteOption, emoji palette, count format, backoff, JWT claims | M1 | T01 | DO-HERE | S | done 2026-12-20 (T02: 8 tests; T02b boundary rule done in T06) | `cargo test -p plodo-core`; `cargo tree -p plodo-core` shows no rune, tokio or reqwest |
| CORE-machine | Session state machine `step(machine, event) -> effects` (§5.3) | M1 | T02 | DO-HERE | S | done 2026-12-20 (T05): 12 tests; added `Event::DismissNotice`; choices in Owner review 1–4 | `cargo test -p plodo-core machine` |
| CORE-stats | Rate, trend and sparkline ring buffer (§9.4) with the four golden tests | M1 | T02 | DO-HERE | S | done 2026-12-20 (T06): 7 tests; 120 points at 2 Hz, capacity 128; Owner review 6–8 | `cargo test -p plodo-core stats` |
| CORE-particles | Closed-form particle model, seeded spawn, cull, cap 400, JS-loop oracle to 1e-4 over 300 frames | M1 | T02 | DO-HERE | S | done 2026-12-20 (T07): 7 tests (JS-loop oracle, cull, cap 400) | `cargo test -p plodo-core particles` |
| API-rest | `plodo-api` REST client, ProblemDetails, config with env overrides | M1 | T03, T02 | DO-HERE | S | done 2026-12-20 (T10): 19 tests; default timeout 15 s (Owner review 9) | `cargo test -p plodo-api --test contract_rest` |
| API-stream | SSE connect, event mapping, reconnect loop, read timeout | M1 | T10, T08 | DO-HERE | S | done 2026-12-20 (T11): 15 contract tests; one connection per call, no loop (D1), the retry timing is tested in T21; read timeout off (D3); connect timeout 10 s (Owner review 14) | `cargo test -p plodo-api --test contract_sse` |
| API-net | Net driver: `NetCmd` in, events out through a trait (Rune-free half of `net.rs`) | M1/M2 | T11, T05 | DO-HERE | S | done 2026-12-20 (T21): 7 unit tests under a paused clock (`driver.rs`), 5 against the stub (`tests/driver.rs`); `DriverInput`, `EventSink`, `Transport`; event `StreamRefused` with 2 machine tests (D2, D15); no-credentials answers in Owner review 33 | `cargo test -p plodo-api driver`; `cargo test -p plodo-api --test driver` |
| E2E-stub | End to end against the stub: create, join, 10 votes, 10 events, delete, terminate | M1 | T11 | DO-HERE | S | done 2026-12-20 (T18): `e2e_stub`, five runs | `cargo test -p plodo-api --test e2e_stub` |
| M1-x1 | Exit: every §6.2 row has a named test | M1 | T05–T11 | DO-HERE | PM | done 2026-12-20: `cargo xtask bug-table` gives 26 ids, 23 with tests, 3 waived (B17, B18, M6: Owner review 29), 0 missing; the M1 rows of section G all have a test | `cargo xtask bug-table` (T09) lists a test per id; PM checks the list against section G |
| M1-x2 | Exit: no Rune dependency in core, api, mock | M1 | T10 | DO-HERE | S | done 2026-12-20 (T09): step four of `cargo xtask ci`, members read from `cargo metadata` | `cargo tree -p plodo-core -p plodo-api -p plodo-mock` has no rune; enforced in `cargo xtask ci` |
| M1-x3 | Exit: live QA test passes | M1 | G0.3, S3 | HUMAN-BLOCKED | HUMAN | open-human | After G0.3: owner runs `cargo test -p plodo-api --features live -- --ignored` (written by T18 on 2026-12-20, compiled, never run here) |
| M1-x4 | Exit: SSE fixture recorded from QA and checked in | M1 | G0.3 | HUMAN-BLOCKED | HUMAN | open-human | After G0.3: owner runs the recorder `cargo xtask record-sse` (T18, done 2026-12-20). Until then a synthetic fixture marked as such is used |

## F. Feature parity matrix (§3, lines 100–128)

"Here" means logic and headless tests; rows with OS integration stay PARTIAL until the manual matrix (TEST-manual-run) passes them.

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| F1 | Create session with 1–3 emoji from a palette of 8 | M2/M3 | T10, T20, T32 | DO-HERE | S | done 2026-12-20 (T32 screen, T35 `flow_setup`, REST contract test); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | Headless flow test (pick, unselect, reset, start) and REST contract test |
| F2 | Session id: show, copy, open in browser | M3 | T32 | PARTIAL | S | here half: screen done 2026-12-20 (T32), copy and open-URL by `effects::dispatch` (T59), flow test written and passing (T35); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20) | Here: flow test asserts the copy and open-URL intents and the URL string. Final: clipboard and browser on both OSes |
| F3 | Counter cards: rate, total, trend arrow, sparkline | M3 | T06, T31 | DO-HERE | S | done 2026-12-20 (T31c card and sparkline, T62 sample tick, T33b `session-live` snapshot, T64 card height and sparkline width); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. The trend arrow's `margin-left: -1rem` is one of the 3 unchecked gaps (FU-visual). Sparkline look: S6-human | Stats goldens, `session-live` snapshot. Sparkline look accepted under S6-human |
| F4 | Live votes over SSE | M1 | T11 | DO-HERE | S | done 2026-12-20 (T11 `contract_sse`, T18 `e2e_stub`) | `contract_sse`, `e2e_stub`. Real backend under M1-x3 |
| F5 | Connection pill and manual reconnect (B9, B10) | M2/M3 | T05, T32 | DO-HERE | S | done 2026-12-20 (T05, T21, T31a, T32, T37; T65: Reconnect works from an open or connecting stream; T64: the button shows whenever a session exists); machine tests, `flow_reconnect`, `session-reconnecting` snapshot; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | Machine tests, headless flow test, `session-reconnecting` snapshot |
| F6 | End session (B11) | M2 | T05, T10 | DO-HERE | S | done 2026-12-20 (T05, T10, T21, T32; T35 `flow_end_outcomes`); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | Machine tests for ok, fail, 401/403/404; flow test |
| F7 | Celebration overlay with floating emoji | M4 | T07, T36, GATE | PARTIAL | S | here half done 2026-12-20 (T36 view; T45 wiring and `--test overlay_trace`, CI green); the overlay's scene for the binary: batch-12 (T33b, T16b). The binary's overlay scene and trace done (T33b, T16b). Here half complete 2026-12-20; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. | Here: trace test, rects equal `pose()`. Final: P1, S1b and the M4 exit on hardware |
| F8 | "Show celebration" switch, default off, persisted (C3 fixed) | M4 | T20, T41 | PARTIAL | S | reducer half done 2026-12-20 (T20); prefs round trip done 2026-12-20 (T41); the switch on the screen done (T32); real overlay open | Here: reducer test emits `Overlay(Show/Hide)` at once, prefs round trip. Final: real overlay on both OSes |
| F9 | Choose celebration display, with hot-plug | M4 | T20, T45 | PARTIAL | S | here half done 2026-12-20 (T20 labels and re-resolve; T45 display picker and wiring, CI green) | Here: label and re-resolve tests with fake display lists. Final: mixed-DPI and unplug on hardware |
| F10 | Audience counter: dropped | M1 | T05 | DO-HERE | S | done 2026-12-20 (T05) | test `f10_audience_joined_ignored`; no audience field in state (`b2_no_audience_state`) |
| F11 | Tray: click toggles window; menu Toggle, Check for updates, version, Quit | M2 | T40, P2 | PARTIAL | S | menu model and toggle done 2026-12-20 (T40); menu rebuilt from the update state (T44, `b18_menu_follows_update_state`); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20); tray icon: batch-12, wave 12a (T60). Tray icon done (T60: white "p" on `#1B1464`, rendered by `cargo xtask assets --render`). Not a macOS template image (FU-tray-template). Here half complete 2026-12-20; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. | Here: menu model test (items, disabled version item, B18 rebuild). Final: P2 and the manual matrix |
| F12 | Manual update check with dialogs, optional startup check | M6 | T44, P4 | PARTIAL | S | here half written 2026-12-20 (T44: update state as pure code, check with `rune-update`, fallback against `/v1/app/latest`; tests pass); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20). `PUBLIC_KEY_HEX` is empty until the owner makes the key: until then only the API fallback works (Owner review 73) | Here: update state machine test, fallback updater against the stub's `/v1/app/latest`. Final: P4.3 and M6 exit |
| F13 | Settings screen: display picker, issue link, about, GitHub and PayPal links, attributions | M3 | T32 | DO-HERE | S | done 2026-12-20 (T32 screen and string test; T63 links focusable; T33b `settings` snapshot); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. The attribution wording is the owner's to review (Owner review 45) | `settings` snapshot, tree test, string test against the Vue templates |
| F14 | Session survives restart; token in the OS credential store | M2 | T22, T41 | PARTIAL | S | here half done 2026-12-20: model (T22), `persist.rs` (T41; the real OS store was never touched), `flush()` at quit (T62) | Here: persist round trip with a file-backed fake store, expired token dropped (M3). Final: Keychain and Credential Manager |
| F15 | File logging; panic recovery and a "Report issue" link | M2 | T43 | PARTIAL | S | here half done 2026-12-20 (T43: log file, panic hook, no token in the log); what the user sees after a recovered panic is open (Owner review 67) | Here: log file written under `RUNE_PREFS_DIR`, panic hook test. Final: one forced panic on each OS |
| F16 | Endpoint switch by build profile and `PLODO_API` / `PLODO_STREAM` | M1 | T10 | DO-HERE | S | done 2026-12-20 (T10) | test `f16_endpoints_default_and_env_override` (`cargo test -p plodo-api config`) |
| FX-hide | Hide to tray on close; no Dock icon on macOS | M2 | T40, P2 | PARTIAL | S | here half done 2026-12-20 (T40) | Here: `cargo check` of the shell. Final: P2.3 and P2.4 |
| FX-anchor | Window anchored to the tray icon | M2 | T20, T40 | PARTIAL | S | here half done 2026-12-20 (T20 placement function, T40 shell); OPEN in `origin_for`: the OS frame is not added to the window size | Here: placement function tests (under on macOS, above on Windows, centre on `None`). Final: P2.2 |
| FX-single | Single instance (new) | M2 | T40, P2 | PARTIAL | S | here half done 2026-12-20 (T40) | Here: `cargo check`. Final: P2.5 |
| FX-scheme | `plodo://` not registered | M6 | T27, P4 | PARTIAL | S | here half done 2026-12-20 (T27: lib test, empty scheme; the same `product_spec()` in `plodo-app/src/win.rs`) | Here: test that `product_spec()` has an empty scheme. Final: registry check in P4.1 and P4.3 |
| FX-devtools | DevTools item replaced by headless flags in debug builds | M2 | T33 | DO-HERE | S | done 2026-12-20: `--list-scenes`, `--snap`, `--tree` and `--trace` of the built binary run in `tests/cli.rs`, `tree.rs`, `snapshots.rs` (T40, T34, T33b; `cli_overlay_trace_equals_pose` by T16b); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | `plodo --list-scenes`, `--snap`, `--tree` run in a test |
| FX-macloc | `enforceMacOSAppLocation`: drop unless the updater needs it | M6 | P4 | HUMAN-BLOCKED | HUMAN | open-human | Operator: run the P4.3 update with the `.app` outside `/Applications` on the Mac and record the result |

## G. Bug and mismatch decisions (§6.2, lines 465–496): one named test each

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| B1 | Unknown vote: logged, not counted, not animated | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02) | `plodo-core` test `b1_unknown_vote_ignored` |
| B2 | No audience state | M1 | T05 | DO-HERE | S | done 2026-12-20 (T05) | test `b2_no_audience_state` |
| B3 | Count formatting thresholds | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02 thresholds, T06 boundary rule; rule below the table) | test `b3_count_format_goldens` |
| B4 | Bounded 2 Hz sample history | M1 | T06 | DO-HERE | S | done 2026-12-20 (T06) | test `b4_buffer_bounded_after_10_min` |
| B5 | Cull every frame; no frames when empty | M1/M4 | T07, T36 | DO-HERE | S | done 2026-12-20: model half (T07, `b5_cull_every_frame`), overlay half (T36: nothing armed when empty) | test `b5_cull_every_frame`; overlay trace test shows no wake when empty |
| B6 | Time-based motion at a 60 Hz reference | M1 | T07 | DO-HERE | S | done 2026-12-20 (T07; also `b6_frame_rate_independent`) | test `b6_pose_matches_js_loop` |
| B7 | Cap of 400 live particles, oldest culled first | M1 | T07 | DO-HERE | S | done 2026-12-20 (T07) | test `b7_particle_cap` |
| B8 | Switch shows or hides at once; display change only moves | M2/M4 | T20 | PARTIAL | S | here half done 2026-12-20 (T20); real overlay open (M4) | Here: reducer test `b8_switch_and_display`. Final: real overlay in M4 |
| B9 | Pill states Ready, Connecting…, Connected, Reconnecting in Ns; reconnect whenever a session exists | M1/M3 | T05, T20 | DO-HERE | S | done 2026-12-20 (T05; the reopened case closed by T65: `Event::Reconnect` reconnects from an open or connecting stream); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | test `b9_pill_and_reconnect` |
| B10 | Connected only after HTTP 200 with `text/event-stream` | M1 | T11 | DO-HERE | S | done 2026-12-20 (T11) | test `b10_connected_after_200_event_stream` |
| B11 | End session navigates only on success or 401/403/404 | M1 | T05 | DO-HERE | S | done 2026-12-20 (T05; client half T10 `b11_end_gone_on_401_403_404`) | test `b11_end_session_outcomes` |
| B12 | Create has a busy state and shows the ProblemDetails title | M1/M3 | T05, T10 | DO-HERE | S | done 2026-12-20 (T05; client half T10 `b12_create_error_carries_problem_title`) | test `b12_create_busy_and_error` |
| B13 | Header auth only; token in the OS credential store | M1/M2 | T11, T41 | PARTIAL | S | here half done 2026-12-20 (T10, T11: `b13_query_auth_never_sent`; T22: `b13_token_not_in_prefs`; T41: token only through the credential-store trait, memory fallback); the OS stores are the final | Here: test `b13_query_auth_never_sent`, fake credential store. Final: Keychain and Credential Manager |
| B14 | `terminate` outside an End ends the session with a notice; during End it is silent | M1 | T05, T11 | DO-HERE | S | done 2026-12-20 (T05 machine half; T11 `b14_terminate_before_delete_response`) | tests `b14_terminate_*`, plus the stub ordering test |
| B15 | Display size shown in physical pixels | M2 | T20 | DO-HERE | S | done 2026-12-20 (T20) | test `b15_display_labels` |
| B16 | Backoff 1, 2, 4 … 64 s, reset on open, ±10 % jitter | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02) | test `b16_backoff_sequence` |
| B17 | Tray click before the window exists cannot throw | M2 | T40 | PARTIAL | S | here half done 2026-12-20 (T40): the toggle is a total function with a test per combination. `cargo xtask bug-table` on 2026-12-20 finds a test for B17 too (25 of 26 ids with tests, only M6 waived) | By construction; reviewed in T40; P2.1 on hardware |
| B18 | Tray menu rebuilt from the update state | M6 | T44 | PARTIAL | S | here half written 2026-12-20 (T44, `b18_menu_follows_update_state` passes); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20); the waiver in `xtask bug-table` goes in batch-12, wave 12b (T16b). The waiver left `xtask bug-table` (T16b): 26 ids, 25 with tests, 1 waived (M6), 0 missing. Here half complete 2026-12-20; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. | Here: menu model test `b18_menu_follows_update_state`. Final: manual matrix |
| B19 | Votes during a gap are lost; "votes may be missing" marker | M1/M3 | T05, T19 | DO-HERE | S | done 2026-12-20 (T05); soak half done (T19); the read-timeout case is B19-idle (D22) | test `b19_gap_marker` |
| B19-idle | A stream ended by the client's own read timeout sets no marker and reconnects at once; the marker comes only if that connect fails (D22) | M1 | T19 | DO-HERE | S | done 2026-12-20 (T57): `Event::StreamIdleTimeout`, one free connect, marker only if that connect fails | tests `b19_idle_timeout_*`; `cargo test -p plodo-api --test soak` |
| B20 | Only votes matching a session option count or animate | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02) | test `b20_non_option_vote_ignored` |
| B21 | Rate history owned by app state, sampled by a timer | M1/M2 | T06, T20 | DO-HERE | S | done 2026-12-20 (T06; owned by app state since T20, `b21_sampling_ignores_route`) | test `b21_history_survives_route_change` |
| M2 | Ignore `accessToken.expires`; lifetime from JWT `exp` | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02) | test `m2_exp_from_jwt` |
| M3 | Expired host token at launch or before DELETE: drop the session with a notice | M1 | T05 | DO-HERE | S | done 2026-12-20 (T05) | test `m3_expired_token_drops_session` |
| M5 | Palette has no ASCII | M1 | T02 | DO-HERE | S | done 2026-12-20 (T02) | test `m5_palette_matches_server_regex` |
| M6 | SSE CORS | — | — | DO-HERE | PM | done 2026-12-20 | Not applicable to a native client (plan line 495); nothing to build |
| M11 | Accept any 2xx on create | M1 | T10 | DO-HERE | S | done 2026-12-20 (T10) | test `m11_create_accepts_200_and_201` |

**B3 boundary rule (PM decision 2026-12-20, default under Q6; the owner may override).** The old app is no oracle above 999: its
first branch catches everything, so it prints `(count / 1000).toFixed(2) + "K"` for every count (`SmileyCounter.vue:81`; the two
other branches are unreachable): 9 999 → `10.00K`, 999 999 → `1000.00K`, 1 000 000 → `1000.00K`. Plan line 473 fixes the tiers and is
silent on rounding at a tier edge. Rule: **the tier is chosen by the rounded value, so a mantissa never shows more digits than its
tier allows.** 9 994 → `9.99K`; 9 995–9 999 → `10.0K`; 999 949 → `999.9K`; 999 950–999 999 → `1.00M`. `M` is the top unit, as in the
old app (no `B`): 999 999 999 → `1000.00M`, 1 234 567 890 → `1234.57M`. Rounding stays half up on the integer; JS `toFixed` rounds
the binary double, so a few ties differ on purpose (1 005: old `1.00K`, new `1.01K`). Task T02b in `tasks/batch-02.md` (in T06's brief).

## H. Test layers (§10, lines 796–832)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| TEST-unit | Unit layer in `plodo-core` | M1 | T02, T05–T07 | DO-HERE | S | done 2026-12-20: 50 tests in `plodo-core` after batch 03 (T02, T05, T06, T07, T20); batch 05 added 10 (T21: 2, T22: 8) | `cargo test -p plodo-core` |
| TEST-contract | Contract layer against `plodo-mock` (all cases of line 805) | M1 | T10, T11 | DO-HERE | S | done 2026-12-20: REST half T10, SSE half T11 (15 tests in `contract_sse`) | `cargo test -p plodo-api` |
| TEST-drift-rest | REST drift guard against the API's `swagger.json` | M1 | T03 | DO-HERE | S | done 2026-12-20 (T17): `contract/swagger.snapshot.json`, `export-swagger.sh` on a patched copy of `api/` (D25), `cargo xtask drift` | .NET 8 SDK installed under `/srv/dev/cache/dotnet`; API built from a copy in `/srv/dev/tmp`; `cargo xtask drift` compares the snapshot |
| TEST-drift-sse1 | SSE fixture replayed by the parser and served by the stub | M1 | T11 | DO-HERE | S | done 2026-12-20 (T11, `fixture_replays`): synthetic fixture, replaced under M1-x4 | Synthetic fixture now; replaced under M1-x4 |
| TEST-drift-sse2 | `presenter/contract/SseContract.Tests` (xUnit, real API, in-memory repository) | M1 | T17 | DO-HERE | S | done 2026-12-20 (T17): `contract/SseContract.Tests` on the patched copy; one known-finding test for API-F4 | `dotnet test`; dropped if it costs more than a day (plan line 807) |
| TEST-flows | Headless UI flows, including one keyboard-only run | M2/M3 | T35 | DO-HERE | S | done 2026-12-20 (T35 seven flows; T63 new Tab stops; T64 `flow_reconnect`); nothing ignored; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | `cargo test -p plodo-app --test flows` |
| TEST-tree | `--tree` assertions: role, name, tooltip per §9.7 row; overlay has no accessible nodes | M3 | T34 | DO-HERE | S | done 2026-12-20 (T34; T63 closed the two link gaps: `KNOWN_GAPS` is empty, checked by the PM in the file; T64 `tree_reconnect`); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | `cargo test -p plodo-app --test tree` |
| TEST-snap | Snapshot suite, six scenes at both content sizes | M3 | T33 | PARTIAL | S | here half partial 2026-12-20 (T33, see UI-scenes); batch-12, wave 12a (T33b), then wave 12b (T64). Here half done 2026-12-20 (T33b, T64): the test passes with the CPU painter; 9 known differences (Owner review 81). Goldens are not locked: that is the `macos-15` runner after M3-x1 | Here: tolerance metric against the references. Final: goldens produced and locked on the `macos-15` runner |
| TEST-motion | Overlay trace: rects per frame equal `pose()`; contact sheet | M4 | T36 | DO-HERE | S | done 2026-12-20: in-process (T36), through the app's overlay (T45, `--test overlay_trace`), contact sheet `overlay-burst-strip.png` (T33b), the built binary's `--trace` against `pose()` (T16b, `cli_overlay_trace_equals_pose`); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. Follow-up FU-clock: the overlay's `poll` clock follows wall time, not the trace's t | `cargo test -p plodo-ui --lib overlay` (rects per frame equal `pose()`, nothing armed when empty); later `cargo test -p plodo-app --test overlay_trace` |
| TEST-live | Live end to end against QA, nightly | M1 | G0.3 | HUMAN-BLOCKED | HUMAN | open-human | Same as M1-x3; then enabled in `presenter-nightly.yml` |
| TEST-manual-doc | `manual-test-matrix.md` with the rows and columns of §10.4 | M2 | — | DO-HERE | H | done 2026-12-20 (T15) | PM review against lines 829–832 |
| TEST-manual-run | Run the manual matrix before each beta and release | M7 | Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator fills the matrix on Windows 10, Windows 11 and macOS, with Narrator, VoiceOver, reduce motion and the no-GPU VM |
| TEST-capture | Extra reference screenshots and a 60 fps recording from the installed 1.0.1 | M3 | G0.3 | HUMAN-BLOCKED | HUMAN | open-human | After G0.3: operator captures Settings, dropdown open, disconnected, and the overlay recording |

## I. M2 app shell (line 1014; §4.2, §4.5, §4.6, §5.2)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| APP-model | Rune-free app model: State, Route, SetupDraft, intents and reducers, notices, strings | M2 | T05, T06 | DO-HERE | S | done 2026-12-20 (T20); choices in Owner review 16–20 | `cargo test -p plodo-core app` |
| APP-display | Display choice: labels, persisted key (name, position, size), re-resolve, removed display falls back to primary | M2 | T20 | DO-HERE | S | done 2026-12-20 (T20); re-resolve rule in Owner review 16 | `cargo test -p plodo-core display` |
| APP-persist-model | Prefs schema and credential-store trait with memory and file fakes | M2 | T20 | DO-HERE | S | done 2026-12-20 (T22): 8 tests; options saved as `{emoji, count}` (D18); Owner review 32, 34, 35 | `cargo test -p plodo-core persist` |
| APP-main | `plodo-app` `main()` per §4.2 (with R5-2 and R5-3): shell, tray, close hides, reopen, single instance | M2 | RUNE-L0, T20 | PARTIAL | S | here half done 2026-12-20 (T40 shell; T59 library and effects; T62 the real view, the quit path, the tray hooks; CI green); `net::shutdown()` at quit: batch-12, wave 12a (T65). `net::shutdown()` on both quit paths done (T65). Here half complete 2026-12-20; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. **Not checked for Windows:** `cargo check -p plodo-app --target x86_64-pc-windows-gnu` cannot run here (FU-win-check) | Here: `cargo check -p plodo-app`, headless runtime starts. Final: P2 criteria with the real app |
| APP-persist | `persist.rs` on `rune::prefs` and `rune::credentials` | M2 | T22, T40 | PARTIAL | S | here half done 2026-12-20 (T41: prefs under `RUNE_PREFS_DIR`, worker thread, `FallbackStore`; T62: `flush()` on both quit paths, once) | Here: prefs round trip under `RUNE_PREFS_DIR`. Final: OS credential stores |
| APP-net | `net.rs`: `plodo-net` thread with a current-thread tokio runtime, wired to `AppHandle::update` | M2 | T21, T40 | PARTIAL | S | here half done 2026-12-20 (T42, wave 11a, CI green: `plodo-net` thread, `net::start`, a flow against the stub; T35's `flow_against_the_stub` passes five runs); the thread is not told to stop at quit: batch-12, wave 12a (T65). The thread is stopped at quit since T65. Here half complete 2026-12-20; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. | Here: headless flow against the stub. Final: full session flow from `cargo run` on both OSes |
| APP-log | Logging to a file and panic recovery | M2 | T40 | PARTIAL | S | here half done 2026-12-20 (T43); see F15 | See F15 |
| APP-effects | `plodo-app` as library plus thin binary; one `dispatch(state, intent, tx)` that applies the intent and routes every `AppEffect` to a registered handler (net and timers, overlay, saving, clipboard, browser); `win.rs` takes the channel from `plodo-core::channel` (D27) | M2 | T40, T52 | DO-HERE | S | done 2026-12-20 (T59): `plodo_app::effects::dispatch`, handlers per group (`register`), unhandled effects counted, never a panic; `win.rs` on `plodo-core::channel` | `cargo test -p plodo-app`: every effect kind reaches its handler; an effect without a handler is recorded, never a panic |
| APP-view | The real view in `plodo-app`: `plodo_ui::screens::root` with `effects::dispatch`, the four fonts, the half-second sample tick, `persist::flush()` on every quit path, tray hooks for the update task, the marked line for the overlay (D31) | M2 | T32, T59, T41 | DO-HERE | S | done 2026-12-20 (T62, wave 11a, CI green): `screens::root` with `effects::dispatch`, four fonts, sample tick only while a session exists, `flush()` once on both quit paths, tray hooks, `overlay_wire::attach` in `run()` (T33). The net thread's stop at quit is T65 (batch-12) | `cargo test -p plodo-app --lib app`; `cargo test -p plodo-app --lib view`; `cargo test -p plodo-app --test cli` |
| APP-trayicon | Tray icon made from the brand logo (PNG per OS need; today a placeholder disc) | M2 | T40, T12 | PARTIAL | H | here half done 2026-12-20 (T60): `assets/brand/tray-icon.svg` rendered into `plodo-app/assets/tray.png`, checksums in the manifest, `cargo xtask assets --check` ok. Open: no black template image for the macOS menu bar (FU-tray-template) | Here: the PNG is rendered from `assets/brand/plodo-logo.svg` by a command and its checksum is in the assets manifest. Final: the look in the Windows tray and the macOS menu bar (light and dark) |
| M2-x1 | Exit: full session flow against QA on Windows and macOS from `cargo run` | M2 | G0.3, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator runs one session on each OS against QA (against the stub until G0.3) |
| M2-x2 | Exit: headless flow tests green; manual matrix file exists | M2 | T35, T15 | DO-HERE | PM | done 2026-12-20: `--test flows` passes in the final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b; `manual-test-matrix.md` exists | `cargo test -p plodo-app --test flows`; file present |

## J. M3 visual port and accessibility (line 1017; §9)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| UI-assets | Vendor assets: Twemoji SVG for 10 codepoints and 144 px PNG, Quicksand, Courier Prime, 13 Font Awesome paths, logo, illustration; `THIRD_PARTY_NOTICES.md` | M3 | T01 | DO-HERE | S | done 2026-12-20 (T12): 42 files with checksum manifest, `xtask assets --check`; three OPEN points in Owner review 44–46 | `cargo xtask assets --check` (checksums and licence files) |
| UI-theme | `theme.rs` design tokens of §9.1 (1rem = 14.667 px) | M3 | RUNE-L0 | DO-HERE | S | done 2026-12-20 (T30): tokens, fonts, type scale, module layout; the card radius has no token (Owner review 59, settled in T31c) | Token unit test against the table in lines 671–694 |
| UI-comp-1 | Components: tab bar, pill buttons, outlined and square buttons, status pill, footer | M3 | T30, T12 | DO-HERE | S | done 2026-12-20 (T31a); OPEN constants in Owner review 69 | Component scenes snapshot; tree roles |
| UI-comp-2 | Components: option dropdown, display select, switch, button group | M3 | T30 | DO-HERE | S | done 2026-12-20 (T31b: keyboard tests; the hover border of the select is not drawn, Owner review 69) | Same, plus keyboard tests (arrows, Escape) |
| UI-comp-3 | Components: stat card, sparkline with gradient stroke, emoji and icon rendering, illustration | M3 | T30, T12, T06 | DO-HERE | S | done 2026-12-20 (T31c): card radius 2 px (Owner review 59), sparkline 50 px high | Same; sparkline fallback to a CPU `Pixels` buffer if the gradient stroke is missing |
| UI-screens | Screens Setup, Session, Settings in the common shell (§9.5); copy verbatim from the Vue templates | M3 | T31a–c, T20 | DO-HERE | S | done 2026-12-20 (T32): three screens in the common shell, `Dispatch = fn(&mut State, Intent, &mut Tx)`, 39 strings compared with the Vue templates; follow-ups in T37 (D30) | String test against `presenter-app/src/views/*.vue`; snapshots |
| UI-fix10 | Follow-ups of batch 10 in `plodo-ui` (D30): pill text from `Pill::label()`; the open flag of the display select is closed when its screen is not shown | M3 | T31a, T32 | DO-HERE | S | done 2026-12-20 (T37, wave 11a, CI green); open: the pill's longer texts may move the logo (T64, batch-12) | `cargo test -p plodo-ui --lib components::pill`; `cargo test -p plodo-ui --lib screens` |
| UI-fidelity | The screens match the reference screenshots at 382×674 within the snapshot test's tolerances: tab bar height, Setup's slot row and vertical positions, the session's id row, select, switch, cards and sparkline, the Reconnect add-on on the pill; the pill's text never moves the logo (D34) | M3 | T33b, T63 | DO-HERE | S | done 2026-12-20 by its own rule (T64): `--test snapshots` passes; 9 entries are left in `KNOWN_DIFFERENCES`, each in Owner review 81 with its reason (7: the screenshot of Setup is cropped by 2.3 px; 2: the select is 10.7 px narrower than in the screenshot). **Not covered by the test:** 3 visual gaps (Owner review 82) and two things the PM saw on the sheet (Owner review 83): row FU-visual | `cargo test -p plodo-app --test snapshots` with `KNOWN_DIFFERENCES` empty, or each entry left in Owner review with its reason; side-by-side sheets in `presenter/snapshots/review/` |
| UI-scenes | Scenes `setup-empty`, `setup-3`, `session-live`, `session-reconnecting`, `settings`, `overlay-burst`; snapshot harness; `*.boxes.json` | M3 | T32 | DO-HERE | S | done 2026-12-20 (T33, T33b): six scenes, harness, `*.boxes.json`, the overlay scene wired into `overlay_wire::spec()`; review sheets in `presenter/snapshots/review/` (5 files, written after the last UI edit); final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | `cargo test -p plodo-app --test snapshots` at 382×674 and 400×715 |
| UI-a11y | Roles, names, tooltips, focus ring, keyboard order, live region (§9.7 items 1–3, 6) | M3 | T32 | DO-HERE | S | done 2026-12-20 (T34, T35, T63): the three text links take focus, show the ring and open with Enter; Open issue has the role `link`; `flow_keyboard_only` passes; final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b. A screen reader was never run: that is A11Y rows on hardware | `--tree` assertions for every row of lines 768–784; keyboard-only flow test |
| UI-motion-pref | Reduce motion: static fade instead of particles; switch thumb snaps | M4 | T36 | PARTIAL | S | here half done 2026-12-20 (T31b: the switch thumb snaps; T37: static fade in the overlay, 600 ms at most; CI green) | Here: headless test with reduced motion forced. Final: OS setting on both OSes |
| UI-titlebar | macOS hidden title bar with inset traffic lights and tab-bar drag region; Windows standard frame, fixed size | M3 | T40 | PARTIAL | S | here half done 2026-12-20 (T40); the macOS block is not compiled here | Here: `cargo check`. Final: manual matrix |
| UI-contrast | White on `#22D56D` fails WCAG AA: recorded as a known issue | M3 | — | DO-HERE | H | done 2026-12-20 (T15) | Line in `presenter/README.md` "Known limits" |
| M3-x1 | Exit: `setup-3` and `session-live` accepted by a human and locked as goldens | M3 | T33 | HUMAN-BLOCKED | HUMAN | open-human | Owner reviews the side-by-side sheet and approves; goldens then produced on `macos-15` |
| M3-x2 | Exit: both sizes snapshot-tested; §9.7 table asserted; keyboard-only flow green | M3 | T33–T35 | DO-HERE | PM | done 2026-12-20: `--test snapshots` (382×674 and 400×715), `--test tree`, `--test flows` pass in the final `cargo xtask ci` (fmt, clippy, test, rune, deny) passed after waves 12a and 12b | The three test targets pass |
| M3-x3 | One pass with Narrator and one with VoiceOver | M3 | Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, part of the manual matrix |

## K. M4 celebration overlay (line 1020; §4.3, §7.3, §8, §8.1)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| OV-view | `overlay.rs`: view and poll on `Live` values, `wake_after` loop, nothing armed when empty | M4 | RUNE-L0, T07, T12 | PARTIAL | S | here half done 2026-12-20 (T36): `plodo-ui/src/overlay.rs`, `Live` offset and scale per particle, `Celebration` keeps its own list of sprites | Here: trace test. Final: P3 and the M4 exit |
| OV-wire | Overlay wiring in `plodo-app`: show, hide, spawn per vote, `set_display` | M4 | T36, T40 | PARTIAL | S | here half done 2026-12-20 (T45, wave 11a, CI green: `spec()`, `attach`, handler behind a trait with a fake, trace through the app's overlay). `CPU_PAINTER_CAP` is never applied: Rune cannot tell which painter runs (Owner review 75) | Here: flow test with a fake overlay handle. Final: hardware |
| OV-hotplug | `on_displays`: re-resolve, removed display falls back to primary, dropdown updates | M4 | T20, T45 | PARTIAL | S | here half done 2026-12-20 (T20 reducer; T45 wiring with fake display lists, CI green) | Here: reducer tests with fake display events. Final: unplug mid-session |
| OV-degrade | Degradation rule (§8): unsupported click-through, topmost or placement hides the overlay and shows the reason | M4 | T20 | PARTIAL | S | rule done 2026-12-20 (T20; reason wording in Owner review 17); a degraded host is open | Here: pure rule test over capability combinations. Final: a degraded host |
| OV-nogpu | No-GPU behaviour (§8.1): cap 100, 1× scale, disable above the threshold, device loss | M4 | S2b | PARTIAL | S | todo (no here half yet: waits for S2b (the thresholds from the no-GPU run, P3.4)) | Here: rule test with injected painter kind and frame cost. Thresholds and final check need S2b on the VM |
| M4-x1 | Exit: P1 and S1b re-run with the real app | M4 | T45, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Operator, both OSes |
| M4-x2 | Exit: motion accepted side by side with `demo-recording.gif` | M4 | T36 | HUMAN-BLOCKED | HUMAN | open-human | Owner compares the `--strip` contact sheet and a recording with the gif |
| M4-x3 | Exit: idle overlay draws zero frames | M4 | T36 | PARTIAL | S | here half done 2026-12-20 (T36: no wake armed when empty) | Here: trace shows no frames when empty. Final: `surface_stats` totals on hardware (P3.2) |

## L. M6 packaging, signing, updater, CI (line 1023; §11, §12)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| PKG-compat | Generator for `latest.yml` and `latest-mac.yml` in electron-builder's shape, with the AppController-shaped parse test | M6 | T01 | DO-HERE | S | done 2026-12-20 (T13): 7 tests; `--version` must be semver (Owner review 39) | `cargo test -p xtask compat_yaml` (keys, order x64 zip first, arm64 dmg first, sha512 base64) |
| PKG-shim | `legacy_nsis_args_shim()` argument mapping and marker file | M6 | T01 | PARTIAL | S | here half done 2026-12-20 (T14): crate `plodo-legacy`, 15 tests (mapping table, marker, run sequence behind `LegacyEnv`); the Windows Desktop-link lookup comes with T27 and T47 (D15); Owner review 36–38 | Here: table test of every argument combination of lines 905–912. Final: P4.4 on the VMs |
| PKG-loop | Loop breaker: rename `app-update.yml`, re-target shortcuts, re-create the Start-menu shortcut | M6 | T14 | PARTIAL | S | here half done 2026-12-20 (T47): `loop_breaker.rs`, trait `LoopEnv`, one `run` for both call sites; Owner review 43; Windows side: PKG-loop-win | Here: decision logic against a fake file tree. Final: the S5a-rest pass rule on the VMs |
| PKG-loop-win | Windows implementation of `LoopEnv` and of the Desktop-link lookup of `LegacyEnv` (shortcut files, known folders); needs Windows APIs, the workspace forbids `unsafe` | M6 | T47, T27 | PARTIAL | S | here half done 2026-12-20 (T27; the same code in `plodo-app/src/win.rs`, T40): both traits written with rune-update's `win_install` helpers, no `unsafe`; Public Desktop is a stand-in (Owner review 58); never run on Windows: T58 | Here: `cargo check --target x86_64-pc-windows-gnu` at best. Final: P4.4 and the no-loop rule on the VMs |
| PKG-remove | "Remove the old plodo" offer: delete exactly the inventoried items, refuse if own exe is inside | M7 | S5a-inv, T47 | PARTIAL | S | todo (no here half yet: waits for the legacy inventory (S5a-inv, in P4.4)) | Here: logic against a fake tree. Needs the real inventory first. Final: VMs |
| PKG-import | One-time import of `celebrate` from the old electron-store file | M7 | T22 | PARTIAL | S | parser half done 2026-12-20 (T22, `persist_import_old_celebrate`; INFERRED, Owner review 35); reading the real file: todo, after S5a-inv | Here: parse test with a fixture of the old JSON. Final: real file locations per OS |
| PKG-bundle | `rune.toml` bundle configs; artefact names of §11.2 | M6 | RUNE-L0, GATE | PARTIAL | S | gated (GATE) (no here half yet: waits for the gate decision (P4, Q4)) | Here: config lint, Linux `tar-gz` bundle as a smoke test. Final: `win-setup`, `win-zip`, `dmg`, `app-zip` on the runners |
| PKG-manifest | `latest.json` signing with Ed25519, test keys, tamper test | M6 | RUNE-L0 | PARTIAL | S | here half done 2026-12-20 (T52: `cargo xtask manifest`; T44: the real `rune-update` verifier accepts its manifests and refuses a tampered one); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20) | Here: sign and verify a manifest, flipped byte refused. Final: P4.3 on both OSes |
| PKG-channel | Channel fixed at compile time; stable builds ignore the beta pref; identity check (R5-4) | M6 | T52 | PARTIAL | S | here half done 2026-12-20 (T52 rule; T59 `win.rs`; T44: the update check uses the build's channel); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20) | Here: test both channel builds against local manifests. Final: S5a-beta |
| PKG-updater | `update.rs`: check, dialogs, progress, restart; silent check after 30 s; never during a session; fallback updater | M6 | T44 | PARTIAL | S | here half written 2026-12-20 (T44: tests pass; silent check after 30 s, never during a session, fallback updater); `cargo xtask ci` passed after waves 12a and 12b (2026-12-20); `make_platform` for macOS and Windows was not compiled here (Windows: the PM's `cargo check --target x86_64-pc-windows-gnu`; macOS: a runner). **2026-12-20: the Windows check could not be made.** `plodo-core`, `plodo-ui`, `plodo-legacy` pass `cargo check --target x86_64-pc-windows-gnu`; `plodo-api` and `plodo-app` do not get that far: `aws-lc-sys` needs `x86_64-w64-mingw32-gcc`, which this box does not have (an environment limit, not a code defect). So `make_platform` is still uncompiled for Windows and for macOS (FU-win-check, Owner review 74) | Here: update state tests, fallback against the stub. Final: M6 exit |
| PKG-trust | Release trust policy: `MacTeamPolicy::TeamId`, `WindowsPublisherPolicy::AnyOf` | M6 | Q4 | HUMAN-BLOCKED | HUMAN | open-human | Needs signed builds: owner supplies credentials (Q4); verified in S5b |
| PKG-store | Store builds disable the in-app updater; MSIX submission | M6 | Q3 | HUMAN-BLOCKED | HUMAN | open-human | Owner decides Q3 and submits by hand |
| PKG-rosetta | Prefer the arm64 target when running translated (`sysctl.proc_translated`) | M6 | T44 | HUMAN-BLOCKED | HUMAN | open-human | Operator on an Apple Silicon Mac with the x64 build |
| CI-ci | `presenter-ci.yml`: fmt, clippy, pins check, tests on Windows and macOS, pure-Rust tests on Ubuntu, `cargo deny` | M6 | T09 | PARTIAL | S | here half done 2026-12-20 (T09 `cargo xtask ci`, T16 `presenter-ci.yml`, `actionlint` clean); the four guarded steps get their commands in batch-12, wave 12b (T16b); never run (nothing pushed). The four guarded steps have their commands (T16b); `actionlint` clean (PM, 2026-12-20). The "Rune pin check" step is only an `echo` and a `grep` of the pin: the `rune` CLI is not installed in CI (FU-pin-check). Still never run | Here: `actionlint`, and the Ubuntu job's commands run locally through `cargo xtask ci` (fmt, clippy, tests, no-Rune check, `cargo deny check licenses`). Final: first run after the owner pushes |
| CI-deny | `cargo deny check licenses` green: `[graph] targets` in `deny.toml` limited to the four shipped targets (D4) | M6 | T10 | DO-HERE | H | done 2026-12-20 (T54): `cargo deny check licenses` passes | `cargo deny check licenses` exits 0 in `presenter/` |
| CI-contract | `presenter-contract.yml`: build the API, export swagger, drift guard | M6 | T17 | PARTIAL | S | here half done 2026-12-20 (T16, `actionlint` clean; calls `export-swagger.sh` and `cargo xtask drift --fresh`); never run | Same |
| CI-nightly | `presenter-nightly.yml`: live QA run (after G0), build against Rune `dev` HEAD | M6 | T16 | PARTIAL | S | here half done 2026-12-20 (T16, `actionlint` clean); the live job is behind a repository variable until G0.3; never run | Same; the live job stays disabled until G0.3 |
| CI-release | `presenter-release.yml`: matrix build, bundle, sign, manifests, publish from the protected environment; beta tags to `plodo-beta` | M6 | T13, T52, Q4, Q10 | PARTIAL | S | todo (no here half yet: waits for the gate decision and Q4 (signing route)) | Here: `actionlint` and a dry run of the script steps. Final: a beta tag on GitHub |
| CI-protect | Release protection: environment with reviewers, immutable releases, tag ruleset, access cut, old tokens revoked | M6 | Q10 | HUMAN-BLOCKED | HUMAN | open-human | Owner configures the repo settings from the checklist (T53) and does the dry run: a tag from one person waits for another; a tag off `master` is refused |
| CI-protect-doc | Checklist for the above, including the R5-5 corrections | M6 | — | DO-HERE | H | done 2026-12-20 (T53): `release-protection-checklist.md`, 111 lines | PM review against lines 938–945 |
| CI-secrets | CI secrets: Apple, Key Vault, `PLODO_UPDATE_ED25519_KEY` | M6 | Q4 | HUMAN-BLOCKED | HUMAN | open-human | Owner creates the Ed25519 key pair and adds the secrets |
| CI-vendor | `cargo vendor` snapshot attached to each release tag (R1) | M6 | CI-release | PARTIAL | S | todo (no here half yet: waits for the gate decision) | Here: `cargo vendor` builds offline. Final: attached by the release job |
| M6-x1 | Exit: `v2.0.0-beta.1` produced and published by CI in `plodo-beta`; beta.1 → beta.2 on both OSes; stable not offered the beta | M6 | CI-release, Q10, Q11 | HUMAN-BLOCKED | HUMAN | open-human | Owner pushes the tags; operator installs and updates on both OSes |

## M. M7, M8, M9 (lines 1026–1041)

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| M7-beta | Public beta through `plodo-beta` | M7 | M6-x1 | HUMAN-BLOCKED | HUMAN | open-human | Owner publishes and collects feedback |
| M7-legacy | Legacy hand-over with signed builds: 1.0.1 manual, 0.x unattended, macOS swap on Apple Silicon and Intel, old-install removal | M7 | S5b, PREP-2 | HUMAN-BLOCKED | HUMAN | open-human | Operator on the VMs and Macs against the scratch repo |
| M7-signoff | Legacy sign-off: safe, or fallback (a) or (b) of §11.6 chosen | M7 | M7-legacy | HUMAN-BLOCKED | HUMAN | open-human | Owner signs before any stable 2.x release |
| M7-fix | Fix list from the beta and the matrix | M7 | M7-beta | PARTIAL | S | todo (no here half yet: opens at milestone M7 (after the gate)) | Per fix: a regression test here, a re-check on the OS concerned |
| M8-publish | Publish 2.0.0 for Windows and macOS | M8 | M7-signoff, G0.4 | HUMAN-BLOCKED | HUMAN | open-human | Tag pushed by one person, approved by another |
| M8-verify | `https://api.plodo.io/v1/app/latest` returns the new assets; site buttons work; clean-machine install to celebration | M8 | M8-publish | HUMAN-BLOCKED | HUMAN | open-human | Operator on clean Windows and macOS machines |
| M8-delete | Delete `presenter-app/` in a separate PR | M8 | M8-verify | HUMAN-BLOCKED | HUMAN | open-human | Owner approves the PR after cut-over; an agent can prepare it then |
| M8-readme | Root `README.md` updated, with the Linux status and known limits | M8 | M8-verify | DO-HERE | H | todo | PM review; prepared on the branch, merged at cut-over |
| M9-spike | Linux overlay spike on KDE Wayland, X11, GNOME Wayland | M9 | Q2 | HUMAN-BLOCKED | HUMAN | open-human | Not scheduled (Q2 default). Needs a person at a Linux desktop session; this box is headless |
| M9-hard | No-tray fallback, GNOME limits in the UI, Secret Service or memory-only token | M9 | Q2 | PARTIAL | S | todo (no here half yet: Linux, not scheduled (Q2)) | Not scheduled. Here: logic tests. Final: three desktop sessions |
| M9-pkg | `tar-gz`, AppImage, `.deb` smoke tests | M9 | Q2 | DO-HERE | S | todo | Not scheduled. `rune bundle --format tar-gz` and a start under `xvfb-run` |

## N. Risk register (§14, lines 1045–1068): where each risk is worked

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| R1 | Rune bus factor: mirror, vendor snapshot, thin modules, issues filed upstream | all | RUNE-L0, RUNE-MIRROR, CI-vendor | PARTIAL | PM | ongoing (local mirror `/srv/dev/repos/rune-mirror.git` made 2026-12-20) | Local mirror exists (T04); Rune imports only in `plodo-ui` and `plodo-app` (`cargo xtask ci` check); the GitHub mirror is RUNE-MIRROR |
| R2 | Rune churn (accepted): exact pin, nightly canary | all | CI-nightly | DO-HERE | PM | todo (the exact pin is one rev in both manifests; the CI step is an `echo`+`grep`, not `rune pins check`: FU-pin-check; the nightly canary has never run) | One rev in the manifest; `rune pins check` in CI |
| R3 | Overlay fails on Windows or macOS | M0a | P1 | HUMAN-BLOCKED | HUMAN | open-human | Closed only by P1 on hardware |
| R4 | GNOME Wayland limits (tier 2) | M9 | M9-spike | DO-HERE | H | todo | Documented in the README known limits; no gate |
| R5 | `rune-update` not validated by us | M0a/M6 | P4, T44 | HUMAN-BLOCKED | HUMAN | open-human | Closed only by P4.3 on hardware; the fallback updater (T44) is the mitigation built here |
| R6 | Key Vault signing does not fit the bundle hooks | M6 | S5b | HUMAN-BLOCKED | HUMAN | open-human | Closed by S5b with credentials |
| R7 | Legacy hand-over harms existing users | M6/M7 | T14, T47, CI-protect, M7-signoff | HUMAN-BLOCKED | HUMAN | open-human | Code mitigations are PKG-shim and PKG-loop; closed only by the M7 sign-off. Add the R5-1 sentence (dormant installs) |
| R8 | `/v1/app/latest` breaks at release | M6 | T13 | DO-HERE | S | done 2026-12-20 (T13) | AppController-shaped test; wording fixed by R5-5 |
| R9 | Pixel fidelity | M3 | T33, S6-human | PARTIAL | S | partial 2026-12-20 (T33: mean difference 0.05 per channel, 15 to 16 % of the pixels off by more than 16; about 30 boxes off from eight causes); batch-12: T33b, then T64. After T33b and T64 (2026-12-20): the snapshot test passes within its tolerances; 9 boxes are off for two known reasons (Owner review 81). Human acceptance under M3-x1 is open | Tolerance metric here; human acceptance under M3-x1 |
| R10 | Idle SSE connections dropped | M0b | T19, S3 | PARTIAL | S | here half done 2026-12-20 (T19: read timeout, 80 % helper, soak tests); marker rule done 2026-12-20 (T57); the real idle limit needs S3 | Client read timeout and proactive reconnect built and tested on the stub; the real idle limit needs S3 |
| R11 | No Secret Service on Linux (tier 2) | M9 | T22 | DO-HERE | S | done 2026-12-20 (T22): `r11_memory_store_does_not_survive_restart` | Memory-only store behind the trait; test |
| R12 | Licence compliance | M3 | T12, T01 | DO-HERE | H | T12 done 2026-12-20 (notices written, licence check passes); attributions on the Settings screen done (T32); copyright lines against upstream: batch-12, wave 12b (T66, Owner review 45); the brand files' licence is the owner's to confirm (Owner review 46). **Batch 12 (T66, 2026-12-20):** copyright lines and licence copies compared with the upstream files; `cargo xtask assets --check` ok. Still open, both the owner's: the Twemoji and Font Awesome attribution sentences differ from the wording of the upstream LICENSE files (Owner review 45), and the brand files' licence (46). Not `done` until the owner has answered both | `THIRD_PARTY_NOTICES.md`, attributions in Settings (string test), `cargo deny check` |
| R13 | Toolchain 1.99.1 | M1 | T01 | DO-HERE | H | done 2026-12-20 (T01) | `rust-toolchain.toml`; `rustc --version` in the workspace prints 1.99.1 |
| R14 | Store users stranded | M6 | Q3 | HUMAN-BLOCKED | HUMAN | open-human | Owner decision Q3 |
| R15 | Performance on low-end laptops at 4K | M0a | P3 | HUMAN-BLOCKED | HUMAN | open-human | P3.1 on integrated graphics |
| R16 | Unverified items from the mapping docs | all | — | DO-HERE | PM | todo | Each brief names the [U] and [S] items it touches; the subagent verifies in source or reports |
| R17 | No usable GPU | M0b | S2b, OV-nogpu | HUMAN-BLOCKED | HUMAN | open-human | S2b on the VM; rule code is OV-nogpu |
| R18 | Overlay loses topmost to the slideshow | M0a/M0b | P1.7, S1b | HUMAN-BLOCKED | HUMAN | open-human | P1.4, P1.7, S1b on hardware |
| R19 | Backend not running; credentials may have lapsed | G0 | G0-STUB, Q4, Q5 | HUMAN-BLOCKED | HUMAN | open-human | Development is unblocked by the stub; the risk closes only with G0.3 and Q4 |
| R20 | Gate needs real machines | M0a | Q11 | HUMAN-BLOCKED | HUMAN | open-human | Owner answers Q11 |

## O. Review round 5 findings (`review-round-5.md` lines 73–147)

The review lists seven minor findings. Findings 1–5 are the ones it asks to close (1–2 in gate preparation, 3–5 before M6); 6 and 7 are text.

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| R5-1 | 0.7.3 VM snapshot turns into 1.0.1 by itself: new preparation procedure; sentence on dormant installs in §2.1 and R7 | M0a | — | DO-HERE | H | done 2026-12-20 (T29 plan text, T28 runbook) | Plan text and runbook carry the procedure (networking off, Task Manager, edit `app-update.yml`, check version, snapshot) |
| R5-2 | §4.2: one entry call `apply::run_if_asked_with(ApplyHostConfig::new(..).with_windows(..))`; `win-install` feature on | M0a | — | PARTIAL | S | plan text done 2026-12-20 (T29); code done 2026-12-20 in the P4 spike (T27) and in `plodo-app` (T40); final on Windows | Plan text fixed (T29); code in the P4 spike (T27): `cargo check` here, P4.1 on Windows |
| R5-3 | `product_spec()`: `.with_publisher("Thinkability ApS")`; channel follows the build | M6 | — | PARTIAL | S | plan text done 2026-12-20 (T29); code done 2026-12-20 in the P4 spike (T27) and in `plodo-app/src/win.rs` (T40); final on Windows | Unit test on the spec here; Apps & features entry on Windows |
| R5-4 | Beta channel chosen at compile time; stable ignores or clears the pref; both ends of the beta tested | M6 | — | PARTIAL | S | plan text done 2026-12-20 (T29); rule done 2026-12-20 (T52); `plodo-app/src/win.rs` uses it (T59); final in S5a-beta | See PKG-channel |
| R5-5 | Release protection text: re-marking an existing release as Latest; draft, upload, publish inside the protected job; R8 wording | M6 | — | DO-HERE | H | done 2026-12-20 (T29 plan text, T53 checklist) | Plan text and checklist updated |
| R5-6 | P4.4 pass rule: user-Desktop `plodo.lnk` starts 2.0 when `--desktop-shortcut` was forwarded | M0a | — | DO-HERE | H | done 2026-12-20 (T29 plan text, T28 runbook) | Plan text and runbook row |
| R5-7 | Text: range 41–63 composition in §13; drop "review round 1" line in §4.0 | — | — | DO-HERE | S | done 2026-12-20 (T29): no line moved before line 1295, §24 appended (plan now 1307 lines) | Plan text; new §24 revision log |

## P. Out of scope, recorded so nothing is lost

| id | title | ms | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| BR | Backend recommendations §6.3 items 1–8 and 10 (item 9 is in G0.3) | — | Q9 | HUMAN-BLOCKED | HUMAN | open-human | Owner schedules them; `/api` is not touched by this migration |
| DOC-09 | `09-spike-results.md` kept current (gate tables, defects, findings) | all | T04 | DO-HERE | PM | ongoing (created by T04 with §L0) | Exists after T04; every spike and finding has a row |
| DISK | Disk hygiene on `/srv/dev`: clean the Rune spike target after writing down what a rebuild needs; survey of stale target dirs (report only); disk budget for Rune builds (D9, D12) | all | T04 | DO-HERE | H | done 2026-12-20 (T55): spike target cleaned, `/srv/dev` 27 GB free, `presenter/target` 1.6 GB after T09's rebuild; survey written (other projects' space: Owner review 31) | `09-spike-results.md` §L0 has the rebuild note; `df` before and after in the report; survey in `/srv/dev/tmp/plodo-disk-survey.txt` |

## Q. Follow-ups found in the closing round (batch 12, 2026-12-20)

None of these blocks the hand-over. The DO-HERE ones and the "here" half can be given to agents in one small batch (13).

| id | title | milestone | deps | class | owner | status | verification |
|---|---|---|---|---|---|---|---|
| FU-clock | The overlay's `poll` clock is decoupled from wall time: a `--trace` run takes its time from the trace's t (Owner review 85) | M4 | T16b | DO-HERE | S | done 2026-12-20: tooling runs take the overlay clock from frame / --fps (overlay_wire); `cli_overlay_trace_equals_pose` at 10/60/120 fps and `cli_overlay_trace_repeats` | `cargo test -p plodo-app --test cli` and `--test overlay_trace`: the same trace twice, and with a slowed wall clock |
| FU-visual | The visual gaps no test checks: Start's play icon 22 px against 16 px; the trend arrow's `margin-left: -1rem`; the select's chevron; the select 10.7 px narrower than the screenshot; `setup-empty`: the third slot lies under the Start button; `session-reconnecting`: the third card runs under the footer (Owner review 81 to 83) | M3 | T64 | DO-HERE | S | partial 2026-12-20: slot wrap fixed, scroll behaviour confirmed as the old CSS, play icon, trend arrow and select arrow fixed from the old CSS with tests and boxes (Owner review 82, 83); still open: the select is 10.7 px narrower than the screenshot (needs a second display in `scenes.rs`, not this agent's file), and 5 x-edge px of Start (Owner review 82); `KNOWN_DIFFERENCES` still has 9 entries, not the 7 crop entries | Each gap fixed from the old CSS and given a box in `*.boxes.json` or a test; `--test snapshots` with at most the 7 crop entries left; new review sheets |
| FU-state-clock | `Intent::Sample` cannot step `state.clock` backwards after a scene is posed (Owner review 84). Harmless today | M2 | T67 | DO-HERE | H | done 2026-12-20: `Intent::Sample` older than the clock is ignored whole; test `sample_older_than_the_clock_is_ignored` | A unit test in `plodo-core` (`app`): a sample older than the clock leaves the clock as it is |
| FU-pin-check | The CI's "Rune pin check" is an `echo` and a `grep`. Replace it by a real check that needs no `rune` CLI (an `xtask` step: one rev in `presenter/Cargo.toml`, `spikes/Cargo.toml` and both lock files), or install the CLI in the job (R2) | M6 | T16b | DO-HERE | H | here done 2026-12-20 except one step: `cargo xtask pins` (xtask/src/pins.rs, 11 tests) checks the rev in presenter/Cargo.toml, spikes/Cargo.toml, spikes/p4-update/Cargo.toml and both lock files; `presenter-ci.yml` runs it (ubuntu job and the guarded step), `actionlint` clean. Open: `cargo xtask ci` does not call it yet (ci.rs was not in the owner list); the CI run never happened | `cargo xtask ci` fails when one of the four places names another rev; `actionlint` clean |
| FU-runbook | Gate runbook: command placeholders filled from the spikes' READMEs; "If P1 fails" has two ways (Owner review 54, 86) | M0a | T61 | DO-HERE | PM | done 2026-12-20 (PM: no placeholder left; P1, P2, P3, P4, PREP-3 carry their commands; P2.5 names `p2-shell.app`) | `grep -c "exact command: filled in" gate-runbook.md` gives only the change note |
| FU-tray-template | A black template image of the tray icon for the macOS menu bar (Owner review 60) | M2 | T60 | PARTIAL | H | here half mostly done 2026-12-20: `brand/tray-template.svg` (black on transparent) rendered to `tray-template.png` (64) and `tray-template@2x.png` (128), in the manifest and the app's assets, `assets --check` ok; `tray::icon()` in plodo-app/src/tray.rs builds the template icon on macOS only (cfg; never compiled for macOS). Open: `app.rs` `start_tray` must call `tray::icon(TRAY_ICON_PNG)` instead of `TrayIcon::from_png` (not an owned file) | Here: `cargo xtask assets --check`. Final: the look in the macOS menu bar, light and dark (P2.1, manual matrix) |
| FU-win-check | `cargo check -p plodo-api -p plodo-app --target x86_64-pc-windows-gnu` (the updater's `make_platform`, `win.rs`, the Windows half of the loop breaker) | M6 | T44 | HUMAN-BLOCKED | HUMAN | open-human | `aws-lc-sys` needs `x86_64-w64-mingw32-gcc`. Owner: install the package `mingw-w64` on this box (agents have no sudo) and let the PM run the check, or push and read the first Windows runner job. Same for macOS: only a runner compiles it |

## Counts per class

Regenerate with:
`awk -F'|' 'NF>8 && $6 ~ /DO-HERE|PARTIAL|HUMAN-BLOCKED/ {gsub(/ /,"",$6); c[$6]++} END {for (k in c) print k, c[k]}' PROGRESS.md`

As of 2026-12-20 after batch 12 (the loop is closed), 252 rows (new: the seven follow-ups of table Q):

| class | rows | done | not done | of the not done |
|---|---|---|---|---|
| DO-HERE | 106 | 89 | 17 | **4 that agents can still do now:** FU-clock, FU-visual, FU-state-clock, FU-pin-check. 1 waits for the owner twice: R12 (wording against the upstream licences, Owner review 45; the brand files' licence, 46). 5 plan defaults in force, never `done` until the owner confirms (Q2, Q6 to Q9). 2 bookkeeping rows (`ongoing`: T-RULES, DOC-09). 5 not scheduled (M8-readme at cut-over; M9-pkg and R4 with Linux, Q2; R2 and R16 close with the project) |
| PARTIAL | 60 | 0 | 60 | 52 have their "here" half (checked on Linux, headless); 1 has an open here half that an agent can do (FU-tray-template); 7 have none yet because they wait for the gate or a milestone (OV-nogpu, PKG-remove, PKG-bundle, CI-release, CI-vendor, M7-fix, M9-hard). **None can close without macOS, Windows or a pushed CI run.** `plodo-api` and `plodo-app` were not even compiled for Windows or macOS (FU-win-check) |
| HUMAN-BLOCKED | 86 | 0 | 86 | all `open-human`: the owner's answers (Q1, Q3 to Q5, Q10, Q11), the backend gate G0 with the four API findings (API-F1 to API-F4), the M0a gate on hardware (`gate-runbook.md`), the M0b spikes' human halves, signing and release, the manual matrix, FU-win-check |

Done (89): batch 01: WS, CORE-types, G0-STUB, RUNE-L0, B1, B16, B20, M2, M5, R13, and M6 (nothing to build).
Batch 02: G0-STUB2, CORE-machine, CORE-stats, API-rest, F10, F16, B2, B3, B4, B9, B11, B12, B19, B21, M3, M11.
Batch 03: CORE-particles, API-stream, B6, B7, B10, B14, B15, TEST-unit, TEST-contract, TEST-drift-sse1, TEST-manual-doc,
APP-model, APP-display, UI-contrast, CI-deny.
Batch 04: PREP-4, M1-x1, M1-x2, CI-protect-doc, R5-1, R5-5, R5-6, R5-7, DISK.
Batch 05: API-net, APP-persist-model, PKG-compat, R8, R11.
Batch 06: E2E-stub, F4, S3-local, TEST-drift-rest, TEST-drift-sse2, UI-assets, SPK-WS.
Batch 08: UI-theme, B19-idle.
Batch 10: UI-comp-1, UI-comp-2, UI-comp-3, UI-screens, APP-effects, B5.
Batch 11 (wave 11a): APP-view, UI-fix10.
Batch 12: S6-auto, FX-devtools, TEST-flows, TEST-tree, TEST-motion, M2-x2, M3-x2, UI-fidelity, UI-scenes, UI-a11y, F1, F3, F5, F6,
F13 (B9's reopened case closed), and FU-runbook (PM).

**No batch is left.** The loop of planned batches is closed (D36 to D38). What agents can still do without a human is
the small batch 13 of table Q: FU-clock, FU-visual, FU-state-clock, FU-pin-check and the here half of FU-tray-template.
Everything else needs the owner: see `HANDOVER.md` for the ordered list.

RUNE-L0 passed on 2026-12-20: the 36 rows that were `gated (RUNE-L0)` (DO-HERE and PARTIAL together) are now `queued`; they stay in
the last batches (08–11 since the re-cut after batch 02) by working rule 3. One row is still gated: PKG-bundle, on GATE.

Tools on this box since batch 06: `dotnet` 8 SDK under `/srv/dev/cache/dotnet` (T17; `presenter/contract/env.sh`), `actionlint`
under `/srv/dev/cache/actionlint` (T16), the Rust target `x86_64-pc-windows-gnu` (T47). Still missing: `xvfb-run` and any
display (so the Electron baseline was never started), a Vulkan driver (Rune paints with its CPU painter), the `rune` CLI,
and `x86_64-w64-mingw32-gcc` (so `plodo-api` and `plodo-app` cannot be checked for Windows: FU-win-check).
After batch 12: both `target/` folders are removed, 26 GB free (91 % used).
Disk: `/srv/dev` has 26 GB free after wave 11b and `cargo clean` in `presenter/` on 2026-12-20. Wave 11b reached the 12 GB
floor with four agents building test targets of `plodo-app` (T33 stopped there): batch 12 is dispatched from 19 GB or more after warming. A whole-workspace `cargo xtask ci` leaves 11.5 GB in `presenter/target`. Rule for batches 10 and 11: D28 and
the table at the top of `batch-10.md` (20 GB free and a cleaned target at the start of each wave). What fills the disk is listed in D12. The reaper
deletes free slots' `target/` below 15 % free (the case today); our held slot is safe.

## 2026-12-22: "Copy QR code" button (session ID box)
A fourth button beside copy: puts a branded QR code of the join link (`https://www.plodo.io/#/start/<code>`, the site of the backend the build
talks to) on the clipboard as a picture, to paste into a slide (`plodo-app/src/qr.rs`: `qrcode` for the matrix, `tiny-skia` for the drawing,
`arboard` for the clipboard, since Rune's own clipboard holds text only). Level H, the square logo on a white badge in the middle, plodo blues,
white card with the standard quiet zone and transparent rounded corners, 1170 px. Verified: a strict independent decoder (`rqrr`) reads it back
in a test; on macOS the real clipboard holds the picture (PNG/TIFF) and Apple's Vision detector reads the pasted PNG. Choices: modules touch and
the finder patterns keep square geometry, because `rqrr` refuses gaps and round finders (phones would likely cope; not tried). NOT verified:
the Windows clipboard (arboard/clipboard-win) and pasting into Keynote or PowerPoint. Owner: `deny.toml` now allows BSL-1.0 (clipboard-win,
error-code; Windows only). No code text under the QR yet (no text drawing in the picture; the code is on the slide anyway if the owner adds it).

## 2026-12-22: reaction layout and edge glow (Settings)
Settings, "Celebration settings": a picker of four layouts and a separate "Edge glow" switch (`plodo-core/src/layout.rs`, `motion.rs`,
`plodo-ui/src/components/layout_picker.rs`, `overlay.rs`; saved as `layout` and `glow` in the prefs, defaults bottom right and no glow).
Layouts: bottom right (right third, lower third), bottom left, full width (lower fifth), all sides (a band a sixth of the shorter side deep
along every edge, the emoji drifting inward). Tests keep every flight of every layout inside its band over a grid of random numbers.
Changed on purpose: the old motion rose 45 to 80 % of the screen height, not the lower third; it now stays in the band, so even
"bottom right" is less intrusive than before (owner: the slide is what matters). The glow is a soft radial wash (peak 20 %, 1.1 s, at most 12
at once, none under reduced motion) in the emoji's colour (a table for the eight palette emoji, blue for others) centred on the screen edge
where the emoji enters; several emoji at once blend by overlap. Verified headless (`ci/render-scenes.sh` renders `overlay-*` at 1.0 s) and in
tests; the live app restored layout and glow from the prefs file on macOS. NOT verified: the overlay with these settings above Keynote or
PowerPoint on a real screen, the Windows overlay, and the glow's look on a bright slide.

## 2026-12-22: security audit fixes (branch `security-audit-fixes`)
Join limit before the code lookup (600 a minute per address), updater fails closed and opens only release URLs, CI split into build,
deploy and release jobs, no caches in release builds, test-tooling overrides (`docs/web/SECURITY.md` findings 19 to 21). Verified: web tests,
`cargo xtask ci` on macOS, and a local `wrangler deploy --dry-run` from the build artifact. NOT verified: the changed workflows on GitHub
(the deploy and release jobs only run on master), an update check of a released app after this change.
**Owner:** follow-up repository and hosting settings were handed over separately. The 600 limit is a choice made without the owner.

## 2026-12-23: SonarQube Cloud

Analysis runs from `.github/workflows/sonar.yml` (settings in `sonar-project.properties`, `presenter/spikes` excluded). Shell tests in the
CI and smoke scripts use `[[ ]]`. Verified locally: `smoke.sh`, `render-scenes.sh`, `next-version.sh` (same output), `cargo xtask ci` (macOS).
Unverified: `make-dmg.sh`, `make-release-files.sh` and `setup-update-key.sh` were not run.

## 2026-12-23: licensing and legal documents (branch `legal-and-attribution`)
Owner decisions: keep AGPL-3.0 (major licences only), contributor agreement for later dual licensing, brand and artwork out of
the AGPL. Added `NOTICE`, `BRAND.md`, `CLA.md`, `CONTRIBUTING.md`, the notices files and their CI checks (`cargo xtask notices`,
`web/scripts/notices.mjs`), a rewritten privacy policy, a terms page on the site with a line in the app, and a draft EULA in `docs/legal/`. The licence texts of the Rust dependencies now
ship with the app. Verified on macOS: `cargo xtask ci`, assets check, web typecheck, both test suites and
build, a local bundle holds both licence files, the Settings scene. NOT verified: Windows packaging, the workflows on GitHub, the
"Open-source licences" link (it works only after the merge), `plodo.exe --licenses` output on Windows.
**Owner:** a lawyer's review of `CLA.md`, `BRAND.md`, `docs/legal/` and the privacy policy; a private contact address for the
privacy policy (GitHub issues are public); a written assignment of the code from Lars Baunwall to thinkability ApS
(the legal documents name the company); its CVR number, address and contact email for the terms and privacy pages. Consider serving the
Quicksand font from the site itself instead of Google Fonts.

## Dock icon and tray click (branch `dock-icon-and-tray-click`)
Owner report: the window disappears under PowerPoint's presenter view. Owner chose a Dock icon (so it is in Cmd-Tab) while the
window is open or a session runs, and a first tray click that brings a covered window forward instead of hiding it (macOS: hide
only when the window has the keyboard; Windows and Linux unchanged). Verified on macOS: `cargo xtask ci`; a bundle is `accessory` with the window hidden and `regular` with it open; with Finder in
front of the open window, running the tray toggle brought plodo to the front and running it again hid it (temporary probe, not a real
click). NOT verified: a real tray click and Cmd-Tab over PowerPoint's presenter view; the overlay after the app switches from
accessory to regular at run time, and over PowerPoint in its own full-screen Space.
Known limit: with the window closed during a session the Dock icon stays and clicking it opens the window, but Cmd-Tab only
activates the app (no reopen is sent, and Rune has no app-activation hook that was found).

"Stay on top" (same branch, owner request): a pin button at the right of the tab bar (my placement and my own thumbtack
drawing; label "Stay on top"), saved in the preferences, macOS only. The window goes to level 26, just under the overlay (27),
on every Space; set through `objc2-app-kit` (`plodo-app/src/pin.rs`) because Rune stops at the floating level. While the window
is pinned and open the app has NO Dock icon: a probe showed macOS keeps the window off another app's full-screen Space
otherwise. Verified on macOS with a temporary probe: level 26 under 27, visible over a full-screen test app, level 0 and Dock
icon back when unpinned; it stayed through focus moving to plodo and back over that app, and came back after a restart. The on
state was rendered in light and dark. NOT verified: PowerPoint itself, or several displays. Windows has no button: no public Rune handle for the main window was found.

Tooltips and copy notice (same branch, owner request): every button, switch, tab, select and reaction-menu item has a short
tooltip (text links have none); "Copy to clipboard" became "Copy session code" and "Open in browser" became "Open the join
page". Copying shows "Code copied" or "QR code copied" for 1.6 s above the footer (the QR one only when the picture reached
the clipboard). All wording is mine, for the owner to check. Verified on macOS: tests, renders of the notice, and a hover over
the pinned window opens a tooltip above it; a real click on the pin toggles the window level. NOT verified: a real click on the
copy buttons in the running app, the slide and fade by eye, whether the tooltip of the disabled Start button shows, and Windows.
The pin's tooltip is "Keep this window above other apps".

## Updater dialogs (branch `update-dialog`, owner request)
macOS: the alert is built in `plodo-app/src/dialog.rs` (JavaScript for Automation `NSAlert`) with the bundle's `plodo.icns`
instead of the folder icon; a pinned window steps down while a dialog is open. New wording on every update dialog (mine, for
the owner to check). Windows and Linux keep Rune's dialogs with the new text. Verified: `cargo xtask ci`; a trial of the same
script showed the icon. NOT verified: the dialogs from a real update in the built app, the layering over a pinned window, and
Windows.

## 2026-12-26: audience join screen (branch `join-redesign`)
A join link joins by itself and shows one screen without the site menu; typing a code on the home page leads to the same reaction
screen. A vote refused with 401/403 shows "session ended" (the audience has no stream, so this shows on the next tap); a vote 429
is silent. Verified in Chromium against the local Worker: join, votes on the presenter stream, unknown code, ended after DELETE;
connecting, join 429 and offline by request interception. NOT verified: a real phone, Safari, Firefox, a screen reader, the built
site under its CSP headers.
**Owner:** approve the new audience wording (proposed, not agreed); a server error on join shows the "check your internet
connection" text; opening a join link now makes a Worker request on load (`ARCHITECTURE.md` updated to say so).

## 2026-12-26: new front page (branch `frontpage`, owner request)
The setup screen dropped the illustration. All eight reactions are on screen; press to pick up to three, press again to drop;
a number shows the order. The reset button and the dropdown under a slot are gone from the screen. The two long footer lines
became "Support plodo · plodo.io"; the terms line sits under Start. **Owner:** all new wording ("New session", "Pick up to
three reactions", "0 of 3", "Support plodo", "Three at most. Remove one first.") and the tile sizes are proposals.
Verified: `cargo xtask ci`; renders in light and dark. NOT verified: the running app by hand, Windows, a screen reader.
Left over: the dropdown component and its intents in `plodo-core` are no longer used by any screen.

## 2026-12-26: screen names in the screen list (branch `screen-names`, owner request)
The list shows each screen's name, the primary first (no size: the owner found it made entries too long). macOS: `NSScreen.localizedName`, matched to Rune's screen by its top-left
corner. Windows: the monitor's friendly name through `display-info` (Apache-2.0, a Windows-only dependency, since our crates
forbid unsafe code). Linux: Rune's connector name. No name: "Primary" / "External N". The saved screen choice is
unchanged. Verified: `cargo xtask ci` on macOS; the matching on the built-in screen; a render with a long name. NOT verified:
an external screen or projector on a real machine (unit test only), Windows beyond CI's build and tests, very long names in the dropdown.

## 2026-12-26: edge glow after Siri (branch `screen-names`, owner request)
A reaction's glow is a band with a lit rim and a soft bloom where its emoji comes in, its colour running in from the
previous one (the owner asked for it local: no sliding, no frame round the screen). Generated bitmaps (`overlay/glow.rs`), no
shader. Coffee, poo and eagle now glow warm orange, coral and sky blue instead of browns. Verified: `cargo xtask ci`; headless
renders on white. NOT verified: on a real slide (dark ones too), the motion by eye, frame cost on a large screen, Windows.
After the owner's review the glow is at 70 % of its first strength, fades further into the screen, and its outermost
rim is at half of that again.

## 2026-12-26: session screen, recap and shared style (branch `screen-names`, owner approved the mockup)
The session screen is an invitation (code, QR) until the first reaction, then the pace of the last minute, a lane per
reaction over the whole talk and the biggest 30 seconds. Ending a talk with reactions shows a recap with "Copy summary".
The talk's timing (10 s buckets, `plodo-core/src/timeline.rs`) is saved with the session, so a restart keeps it. Body
text is now the system font; the start button is blue; the status is a dot and words; Settings is a few rows. The recap
is free (no premium gating yet). No server change.

New wording and numbers, all proposals for the owner to change: the strings at the end of `app/strings.rs`; "Copy code",
"Copy QR", "Open page", "Start", "Now"; "Report a bug or idea", "Source code on GitHub", "Celebration"; a moment needs 3
reactions in 30 s; lanes have 14 to 28 bars. The mockup's "toughest minute" and "ended on a high" were left out: they do
not fit every reaction, so the recap shows each reaction's biggest burst instead. The Settings texts about support and
getting involved were cut to links.

Verified: `cargo xtask ci`; headless renders of every window scene, light and dark; the rendered QR codes decode to the
join link; a test opens the screen list at its new place and finds every entry inside the window. The system font is
San Francisco on macOS (found as "System Font"; `system-ui` does not resolve in Rune). NOT verified: a real talk in the
running app by eye, scanning with a phone, the font on Windows (meant: Segoe UI) and Linux.
