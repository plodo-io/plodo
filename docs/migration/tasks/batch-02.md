# Batch 02 — core logic, stub faults, REST client (4 tasks, run in parallel)

Backlog: `../PROGRESS.md`. Queue: `queue.md`. Send each fenced brief below as it is; each one is complete on its own.
Written 2026-12-20 after batch 01 (T01–T04 done, RUNE-L0 outcome A). No Rune code in this batch: the UI stays in batches 07–10.

| task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|
| T05 | Sonnet | CORE-machine, B2, B9, B11, B12, B14, B19, M3, F10 | `presenter/crates/plodo-core/src/machine.rs` |
| T06 | Sonnet | CORE-stats, B4, B21, and T02b (B3 boundary rule) | `presenter/crates/plodo-core/src/stats.rs`, `presenter/crates/plodo-core/src/format.rs` |
| T08 | Sonnet | G0-STUB2 | `presenter/crates/plodo-mock/` |
| T10 | Sonnet | API-rest, M11, F16, B12 (client half) | `presenter/crates/plodo-api/` (new crate) |

Changes against `queue.md` as first written: T10 is pulled forward from batch 03 (it needs only T02 and T03, and the SSE client
T11 needs both T10 and T08, so this order puts T11 in the next batch). T07, T12 and T15 move to batch 03: a batch holds at most
four tasks, and none of the three blocks the client. T02b is new: the B3 boundary rule decided in PROGRESS.md under table G.

Why these do not collide: each task writes only the files it owns. `plodo-core/Cargo.toml` and `plodo-core/src/lib.rs` are
frozen for this batch (all modules are declared already; T05 and T06 need no new dependency). Two things are shared and are
handled by a rule in every brief:

- T05 and T06 build the same crate, and T10 builds it as a dependency. A file saved in a state that does not compile stops the
  others, so each brief says: save only what compiles, and wait and retry when the error is in a file of another agent.
- T10's tests use `plodo-mock` while T08 extends it. T08 keeps the existing public API and tests unchanged; T10 uses only
  that existing API.

`Cargo.lock` and `presenter/target` are shared; cargo serialises access by itself.

After the batch the PM runs, in `/srv/dev/worktrees/plodo/slot-1/presenter`:
`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && crates/plodo-mock/smoke.sh && cargo deny check licenses`
then checks `cargo tree -p plodo-core -p plodo-api -p plodo-mock -e normal | grep -ci rune` prints 0, reads every `OPEN:` and
`INFERRED:` comment named in the reports, updates PROGRESS.md and commits on `rust-presenter`.

---

## T05 — session state machine in `plodo-core` (Sonnet)

