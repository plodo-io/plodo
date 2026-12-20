# Batch 05 — net driver, persistence model, legacy argument shim, compat YAML (4 tasks, run in parallel)

Backlog: `../PROGRESS.md`. Queue: `queue.md`. Send each fenced brief below as it is; each one is complete on its own.
Written 2026-12-20 after batch 04 (T09, T28, T29, T53, T55 done; `cargo xtask ci` passes with its five steps,
`cargo xtask bug-table` gives 26 ids: 23 with tests, 3 waived, 0 missing). No Rune code in this batch. `/srv/dev` has 27 GB free.

| task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|
| T21 | Sonnet | API-net, decisions D1 (retry timer) and D2 (stream connect 401/403), F5 and F6 (driver halves) | `presenter/crates/plodo-api/` (whole crate, with its `Cargo.toml`); `presenter/crates/plodo-core/src/machine.rs` (one event and its tests); additions to `presenter/crates/plodo-mock/` |
| T22 | Sonnet | APP-persist-model, F14 (model half), B13 (fake store), R11, PKG-import (parser half) | `presenter/crates/plodo-core/src/persist.rs` (and `src/persist/` if it splits), `presenter/crates/plodo-core/Cargo.toml` |
| T14 | Sonnet | PKG-shim, S5a-loop (shim half), R7 (code mitigation, part) | `presenter/crates/plodo-legacy/` (new crate) |
| T13 | Sonnet | PKG-compat, R8 | `presenter/xtask/src/compat_yaml.rs`, `presenter/xtask/Cargo.toml`, one help line in `presenter/xtask/src/main.rs` |

Changes against `queue.md` as it stood after batch 04 (PROGRESS.md D15): the new machine event has a fixed name,
`Event::StreamRefused`; the driver gets its own input type because `NetCmd` cannot carry a timer or a restored token;
T14 writes no Win32 code (the workspace forbids `unsafe`), so the check for the Windows target moves to T47 and T27.

## Who has what

- **`plodo-api`: T21 alone, the whole crate.** `plodo-mock`: T21 alone, additions only.
- **`plodo-core`: shared by T21 and T22, file by file.** T21 writes `src/machine.rs` (and a match arm in `src/app/mod.rs`
  only if the new event breaks the build there). T22 writes `src/persist.rs` and the crate's `Cargo.toml`. Frozen for
  both: `src/lib.rs` (every module is declared) and all other files. Rule in both briefs: save only what compiles; an
  error in the other agent's file means wait and retry.
- **`plodo-legacy`: T14 alone.** The workspace takes every folder under `crates/` as a member, so T14 builds the crate
  skeleton in `/srv/dev/tmp` and moves it in with one `mv`.
- **`xtask`: T13 alone**, and it is the only task that adds a dependency to `xtask`.
- **Frozen for everybody: `presenter/Cargo.toml`, `deny.toml`, `rust-toolchain.toml`.** A new dependency goes into the
  crate's own manifest with `cargo add`; the PM moves shared ones to `[workspace.dependencies]` after the batch.
  `Cargo.lock` changes through cargo only (never by hand); several agents changing it is expected.
- `presenter/target` is shared; cargo serialises access by itself. `PROGRESS.md` and `tasks/`: PM only.

After the batch the PM runs, in `/srv/dev/worktrees/plodo/slot-1/presenter`:
`cargo xtask ci && cargo xtask bug-table && crates/plodo-mock/smoke.sh`
then `for i in 1 2 3 4 5; do cargo test -p plodo-api --test driver || break; done`, checks that
`cargo tree -p plodo-core -p plodo-api -p plodo-mock -p plodo-legacy -e normal | grep -ci rune` prints 0, reads every
`OPEN:` and `INFERRED:` named in the reports, moves shared dependencies to the workspace table, updates PROGRESS.md
(Owner review included) and commits on `rust-presenter`.

---

## T21 — `plodo-api`: the net driver, the retry timer and stream connect 401/403 (Sonnet)

