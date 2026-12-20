# Batch 03 — stream client, particles, app model, licence check and test matrix (4 tasks, run in parallel)

Backlog: `../PROGRESS.md`. Queue: `queue.md`. Send each fenced brief below as it is; each one is complete on its own.
Written 2026-12-20 after batch 02 (T05, T06, T08, T10 done; `cargo xtask ci` green). No Rune code in this batch.

| task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|
| T11 | Sonnet | API-stream, B10, B13, B14 (stub ordering), TEST-contract (SSE half), TEST-drift-sse1, F4 (part) | `presenter/crates/plodo-api/` (whole crate, with its `Cargo.toml`); additions to `presenter/crates/plodo-mock/` |
| T07 | Sonnet | CORE-particles, B5, B6, B7 | `presenter/crates/plodo-core/src/particles.rs` |
| T20 | Sonnet | APP-model, APP-display, OV-degrade, B8, B15; reducer halves of F8, F9, FX-anchor, OV-hotplug | `presenter/crates/plodo-core/src/app/`; one addition to `presenter/crates/plodo-core/src/stats.rs` |
| T15 + T54 | Haiku | TEST-manual-doc, UI-contrast, CI-deny | `presenter/deny.toml`, `presenter/README.md`, `docs/migration/manual-test-matrix.md` |

Changes against `queue.md`: T20 comes forward from batch 04 (it needs only T05 and T06, and T22, T40 and T32 wait for it).
T12 moves back (its folder would have broken the workspace, PROGRESS.md decision D8, and it needs `xtask`). T54 is new
(decision D4) and rides in T15's brief. T11 has no reconnect loop (decision D1).

## Who has what (shared crates)

- **`plodo-api`: T11 alone, the whole crate.** T11 is the only task of this batch that adds dependencies, so it is the
  only one that changes a `Cargo.toml` and `Cargo.lock`.
- **`plodo-mock`: T11 alone, additions only.** Nobody else writes there. Existing tests and the public API stay as they are.
- **`plodo-core`: shared by T07 and T20, file by file.** T07 writes `src/particles.rs`; T20 writes `src/app/` and makes one
  addition to `src/stats.rs`. Frozen for both: `Cargo.toml`, `src/lib.rs` (all modules are declared), `machine.rs`,
  `session.rs`, `format.rs`, `backoff.rs`, `jwt.rs`, `emoji.rs`, `persist.rs`. Neither needs a new dependency. T11 builds
  this crate as a dependency. So all three briefs carry the rule: save only what compiles; an error in a file of another
  agent means wait and retry.
- **`presenter/Cargo.toml` and `xtask/`: frozen, nobody.** `deny.toml` and `README.md`: T15/T54 alone.
- `presenter/target` is shared; cargo serialises access by itself.

After the batch the PM runs, in `/srv/dev/worktrees/plodo/slot-1/presenter`:
`cargo xtask ci && crates/plodo-mock/smoke.sh && cargo deny check licenses`
then runs `cargo test -p plodo-api --test contract_sse` five times in a row (a network test that passes once is not yet
stable), checks `cargo tree -p plodo-core -p plodo-api -p plodo-mock -e normal | grep -ci rune` prints 0, reads every `OPEN:` and
`INFERRED:` comment named in the reports, updates PROGRESS.md (Owner review list included) and commits on `rust-presenter`.

---

## T11 — `plodo-api`: the SSE stream client (Sonnet)

