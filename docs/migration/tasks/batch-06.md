# Batch 06 — two waves: 06a (end to end, soak, loop breaker, Electron baseline) and 06b (assets, drift guard, spikes workspace, CI)

Backlog: `../PROGRESS.md`. Queue: `queue.md` (06a = its batch 06, 06b = its batch 07; PROGRESS.md D16). Send each fenced
brief below as it is; each one is complete on its own. Written 2026-12-20 after batch 05 (T21, T22, T14, T13 done;
`cargo xtask ci` passes). `/srv/dev` has 26 GB free.

**Rune in this batch.** No task writes code that uses Rune. One task, T56 in wave 06b, compiles Rune: `cargo check`
only (about 0.2 GB), for the spikes workspace. Rune-dependent work proper starts with batch 08.
**Disk floor.** The PM runs `df -h /srv/dev` before each wave and dispatches only with **15 GB or more free** (D9;
needed for 06b because of T56, kept for 06a to have one rule). Expected use: 06a about 0.6 GB (Electron and
`node_modules`), 06b about 2.5 GB (.NET SDK and packages 1.5 GB, API build, Rune check 0.2 GB).

| wave | task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|---|
| 06a | T18 | Sonnet | E2E-stub, F4, M1-x3 and M1-x4 (tools for the owner), TEST-live (test written) | `presenter/crates/plodo-api/tests/{e2e_stub.rs,live.rs,common/}`, `presenter/crates/plodo-api/Cargo.toml`, `presenter/xtask/src/record_sse.rs`, `presenter/xtask/Cargo.toml`, one help line in `presenter/xtask/src/main.rs` |
| 06a | T19 | Sonnet | S3-local, R10 (here half), B19 (soak half) | `presenter/crates/plodo-api/src/{stream.rs,driver.rs}`, `presenter/crates/plodo-api/tests/soak.rs`, additions to `presenter/crates/plodo-mock/` |
| 06a | T47 | Sonnet | PKG-loop, S5a-loop (loop-breaker half), R7 (code mitigation, part) | `presenter/crates/plodo-legacy/` (whole crate) |
| 06a | T23 | Sonnet | PREP-3 | `presenter/spikes/electron-baseline/` (new folder) |
| 06b | T12 | Sonnet (queue had Haiku, D19) | UI-assets, R12 | `presenter/assets/`, `presenter/THIRD_PARTY_NOTICES.md`, `presenter/xtask/src/assets.rs`, `presenter/xtask/Cargo.toml`, two help lines in `presenter/xtask/src/main.rs` |
| 06b | T17 | Sonnet | TEST-drift-rest, TEST-drift-sse2 | `presenter/contract/` (new folder), `presenter/xtask/src/drift.rs`, `/srv/dev/cache/dotnet*`, `/srv/dev/cache/nuget`, `/srv/dev/tmp/plodo-api-build` |
| 06b | T56 | Haiku | SPK-WS (D9 rule 2) | `presenter/spikes/` except `electron-baseline/`, `rune-linux-check/src/` and `rune-linux-check/evidence/` |
| 06b | T16 | Sonnet | CI-ci, CI-contract, CI-nightly | `.github/workflows/presenter-*.yml` (worktree root), `/srv/dev/cache/actionlint` |

## Who has what

- **Frozen in both waves: `presenter/Cargo.toml`, `deny.toml`, `rust-toolchain.toml`, `presenter/README.md`.** A new
  dependency goes into the crate's own manifest with `cargo add`; `Cargo.lock` changes through cargo only.