```text
You are writing the net driver of the plodo presenter rewrite (an Electron desktop app being rewritten in Rust). The
presenter creates a voting session over REST, then holds one long-lived event stream (Server-Sent Events) and receives
a `vote` event per audience vote. Three pieces exist and are tested: a pure session state machine
(plodo-core/src/machine.rs: `step(&mut SessionMachine, Event) -> Vec<Effect>`), a REST client and a stream client
(plodo-api/src/rest.rs, stream.rs). Missing is the piece between them: the driver, an async task that carries out the
machine's commands with the two clients and turns what happens on the network into machine events. The real backend is
offline; plodo-mock, a local server in the same workspace, stands in for it.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this batch: the whole crate presenter/crates/plodo-api/ (Cargo.toml included), and ONE file of another
  crate, presenter/crates/plodo-core/src/machine.rs. You may ADD to presenter/crates/plodo-mock/ when a test needs
  something the mock cannot do yet: additions only, its existing tests, smoke.sh and public API stay unchanged.
- Do not edit presenter/Cargo.toml, xtask/, deny.toml, or any other file of plodo-core. One exception: if your new
  event makes a `match` in plodo-core/src/app/mod.rs fail to compile, add the smallest arm that restores the present
  behaviour there, and name it in the report.
- A new dependency goes into plodo-api/Cargo.toml with `cargo add` (never a version typed from memory). Prefer none.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
  No request may leave this machine: tests talk to 127.0.0.1 only. Stop only processes you started, by their PID.
- Three other agents build in the same workspace at the same time. One of them writes
  plodo-core/src/persist.rs, one creates a new crate crates/plodo-legacy, one changes xtask. A build can fail on a
  half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10 times); never edit their files.
  For the same reason save machine.rs only in a state that compiles.

READ FIRST (only these)
- presenter/crates/plodo-core/src/machine.rs, whole (1019 lines; the tests are the lower half). Note `NetCmd`,
  `Event`, `Effect`, how `StreamEnded { jitter }` leads to `StartRetryTimer { secs }`, what `RetryTimerFired` and
  `Tick` do, and how the expired-token case is handled at `AppStart` (test `m3_expired_token_drops_session`).
- presenter/crates/plodo-api/src/stream.rs and rest.rs (public items and their doc comments), tests/contract_sse.rs
  (how tests start the mock and steer it).
- presenter/crates/plodo-mock/README.md: the control API under /__stub/ (forced status, closing a stream, token lifetime).
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 324-337 (the net thread and `NetCmd`) and 392-434
  (state, the machine diagram, the data path of a vote). Lines are long: read them whole.
- /home/lars/Repos/plodo/docs/migration/PROGRESS.md: decisions D1, D2, D3 (under "PM decisions after batch 02") and
  rows 3 and 12 of the "Owner review" table.
- The tokio documentation for a paused test clock (`start_paused`, `tokio::time::pause`, auto-advance): look it up
  before you write the timing tests.

BUILD
1. machine.rs, decision D2. Today a stream connect that is answered 401 or 403 looks like any failure and is retried
   for ever. Add ONE event, with exactly this name and shape:
     Event::StreamRefused { now: i64, jitter: f64 }      // stream connect answered 401 or 403; now = Unix seconds
   If the session's token is expired at `now` (the same rule as at AppStart): drop the session with the notice
   NOTICE_TOKEN_EXPIRED and the same effects as the existing expired-token path. Otherwise: exactly what
   `StreamEnded { jitter }` does. Tests `d2_stream_refused_expired_token_drops_session` and
   `d2_stream_refused_valid_token_retries`. No other behaviour of the machine changes and no existing test is edited.
2. plodo-api/src/driver.rs: the driver. It has no Rune, no UI and no state machine inside: it does not call `step`.
   - In: a tokio unbounded channel of a driver input type that you define. It must cover every `NetCmd` (that enum
     stays as it is), the two timer effects (`StartRetryTimer { secs }`, `CancelRetryTimer`), and a way to hand over
     the id and token of a session restored at app start (a `NetCmd::Connect` carries no token). Give a conversion
     from `Effect` so that a caller can forward the effects of `step` in one line (`Persist` and `Spawn` are not for
     the driver).
   - Out: machine `Event`s through a small trait (one method, `Send`), so that the app can later forward them to its
     UI thread and a test can collect them.
   - Behaviour per command: CreateSession -> REST create -> `CreateOk` or `CreateFailed` (title from the problem
     body, status); the driver keeps id and token. Connect -> stream connect -> `StreamOpened`, then one event per
     stream event (`Vote`, `Terminate`, `Other`), and when the stream ends `StreamEnded`; a connect error that
     `is_auth_failure()` gives `StreamRefused`, any other connect error `StreamEnded`. Disconnect -> the stream is
     dropped (read in the machine whether it expects an event for that). EndSession -> REST end -> `EndOk` or
     `EndFailed` (read in the machine and in rest.rs how 401, 403 and 404 are meant to arrive; do not change B11).
     StartRetryTimer -> `RetryTimerFired` after that many seconds; a new start replaces a running timer;
     CancelRetryTimer stops it. Shutdown -> everything stops and the task ends.
   - `Tick`: find out in the machine what it is for. If something time-based must send it, the driver does, and only
     while it is needed; say in the report what you chose.
   - Commands are served while a stream is open and while a timer runs (a vote stream must not delay an EndSession).
   - The driver computes NO backoff and holds no retry loop: the machine decides when to connect again (D1). One
     `Connect` gives one connection attempt.
   - Time and randomness come from outside: the Unix time for `now` and the jitter number in [0, 1) are supplied by
     the caller (a trait or two closures), with a ready default for the real app. The token never appears in a log
     line, a Debug output or an error text.
   - To make the timing testable without sockets, the driver reaches the network through a trait (create, end,
     connect and the open stream) that RestClient and StreamClient implement; tests can give a fake.
3. Tests.
   a. Unit tests in driver.rs with a paused tokio clock and a FAKE transport (no socket: with real sockets the paused
      clock jumps ahead while the test waits for the network). The test harness owns a real `SessionMachine`: every
      event from the driver goes into `step`, every effect goes back to the driver. Cases, each with the instants
      checked on the tokio clock: the stream fails again and again -> connection attempts follow the machine's delays
      (1, 2, 4 ... 64, 64 s with the jitter you inject; take the rounding from the machine, do not restate it); the
      sequence starts again at 1 s after a `StreamOpened`; a manual `Reconnect` cancels the running timer and connects
      at once, and the old timer never fires; no attempt after EndSession and none after Shutdown; an EndSession is
      answered while a stream is open.
   b. Integration tests in plodo-api/tests/driver.rs against plodo-mock, real time, same harness: create -> connect
      -> three votes counted -> end, ending in `Phase::NoSession` with no notice (the mock sends `terminate` before
      it answers the DELETE); the server closes the stream -> one reconnect after about 1 s and votes count again;
      stream connect forced to 401 with a valid token -> a retry is scheduled, the session stays; the same with a
      token that is expired -> the session is dropped with "Session expired". Keep the real-time waits under 5 s in
      total.

IF IN DOUBT
- Do not invent a rule that the plan, the machine or D1-D3 do not have. Mark the spot with `// OPEN:` and name it in
  the report. If the machine needs more than the ONE new event to be driven correctly, do not add it: report what is
  missing and why.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core machine