```text
You are writing the event-stream client of the plodo presenter rewrite (Electron -> Rust). The presenter app opens one
long-lived HTTP stream (Server-Sent Events) per session and receives a `vote` event for each audience vote and a
`terminate` event when the session ends. The real backend is offline, so the client is proven against plodo-mock, a local
server in the same workspace that speaks the wire contract and can be told to misbehave.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own the whole crate presenter/crates/plodo-api/ (Cargo.toml included) for this batch; nobody else writes there.
  You may also ADD to presenter/crates/plodo-mock/ when a test needs something the mock cannot do yet: additions only,
  its existing tests, smoke.sh and public API stay unchanged, and you say in the report what you added.
- Do not edit presenter/Cargo.toml, xtask/, deny.toml or crates/plodo-core/.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
  No request may leave this machine: tests talk to 127.0.0.1 only. Stop only processes you started, by their PID.
- Two other agents write inside crates/plodo-core at the same time (particles.rs, app/, stats.rs). You depend on that
  crate, so a build can fail on a half-written file of theirs: that is not your bug. Wait 60 s and retry (up to 10
  times); never edit their files.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 439-463 (the contract: your specification), 465-496
  rows B10, B13, B14, B19, line 805 (the contract test layer: the SSE cases listed there are your test list), 807 (the
  fixture), 1141-1155 (crate decision: reqwest plus the `eventsource-stream` parser, a hand-written parser as fallback).
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 182-253 (stream and error format).
- In the workspace: crates/plodo-api/src/{rest,error,config}.rs (the style and the types you reuse: Endpoints, Token,
  ApiError, ProblemDetails), crates/plodo-mock/README.md (section "Faults and control API"), src/control.rs (the typed
  handle `MockHandle::control()`), tests/faults.rs (how the faults are used), crates/plodo-core/src/machine.rs lines
  1-30 and the `Event` enum (who consumes your output later).
- Look up the current API of reqwest (streaming body, timeouts) and of eventsource-stream in their documentation before
  you write code, and add every dependency with `cargo add`, never with a version typed from memory.

DECISIONS ALREADY MADE (project manager; do not reopen)
- No reconnect loop and no backoff in this crate. The session state machine in plodo-core owns the retry timing. Your
  client opens ONE connection per call, delivers its events, and reports how it ended. A later task (the driver, T21)
  connects again when the machine says so.
- The read timeout (no bytes for a set time) is a setting and is OFF by default: the real server sends nothing between
  votes, so a default value would cut healthy quiet streams.
- Header auth only: `Authorization: Bearer <jwt>`. No code path, flag or test helper ever puts the token in a URL.

BUILD
1. src/stream.rs (today a one-line stub). Public, with one doc line per item:
   - A settings type: connect timeout (choose a default, mark it `// OPEN:`), read timeout (`Option`, default `None`).
   - A client built from `Endpoints`, an app version string and the settings. It needs its own reqwest client: the REST
     client sets a whole-request timeout, which would cut a stream after 15 s. TLS verification is never switched off.
   - Connect: `GET {endpoints.stream}` (that value is the full stream URL) with the headers `Accept: text/event-stream`,
     `Authorization: Bearer <token>` and `X-App-Version`. No `Last-Event-ID`, no query string.
   - B10: the connection counts as open only after a response with status 200 AND a content type that starts with
     `text/event-stream`. Everything else is a failed connect with a reason the caller can tell apart: an HTTP status
     (with the ProblemDetails when the body has one; 401 and 403 must be recognisable, T21 treats them differently),
     a wrong content type, a connect timeout, a transport failure.
   - Events, in order: `Vote(emoji)` with the data exactly as received (no trimming beyond the SSE rules, U+FE0F kept),
     `Terminate` (its data is empty), `Other(name)` for any other event name. Comment lines and keep-alives produce nothing.
   - The end of an open stream, each told apart: closed by the server (clean end of body), broken (transport error
     or a cut in the middle), read timeout.
   - Dropping the stream value closes the connection (this is how Disconnect will work). No task or socket is left behind.
   - The token never appears in the Debug output of any type, nor in an error text.
   Choose the API shape (for example a `connect()` that returns a value with an async `next()`); keep the byte parser
   reachable on its own (bytes in, events out, no network), so the fixture can be replayed through it.
2. Parser: `eventsource-stream` over reqwest's byte stream, as the plan chose. If it does not fit reqwest 0.13 or gets a
   case of the test list wrong, write the parser by hand (the server sends only `event:`, `data:` and comment lines) and
   say so in the report. Either way it must stand: a chunk boundary in the middle of an emoji's UTF-8 bytes, `\n` and
   `\r\n` line ends, an event with an empty `data:`, several `data:` lines (joined with `\n`), a comment between events.
3. tests/fixtures/session-stream.sse: a SYNTHETIC recording (connect, one comment line, one vote, one terminate). Its
   first line is an SSE comment that says it is synthetic and will be replaced by a recording from QA (backlog M1-x4).
4. src/rest.rs line 12: replace the `// OPEN:` comment by a normal comment: "15 s: project decision 2026-12-20
   (PROGRESS.md D5), revisit with the S3 measurement". Change nothing else in the REST client.