```text
You are writing the session state machine of the plodo presenter rewrite (Electron -> Rust): one pure function that takes
the machine and an event and returns the effects to carry out. It is the place where most of the old app's bugs get fixed,
so every decision has a named test. No UI framework, no network, no async runtime, no clock and no RNG in this crate.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  You write ONE file: presenter/crates/plodo-core/src/machine.rs (today it holds only a doc comment; `pub mod machine;` is
  already in lib.rs). Do not edit Cargo.toml, lib.rs or any other file, and add no dependency (serde, serde_json and
  thiserror are there).
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Another agent writes stats.rs and format.rs in the same crate at the same time, and two more work in crates/plodo-mock and
  crates/plodo-api. Because you share a crate: save machine.rs only in a state that compiles (grow it in small steps). If
  cargo fails with an error in a file you do not own, that is not your bug: wait 60 s and retry (up to 10 times), never
  edit their file.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 324-337 (NetCmd and the net thread), 392-434 (state, the
  machine diagram, the two meanings of `terminate`, the effect kinds), 439-447 (what create and end return), 465-496 (bug
  table: your rows are B2, B9, B11, B12, B14, B19, M3; B1 and B20 are done in session.rs).
- In the crate, what you build on: src/session.rs (Session, VoteOption, record_vote), src/jwt.rs (decode, is_expired),
  src/backoff.rs (Backoff with a caller-supplied jitter number).
- The old app, as evidence of the bugs only: /home/lars/Repos/plodo/presenter-app/src/common/ApiService.js lines 100-147.

BUILD
1. Types, all public: `SessionMachine` (phase NoSession | Creating | Active | Ending, the stream state Idle | Connecting |
   Connected | Retrying { in_secs } | Closed, the Session with its counts, the host token, the Backoff, an optional notice,
   a "votes may be missing" flag), `Event`, `Effect`, `NetCmd` (the five variants of plan line 331), and `Notice`.
   The machine holds no audience count and no audience list (B2).
2. `pub fn step(m: &mut SessionMachine, e: Event) -> Vec<Effect>`: total (every event in every phase gives a defined result;
   an event that makes no sense in a phase is ignored and changes nothing), and it never panics.
3. Events cover at least: the user asks to create (with the chosen emoji ids), create succeeded (session id, token) or
   failed (an optional ProblemDetails title, an optional status); the stream opened; the stream failed or closed; a retry
   timer fired; a one-second tick for the countdown; the user presses reconnect; a `vote` event with its emoji; a
   `terminate` event; a stream event with any other name; the user asks to end; end succeeded or failed with an optional
   status; app start with a restored session and token. Every event that needs the time carries `now` (unix seconds), and
   the one that starts a retry carries the jitter number in [0, 1): the machine reads no clock.
4. Effects are data, at least: Net(NetCmd), Persist (the session or its absence must be saved), Spawn(emoji) for a counted
   vote (the app model, a later task, decides whether the overlay is on), StartRetryTimer { secs }, CancelRetryTimer.
5. Behaviour, following the diagram of plan lines 415-425:
   - B12: while Creating, a second create is ignored and `is_busy()` is true; a failed create returns to NoSession with a
     notice that is the ProblemDetails title when there is one, else a fixed fallback text.
   - B9: `pill()` returns one of Ready (no session), Connecting, Connected, Reconnecting { in_secs }, with a `label()` giving
     exactly "Ready", "Connecting…" (U+2026), "Connected", "Reconnecting in Ns"; `can_reconnect()` is true whenever a
     session exists; reconnect from Retrying or Closed goes to Connecting at once and cancels the timer.
   - B16 use: each stream failure takes the next Backoff delay; stream opened resets it.
   - B19: the "votes may be missing" flag is set when the stream fails or closes while a session is active, stays set after
     the reconnect, and is cleared only when the session ends. Counts are kept across reconnects.
   - B14: `terminate` while Ending finishes the end without a notice; `terminate` in any Active state ends the session with
     the notice text "Session was closed".
   - B11: end succeeded, or end failed with status 401, 403 or 404: NoSession without a notice. Any other end failure
     (other status, or no status at all for a transport error): back to Active with a notice, session and counts kept.
   - M3: at app start with a restored session, and when the user asks to end: if the token's `exp` has passed, drop the
     session locally with a notice and send no DELETE. A token that cannot be decoded counts as expired.
   - Votes: counted through Session::record_vote; only a counted vote gives Spawn; votes in NoSession or Creating are ignored.
   - A stream event with another name (for example `audienceJoined`) changes nothing (F10).
6. Doc comments: one line per public item, and the transition table at the top of the file as a comment.

TESTS (unit tests in machine.rs; these exact names, each may hold several assertions)
- b2_no_audience_state, b9_pill_and_reconnect, b11_end_session_outcomes, b12_create_busy_and_error,
  b14_terminate_during_end_is_silent, b14_terminate_while_active_gives_notice, b19_gap_marker,
  m3_expired_token_drops_session, f10_audience_joined_ignored,
  plus: machine_happy_path (create -> open -> 3 votes -> end -> terminate -> end ok), machine_backoff_sequence_and_reset,
  and machine_total (every event applied in every phase: no panic, and ignored events leave the machine equal to before).

IF IN DOUBT
- Where the plan leaves something open (for example whether every vote gives a Persist effect, or the fallback notice
  text), do not invent silently: take the reading closest to the plan, mark it with a `// OPEN:` comment, name it in the report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core machine