- cargo test -p plodo-api driver
- for i in 1 2 3 4 5; do cargo test -p plodo-api --test driver || break; done
- cargo test -p plodo-api && cargo test -p plodo-mock           (nothing that passed before fails now)
- cargo clippy -p plodo-api -p plodo-core --all-targets -- -D warnings && cargo fmt -p plodo-api -p plodo-core -- --check
- cargo tree -p plodo-api -e normal | grep -ci -e rune -e plodo-mock        (prints 0)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter/crates/plodo-core     (informative: say which files of plodo-core you changed)

REPORT BACK in at most 15 lines: files changed (names only), the driver's input type and output trait (names and
variants, no code), what sends `Tick`, how the default jitter and clock are made, dependencies added with versions,
what you added to plodo-mock, test counts per file, the result of each acceptance command, every OPEN point, blockers.
Never paste code in the report.
```

---

## T22 — `plodo-core`: prefs schema, credential-store trait and fakes, old-settings import (Sonnet)

```text
You are writing the persistence model of the plodo presenter rewrite (an Electron tray app being rewritten in Rust). The
app remembers a few settings and the running session across a restart; the session's access token goes to the
operating system's credential store, never into the settings file. This task is the framework-free half: the data
shapes, a trait for the credential store with two fakes, and the rules for saving and restoring. A later task connects
it to the real settings file and the real OS stores.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this batch: presenter/crates/plodo-core/src/persist.rs (today one comment line; the module is already
  declared in lib.rs; you may split it into persist.rs plus files under src/persist/), and
  presenter/crates/plodo-core/Cargo.toml (only if you need a dependency: `cargo add`, never a version from memory; the
  crate must stay free of UI, network and async-runtime crates).