5. README.md of the crate: add the stream client in a few lines (at most 40 lines in all).

TESTS: tests/contract_sse.rs, against plodo-mock started in the test (`plodo_mock::start(Config { .. })`). Votes are
cast as the audience does, with raw requests to the mock's REST routes (see its tests/contract.rs).
These exact names, each may hold several assertions:
- b10_connected_after_200_event_stream: a good connect is open; a 200 with another content type is not; 401 and 503 on
  connect are failed connects with their status.
- b13_query_auth_never_sent: with the mock's request log: the stream request carries `Authorization` and
  `X-App-Version`, its query string is empty, and it works against a mock configured for header auth only.
- b14_terminate_before_delete_response: stream open, then `RestClient::end_session`: the `Terminate` event is received,
  and feeding plodo_core::machine::step with UserEnd, Terminate, EndOk in the order observed ends in NoSession without
  a notice. A second case: a terminate with no end in flight gives the notice "Session was closed".
- sse_votes_in_order (10 votes cast, 10 `Vote` events with the right emoji, one of them with U+FE0F),
  sse_split_mid_codepoint (raw bytes split inside an emoji), sse_comments_and_keepalive_ignored,
  sse_unknown_event_is_other (for example `audienceJoined`), sse_server_close_and_cut (two different end reasons, each
  seen within one second), sse_read_timeout (setting on: silence ends the stream with the timeout reason; setting off:
  the same silence does not), sse_expired_token_is_401, sse_two_listeners (mock with a separate stream port),
  sse_drop_closes_connection, fixture_replays (the fixture through the parser alone, and the same bytes served by the
  mock: the same events both ways), sse_token_not_in_debug.
- Time: no test sleeps more than 2 s of real time. A paused tokio clock together with real sockets advances by itself
  whenever the runtime is idle, so a timeout can fire before the bytes arrive: use it only where you have checked that
  this cannot happen, else use short real durations.
- Run the file five times in a row before you report; a test that fails once in five is not done.

IF IN DOUBT
- Where the plan and 03 disagree or leave a value open, do not invent silently: follow plan lines 439-463, mark the spot
  with a `// OPEN:` comment (a guess about the real server: `// INFERRED:`), and name it in the report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-api            (old and new tests)
- for i in 1 2 3 4 5; do cargo test -p plodo-api --test contract_sse || break; done
- cargo test -p plodo-mock && crates/plodo-mock/smoke.sh          (only if you added to the mock)
- cargo clippy -p plodo-api -p plodo-mock --all-targets -- -D warnings
- cargo fmt -p plodo-api -p plodo-mock --check
- cargo tree -p plodo-api -e normal | grep -ciE 'rune|plodo-mock'      (must print 0)
- cargo deny check licenses      (report the result. One failure is known and not yours: `webpki-root-certs`,
  CDLA-Permissive-2.0; another agent repairs deny.toml in this batch. A failure from a crate YOU added is yours: choose
  another feature set or crate, and if that is not possible, report it. Do not edit deny.toml.)

REPORT BACK in at most 15 lines: what changed (files, public type names, test names and count; no contents), parser
crate or hand-written and why, the dependencies added with their versions, what you added to plodo-mock, the result of
each acceptance command, every OPEN and INFERRED point, blockers. Never paste code in the report.
```

---

## T07 — particle model in `plodo-core` (Sonnet)

```text
You are writing the motion model of the celebration overlay for the plodo presenter rewrite (Electron -> Rust): each
audience vote makes an emoji rise from the bottom of the screen and shrink. The old app moved them with a per-frame loop
in Two.js; the new one computes each pose directly from the time, so any frame rate gives the same path. Pure logic: no
UI framework, no network, no async runtime, no clock, and no random-number dependency in this crate.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  You write ONE file: presenter/crates/plodo-core/src/particles.rs (today a one-line doc comment; `pub mod particles;`
  is already in lib.rs). Do not edit Cargo.toml, lib.rs or any other file, and add no dependency.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Another agent writes src/app/ and stats.rs in the same crate at the same time, and a third builds this crate as a
  dependency. So: save particles.rs only in a state that compiles (grow it in small steps). If cargo fails with an
  error in a file you do not own, that is not your bug: wait 60 s and retry (up to 10 times), never edit their file.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 513-545 (requirements table and the closed-form
  model: your specification), 465-496 rows B5, B6, B7, lines 636-640 (a lower cap on machines without a GPU).