- cargo clippy -p plodo-core --all-targets -- -D warnings      (a finding in a file you do not own is reported, not fixed)
- cargo fmt -p plodo-core --check                              (the same: report, and format only your own file)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter/crates/plodo-core      (of your making: machine.rs only)

REPORT BACK in at most 15 lines: what changed (file, public type names, test names; no contents), the result of each
acceptance command, every OPEN point, blockers. Never paste code in the report.
```

---

## T06 — vote statistics in `plodo-core`, and the count-format boundary fix T02b (Sonnet)

```text
You are writing two small pieces of pure logic for the plodo presenter rewrite (Electron -> Rust): first a fix to the vote
count formatter, then the statistics behind each counter card (votes per minute, trend arrow, sparkline). No UI framework,
no network, no async runtime, no clock and no RNG in this crate: the caller passes the time in.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  You write TWO files: presenter/crates/plodo-core/src/format.rs (exists) and presenter/crates/plodo-core/src/stats.rs
  (today only a doc comment; `pub mod stats;` is already in lib.rs). Do not edit Cargo.toml, lib.rs or any other file, and
  add no dependency.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Another agent writes machine.rs in the same crate at the same time, and two more work in crates/plodo-mock and
  crates/plodo-api. Because you share a crate: save your files only in a state that compiles. If cargo fails with an error
  in a file you do not own, that is not your bug: wait 60 s and retry (up to 10 times), never edit their file.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 726-744 (counter semantics and the four golden tests:
  this is your specification for part 2), line 473 (B3), lines 468-496 rows B4 and B21.
- The old app, as the oracle: /home/lars/Repos/plodo/presenter-app/src/components/SmileyCounter.vue lines 60-130.

PART 1 (T02b, do it first, it is small): format.rs
The formatter rounds a value up to the edge of its tier and then prints four digits where the tier allows three: 9999 gives
"10.00K", 999999 gives "1000.0K". The old app is no guide here (its first branch catches every count above 999). The rule,
decided by the project manager: the tier is chosen by the ROUNDED value, so the number part never has more digits than its
tier allows. Rounding stays half up on the integer, no floating point. M is the top unit (there is no B tier).
Replace the goldens of `b3_count_format_goldens` with this list and make them pass:
  0 "0" | 999 "999" | 1000 "1.00K" | 1005 "1.01K" | 1234 "1.23K" | 1235 "1.24K" | 9994 "9.99K" | 9995 "10.0K" |
  9999 "10.0K" | 10000 "10.0K" | 12345 "12.3K" | 99949 "99.9K" | 99950 "100.0K" | 999949 "999.9K" | 999950 "1.00M" |
  999999 "1.00M" | 1000000 "1.00M" | 1234567 "1.23M" | 12345678 "12.35M" | 999999999 "1000.00M" | 1234567890 "1234.57M" |
  u64::MAX must not panic or overflow.
Rewrite the module doc comment to state the rule and remove the OPEN note; add one line that JS `toFixed` rounds the binary
value, so a tie such as 1005 printed "1.00K" in the old app (SmileyCounter.vue:81) and prints "1.01K" here, on purpose.

PART 2: stats.rs
1. One public type per voting option (name it as you see fit, for example `RateHistory`) that owns a BOUNDED buffer of
   samples (t, count, rate). The caller calls `sample(t, count)` twice a second from a timer, and `on_vote(t, count)` at
   once for each vote, so that the step edge is sharp. `t` is seconds as f64 from a clock the caller owns; a `t` earlier
   than the last sample is ignored, never a panic.