- Do not edit any other file: not lib.rs, not machine.rs, session.rs, app/, not presenter/Cargo.toml, xtask/, deny.toml.
  If a type you need lacks a derive or a field, do not change its file: convert inside persist.rs and report it.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp: test files go into a fresh folder under /srv/dev/tmp that the test removes again.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Three other agents build in the same workspace at the same time; one of them edits plodo-core/src/machine.rs. A
  build can fail on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10 times); never
  edit their files. Save your own files only in a state that compiles.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 312-322 (displays, preferences and secrets) and
  the last row of the table at line 916 ("Persisted state"). Lines are long: read them whole.
- presenter/crates/plodo-core/src/session.rs, src/app/display.rs (the type `DisplayKey`), src/jwt.rs, and in
  src/machine.rs only `Event::AppStart` and the test `m3_expired_token_drops_session`.
- presenter-app/src/store/index.js (the old app's state; it was saved as JSON by the package vuex-electron: look in
  presenter-app/node_modules/vuex-electron if it is installed, else in presenter-app/package.json for the version,
  to see how the saved file is shaped and named).
- /home/lars/Repos/plodo/docs/migration/PROGRESS.md: rows B13, F14 and R11 (search for `| B13 |`, `| F14 |`, `| R11 |`).

BUILD (all in plodo-core, module `persist`)
1. Prefs schema, serde, JSON. Keys exactly as plan line 321: `celebrate` (bool, default false), `display` (name,
   position, size: the saved form of `DisplayKey`), `session` (id and options, each option with id and count),
   `window` (placement; its fields are not given by the plan: keep them minimal and mark them `// OPEN:`). A missing
   key takes its default; an unknown key is ignored; text that is not valid JSON gives the defaults plus an error value
   the caller can log. Nothing here panics on bad input. Functions: parse from a string, write to a string.
   Reading and writing the file is not your job (a later task uses the UI framework's settings file for it).
2. The token is never part of the prefs. A test serialises prefs of a live session and asserts that the token text is
   nowhere in the output.
3. Credential store: a trait (get, set, delete, keyed by session id) with an error type that can say "store
   unavailable". Two implementations: a memory store (it is also the real fallback where the OS has no store: the
   session then cannot be resumed after a restart) and a file store that keeps the entries in one JSON file in a
   folder given by the caller. The file store is a TEST FAKE: say so in its doc comment and in its type name.
4. Save and restore rules as plain functions over prefs plus a store: save a session with its token; clear it;
   restore -> the session with its token, or nothing. Restore gives nothing, and clears the saved session, when the
   prefs have a session but the store has no token for it, or the store is unavailable. Whether the token is expired
   is NOT decided here: the state machine does that at `Event::AppStart`.
5. Old-settings import: one function from the text of the old app's saved JSON to `Option<bool>` = its `celebrate`
   value; anything unexpected gives None. Only `celebrate` is imported (plan line 916). Build the fixture from what
   you read in the old source and mark it `// INFERRED:` (no file from a real install is available). Where the old
   file lies on disk is not your job.