- The old app, as the oracle: /home/lars/Repos/plodo/presenter-app/src/views/CelebrationScreen.vue (whole file, 90 lines).
- In the crate, for the style only: src/backoff.rs (how a caller-supplied random number is taken).

BUILD
1. `Particle`: the emoji id, the spawn time, the start position and the start velocity. `Pose`: centre x, centre y and
   scale. Coordinates in logical points, y grows downwards, as in the plan's table.
2. `pub fn pose(p: &Particle, t: f64) -> Option<Pose>` with the formulas of plan lines 533-538, n = (t - t_spawn) * 60
   as a real number. `None` when the particle is culled (scale below 0.1, or y below 0) and for a `t` before its spawn.
   It never panics, also for NaN or huge times.
3. Spawn: a function that takes the emoji, the time, the overlay size (W, H) and three numbers u1, u2, u3 in [0, 1)
   supplied by the caller, and applies the table (x in [0.70 W, 0.90 W), y = H, vx = 4 (u2 - 0.7), vy = -u3).
4. A small seeded generator in this file (for example SplitMix64 or xorshift, a few lines, no dependency) that yields
   numbers in [0, 1), so that tests and the later frame-trace check give the same run for the same seed. The seed comes
   from the caller; nothing here reads a clock or the OS.
5. A container for the live particles, in insertion order (later ones are drawn on top):
   - spawn: adds one; above the cap the OLDEST is removed first (B7). The cap is a field, default 400, settable (a
     machine without a GPU uses 100).
   - cull(t): removes every particle whose pose is `None` at `t` (B5: the caller runs it every frame).
   - poses(t): the emoji and pose of each live particle, in insertion order.
   - is_empty(): the caller arms no frame timer while this is true (B5: no frames when empty).
   - clear(), len().
6. Doc comments: one line per public item, and the model with its formulas at the top of the file.

TESTS (unit tests in particles.rs; these exact names, each may hold several assertions)
- b6_pose_matches_js_loop: a re-implementation of the old loop inside the test (position += velocity; velocity +=
  gravity; scale *= 0.99, in the order the old file and Two.js apply them), run for 300 frames with fixed u1..u3 for at
  least three different triples; pose(p, t_spawn + n/60) equals it to 1e-4 at every integer n until the cull.
- b6_frame_rate_independent: the pose at one instant is the same whether the caller sampled at 30, 60 or 144 Hz before.
- b5_cull_every_frame: a particle is gone at the first frame where scale < 0.1 or y < 0, for both causes; after the
  last one is culled is_empty() is true; a particle is never returned by poses() after its cull.
- b7_particle_cap: 1000 spawns at one instant leave 400, and they are the 400 newest in order; with the cap set to 100
  it is 100.
- particles_spawn_ranges (10 000 seeded spawns stay inside the table's ranges), particles_seed_is_deterministic (same
  seed, same sequence; another seed, another sequence), particles_bad_time_no_panic.
- Put a `file:line` comment pointing at CelebrationScreen.vue next to each constant taken from it.

IF IN DOUBT
- Where the plan and the old source disagree (for example the order of the two updates inside a frame, or which frame
  is n = 0), the old source decides, because the test must match what users saw: mark the spot with a `// OPEN:`
  comment and name it in the report. Do not invent silently.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core particles
- cargo clippy -p plodo-core --all-targets -- -D warnings      (a finding in a file you do not own is reported, not fixed)
- cargo fmt -p plodo-core --check                              (the same: report, and format only your own file)
- cargo tree -p plodo-core -e normal | grep -ciE 'rune|tokio|reqwest|rand'      (must print 0)
- git -C /srv/dev/worktrees/plodo/slot-1 status --short presenter/crates/plodo-core      (the whole presenter/ folder
  is still untracked, so this shows little; state in the report that particles.rs is the only file you wrote)