2. `rate()` = count now minus count 60 s ago (0 before the first sample of the session); `trend()` = rate now minus rate
   5 s ago, and a `Trend` enum Up | Down | Flat from its sign; `sparkline()` = the rate of every sample of the last 60 s,
   oldest first, zero-padded on the left until 60 s of history exist, with the maximum given alongside so the view can
   scale. The sparkline plots the RATE, not the running total (plan lines 734-736 explain why this matters).
3. Bound (B4): the plan says 120 samples at 2 Hz. The extra per-vote samples must not push out history that rate() still
   needs, and a burst of 10 000 votes in one second must not grow the buffer. Choose the capacity and the merge rule (for
   example: a vote inside the current half-second slot replaces that slot's sample), state it in the module doc comment,
   and test it.
4. The output types derive PartialEq, so a view can compare before it redraws: with no votes, two successive samples give
   equal `rate()`, `trend()` and `sparkline()`.
5. `reset()` for a new session. The history is a plain value owned by the caller; nothing in it depends on a view (B21).

TESTS (unit tests in the two files; these exact names, each may hold several assertions)
- b3_count_format_goldens (part 1).
- stats_first_minute_line_equals_total (votes at t = 5, 10, 20 s: the line equals the running total at every sample),
  stats_voting_stopped_decays (10 votes in the first 10 s, none after: holds 10, steps down to 0 by t = 70 s, stays 0),
  stats_trend_arrow (up during a burst, down while the window drains, flat when nothing changes),
  b4_buffer_bounded_after_10_min (10 minutes of simulated time at 2 Hz with vote bursts, including 10 000 votes in one
  second: the length never exceeds the capacity, and rate() is still right),
  b21_history_survives_route_change (sampling continues with nothing reading the output for 30 s; the history afterwards
  is real, not flat), plus one test for a time that goes backwards.
- Put a `file:line` comment pointing at the old JS next to each expectation taken from it.

IF IN DOUBT
- Where the plan and the old source disagree or leave a value open, do not invent silently: take the reading closest to
  plan lines 726-744, mark it with a `// OPEN:` comment, and name it in the report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core format && cargo test -p plodo-core stats
- cargo clippy -p plodo-core --all-targets -- -D warnings      (a finding in a file you do not own is reported, not fixed)
- cargo fmt -p plodo-core --check                              (the same: report, and format only your own files)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter/crates/plodo-core      (of your making: format.rs, stats.rs)

REPORT BACK in at most 15 lines: what changed (files, public type names, test names; no contents), the capacity and merge
rule in one line, the result of each acceptance command, every OPEN point, blockers. Never paste code in the report.
```

---

## T08 — `plodo-mock`: faults, control API, two listeners, demo votes (Sonnet)

```text
You are extending plodo-mock, the local stand-in for the plodo backend (.NET API), which is offline. The crate exists and
works: REST, the SSE stream, tokens, error shapes, 10 integration tests and a smoke script. The Rust client's contract
tests come next, and they must be able to make the server misbehave on purpose: wrong statuses, dropped and silent
streams, odd byte boundaries. You add that, without changing what the server does when nobody asks for a fault.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Work only in /srv/dev/worktrees/plodo/slot-1/presenter/crates/plodo-mock/ (git worktree, branch rust-presenter).
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Three other agents work at the same time in crates/plodo-core and crates/plodo-api. Never write there, and do not depend
  on plodo-core: the stub shares no types with the client. If cargo fails because one of their crates is half-written,
  wait 60 s and retry (up to 10 times).
- The plodo-api agent builds your crate as a test dependency WHILE you work. So: save only what compiles, and keep the
  existing public API source-compatible: `start(Config)`, the `Config` fields with `Config::default()` (new fields are
  fine, every one with a default that means "no fault"), `StreamAuth`, `AppInfo`, and on `MockHandle`: `api_url()`,
  `rest_base()`, `stream_url()`, `addr()`, `signing_secret()`, `shutdown()`.
- Stop only processes you started yourself, by their PID.

READ FIRST (only these)
- The crate as it is: README.md, src/*.rs, tests/contract.rs, smoke.sh.
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 182-253 (stream and error format).
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 805-807 (what the contract tests need from you),
  1002 and 1058 (silent gaps, idle connections closed by the front end: the situations to reproduce).
- Look up the current axum API in its documentation for whatever you have not used in this crate yet (raw streaming
  bodies, a second listener); add any dependency with `cargo add`, never with a version typed from memory.

BUILD
1. src/control.rs: the fault state and a control API. Two ways in, over the same state:
   a. HTTP under `/__stub/` on the REST listener (JSON bodies), for a client or person talking to the running binary;
   b. a typed Rust handle from `MockHandle` (for example `handle.control()`), for tests in other crates.
2. Controls, each with a default of "off":
   - REST: force the next N responses of a named route (create, delete, join, vote, app) to a given status, with a
     problem+json body, an empty body, or (for create) the normal body under another 2xx status such as 201; and an
     optional delay before a response.
   - Stream connect: the next N connects answer a given status (401, 503), or answer 200 with a content type that is not
     `text/event-stream`.
   - Open streams of a session: close them cleanly; cut them without the final chunk; send raw bytes exactly as given
     (base64 in the HTTP form), optionally split into chunks at given byte offsets with a pause between them, so that a
     test can split in the middle of an emoji's UTF-8 bytes; send a comment line.
   - Keep-alive: off by default (the real server sends nothing between votes when it runs in a container); a configurable
     interval and comment text. The real keep-alive bytes are not known: mark the default text with `// INFERRED:`.
   - Token lifetime changed at run time, so that a test can get a token that has already expired.
   - Request log: every request received (listener, method, path, query string, headers, body bytes), readable and
     clearable through both ways in. Client tests use it to prove that `X-App-Version` was sent and that `access_token`
     was never put in a query string.
   - Reset: all faults off, log cleared.
3. Two listeners: a config value and a flag `--stream-port N` (N = 0 for a free port). When set, `/session-stream` is
   served only on the second listener and gives 404 on the REST one, as the real deployment has two hosts;
   `stream_url()` then points at the second listener. Without it, one port as today.
4. `--demo-votes RATE`: while the binary runs, cast random votes from each live session's own options at about RATE votes
   per second per session, as `vote` events on the stream (for work on the UI without an audience). Library: a config value.
5. Update the usage text, the printed start lines (the `PLODO_API=... PLODO_STREAM=...` line must stay correct with two
   listeners), and the README: a section "Faults and control API" with one line per control and a curl example, and the
   "Differences from the real server" list brought up to date. README at most 110 lines.
6. `/__stub/*` does not exist on the real server: no client code may ever call it outside tests. Say so in the README.

TESTS: tests/faults.rs (integration tests with reqwest and raw bytes, not with an SSE client library)
- A forced status on each REST route: one with problem+json, one with an empty body; create answered with 201 and the
  normal body; the fault is used up after N responses and the route is normal again.
- Stream connect answered 401, 503, and 200 with a wrong content type.
- Clean close and cut: the client side sees the end of the body, respectively an error or early end, within one second.
- Raw bytes split inside a multi-byte emoji arrive as the given chunks and add up to the exact bytes.
- Keep-alive comments arrive at the configured interval and not at all by default (use a short interval; no sleep above 2 s).
- An expired token gives 401 on the stream and on DELETE.
- The request log shows header names and values, and the query string, of a request; reset clears faults and log.
- Two listeners: stream works on the second port and gives 404 on the first; a full round trip still passes.
- Demo votes: with a rate set, a stream of a new session receives `vote` events whose data is one of its options.
- tests/contract.rs and smoke.sh pass UNCHANGED (you may add to them, not edit what is there).

IF IN DOUBT
- Where the real server's behaviour is not known, follow 03, mark the spot with a `// INFERRED:` comment, and name it in
  the report. Do not guess silently.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-mock                       (old and new tests)
- cargo test -p plodo-mock --test faults
- cargo clippy -p plodo-mock --all-targets -- -D warnings
- cargo fmt -p plodo-mock --check
- crates/plodo-mock/smoke.sh
- cargo tree -p plodo-mock -e normal | grep -ciE 'rune|plodo-core'      (must print 0)
- Before your first edit, copy tests/contract.rs and smoke.sh to $TMPDIR/t08-before/; at the end, `diff` each against its
  copy: the output may show added lines only.

REPORT BACK in at most 15 lines: what changed (files, the list of controls, flags, test count; no contents), the result of
each acceptance command, the INFERRED points, blockers. Never paste code in the report.
```

---

## T10 — `plodo-api`: the REST client (Sonnet)

```text
You are creating plodo-api, the network crate of the plodo presenter rewrite (Electron -> Rust), and writing its first
part: the REST client for creating and ending a session, the error model, and the endpoint configuration. The real backend
is offline, so the client is proven against plodo-mock, a local server in the same workspace that speaks the wire contract.
The SSE stream client and the driver are later tasks: you leave marked, empty modules for them.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Work only in /srv/dev/worktrees/plodo/slot-1/presenter/crates/plodo-api/ (git worktree, branch rust-presenter; the folder
  does not exist yet, you create it; the workspace picks up crates/* by itself). Do not edit presenter/Cargo.toml.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs, and the other crates. Do not commit
  or push. No request may leave this machine: tests talk to 127.0.0.1 only.
- Three other agents work at the same time: two inside crates/plodo-core (machine.rs, stats.rs, format.rs) and one inside
  crates/plodo-mock (it ADDS fault injection; the API you use stays). You depend on both crates, so a build can fail on a
  file of theirs that is half-written: that is not your bug. Wait 60 s and retry (up to 10 times); never edit their files.
- Create the crate with Cargo.toml and src/lib.rs written back to back, both valid, before any cargo command: a half-made
  crate breaks the workspace for the others.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 352-390 (workspace layout and the dependency rule),
  439-463 (the contract the client implements: your specification), 465-496 rows B11, B12, B13, M2, M11, line 121 (F16),
  line 805 (the contract test layer), 1141-1155 (crate decisions: reqwest; no JWT crate).
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 77-113 (create and delete) and 215-253 (error format).
- In the workspace: crates/plodo-mock/README.md and tests/contract.rs (how to start the mock in a test and what it
  answers), crates/plodo-core/src/{jwt,session}.rs (types you reuse).
- /home/lars/Repos/plodo/presenter-app/src/static/config.development.json and config.production.json (the endpoints).
- Look up the current reqwest API in its documentation before you write the client (builder, timeouts, TLS features), and
  add every dependency with `cargo add`, never with a version typed from memory.

BUILD
1. Crate plodo-api, a library; edition, rust-version, version, licence and publish taken from the workspace. Dependencies:
   plodo-core (path), reqwest (JSON; its default TLS backend; certificate verification is never switched off, in any
   build), tokio, serde, serde_json, thiserror. Dev-dependencies: plodo-mock (path), tokio with macros and the test
   utilities. Nothing else without a reason given in the report. No Rune, ever, in this crate.
2. src/lib.rs declares the public modules config, error, rest, stream, driver. You implement the first three. stream.rs and
   driver.rs hold only a module doc comment naming the future task (T11 and T21), so that those tasks edit only their file.
3. config: `Endpoints { api, stream }`, where `api` is the origin without the version segment (the client appends `/v1`) and
   `stream` is the full stream URL. Defaults: the QA pair in a debug build and the production pair in a release build
   (`cfg!(debug_assertions)`), values from the two JSON files. Overrides from the variables PLODO_API and PLODO_STREAM,
   each on its own. Write the resolution as a pure function over a lookup closure, with a thin wrapper that reads the real
   environment, so that tests never change the process environment. A value that is not an http or https URL is an error
   that names the variable. A trailing slash is tolerated.
4. error: one error type for the crate. It tells apart: transport failure (no response), timeout, an HTTP status with an
   optional ProblemDetails (`title`, `status`, `detail`; parsed when the body is problem+json or JSON with a `title`;
   an empty or non-JSON body is not an error of its own), and a 2xx response whose body cannot be read as expected.
   `user_message()` gives the ProblemDetails title when there is one, else a short fixed text per kind.
5. rest: an async client built from Endpoints, an app version string and a request timeout (configurable; choose the
   default and mark it `// OPEN:`).
   - create_session(option ids) -> the session id and the host token. POST {api}/v1/sessions with the JSON body of plan
     line 445, the strings sent byte for byte as given (U+FE0F kept), and the header `X-App-Version`. Any 2xx is success
     (M11). Read only `sessionId` and `accessToken.token`; ignore `expires` (M2) and unknown fields.
   - end_session(session id, token) -> an outcome that tells apart: ended (2xx); gone (401, 403 or 404, with the status:
     the caller resets without a notice, B11); and an error for everything else. DELETE {api}/v1/sessions/{id} with
     `Authorization: Bearer` and `X-App-Version`. The session id is percent-encoded as a path segment.
   - The token never appears in a URL or in the Debug output of any type of this crate.
6. A README.md in the crate, at most 30 lines: what it is, the two variables, how to run it against plodo-mock.

TESTS
- tests/contract_rest.rs, against plodo-mock started in the test with `plodo_mock::start(Config::default())` (use only
  `Config::default()`, `api_url()`, `rest_base()`, `signing_secret()` and `shutdown()`: the rest of that crate is changing):
  create with three palette emoji, one of them with U+FE0F, then decode the token with plodo_core::jwt and check the role
  and the session id; end -> ended; end again with the same token -> ended (the server does not check existence);
  end with the host token of ANOTHER session -> gone with 401, and the problem title is available; end with an audience
  token (get one with a raw POST to /v1/sessions/{id}/audience) -> gone with 403 and an empty body; end without a valid
  token -> gone with 401; create with an ASCII option -> an error with status 400 and the validation title.
- In the same file, against a small canned-response listener written in the test (a tokio TcpListener that reads one
  request and answers fixed bytes; the mock cannot do these yet): the exact request line, the headers `X-App-Version`,
  `Content-Type` and `Authorization`, and the exact body bytes of create and of end; create answered 201 -> success;
  create answered 500 with problem+json -> error with that title; 500 with an empty body -> error with the fixed text;
  a 200 with a body that is not JSON -> the "cannot be read" error; a server that accepts and never answers -> timeout
  (with a short timeout, under the paused tokio clock or under one second of real time); a closed port -> transport error.
- Named tests, these exact names: m11_create_accepts_200_and_201, b11_end_gone_on_401_403_404,
  b12_create_error_carries_problem_title, b13_token_never_in_url_or_debug, f16_endpoints_default_and_env_override
  (a unit test in config.rs: defaults per build profile, each variable alone, both, a bad value).

IF IN DOUBT
- Where the plan and 03 disagree or leave a value open, do not invent silently: follow plan lines 439-463, mark the spot
  with a `// OPEN:` comment, and name it in the report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-api
- cargo test -p plodo-api --test contract_rest
- cargo clippy -p plodo-api --all-targets -- -D warnings
- cargo fmt -p plodo-api --check
- cargo tree -p plodo-api -e normal | grep -ciE 'rune|plodo-mock'      (must print 0: the mock is a dev-dependency only)
- cargo deny check licenses      (report the result; a failure from a crate you added is yours to resolve by choosing
  another feature set, and if that is not possible, report it; do not edit deny.toml)

REPORT BACK in at most 15 lines: what changed (files, public type names, test names and count; no contents), the
dependencies added with their versions, the result of each acceptance command, every OPEN point, blockers.
Never paste code in the report.
```