6. Tests, with these names where given: `f14_session_round_trip_file_store` (save, new store object on the same
   folder, restore: same session, counts and token), `f14_expired_token_dropped_at_app_start` (restore, feed the
   result into `Event::AppStart` with a `now` after the token's `exp`, the machine ends without a session; build the
   token as the machine's own tests do), `r11_memory_store_does_not_survive_restart`, `b13_token_not_in_prefs`, the
   defaults and bad-input cases of step 1, the display round trip, the import cases. All test names in this module
   also contain the word `persist` or sit in a module named `persist`, so that the filter below finds them.

IF IN DOUBT
- Do not invent a rule the plan does not have (no schema version, no encryption, no migration). Mark the spot with
  `// OPEN:` and name it in the report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core persist                 (report the number of tests run)
- cargo test -p plodo-core                         (nothing that passed before fails now; if machine.rs of the other
                                                    agent breaks the build, wait and retry as said above)
- cargo clippy -p plodo-core --all-targets -- -D warnings && cargo fmt -p plodo-core -- --check
- cargo tree -p plodo-core -e normal | grep -ci -e rune -e tokio -e reqwest        (prints 0)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter/crates/plodo-core     (informative: of the files
                                                    listed you changed only persist.rs, src/persist/ and maybe Cargo.toml)

REPORT BACK in at most 15 lines: files changed (names only), the public types and functions (names only), the JSON
key names as written, what you found about the old saved file (name, shape, where you read it), dependencies added
with versions, the number of tests, the result of each acceptance command, every OPEN and INFERRED point, blockers.
Never paste code in the report.
```

---

## T14 — `plodo-legacy`: the argument shim for updates coming from the old Electron app (Sonnet)

```text
You are writing a small, safety-critical piece of the plodo presenter rewrite (an Electron desktop app being rewritten
in Rust). Old copies of the Electron app update themselves: they download the new Windows setup program and start it
with the command-line arguments of the OLD installer. The new setup program does not know those arguments and would
start as the app itself, without installing. So the new exe runs a "shim" first: it recognises the old call, starts
itself again with the right new arguments, and leaves a marker so that the app's first run knows how it arrived. Some
old copies do this with no user present, so a wrong mapping reaches people who clicked nothing. You write the decision
logic as pure, fully tested code in a new crate. No Windows machine is needed and no Windows API is called.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo. No network is needed.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this batch: the new folder presenter/crates/plodo-legacy/. Nothing else: not presenter/Cargo.toml (the
  workspace takes every folder under crates/ as a member by itself), not xtask/, not deny.toml, no other crate.
- IMPORTANT, creating the crate: three other agents build in this workspace right now, and a folder under crates/
  without a valid manifest breaks every build. Write the skeleton (Cargo.toml and src/lib.rs with one doc comment) in
  /srv/dev/tmp/plodo-legacy-skel/ first, then move it in with ONE command:
    mv /srv/dev/tmp/plodo-legacy-skel /srv/dev/worktrees/plodo/slot-1/presenter/crates/plodo-legacy
  and run `cargo metadata --no-deps --format-version 1 >/dev/null` in presenter/ at once. From then on save only what compiles.
- Cargo.toml of the crate: copy the form of presenter/crates/plodo-core/Cargo.toml (every `*.workspace = true` line and
  `[lints] workspace = true`), name `plodo-legacy`. The workspace lints forbid `unsafe`: keep that. Aim for no
  dependencies at all; a dev-dependency only with `cargo add --dev`.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp: test files go into a fresh folder under /srv/dev/tmp that the test removes again.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- A build can fail on a half-written file of another agent (plodo-core, plodo-api, xtask): not your bug. Wait 60 s and
  retry (up to 10 times); never edit their files.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 899-912. Line 905 is your specification (what
  the old updater passes, what the shim passes on, what it drops); line 907 (the loop breaker) is NOT your task but
  tells you what runs after you; lines 911-912 are the two real cases. Lines are very long: read them whole.
- The same file, line 242 (where the shim is called in `main`).

BUILD
1. The mapping, a pure function from the argument list (without the program name) and one boolean ("a Desktop link to
   the old install exists") to either "not a legacy call" or the exact new argument list:
   - No `--updated` among the arguments: not a legacy call. The app starts normally.
   - With `--updated`: the new list contains ONLY, in this fixed order: `--quiet` if `/S` was given; `--no-launch`
     unless `--force-run` was given; `--desktop-shortcut` if the boolean is true. Every other argument is dropped,
     `--package-file=<path>` included.
   - The result never contains `--updated`, so the re-executed process is not a legacy call again (no loop).
   Take the exact spelling of every flag from plan line 905; if the line leaves a point open (letter case of `/S`,
   an argument given twice), choose the strictest reading, mark it `// OPEN:` and report it.
2. The marker file: write it, and read-and-remove it. It records that this install arrived by hand-over from the old
   app and whether the call was silent (`/S`: the user saw nothing). The folder is a parameter. The plan gives neither
   a file name nor a format: choose a plain one, as constants, marked `// OPEN:`. A missing or unreadable marker
   reads as "did not arrive this way" and never as an error that stops the app.
3. The run sequence, written against a small trait so that it runs in tests on Linux: the trait answers "is there a
   Desktop link into the old install", re-executes the current exe with a given argument list and returns the child's
   exit code, gives the marker folder, and has one hook "after a successful install" (the loop breaker of a later
   task; here it only records that it was called). Sequence: not a legacy call -> return nothing, touch nothing.
   Legacy call -> ask for the Desktop link, re-execute, and if the child's exit code is 0 write the marker and call
   the hook; return the child's exit code for the caller to exit with. If the child cannot be started: no marker, no
   hook, a non-zero code.
4. One real helper, portable and without `unsafe`: re-execute the current exe (`std::env::current_exe`,
   `std::process::Command`) with a given argument list and return its exit code. Do NOT implement the Desktop-link
   lookup for Windows: it needs the Windows known-folder and shortcut APIs, which a later task takes from the UI
   framework. Say so in the trait's doc comment.
5. Tests:
   - A table test over every combination of `/S`, `--force-run` and the boolean (8 rows), each also with extra
     arguments mixed in (`--package-file=C:\x\y.7z`, an unknown flag, the flags in another order).
   - The two real callers by name: old 1.0.1 passes `--updated --force-run` (result: nothing, or only
     `--desktop-shortcut`); old 0.x passes `--updated /S` (result: `--quiet --no-launch`, plus `--desktop-shortcut`).
   - No `--updated` -> not a legacy call, for several lists, the empty one included, and for lists that hold `/S` or
     `--force-run` alone.
   - Feeding any result back into the mapping gives "not a legacy call".
   - The run sequence with a fake of the trait: the order of calls, exit code passed through, marker written only
     after exit code 0, hook called only then, nothing touched on a normal start.
   - Marker: write then read-and-remove, second read gives nothing; a garbage file reads as "did not arrive this way".

IF IN DOUBT
- This code decides what runs on machines of people who did not ask for an update. Where the plan is silent, do not
  guess generously: take the reading that passes on fewer arguments, mark it `// OPEN:` and report it.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-legacy                       (report the number of tests)
- cargo clippy -p plodo-legacy --all-targets -- -D warnings && cargo fmt -p plodo-legacy -- --check
- cargo tree -p plodo-legacy -e normal             (only the crate itself, or name what else and why)
- grep -rnE "unsafe +(fn|impl|\{)|unsafe\{" crates/plodo-legacy/src ; echo "exit=$?"        (no hit, exit=1)
- cargo metadata --no-deps --format-version 1 | grep -c '"name":"plodo-legacy"'      (1)

REPORT BACK in at most 15 lines: files created (names only), the public functions, types and trait (names only), the
flag spellings you took from the plan, the marker's file name and format, the number of tests, the result of each
acceptance command, every OPEN point with its question, blockers. Never paste code in the report.
```

---

## T13 — `xtask compat-yaml`: the two update files the old app and the website read (Sonnet)

```text
You are writing a small release tool for the plodo presenter rewrite (an Electron desktop app being rewritten in Rust).
Every release must carry two YAML files, `latest.yml` and `latest-mac.yml`, in exactly the shape the old build tool
(electron-builder) wrote. Two readers depend on them and cannot be changed: the website's backend, which reads them to
fill the download buttons, and the old installed copies of the app, whose built-in updater (electron-updater) reads
them to find and verify the new version. A wrong key, order or checksum breaks the download buttons or the update of
every existing user. You fill one subcommand of the workspace's task runner: `cargo xtask compat-yaml`.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1, cargo-deny installed. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this batch: presenter/xtask/src/compat_yaml.rs (today a 6-line placeholder with
  `pub fn run(args: &[String]) -> i32`; keep that signature), presenter/xtask/Cargo.toml, and ONE line of
  presenter/xtask/src/main.rs: the help text of `compat-yaml`. Nothing else in xtask, nothing outside it; not
  presenter/Cargo.toml (use `base64.workspace = true` and `serde_json.workspace = true` for those two; any other
  crate with `cargo add -p xtask`, never a version typed from memory).
- Every dependency must pass `cargo deny check licenses` (run in presenter/). Look up which YAML crate is maintained
  today before you choose one (the long-used `serde_yaml` is no longer maintained); use it as a dev-dependency only.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp: test files go into a fresh folder under /srv/dev/tmp that the test removes again.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Three other agents build in the same workspace at the same time (plodo-core, plodo-api, a new crate plodo-legacy). A
  build can fail on a half-written file of theirs: not your bug. Wait 60 s and retry (up to 10 times); never edit
  their files. Save your own files only in a state that compiles.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 842-853 (the artefact names per release) and
  865-886 (the two files: the YAML block, the order of the entries and why, the readers). Lines are very long: read
  them whole. They are your specification.
- api/plodo.Backend.API/Controllers/AppController.cs lines 20-66: the website's reader. Note exactly which keys it
  reads and how (`version`, `path`, `releaseDate` of latest.yml; `releaseDate` and the first `files[].url` that ends
  in `dmg` of latest-mac.yml).
- presenter/xtask/src/main.rs and src/bug_table.rs (the style of a subcommand: argument handling, exit codes, tests).

BUILD
1. A pure generator: from a version, a release date and the list of artefacts (file name, size in bytes, SHA-512)
   to the text of `latest.yml` and the text of `latest-mac.yml`. Write the YAML text yourself, line by line, so that
   key order and quoting are exactly those of the plan's block: `version`, `files` (each entry `url`, `sha512`,
   `size`), `path`, `sha512`, `releaseDate` (in single quotes). `sha512` is the SHA-512 of the file, base64 with
   padding. The top-level `path` and `sha512` are those of: the setup exe in latest.yml; the x64 zip in
   latest-mac.yml.
   - latest.yml lists `plodo-<version>-setup.exe`.
   - latest-mac.yml lists, in this order: `plodo-<version>-x64-mac.zip`, `plodo-<version>-arm64-mac.zip`,
     `plodo-<version>-arm64.dmg`, `plodo-<version>-x64.dmg`. The order is the point: the old updater takes the first
     zip (must be x64), the website takes the first dmg (must be arm64).