REPORT BACK in at most 15 lines: what changed (file, public type names, test names; no contents), the generator you
chose, the result of each acceptance command, every OPEN point, blockers. Never paste code in the report.
```

---

## T20 — the app model in `plodo-core` (Sonnet)

```text
You are writing the app model of the plodo presenter rewrite (Electron -> Rust): the one state value behind the main
window, the list of things a user or the system can do to it (intents), and a pure function that applies an intent and
returns the effects to carry out. It replaces the old app's Vuex store and IPC messages. The windows, the tray and the
network are later tasks that only draw this state and carry out these effects, so everything that can be decided
without a screen is decided and tested here. No UI framework, no network, no async runtime, no clock, no RNG.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  You write inside presenter/crates/plodo-core/src/app/ (today mod.rs with one doc line; `pub mod app;` is already in
  lib.rs; create the sub-modules you need and declare them in app/mod.rs). One more file, one addition only:
  src/stats.rs (see BUILD 6). Do not edit Cargo.toml, lib.rs, machine.rs or any other file, and add no dependency
  (serde, serde_json and thiserror are there).
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Another agent writes src/particles.rs in the same crate at the same time, and a third builds this crate as a
  dependency. So: save files only in a state that compiles (grow them in small steps). If cargo fails with an error in
  a file you do not own, that is not your bug: wait 60 s and retry (up to 10 times), never edit their file.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 280-282 (window placement at the tray icon), 312-322
  (displays; what is persisted), 392-411 (the State sketch), 430-434 (path of one vote), 465-496 rows B8, B15, B19,
  B21, lines 603-626 (the last paragraph is the overlay degradation rule), 746-757 (the three screens and their copy).
- In the crate, what you build on (do not change them): src/machine.rs (SessionMachine, Event, Effect, NetCmd, Notice,
  Pill: the session logic is DONE there and you wrap it), src/stats.rs (RateHistory), src/session.rs, src/emoji.rs
  (the palette of 8), src/format.rs.
- The old app, for behaviour and exact wording: /home/lars/Repos/plodo/presenter-app/src/views/{SetupScreen,
  PlayingSession,SettingsScreen,MainLayout}.vue and src/components/{VotingConfigurator,ScreenSelectionDropdown,
  SessionHealth,TabMenu}.vue, src/common/UIService.js.