- **06a, `plodo-api` is shared file by file.** T19 alone changes `src/`. T18 alone changes `Cargo.toml` (the `live`
  feature) and adds the test files named above. `tests/driver.rs`, `tests/contract_*.rs` and the fixture are frozen.
  `plodo-mock`: additions by T19 only. `xtask`: T18 alone (the wave's one task that may add an `xtask` dependency).
- **06b, `xtask` is shared file by file.** T12 has `Cargo.toml`, `assets.rs` and `main.rs` (it also writes T17's help
  line); T17 has `drift.rs` only and adds no dependency.
- **Interfaces fixed here so that tasks of one wave can refer to each other:**
  - Baseline timestamp file (T23; T26 reads it later): UTF-8 text; first line
    `# plodo-frames v1 app=electron-baseline sprites=<n> width=<px> height=<px> scale=<factor>`; then one line per
    `requestAnimationFrame` callback with the callback's timestamp in milliseconds as a decimal number.
  - `cargo xtask drift` (T17; T16 calls it): no arguments = offline check, exit 0 when the client's and the stub's
    contract table matches `presenter/contract/swagger.snapshot.json`; `--fresh <file>` = compare a just exported
    swagger file with the snapshot. The export itself is `presenter/contract/export-swagger.sh <out-file>`.
  - `cargo xtask assets --check` (T12; T16 calls it): exit 0 when every vendored file matches the checksum manifest.
- `presenter/target` is shared; cargo serialises access. `PROGRESS.md` and `tasks/`: PM only.

## Between the waves and after the batch

- **After 06a, before 06b (short check, D16):** in `/srv/dev/worktrees/plodo/slot-1/presenter` run `cargo xtask ci`;
  read the four reports; commit; `df -h /srv/dev` (floor 15 GB). Nothing else: no PROGRESS.md round.
- **After 06b (full round):** `cargo xtask ci && cargo xtask bug-table && cargo xtask assets --check && cargo xtask drift
  && crates/plodo-mock/smoke.sh`; `for i in 1 2 3 4 5; do cargo test -p plodo-api --test soak --test e2e_stub || break; done`;
  `cargo tree -p plodo-core -p plodo-api -p plodo-mock -p plodo-legacy -e normal | grep -ci rune` prints 0;
  `git status --short --ignored api/ client-app/ presenter-app/` prints nothing; in `presenter/spikes`: `cargo check --workspace`;
  read every `OPEN:` and `INFERRED:` of the reports; move shared dependencies to `[workspace.dependencies]`
  (`plodo-legacy` among them); update PROGRESS.md and `queue.md`; write `batch-08.md`; commit.

---

# Wave 06a

## T18 — end to end against the stub, the live variant for QA, `xtask record-sse` (Sonnet)

```text
You are writing the end-to-end test of the plodo presenter rewrite (an Electron desktop app being rewritten in Rust).
The presenter creates a voting session over REST and holds one event stream (Server-Sent Events) on which the server
sends a `vote` event per audience vote. A REST client, a stream client and a driver exist and are tested piece by
piece. Missing: one scripted run of the whole exchange, the same run for the real QA server (which is down today, so
it is written and compiled, never run here), and a small tool that records the raw bytes of a real stream.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this wave: in presenter/crates/plodo-api: tests/e2e_stub.rs, tests/live.rs, a helper module
  tests/common/ (new), and Cargo.toml; in presenter/xtask: src/record_sse.rs (a placeholder today), Cargo.toml and
  the ONE help line for `record-sse` in src/main.rs.
- Do not edit: anything under plodo-api/src/ (another agent changes stream.rs and driver.rs now), the other test
  files, plodo-mock, plodo-core, presenter/Cargo.toml, deny.toml. If the test needs something that src/ or the stub
  does not offer, do it inside your test helper and name it in the report.
- A new dependency goes into the crate's own Cargo.toml with `cargo add` (if the name is in
  [workspace.dependencies] of presenter/Cargo.toml, use `workspace = true`). Never type a version from memory.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- NO request may leave this machine: everything you run talks to 127.0.0.1. The live test is compiled only.
  Stop only processes you started, by their PID.
- Three other agents work in the same workspace now (plodo-api/src, crates/plodo-legacy, spikes/electron-baseline).
  A build can fail on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10 times).

READ FIRST (only these)
- presenter/crates/plodo-api/tests/driver.rs (how a test starts the stub, the harness with a real SessionMachine)
  and src/driver.rs lines 1-200 (DriverInput, EventSink, Transport, ApiTransport, Driver, DriverHandle).
- presenter/crates/plodo-api/src/config.rs (Endpoints, the env overrides PLODO_API and PLODO_STREAM) and rest.rs
  (public items).
- presenter/crates/plodo-mock/README.md.
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 77-253 (all endpoints: create, delete, join, vote,
  the stream).
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md line 812 (the live run) and lines 806-807 (what the
  recorded fixture is for). Lines are long: read them whole.

BUILD
1. tests/common/: one scripted run, written once and used by both tests. Input: the endpoints. Steps: the host side
   goes through the driver with a real SessionMachine (as tests/driver.rs does): create a session with three palette
   emoji, wait for the stream to be open; the audience side is plain reqwest calls in the helper (the presenter has
   no audience client and must not get one): join the session, cast 10 votes spread over the three options; wait
   until the machine has counted 10 votes with the right count per option; end the session; assert that `terminate`
   was seen and the machine ends in Phase::NoSession with no notice. Every wait has a deadline and a failure message
   that says which step timed out.
2. tests/e2e_stub.rs: the run against a plodo-mock started in the test on 127.0.0.1 (port 0). Add: a second audience
   member's votes are counted too; a vote for an emoji that is not an option of the session is not counted (B20)
   if the stub lets it through. Real time under 5 s in total.
3. tests/live.rs: the same run against the endpoints from the environment, default QA. The whole file is behind
   `#![cfg(feature = "live")]` and each test is `#[ignore]`, so that the plan's command
   `cargo test -p plodo-api --features live -- --ignored` runs it and nothing else does. Add the feature `live = []`
   to plodo-api/Cargo.toml. On a failure the message must tell the owner what to look at (which step, HTTP status,
   the server's problem title); never print a token.
4. xtask record-sse: `cargo xtask record-sse --out <file> [--api <url>] [--stream <url>]` (defaults: QA, with the
   same env overrides as the client). It creates a session, opens the stream with header auth, joins as audience,
   casts ONE vote, deletes the session and writes every byte the stream delivered, unchanged, to <file>, until the
   server closes the stream or 10 s pass after the DELETE. It prints the HTTP status and the content type of the
   stream response and the number of bytes written. It needs the raw bytes, so it uses reqwest directly, not the
   parsed stream of plodo-api. Replace the help line in main.rs ("not implemented yet").
   Test (in record_sse.rs, against a plodo-mock on 127.0.0.1): the recorded file contains `event: vote` with the
   emoji and `event: terminate`, and replaying the file through plodo-api's parser
   (`EventStream::from_byte_stream`) gives Vote then Terminate. Do not overwrite the checked-in fixture
   tests/fixtures/session-stream.sse: that is for the owner, with the real server.

IF IN DOUBT
- Do not invent a rule the contract document does not have. Mark the spot with `// OPEN:` and name it in the report.
- If the stub behaves differently from 03-api-contract.md, do not change the stub: report the difference.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- for i in 1 2 3 4 5; do cargo test -p plodo-api --test e2e_stub || break; done
- cargo test -p plodo-api --features live --no-run            (compiles; do NOT run it)
- cargo test -p plodo-api -- --ignored 2>&1 | tail -3         (without the feature: no live test exists)
- cargo test -p xtask record_sse
- cargo clippy -p plodo-api -p xtask --all-targets --features plodo-api/live -- -D warnings
- cargo fmt -p plodo-api -p xtask -- --check     (if it complains about a file that is not yours, say so; do not format it)
- cargo deny check licenses
- cargo tree -p plodo-api -e normal | grep -ci -e rune -e plodo-mock        (prints 0)

REPORT BACK in at most 15 lines: files changed (names only), the steps of the run and their deadlines, how the live
test picks its endpoints, the exact commands the owner runs for M1-x3 (live test) and M1-x4 (recorder), dependencies
added with versions, test counts per file, the result of each acceptance command, every OPEN point, every difference
between stub and contract document, blockers. Never paste code in the report.
```

---

## T19 — soak against the stub: silent gaps, read timeout, recovery, gap marker (Sonnet)

```text
You are writing the soak tests of the network layer of the plodo presenter rewrite (an Electron desktop app being
rewritten in Rust). The presenter holds one long-lived event stream (Server-Sent Events); the server sends a `vote`
event per audience vote and NOTHING in between, and the cloud front end in front of it is believed to close a stream
after about 4 minutes of silence. A talk has longer silences than that. Every closed stream is a window in which
votes are lost for good. This task proves, with a paused clock and with the local stub server, what the client does
in silence and after a drop, and makes the two settings that the later measurement against the real server will fill
in (read timeout, proactive reconnect) usable from the driver.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this wave: presenter/crates/plodo-api/src/stream.rs and src/driver.rs, the new file
  presenter/crates/plodo-api/tests/soak.rs, and you may ADD to presenter/crates/plodo-mock/ (additions only: its
  existing tests, smoke.sh and public API stay unchanged).
- Do not edit: plodo-api/Cargo.toml (another agent adds a feature there now; the test-util feature of tokio and the
  plodo-mock dev-dependency are already present; if you need a dependency, stop and report it), the existing test
  files of plodo-api (tests/driver.rs and tests/contract_*.rs must pass unchanged: no breaking change to a public
  item they use), plodo-core, xtask, presenter/Cargo.toml.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
  No request may leave this machine: tests talk to 127.0.0.1 only. Stop only processes you started, by their PID.
- Three other agents work in the same workspace now (new test files in plodo-api/tests and xtask,
  crates/plodo-legacy, spikes/electron-baseline). A build can fail on a half-written file of theirs: that is not
  your bug. Wait 60 s and retry (up to 10 times). Save your own files only in a state that compiles.

READ FIRST (only these)
- presenter/crates/plodo-api/src/stream.rs, whole (StreamSettings, StreamEnd, `EventStream::from_byte_stream`).
- presenter/crates/plodo-api/src/driver.rs, whole: the Transport and NetStream traits, how a stream end becomes
  `StreamEnded`, the unit tests' fake transport and paused clock (lines 400-790).
- presenter/crates/plodo-core/src/machine.rs: the table at the top, `votes_may_be_missing` (where it is set and
  where it is cleared), `StreamEnded`, `StartRetryTimer`, test `b19_gap_marker`.
- presenter/crates/plodo-mock/README.md and the public functions of src/control.rs (close_streams, cut_streams,
  send_comment, set_keepalive, fail_stream_connect).
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 1002 and 1058 (spike S3 and risk R10; long lines,
  read them whole).
- /home/lars/Repos/plodo/docs/migration/PROGRESS.md decisions D1 and D3 (under "PM decisions after batch 02").

FIXED BY EARLIER DECISIONS (do not change)
- D1: the session machine owns the backoff and the retry timer. The stream client opens ONE connection per call;
  the driver has no retry loop of its own.
- D3: the read timeout is off by default. Its value comes later from a measurement against the real server.
- A "proactive reconnect" is therefore not a second mechanism: it is the read timeout set below the server's idle
  limit (the plan's example: 80 % of the measured limit). The stream ends with the timeout reason, the driver
  reports `StreamEnded`, the machine reconnects after its first backoff step.

BUILD
1. Settings reach the stream from the driver's caller: whoever builds the driver's real transport can give a
   StreamSettings (read timeout included) without touching the stream client's internals. If that is already
   possible, change nothing and say so. Add a helper that derives the read timeout from a measured idle limit
   (`limit * 0.8`, as the plan's example), with a unit test; it is not called by default.
2. tests/soak.rs, part A, paused tokio clock, NO sockets (with real sockets a paused clock jumps ahead while the
   test waits for the network): your own implementation of the driver's Transport trait whose stream is fed from
   the test, and a real SessionMachine in the loop (every event into `step`, every effect back to the driver).
   Cases, each with its instants checked on the tokio clock:
   a. Timeout off (the default): silent gaps of 5, 10 and 20 minutes; the stream stays open, no `StreamEnded`, the
      vote after each gap is counted, `votes_may_be_missing` stays false.
   b. Timeout set to 192 s (80 % of 4 minutes): in 20 minutes of silence the stream is ended and reconnected again
      and again; assert the number of connects, that each reconnect comes one backoff step after the timeout (take
      the delay from the machine, do not restate it), and that a vote after the silence is counted.
   c. Comment lines (keep-alive bytes) arriving every 60 s keep a stream with a 192 s timeout open for 20 minutes.
   d. The server closes the stream after 4 minutes of silence (what the cloud front end is believed to do), timeout
      off: the driver reports it, the machine reconnects after its first step, the time from the close to the open
      stream is under 5 s, and the marker `votes_may_be_missing` is set. Assert when the machine clears the marker
      again, exactly as the machine has it today.
3. tests/soak.rs, part B, real time against plodo-mock on 127.0.0.1 (port 0), under 8 s in total: the stream is cut
   mid-session (`cut_streams`) -> open again in under 5 s (measure and print it); two votes cast while the stream is
   down are NOT counted and the marker is set; a vote after the reconnect is counted; stream connect answered 503
   twice -> two more backoff steps, then open.
4. Add to plodo-mock only what part B cannot do with the control API as it is.

REPORT THE PRODUCT QUESTION, DO NOT DECIDE IT
With a read timeout below the idle limit, every long silence ends in a reconnect, and the machine then shows
"votes may be missing" although most likely none was lost. Write down exactly what the machine does today (when the
marker is set, when it clears) and what that means for a 20-minute silence with the timeout at 192 s. Do not change
plodo-core. Mark the spot in your test with `// OPEN:`.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- for i in 1 2 3 4 5; do cargo test -p plodo-api --test soak || break; done
- cargo test -p plodo-api && cargo test -p plodo-mock            (nothing that passed before fails now)
- cargo clippy -p plodo-api -p plodo-mock --all-targets -- -D warnings
- cargo fmt -p plodo-api -p plodo-mock -- --check     (if it complains about a file that is not yours, say so; do not format it)
- cargo tree -p plodo-api -e normal | grep -ci -e rune -e plodo-mock        (prints 0)

REPORT BACK in at most 15 lines: files changed (names only), what changed in src/ (public items by name, no code),
the measured recovery times, the numbers asserted in case b (connects, delays), the answer to the product question
above in three lines, what you added to plodo-mock, test counts, the result of each acceptance command, every OPEN
point, blockers. Never paste code in the report.
```

---

## T47 — `plodo-legacy`: the loop breaker's decision logic (Sonnet)

```text
You are writing the "loop breaker" of the plodo presenter rewrite. plodo is a Windows and macOS tray app; version
1.x is an Electron app, version 2.0 is a Rust rewrite that installs into a DIFFERENT folder. Old installs
(0.4.0-0.7.3) check for updates at every launch, download the 2.0 setup without asking and run it when the old app
quits. Because the old app stays on the disk, every later start of the old app would download and install 2.0 again:
a loop. The loop breaker stops it with small, reversible steps, without deleting anything. This task is the decision
logic only, over an abstract file tree, fully testable on Linux. Nothing here calls Windows.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No Windows machine. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this wave: the whole crate presenter/crates/plodo-legacy/ (today one file, src/lib.rs, with the
  argument shim and its 15 tests). New code goes into src/loop_breaker.rs; in lib.rs you add the `pub mod` line and
  nothing else changes there unless a step below says so. The existing tests stay unchanged and pass.
- Do not edit anything outside that crate. The workspace forbids `unsafe` (lint in presenter/Cargo.toml): no Win32
  call, no FFI, no `windows` crate. Prefer no new dependency; if one is needed, `cargo add` it to the crate's own
  Cargo.toml and name it in the report.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Three other agents work in the same workspace now (plodo-api, xtask, spikes/electron-baseline). A build can fail
  on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10 times).

READ FIRST (only these)
- presenter/crates/plodo-legacy/src/lib.rs, whole: the LegacyEnv trait and its method `after_successful_install`,
  `run_legacy_shim`, the marker.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 899-913 (section 11.6: the loop breaker
  paragraph and the table of paths; the lines are very long, read them whole) and line 242.
- /home/lars/Repos/plodo/docs/migration/gate-runbook.md: search for "loop" and "no-loop" and read those rows (the
  pass rule an operator will check on a real PC).

BUILD
1. A trait for what the logic needs from the system, small and without Windows types: does a path exist; rename a
   file; list the shortcut files (`plodo.lnk`) in a given folder; read where a shortcut points; point a shortcut at
   another target; create a shortcut. And a plain struct with the paths the caller supplies: the old install folder
   (`...\Programs\plodo`), the 2.0 exe, the Desktop folder, the Public Desktop folder, the pinned-taskbar folder,
   the 2.0 Start-menu shortcut path. The logic never builds a Windows path from an environment variable itself.
2. The run, a pure function over that trait. It returns a report (what was done, what was skipped and why, what
   failed) and never panics and never stops at the first failure:
   a. Only when the old install folder exists: rename `resources\app-update.yml` in it to `app-update.yml.disabled`.
   b. Only when the old install folder exists: every `plodo.lnk` in the three shortcut folders that points INTO the
      old install folder is pointed at the 2.0 exe. A shortcut that points elsewhere is left alone. "Into" is a
      comparison of path components, case-insensitive (Windows), not a string prefix: `...\Programs\plodo-presenter`
      is NOT inside `...\Programs\plodo`.
   c. Always, with or without an old folder: if the 2.0 Start-menu shortcut is missing, create it.
   Running it twice changes nothing the second time. Nothing is ever deleted.
3. The two call sites, as functions that take the trait: one for "right after a successful hand-over install" (what
   an implementation of `LegacyEnv::after_successful_install` calls) and one for "at every start of 2.0". If they
   are the same run, make them one function and say so.
4. A fake file tree for the tests (in the test module or behind `#[cfg(test)]`), able to fail a chosen operation.
5. Tests, table style, each named for its case: fresh machine without an old folder (only step c acts); old 0.7.3
   install with Desktop link and taskbar pin; old install plus a 2.0 installed from the website; second run is a
   no-op; `app-update.yml` already disabled; both `app-update.yml` and `app-update.yml.disabled` present (the old
   app was reinstalled); a shortcut that points to another program; a shortcut whose target cannot be read; the
   rename fails (the rest still runs, the failure is in the report); the path comparison (`plodo` against
   `plodo-presenter`, upper and lower case, trailing separator, forward and backward slashes).
6. One try for the Windows target, no more: `rustup target add x86_64-pc-windows-gnu`, then
   `cargo check -p plodo-legacy --target x86_64-pc-windows-gnu`. If the target cannot be installed, report the
   error text in one line and go on; do not retry and do not look for another way.

IF IN DOUBT
- The plan decides what is done; where it is silent (for example: both yml files present), choose the reversible
  option that stops the old updater, mark it `// OPEN:` and name it in the report. Do not add a step the plan does
  not have (no deleting, no registry, no uninstaller).

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass, except the last, which is reported)
- cargo test -p plodo-legacy loop_breaker
- cargo test -p plodo-legacy                               (the 15 old tests still pass)
- cargo clippy -p plodo-legacy --all-targets -- -D warnings && cargo fmt -p plodo-legacy -- --check
- cargo tree -p plodo-legacy -e normal                      (list what it depends on)
- cargo check -p plodo-legacy --target x86_64-pc-windows-gnu     (one try; pass, or the reason in one line)

REPORT BACK in at most 15 lines: files changed (names only), the trait's methods by name, the fields of the paths
struct, whether the two call sites are one function, what the report type holds, test count, the result of each
acceptance command, what the later Windows implementation must supply (one line per method: which Windows facility
it stands for), every OPEN point, blockers. Never paste code in the report.
```

---

## T23 — the Electron 8.2.5 baseline app for the proof gate (Sonnet)

```text
You are building a small throwaway Electron app, the "baseline", for the plodo presenter rewrite. plodo is a tray
app that shows a transparent, click-through, always-on-top full-screen window (the "celebration overlay") on which
emoji float up when the audience votes. The app is being rewritten from Electron to Rust. Before the rewrite is
accepted, a person will run the new overlay and the OLD technique side by side on a real Mac and a real Windows PC
and compare (a) whether the window stays above a running slideshow and (b) how many sprites it animates smoothly.
The baseline is the old technique, isolated: the old app's overlay only draws when votes arrive from a backend that
is offline, so the baseline feeds the same animation from a timer and measures itself.

ENVIRONMENT
- Linux x86_64 dev box without a display server (no X, no Wayland, `xvfb-run` is not installed). node and npm are
  installed. No person at a screen. Do not use sudo and do not install system packages.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter).
- You own for this wave: the new folder presenter/spikes/electron-baseline/ and nothing else. It is not a Rust
  crate and must not contain a Cargo.toml.
- Read-only for you: presenter-app/ (the old app, your source), api/, client-app/, the rest of presenter/,
  /home/lars/Repos/plodo/docs. Do not commit or push.
- Disk: everything goes to /srv/dev. Set for every npm command: npm_config_cache=/srv/dev/npm-cache,
  ELECTRON_CACHE=/srv/dev/cache/electron, TMPDIR=/srv/dev/tmp (never /tmp).
- Network: allowed for this task only towards the npm registry and Electron's release downloads (`npm install`).
  Send nothing else anywhere. Stop only processes you started, by their PID.
- Three other agents work in the Rust workspace next door; you share no file with them.

READ FIRST (only these)
- presenter-app/src/windows/CelebrationWindow.js (whole), presenter-app/src/background.js (whole),
  presenter-app/src/views/CelebrationScreen.vue (whole): the window flags and the Two.js sprite loop.
- presenter-app/package.json and yarn.lock: the exact resolved versions of `electron` and `two.js`.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 969-973 (the baseline's definition and the
  baseline rule; the lines are very long, read them whole) and line 179 (how the two numbers are used).
- /home/lars/Repos/plodo/docs/migration/gate-runbook.md lines 50-60 and 170-185 (what the operator does with it).

BUILD
1. package.json with `electron` pinned to exactly 8.2.5 and `two.js` pinned to the exact version the old app's
   yarn.lock resolved, no other runtime dependency, no bundler, no Vue: plain JavaScript files loaded by Electron.
   Create the lock file with `npm install`, then prove it with `npm ci`. `.gitignore` for node_modules and output.
2. The main process: the overlay window with exactly the old flags and calls (transparent, frameless,
   simpleFullscreen, useContentSize, always on top at the level and relative level the old code uses, mouse events
   ignored, not focusable, the Dock hidden on macOS, and every other option CelebrationWindow.js and background.js
   set for this window). Next to each flag a comment with the old file and line it comes from. Do not "improve" a
   flag: where the old code looks wrong, copy it and note it in the README.
3. The renderer: the ORIGINAL Two.js loop from CelebrationScreen.vue (same sprite creation, same per-frame update,
   same removal rule, same emoji rendering), fed by a timer instead of votes so that a chosen number of sprites is
   alive at the same time, steadily. Say in the README how the feeding rate is derived from the sprite lifetime.
4. Options on the command line (after `--`): `--sprites=<n>` 100 to 400 in steps of 50 (default 100; other values
   are refused with a message), `--seconds=<n>` run length (default 40), `--display=<index>` which display,
   `--out=<file>` the timestamp file (default: `frames-<sprites>.txt` in the current folder). The app quits by
   itself when the time is over and prints the file's path.
5. The timestamp file, exactly this format (another tool will read it): UTF-8 text; first line
   `# plodo-frames v1 app=electron-baseline sprites=<n> width=<px> height=<px> scale=<factor>`; then one line per
   `requestAnimationFrame` callback holding that callback's timestamp argument in milliseconds as a decimal number.
   Timestamps are collected in memory and written when the run ends (writing per frame would disturb the measurement).
6. Whatever can be tested without a window goes into plain modules with a test run by `npm test` (node's built-in
   test runner, no test dependency): the option parsing with its refusals, the header line and file format, the
   feeding-rate arithmetic.
7. README.md for the operator: how to install and start on macOS (Electron 8.2.5 has no Apple Silicon build: say
   what that means and how it is run there, from plan lines 969-973) and on Windows 11; one command per sprite count;
   where the file lands; how to quit early; the 10-minute start check (starts, sprites visible, file written).

WHAT CANNOT BE DONE HERE
This box has no display, so the app cannot start here. Do not try to work around that (no virtual display, no
downloaded X server). The start check is the operator's. State this in the report in one line.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter/spikes/electron-baseline, with the three variables above)
- rm -rf node_modules && npm ci
- npx electron --version          (prints v8.2.5; if even that needs a display, report its output and go on)
- for f in *.js; do node --check "$f" || break; done           (and the same for files in sub-folders)
- npm test
- du -sh node_modules; df -h /srv/dev | tail -1
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter-app      (prints nothing)

REPORT BACK in at most 15 lines: files written (names only), the pinned versions, the list of window flags with
their old file:line, anything in the old code you copied although it looks wrong, how the sprite count is held
steady, the start commands for the operator, test count, the result of each acceptance command, sizes on disk, what
is left to the human (start check), every OPEN point, blockers. Never paste code in the report.
```

---

# Wave 06b (dispatch only after `cargo xtask ci` passed on 06a and with 15 GB free)

## T12 — vendored assets, checksum manifest, notices, `xtask assets` (Sonnet)

```text
You are vendoring the image and font assets of the plodo presenter rewrite (an Electron tray app being rewritten in
Rust with a GUI framework named Rune). The new app must look like the old one and must work offline, so the emoji
pictures, the fonts and the icons are checked into the repository, each with its licence, its source and a
checksum, and a command verifies that nothing changed. No GUI code is written in this task and nothing here uses Rune.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo and do not install system packages.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this wave: presenter/assets/ (new; NOT under presenter/crates/, where every folder is taken as a
  crate), presenter/THIRD_PARTY_NOTICES.md (new), presenter/xtask/src/assets.rs (a placeholder today),
  presenter/xtask/Cargo.toml, and in presenter/xtask/src/main.rs exactly two help lines: the one for `assets` and
  the one for `drift` (replace "not implemented yet, task T17" there by "API drift guard: offline check, or --fresh <file>").
- Do not edit: xtask/src/drift.rs (another agent writes it now), any other xtask file, any crate under
  presenter/crates/, presenter/Cargo.toml, deny.toml, presenter/README.md.
- A new dependency goes into xtask/Cargo.toml with `cargo add` (never a version typed from memory), and only if
  `cargo deny check licenses` still passes with it. If it does not pass: remove the dependency again, do NOT touch
  deny.toml, and report it.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp. Downloads go to /srv/dev/tmp/plodo-assets first, then the chosen files are copied in.
- Network: allowed for this task only to download the upstream files named below (GitHub and the fonts' upstream
  repositories). Send nothing else anywhere.
- Read-only for you: presenter-app/, artwork/, api/, client-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Three other agents work now (xtask/src/drift.rs and presenter/contract, presenter/spikes, .github/workflows). A
  build of xtask can fail on a half-written drift.rs: that is not your bug. Wait 60 s and retry (up to 10 times).

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 584-599 (emoji), 686, 699 (fonts), 720-722
  (logo, icons, illustration) and 1060 (licences). Lines are long: read them whole.
- presenter-app/package.json (the Font Awesome package versions the old app used) and presenter-app/src/main.js
  lines 1-60 (which icons it registers).
- presenter/xtask/src/compat_yaml.rs lines 1-60 and src/main.rs (how a subcommand of this tool is written).

VENDOR (each file unchanged, byte for byte, from a tagged upstream release; record tag and commit)
1. Twemoji SVG from the maintained fork `jdecked/twemoji`: first confirm on GitHub that the fork is alive and pick
   its newest release tag. Ten files by codepoint: 1f600, 1f621, 2764, 1f44d, 1f44e, 2615, 1f4a9, 1f985, 1f4aa, 2b50.
   -> presenter/assets/twemoji/svg/. Licence: CC-BY 4.0 (copy the fork's licence file for the graphics).
2. PNG 144x144 of the eight palette emoji (the first eight above), rendered from those SVG files.
   -> presenter/assets/twemoji/png144/. They are generated here and checked in; `cargo xtask assets --render`
   regenerates them. For the rendering you may add ONE SVG rasteriser crate to xtask (subject to the licence rule
   above). The check must not depend on the renderer giving the same bytes on another machine: `--check` verifies
   the checked-in PNG files by checksum and by decoded size 144x144, it does not re-render.
   If no rasteriser passes the licence check: vendor no PNG, write the reason into the manifest and the report.
3. Fonts: Quicksand Regular and Bold as static TTF files, Courier Prime Regular and Bold (all SIL OFL 1.1), each
   from its upstream repository or from `google/fonts`, with the OFL text. -> presenter/assets/fonts/. If upstream
   offers Quicksand only as a variable font, vendor that one file instead and say so: do not convert fonts.
4. Font Awesome Free 5, the tag that matches the old app's package version: the SVG files of the 12 solid icons
   bullhorn, cog, play, undo, copy, external-link-alt, sign-out-alt, tv, asterisk, angle-up, angle-down, question
   and the regular icon heart. -> presenter/assets/icons/. Licence for the icons: CC-BY 4.0.
5. From this repository: the logo `artwork/logo/SVG/plodo-logo.svg` and the illustration `communication.svg` (find
   it under presenter-app/src/assets/). -> presenter/assets/brand/. These are the project's own files.
6. presenter/assets/manifest.json: one entry per file: path, sha256, bytes, source URL, upstream tag and commit,
   licence id. Sorted by path, stable formatting.
7. presenter/THIRD_PARTY_NOTICES.md: one section per upstream (name, what is used, licence, copyright line, source
   URL, tag), the attribution sentences that CC-BY asks for, and a note that the Rust dependencies' notices are
   added at release time. The licence texts themselves sit next to the files under presenter/assets/.

BUILD
- `cargo xtask assets --check`: every file in the manifest exists with that size and sha256; no file under
  presenter/assets/ is missing from the manifest (manifest and licence texts excepted); every asset entry has a
  licence id and a licence text present; the PNG rule of point 2. Exit 0 or a list of what is wrong and exit 1.
- `cargo xtask assets --update-manifest`: rewrites the checksums and sizes (keeps source, tag, licence).
- `cargo xtask assets --render`: point 2.
- Tests in assets.rs (with a temporary folder under /srv/dev/tmp): a changed byte is found; a missing file is
  found; an unlisted file is found; an entry without licence is found; the real presenter/assets passes.

IF IN DOUBT
- A file you cannot get from a tagged upstream release is not vendored from somewhere else: leave it out, list it in
  the report. Do not take a file from a CDN, a mirror or an npm package build unless it is the upstream's own.
- An unclear licence is a blocker for that file, not a judgment call: report it.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo xtask assets --check
- cargo test -p xtask assets
- cargo xtask --help | grep -c "not implemented yet, task T12"        (prints 0)
- cargo clippy -p xtask --all-targets -- -D warnings && cargo fmt -p xtask -- --check   (a complaint about drift.rs is not yours: say so)
- cargo deny check licenses
- du -sh assets; git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter-app artwork     (the second prints nothing)

REPORT BACK in at most 15 lines: number of files vendored per group, each upstream with tag and commit, the
rasteriser crate and its licence (or why none), whether Quicksand is static or variable, files left out and why,
dependencies added with versions, total size, test count, the result of each acceptance command, every OPEN point,
blockers. Never paste code in the report.
```

---

## T17 — contract drift guard: swagger snapshot, `xtask drift`, `SseContract.Tests` (Sonnet)

```text
You are building the contract drift guard of the plodo presenter rewrite. The presenter (being rewritten in Rust)
talks to a .NET 8 web API that lives in the same repository under api/. The Rust client and a local stub server
were written from a contract document, not from the running server. The guard makes a later change of the server
break the build: (1) a snapshot of the API's generated swagger file is checked in and compared with the shapes the
Rust side uses; (2) a small .NET test project boots the real API in memory and pins the behaviour of the event
stream, which swagger does not describe.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. The .NET SDK is NOT installed. Do not use sudo and do not install
  system packages.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this wave: presenter/contract/ (new folder), presenter/xtask/src/drift.rs (a placeholder today), and
  outside the repository /srv/dev/cache/dotnet (the SDK), /srv/dev/cache/dotnet-home, /srv/dev/cache/nuget and
  /srv/dev/tmp/plodo-api-build.
- Do not edit: any other xtask file (another agent has Cargo.toml, main.rs and assets.rs now; `drift` is already
  dispatched in main.rs and its help line is updated by that agent). No new xtask dependency: serde_json is there,
  and .NET is run by the shell script, not by xtask. If you believe you need one, report it instead.
- **api/ is strictly read-only: not one file may appear or change under it, not even bin/ or obj/ folders.** A
  .NET build writes those next to the project file, so never build inside the worktree's api/: build a COPY in
  /srv/dev/tmp/plodo-api-build, or redirect all build output with the SDK's artifacts-path option. The same holds
  for a project reference from your test project to the API. Check at the end (see ACCEPTANCE).
- .NET setup: Microsoft's official `dotnet-install.sh` script, channel 8.0, install dir /srv/dev/cache/dotnet.
  Export for every dotnet command: DOTNET_ROOT=/srv/dev/cache/dotnet, PATH with it first,
  DOTNET_CLI_HOME=/srv/dev/cache/dotnet-home, NUGET_PACKAGES=/srv/dev/cache/nuget, DOTNET_CLI_TELEMETRY_OPTOUT=1,
  DOTNET_NOLOGO=1, TMPDIR=/srv/dev/tmp (never /tmp).
- Network: allowed for this task only for that install script, the SDK download and NuGet package restore. The
  API is never started on a public interface and nothing is sent to plodo's real hosts.
- Builds of Rust go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
- Read-only for you besides api/: client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
  Stop only processes you started, by their PID.
- Three other agents work now (xtask assets and presenter/assets, presenter/spikes, .github/workflows). A build of
  xtask can fail on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10 times).

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 806-807 (the two guards; long lines, read them whole).
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 16-253 (endpoints, auth, the stream).
- api/global.json, api/plodo.Backend.sln, api/plodo.Backend.API/*.csproj, Startup or Program file, and
  Controllers/SessionController.cs: how swagger is set up, how the repository and the stream are registered.
- presenter/crates/plodo-api/src/rest.rs and presenter/crates/plodo-mock/src/handlers.rs (public shapes: routes,
  methods, field names).

BUILD, PART 1: REST (required)
1. presenter/contract/export-swagger.sh <out-file>: copies api/ to /srv/dev/tmp/plodo-api-build (or uses the
   artifacts-path route), builds it and writes the API's swagger v1 JSON to <out-file>. Choose the simplest route
   that works without a database (the Swashbuckle command-line tool, or starting the built API on 127.0.0.1 with a
   free port and fetching the file). The script stops whatever it started and prints the SDK version it used. It
   finds dotnet through DOTNET_ROOT or PATH, so that it also runs on a CI machine.
2. presenter/contract/swagger.snapshot.json: the export of today, normalised (sorted keys, stable indentation) so
   that a diff is readable. presenter/contract/README.md: what the folder is, how to refresh the snapshot, and what
   to do when the guard fails.
3. `cargo xtask drift` (no arguments, needs no .NET): a table in drift.rs of what the Rust client and the stub use:
   per route the path, the method, the request field names and the response field names. The command checks each
   entry against the snapshot and prints every difference; exit 0 only when there is none. Where the snapshot
   contradicts 03-api-contract.md or the Rust code, do NOT bend the table: the difference is the finding. List it.
4. `cargo xtask drift --fresh <file>`: compares a just exported file with the snapshot after the same
   normalisation; exit 1 with a readable list of changed paths when they differ.
5. Tests in drift.rs: the real snapshot passes the offline check; a snapshot with a renamed response field, a
   removed route and a changed method each fail with a message naming it; `--fresh` on an identical and on a
   changed file.

BUILD, PART 2: THE STREAM (time-boxed)
6. presenter/contract/SseContract.Tests: an xUnit project that boots the real API in memory
   (WebApplicationFactory) with an in-memory session repository in place of the Cassandra one, and asserts, as the
   plan's line 807 lists: stream connect with header auth gives 200 and `text/event-stream`; with query-string auth
   only, whatever status the code gives today (write the observed status into the test and the README: it documents
   a known finding); a vote produces `event: vote` with the emoji as data; DELETE produces `event: terminate`
   before its 200 arrives.
   TIME BOX: if the API cannot be booted in memory with a replaced repository after a serious attempt (about 40
   tool calls on this part), stop, delete the half-done project, and write into the README and the report exactly
   what blocked it. The plan allows dropping this part; part 1 then stands alone.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter, with the .NET variables set; all must pass, the dotnet test only if part 2 was kept)
- contract/export-swagger.sh /srv/dev/tmp/plodo-swagger-fresh.json && cargo xtask drift --fresh /srv/dev/tmp/plodo-swagger-fresh.json
- cargo xtask drift
- cargo test -p xtask drift
- dotnet test contract/SseContract.Tests            (with build output outside api/)
- cargo clippy -p xtask --all-targets -- -D warnings && cargo fmt -p xtask -- --check   (a complaint about assets.rs is not yours: say so)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short --ignored api/        (MUST print nothing)
- du -sh /srv/dev/cache/dotnet /srv/dev/cache/nuget /srv/dev/tmp/plodo-api-build; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only), the SDK version, how swagger is exported, the routes
in the table, EVERY difference between snapshot, contract document and Rust code (one line each, with file and
line), part 2 kept or dropped (and the observed status for query-only auth, or the blocker), test counts, the result
of each acceptance command, sizes on disk, every OPEN point, blockers. Never paste code in the report.
```

---

## T56 — the spikes workspace (Haiku)

```text
You are setting up one Rust workspace for five small test programs ("spikes") of the plodo presenter rewrite. The
spikes will be written later by other agents and all use a large GUI library named Rune. One build of Rune fills
3.3 GB of disk, so the spikes must share ONE workspace and ONE target folder. One spike exists already as a
stand-alone project; you move it into the new workspace and add five empty member crates. You write no GUI code.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). Work only in presenter/spikes/ in it.
- You own: presenter/spikes/ EXCEPT these, which you must not change, move or delete:
  presenter/spikes/electron-baseline/ (a Node project of another task; it is not a member of your workspace),
  presenter/spikes/rune-linux-check/src/ and presenter/spikes/rune-linux-check/evidence/.
- Do not edit anything outside presenter/spikes/. presenter/Cargo.toml already has `exclude = ["spikes"]`: leave it.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: run only `cargo check`. Never `cargo build`, `cargo test`, `cargo run` or `--release` in this task.
  Before the first cargo command run `df -h /srv/dev`; if less than 15 GB are free, stop and report.
- Do not commit or push. Three other agents work elsewhere in the repository; you share no file with them.

READ FIRST
- presenter/spikes/rune-linux-check/Cargo.toml, its rust-toolchain.toml and .gitignore.
- presenter/rust-toolchain.toml and the last three lines of presenter/Cargo.toml.

DO, IN THIS ORDER
1. Move the lock file so that the same dependency versions stay in use:
   `mv presenter/spikes/rune-linux-check/Cargo.lock presenter/spikes/Cargo.lock` (if there is no lock file, skip).
2. Delete presenter/spikes/rune-linux-check/rust-toolchain.toml and copy presenter/rust-toolchain.toml to
   presenter/spikes/rust-toolchain.toml.
3. Write presenter/spikes/Cargo.toml:
   - `[workspace]` with `resolver = "3"` and `members` as an explicit list (no `*`):
     "rune-linux-check", "p1-overlay", "p2-shell", "p3-sprites", "p4-update", "frame-check".
   - `[workspace.package]`: edition = "2024", rust-version = "1.99.1", version = "0.0.0",
     license = "AGPL-3.0-or-later", publish = false.
   - `[workspace.dependencies]` with exactly one entry, `rune`, copied character for character (URL and rev) from
     the `[dependencies]` of rune-linux-check/Cargo.toml. A comment above it: "Rune pin for all spikes: the same
     rev as in presenter/Cargo.toml. Change it in both places together."
   - `[profile.dev.package."*"]` with `debug = false`, and the comment "dependencies without debug info: keeps
     target/ small".
   - No `[workspace.lints]`.
4. In presenter/spikes/rune-linux-check/Cargo.toml: remove the line `[workspace]`, and replace the `rune = { git ...}`
   line by `rune.workspace = true`. Change nothing else in that file (it keeps its own edition).
5. Create five crates. For each of p1-overlay, p2-shell, p3-sprites, p4-update: `Cargo.toml` with name, and
   `edition.workspace = true`, `rust-version.workspace = true`, `version.workspace = true`,
   `license.workspace = true`, `publish.workspace = true`, an empty `[dependencies]`; and `src/main.rs` whose main
   prints the crate name and "not written yet". For frame-check the same, plus an empty `src/lib.rs` with a
   one-line doc comment. None of the five depends on rune yet: the later tasks add it.
6. presenter/spikes/.gitignore with the single line `target/`. If rune-linux-check/.gitignore only ignores its own
   target folder, delete it; if it ignores anything else, keep it.
7. presenter/spikes/README.md, about 15 lines: what the folder is; ONE workspace, ONE target, and why (3.3 GB per
   Rune build); `cargo check` is the normal command, a `cargo build` only when a task says so; where the Rune pin
   is; that electron-baseline is a Node project and not a member; one line per member saying what it will be
   (p1-overlay: overlay window; p2-shell: tray and app shell; p3-sprites: sprite animation with frame timestamps;
   p4-update: install and update; frame-check: reads a timestamp file and applies the pass rule;
   rune-linux-check: the Linux check of 2026-12-20).
8. In presenter/spikes run `cargo check --workspace`. It downloads and checks Rune once (some minutes). If cargo
   wants to change the moved lock file, let it.

IF SOMETHING FAILS
- Do not change the Rune URL or rev, do not edit rune-linux-check/src, do not try another toolchain. Copy the first
  error (at most 10 lines) into the report and stop.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter/spikes)
- cargo metadata --no-deps --format-version 1 | grep -o '"name":"[a-z0-9-]*"' | sort -u        (six member names)
- cargo check --workspace
- test ! -e rune-linux-check/Cargo.lock && test ! -e rune-linux-check/rust-toolchain.toml && echo moved
- ls rune-linux-check/src rune-linux-check/evidence        (unchanged: main.rs; snap.png and tree.json)
- du -sh target; df -h /srv/dev | tail -1
- cd .. && cargo metadata --no-deps --format-version 1 >/dev/null && echo "main workspace still loads"

REPORT BACK in at most 10 lines: files written and deleted (names only), the result of each acceptance command, the
size of target/, free space, whether the lock file changed, the first error if any. Never paste code in the report.
```

---

## T16 — GitHub Actions workflows for the presenter (Sonnet)

```text
You are writing the first three GitHub Actions workflows of the plodo presenter rewrite (an Electron tray app being
rewritten in Rust, in the folder presenter/ of the repository larsbaunwall/plodo; the repository has no workflow
yet). Nothing is pushed in this task and nothing will run until the repository's owner pushes: you write the files
and check them with a linter and by running the Linux job's commands locally. Half of what the final workflows will
run does not exist yet (the GUI crates); those steps are written now and switch themselves on when the files appear.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo and do not install system packages.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter).
- You own for this wave: .github/workflows/presenter-ci.yml, presenter-contract.yml and presenter-nightly.yml at
  the worktree root (create the folders), and /srv/dev/cache/actionlint for the linter binary. Nothing else: no
  file under presenter/, no other workflow, no repository setting.
- actionlint: download the release binary for linux amd64 from the project's GitHub releases (rhysd/actionlint)
  into /srv/dev/cache/actionlint, check it against the release's checksum file, run it from there.
- Network: allowed for this task only for that download and for looking up action versions on github.com.
- TMPDIR=/srv/dev/tmp, never /tmp. Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
- Read-only for you: everything else. Do not commit, push, or call the GitHub API with write intent.
- Three other agents work in presenter/ now (xtask assets, xtask drift and presenter/contract, presenter/spikes). A
  local `cargo xtask ci` can fail on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up
  to 10 times); if it still fails in a file that is not a workflow, report the file and go on.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 923-946 (CI/CD; long lines, read them whole)
  and line 812 (the live run).
- presenter/xtask/src/ci.rs (what `cargo xtask ci` runs, step by step), presenter/xtask/src/main.rs (the
  subcommands), presenter/rust-toolchain.toml, presenter/deny.toml, presenter/Cargo.toml.
- presenter/README.md.

COMMANDS OF OTHER TASKS THAT YOUR WORKFLOWS CALL (they are being written in parallel; use these names as given)
- `cargo xtask ci`: fmt check, clippy with warnings denied, workspace tests, the check that the pure crates do not
  depend on Rune, `cargo deny check licenses`.
- `cargo xtask assets --check`: vendored assets match their checksum manifest.
- `cargo xtask drift`: offline contract check against presenter/contract/swagger.snapshot.json.
- `presenter/contract/export-swagger.sh <out-file>`: builds the API with the .NET 8 SDK and writes its swagger
  file; then `cargo xtask drift --fresh <out-file>` compares it with the snapshot.
- `dotnet test presenter/contract/SseContract.Tests`: may not exist (the task may drop it): guard the step with
  `hashFiles('presenter/contract/SseContract.Tests/*.csproj') != ''`.
- `cargo test -p plodo-api --features live -- --ignored`: the live run against QA, endpoints from the env
  variables PLODO_API and PLODO_STREAM.

BUILD
1. presenter-ci.yml. Triggers: pull requests and pushes that touch presenter/** or the workflow file itself.
   Jobs as plan line 929 lists them:
   - Ubuntu 24.04, required, exists today: `cargo xtask ci`, `cargo xtask assets --check`, `cargo xtask drift`.
     This job must never build a GUI crate (the pure crates only).
   - Windows 2025 and macOS 15: `cargo test --workspace`. Today the workspace has only pure crates, so this runs now.
   - Steps for what does not exist yet, each guarded so that it is skipped today and runs by itself once the file
     appears (guard on `hashFiles('presenter/crates/plodo-app/Cargo.toml') != ''`): the Rune pin check, the
     headless snapshot, tree and trace tests on macOS, the upload of diff images on failure. Write their commands
     from the plan where it names them; where it does not, leave the step with a comment "command: filled in by
     task T33/T34/T36" and an `echo`.
   - Ubuntu, NOT required (`continue-on-error`): `cargo build --workspace`, with the two system packages the plan names.
2. presenter-contract.yml. Triggers: pull requests touching api/** or presenter/crates/plodo-api/** or
   presenter/contract/**. Steps: set up .NET 8, export swagger, `cargo xtask drift --fresh`, `cargo xtask drift`,
   the guarded `dotnet test`.
3. presenter-nightly.yml. Triggers: a nightly cron and manual dispatch. Two jobs:
   - the live QA run, which stays OFF until the owner switches it on: `if: vars.PLODO_LIVE_QA == 'true'`.
   - a build against Rune's `dev` branch head, allowed to fail; skipped until plodo-app exists (same guard as
     above). Opening an issue on failure: write the step, guarded the same way, with the smallest permission that
     allows it on that job only.
4. For all three: `permissions: contents: read` at the top (more only on the one job that needs it); no secret is
   used anywhere in these files; a `concurrency` group that cancels superseded runs on pull requests; a timeout on
   every job; the Rust toolchain comes from presenter/rust-toolchain.toml; cargo caching keyed so that a change of
   the Rune rev in presenter/Cargo.toml gives a new cache; `working-directory: presenter` where commands need it.
   Every third-party action is pinned to a full commit SHA with the version in a comment; look each SHA up on
   github.com, never type one from memory. No `pull_request_target`. No expression that puts PR-controlled text
   (title, branch name, body) into a `run:` line.
5. A comment block at the top of each file: what it does, which jobs are required, what is switched off today and
   what switches it on.

IF IN DOUBT
- The plan's table is the specification. A job the plan does not name is not added. Anything about releases,
  signing or publishing belongs to a later workflow (`presenter-release.yml`): write nothing of it.

ACCEPTANCE
- /srv/dev/cache/actionlint/actionlint /srv/dev/worktrees/plodo/slot-1/.github/workflows/presenter-*.yml      (no finding)
- In /srv/dev/worktrees/plodo/slot-1/presenter, the Ubuntu job's commands as the workflow has them: `cargo xtask ci`
  (must pass, see the retry rule), then `cargo xtask assets --check` and `cargo xtask drift` (these two may still
  say "not implemented yet" if the other agents are not done: report what they printed).
- grep -n "uses:" .github/workflows/presenter-*.yml | grep -vc "@[0-9a-f]\{40\}"        (prints 0)
- grep -c "secrets\." .github/workflows/presenter-*.yml                                  (0 for each file)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short | grep -v "^?? presenter/" | grep -v "^?? .github/"     (prints nothing)

REPORT BACK in at most 15 lines: the jobs per workflow (required or not, on today or guarded, and by what), the
actions used with version and SHA, the actionlint version and result, the result of each acceptance command, what
the owner must do after the first push (which checks to mark as required, which repository variable switches the
live run on), every place where the plan gave no command, every OPEN point, blockers. Never paste the files in the report.
```