2. The command: `cargo xtask compat-yaml --version <v> --release-date <RFC 3339 UTC> --dir <folder with the five
   artefacts> --out <folder>`. It reads the five files by the names above, computes size and SHA-512 (streaming:
   the files are large), writes the two YAML files into --out and prints their paths. A missing artefact, a missing
   or malformed argument, or a date that is not of the form `2027-01-31T12:00:00Z` (fractional seconds allowed) ends
   with exit code 1 and one line that names the problem. `--help` prints the usage. No date library: check the form
   by hand and pass the text through.
3. main.rs: the help line of `compat-yaml` says what it does now, in one line.
4. Tests (in compat_yaml.rs; every test name starts with `compat_yaml_`):
   - Exact text: for fixed inputs the two outputs equal two expected strings written out in the test.
   - The website's reader: parse both outputs with the YAML crate into a generic map, as AppController does, and
     take `version`, `path`, `releaseDate` as strings and the first `files[].url` ending in `dmg`: it is the arm64
     dmg; `releaseDate` parses as a date-time; `version` comes back as the same text also for `2.0.0-beta.1` and
     for a version that could be read as a number if it were not handled (decide by test what the parser returns for
     the version scalar and whether quoting is needed; the plan's block shows `version: 2.0.0` unquoted).
   - The old updater's reader: the first `files[].url` ending in `.zip` is the x64 zip; the top-level `path` and
     `sha512` equal those of that entry; in latest.yml they equal those of the setup exe.
   - The checksum: for a small file with known content the `sha512` equals a value you compute independently in the
     test setup (for example with the `sha512sum` and `base64` commands, or a published test vector), and `size` is
     the byte count.
   - The command end to end in a folder under /srv/dev/tmp with five small made-up files; and the failures of step 2.

IF IN DOUBT
- The plan's YAML block and the two readers are the specification. Do not add keys the block does not have
  (electron-builder also knew `blockMapSize` and `releaseNotes`: leave them out). Where the block and the prose
  disagree or leave a point open, mark it `// OPEN:` and report it.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p xtask compat_yaml                  (report the number of tests)
- cargo test -p xtask                              (the tests of ci and bug-table still pass)
- cargo xtask --help | grep compat-yaml ; cargo xtask compat-yaml --help
- cargo xtask compat-yaml --version 2.0.0 --release-date 2027-01-31T12:00:00Z --dir /srv/dev/tmp/no-such-folder --out /srv/dev/tmp/plodo-t13-out ; echo "exit=$?"     (exit=1, one line)
- cargo clippy -p xtask --all-targets -- -D warnings && cargo fmt -p xtask -- --check
- cargo deny check licenses
- cargo xtask bug-table | tail -1                  (still "26 ids: 23 with tests, 3 waived, 0 missing", or more tests)

REPORT BACK in at most 15 lines: files changed (names only), dependencies added with versions and licences (normal
and dev), the YAML crate you chose and why, what the version-quoting test showed, the number of tests, the result of
each acceptance command, every OPEN point, blockers. Never paste code or file contents in the report.
```