BUILD
1. `State`, plain data, no handles: the route (Setup | Session | Settings), the setup draft (up to 3 chosen emoji in
   slots, which slot's dropdown is open), the SessionMachine, one RateHistory per session option, `celebrate`
   (default false), the known displays and the chosen display key, the overlay status (Ok | Unavailable(reason)), and
   the notice to show. Session, stream state, busy state and pill come from the machine: do not copy them into fields.
2. `Intent`: everything that can happen. At least: choose an emoji for a slot; press a chosen slot (unselects it);
   reset the draft; open or close a slot's dropdown; start the session; copy the session id; open the join page; set
   `celebrate`; choose a display; end the session; reconnect; go to a tab; dismiss the notice; the display list
   changed; the overlay reported its capabilities after show; a session event from the network or a timer (wraps
   machine::Event); the half-second sample tick with the time `t`; restored preferences at start.
3. `pub fn apply(state: &mut State, intent: Intent) -> Vec<AppEffect>`: total and never panics, like machine::step.
   `AppEffect` is data: Net(NetCmd), the timer effects of the machine passed on, Overlay(Show | Hide | Spawn(emoji) |
   MoveTo(display key)), CopyText(String), OpenUrl(String), SavePrefs, SaveSession (the machine's Persist).
4. Behaviour:
   - Setup: an emoji can sit in one slot only; the dropdown of a slot offers the palette minus the chosen ones; Start
     is possible with 1 to 3 chosen and not while busy; the option ids sent are the palette ids byte for byte.
   - Routes: a session coming into being goes to Session; its end (any cause) goes to Setup and clears the histories;
     the Session tab cannot be opened without a session.
   - B8: setting `celebrate` gives Overlay(Show) or Overlay(Hide) AT ONCE, with a session or without, and SavePrefs.
     Choosing a display gives Overlay(MoveTo) and SavePrefs, never a Show or Hide.
   - A vote: the machine's Spawn becomes Overlay(Spawn) only while `celebrate` is on and the overlay status is Ok; the
     count and the RateHistory (`on_vote`) are updated in every case.
   - B21: the sample tick feeds every RateHistory whatever the route is.
   - Copy gives CopyText with the session id; open gives OpenUrl with the join URL exactly as PlayingSession.vue
     lines 112-113 build it.
   - Notices: the machine's notice is the one shown; dismissing it goes through the machine (Event::DismissNotice).
5. Sub-modules with their own tests:
   - display: `DisplayInfo` (name, position, size in physical pixels, scale, primary) as plain data; labels
     `Primary (WxH)` and `External N: (WxH)` with the wording of ScreenSelectionDropdown.vue and the PHYSICAL size
     (B15); the persisted key (name, position, size; serde); re-resolve of the key against a new display list; a
     chosen display that is gone falls back to the primary one, the choice shown follows, and the overlay is moved.
   - placement: the main window's origin from the tray icon's rectangle `Option<[i32; 4]>`, the window size and the
     primary display's work area: centred under the icon plus 4 px (macOS rule), centred above the icon (Windows
     rule), centred in the work area when there is no rectangle; always kept inside the work area. The OS is a
     parameter (an enum), not a `cfg`, so that all rules are tested on Linux.
   - overlay rule (plan lines 624-626): input is what the overlay reported for click-through, always-on-top and
     placement, each Supported | Unsupported | Failed, as your own plain enum; if any is not Supported the result is
     Hide plus `Unavailable(reason)` with a short text naming what is missing; while Unavailable, setting `celebrate`
     on gives no Show. Test every combination.
   - strings: every user-visible text of the three screens as constants, copied character for character from the Vue
     templates (a later test compares them with the files): titles, labels, button texts, tooltips, footer lines.
     Texts that have no source in the old app are marked `// OPEN:`.
6. src/stats.rs, one addition (decided by the project manager): a restored session must start with rate 0. Today a first
   sample with a non-zero count takes the baseline 0, so the card would show rate = total for a minute after a restart.
   Add a constructor or method that starts the history at a given count (for example `RateHistory::starting_at`), with
   a test `stats_restored_session_starts_at_rate_zero`, and replace the `OPEN:` note in the module comment by the rule.
   Change nothing else there. Use it when a session is restored (machine Event::AppStart).

TESTS (unit tests next to the code; these exact names, each may hold several assertions)
- b8_switch_and_display, b15_display_labels, b21_sampling_ignores_route,
  app_setup_draft_rules (choose, unselect by pressing, reset, no duplicate, dropdown content, Start conditions),
  app_happy_path (start -> created -> stream open -> votes -> end -> back on Setup with an empty draft or the old one:
  take what the old app does and say which), app_vote_spawns_only_when_celebrating, app_copy_and_open_url,
  app_notice_shown_and_dismissed, app_restore_at_start, app_total (every intent in every route and phase: no panic),
  display_reresolve_and_fallback, placement_rules, overlay_rule_all_combinations,
  stats_restored_session_starts_at_rate_zero.

IF IN DOUBT
- Where the plan and the old source leave something open, do not invent silently: take the reading closest to the plan,
  mark it with a `// OPEN:` comment and name it in the report. If you need a change in machine.rs, do not make it:
  describe it in the report in one line.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core app && cargo test -p plodo-core display && cargo test -p plodo-core stats
- cargo test -p plodo-core                                      (nothing of the earlier tasks broke)
- cargo clippy -p plodo-core --all-targets -- -D warnings      (a finding in a file you do not own is reported, not fixed)
- cargo fmt -p plodo-core --check                              (the same: report, and format only your own files)
- cargo tree -p plodo-core -e normal | grep -ciE 'rune|tokio|reqwest'      (must print 0)

REPORT BACK in at most 15 lines: what changed (files, public type names, test names; no contents), the result of each
acceptance command, every OPEN point, any change you need in machine.rs, blockers. Never paste code in the report.
```

---

## T15 + T54 — licence check targets, manual test matrix, known limits (Haiku)

```text
Three small jobs for the plodo presenter rewrite (an Electron desktop app being rewritten in Rust): a two-line fix of
the licence check, one new document, and one new section in a README. Do them in this order.

ENVIRONMENT
- Linux x86_64 dev box, cargo 1.99.1 and cargo-deny 0.20.2 installed. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You write exactly three files:
  /srv/dev/worktrees/plodo/slot-1/presenter/deny.toml (exists),
  /srv/dev/worktrees/plodo/slot-1/presenter/README.md (exists),
  /home/lars/Repos/plodo/docs/migration/manual-test-matrix.md (new).
  Everything else is read-only, also the other files under /home/lars/Repos/plodo/docs. Do not commit or push.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- Three other agents work in presenter/crates at the same time. Never write there.

JOB 1 (T54): deny.toml
`cargo deny check licenses` fails today on the crate `webpki-root-certs` (licence CDLA-Permissive-2.0). That crate is
used only on platforms the app is not built for. The decision is made: limit the check to the four targets we ship, and
do NOT add the licence to the allow list. Add this table to deny.toml, with a comment line saying why:

  [graph]
  targets = [
      "x86_64-unknown-linux-gnu",
      "aarch64-apple-darwin",
      "x86_64-apple-darwin",
      "x86_64-pc-windows-msvc",
  ]

Change nothing else in the file. Then run, in /srv/dev/worktrees/plodo/slot-1/presenter:
  cargo deny check licenses
It must end with "licenses ok". If cargo-deny rejects the table, read `cargo deny check --help` and the configuration
page of the cargo-deny documentation for version 0.20, correct the form, and say in the report what you changed. If it
still fails on a licence, do not add anything to the allow list: report the crate and its licence. (Another agent adds
crates to the workspace while you work, so run the command once more as your last step.)

JOB 2 (T15): /home/lars/Repos/plodo/docs/migration/manual-test-matrix.md
Read /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 829-832 (only these). Write the manual test
matrix they describe, as a document a tester fills in by hand before each release:
- A short intro (3 lines): what it is, when it is run, that every cell gets pass, fail or n/a with a note.
- One table per group of checks, so that no table is wider than a page: the rows are the checks (the "Columns" list of
  line 832: one row per item, split an item that names several things into several rows), the columns are the test
  machines (the "Rows" list of line 831: Windows 11 at 100 %, Windows 11 at 150 %, Windows 11 with 2 monitors,
  Windows 10, macOS Apple Silicon built-in display, macOS Apple Silicon with external display, macOS Intel).
  Groups: Tray and window; Session; Overlay; Displays; Network and restart; Install and update; Accessibility and
  special machines.
- Number the checks (M-01, M-02, ...) and give each one sentence saying what to do and what counts as a pass. Take the
  content from line 832 only; do not invent checks.
- A last section "Linux (informational, added in milestone M9)" with the four Linux sessions named in line 831 and the
  sentence that a failing Linux row becomes a documented limit and never blocks a release.
- A sign-off block: tester, date, build version, result.
At most 150 lines.

JOB 3 (T15): section "Known limits" in /srv/dev/worktrees/plodo/slot-1/presenter/README.md
Read plan lines 603-640 and 786-793 (same plan file). Add ONE section "## Known limits" at the end of the README, at most
20 lines, as a list, and change nothing above it:
- White text on the green #22D56D does not meet WCAG AA contrast for small text; kept from the original design, not
  fixed in 2.0 (plan line 791).
- Windows and macOS are the supported platforms; Linux is best effort (one line naming the GNOME Wayland limits from
  the table: no tray without the AppIndicator extension, the overlay may ignore the chosen display).
- The overlay cannot be shown above an application in exclusive full-screen mode on Windows.
- Without graphics acceleration (virtual machines, remote desktop) the celebration overlay may be reduced or switched
  off (plan lines 628-640).
- Reduce motion: with the OS setting on, votes fade a static emoji in and out; there is no override (line 790).
- No automatic update on Linux in 2.0.0.
Write each as one plain sentence a user understands. Add nothing that is not in the lines you read.

ACCEPTANCE
- cargo deny check licenses        (in presenter/: "licenses ok")
- wc -l /home/lars/Repos/plodo/docs/migration/manual-test-matrix.md      (at most 150)
- Every item of plan line 832 has at least one check: list in the report how many checks you wrote per group.
- git -C /srv/dev/worktrees/plodo/slot-1 diff --stat is of no use here (the folder is untracked): state in the report
  that you wrote only the three files.

REPORT BACK in at most 10 lines: the result of `cargo deny check licenses` (its last line), the number of checks per
group, the line counts of the two documents, anything you could not do. Never paste file contents in the report.
```
