# Batch 11 — two waves: 11a (the view in the app, network, overlay wire, UI follow-ups) and 11b (updates, snapshots, tree and flow tests)

Backlog: `../PROGRESS.md`. Queue: `queue.md` (batch 11; PROGRESS.md D30–D32). Send each fenced brief below as it is;
each one is complete on its own. Written 2026-12-20 after batch 10 (waves 10a and 10b done; the CI re-run after
`cargo fmt --all` was still going). `/srv/dev` has 26 GB free after `cargo clean` in `presenter/`.

**Why the cut differs from D29 (D31).** D29 gave `app.rs` and `view.rs` to T33 in 11b, next to two test tasks that
need the real view. Now the view comes first (T62, wave 11a), and every call between two tasks goes from wave 11b
back to 11a. T60 (tray icon) moves to the closing round.

| wave | task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|---|
| 11a | T62 | Sonnet | APP-view, APP-main, F3 (tick), F14 (flush) | `presenter/crates/plodo-app/src/{app,view}.rs` |
| 11a | T42 | Sonnet | APP-net, F4 to F6 (app half) | `presenter/crates/plodo-app/src/net.rs`, `presenter/crates/plodo-app/Cargo.toml` |
| 11a | T45 | Sonnet | OV-wire, OV-hotplug, F7, F9, TEST-motion (app half) | `presenter/crates/plodo-app/src/overlay_wire.rs`, `presenter/crates/plodo-app/tests/overlay_trace.rs` |
| 11a | T37 | Sonnet | UI-motion-pref, UI-fix10 | in `presenter/crates/plodo-ui/src/`: `overlay.rs`, `overlay/`, `components/pill.rs`, `screens/` |
| 11b | T44 | Sonnet | PKG-updater, F12, B18, PKG-manifest (verifier), PKG-channel | `presenter/crates/plodo-app/src/{update,tray}.rs`, `presenter/crates/plodo-api/src/latest.rs` (new) and one `pub mod` line in its `lib.rs` |
| 11b | T33 | Sonnet | UI-scenes, TEST-snap, S6-auto, R9, FX-devtools | `presenter/crates/plodo-app/src/scenes.rs`, `presenter/crates/plodo-app/tests/snapshots.rs`, `presenter/snapshots/`, the marked line in `app.rs` |
| 11b | T34 | Sonnet | TEST-tree, UI-a11y | `presenter/crates/plodo-app/tests/tree.rs` |
| 11b | T35 | Sonnet | TEST-flows, F1, F2, F5, F6, M2-x2 | `presenter/crates/plodo-app/tests/flows.rs` |

## Steps of the PM

| step | what | free after |
|---|---|---|
| before 11a | The CI re-run of batch 10 has passed; `cargo xtask bug-table`; `cargo clean` in `presenter/`; `df -h /srv/dev` (20 GB or more, else two halves: T62 + T37, then T42 + T45) | 26 GB |
| join (D27) | In `presenter/Cargo.toml` under `[workspace.dependencies]`: `plodo-ui = { version = "2.0.0-dev.0", path = "crates/plodo-ui" }`. In `crates/plodo-app/Cargo.toml` under `[dependencies]`: `plodo-ui.workspace = true`. Then `cargo check -p plodo-app` | — |
| warm | `cargo test -p plodo-ui --lib --no-run && cargo test -p plodo-app --no-run` | about 19 GB |
| wave 11a | four briefs | 17 GB or more |
| after 11a | `cargo fmt --all`; `cargo xtask ci`; `cargo run -p plodo-app -- --list-scenes`; read the four reports; check the three seams (below); commit when the owner has said so; `cargo clean`; warm again | 26 GB, then 19 GB |
| wave 11b | four briefs (under 20 GB: T44 + T33, then T34 + T35) | 17 GB or more |
| after 11b | `cargo fmt --all`; `cargo xtask ci && cargo xtask bug-table`; the three test targets by name; read every `OPEN:`, `INFERRED:` and every ignored test; `cargo clean`; update PROGRESS.md and `queue.md`; write the closing round | 26 GB |

**The three seams to check after 11a** (wave 11b is written against them):
1. `plodo_app::app::set_tray_update_action(Box<dyn Fn() + Send + Sync>)` and
   `plodo_app::app::set_tray_menu(&[plodo_app::tray::MenuItem])` exist (T62), and `run()` has the line
   `// MARK overlay-attach` (T62).
2. `plodo_app::overlay_wire::attach(app: &mut rune::App<State>)` exists (T45).
3. `plodo_app::net::start(...)` exists and a test can call it with the stub's endpoints (T42). Copy its signature
   from T42's report into T35's brief where that brief says `<SIGNATURE FROM T42>`.

## Who has what

- **Frozen in both waves:** `presenter/Cargo.toml`, `deny.toml`, `rust-toolchain.toml`, `presenter/assets/`,
  `presenter/contract/`, `.github/`, `presenter/spikes/`, `plodo-core`, `plodo-mock`, `plodo-legacy`, `xtask`, and
  in `plodo-app`: `lib.rs`, `main.rs`, `effects.rs`, `persist.rs`, `log.rs`, `win.rs`, `tests/cli.rs`. `plodo-api`
  is frozen except T44's one new file. `plodo-ui` is frozen except T37's files (and wholly in 11b).
  `Cargo.lock` changes through cargo only.
- **`plodo-app/Cargo.toml`:** T42 alone in 11a. In 11b T44 and T33 may add a dependency with
  `cargo add -p plodo-app` (the second one retries when the lock file is busy); T34 and T35 add none.
- `presenter/target` is shared; cargo serialises access. `PROGRESS.md`, `tasks/`: PM only.
- The Rune source at the pinned rev is at `/srv/dev/repos/rune-src` (read-only; `docs/api-index.md`, `examples/`).
  It is the only authority for Rune's API.

---

# Wave 11a (dispatch with the join made, a cleaned and warmed target and 17 GB or more free)

## T62 — the real view in the app, the sample tick, the quit path, the tray hooks (Sonnet)

```text
You are joining the finished screens into the plodo presenter app. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue, the rewrite is Rust on a GUI library named Rune. The
crate plodo-ui has the three screens (Setup, Session, Settings); the crate plodo-app has the shell (window, tray,
single instance) and still shows a placeholder view: the app name and the route as text. You replace the
placeholder and add four small things the shell lacks. Three other agents work beside you now: one writes
net.rs, one overlay_wire.rs, one changes files of plodo-ui. This box is Linux without a display: everything is
tested with Rune's headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own two files: presenter/crates/plodo-app/src/app.rs and view.rs. You edit nothing else: not lib.rs,
  effects.rs, scenes.rs, tray.rs, persist.rs, log.rs, net.rs, update.rs, overlay_wire.rs, not Cargo.toml (no new
  dependency: report a need), nothing in plodo-ui.
- Other agents edit other files of this crate and of plodo-ui (which this crate builds) now. Write a file
  completely, then save it, so that the crate compiles after every save. If cargo fails in a file that is not
  yours, wait 60 s and retry (up to 10 times); do not touch their file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib <filter>`, `cargo test -p plodo-app --test cli`,
  `cargo clippy -p plodo-app --all-targets`, `cargo run -p plodo-app -- <headless flags>`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not
  commit.

READ FIRST
- presenter/crates/plodo-app/src/app.rs, view.rs, effects.rs (`dispatch`), tray.rs, scenes.rs, and the function
  `flush` in persist.rs (line 439).
- presenter/crates/plodo-ui/src/screens/mod.rs (`root(s, cx, dispatch)` and the type `Dispatch`) and fonts.rs
  (`FONTS`, `FAMILIES`).
- presenter/crates/plodo-core/src/app/mod.rs: `Intent::Sample { t }` and the test `b21_sampling_ignores_route`.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 223-282 (the shell) and 746-757 (the screens).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `AppSpec.fonts`, `AppSpec.families`, `AppSpec.poll`,
  `Tx::wake_after_key`, `Tx::clock`, `App::on_quit`, `App::on_quit_request`, `AppHandle::quit`, `Tray`),
  examples/background (tray and menu). Where the plan and the Rune source differ, the source wins and you report it.

BUILD
1. view.rs: `view(s, cx)` returns `plodo_ui::screens::root(s, cx, crate::effects::dispatch)`. Keep the public
   constant `APP_NAME`. Remove what the placeholder alone used. On macOS the tab bar of `root` is the drag region:
   check that the traffic lights (inset 16, 8 in app.rs) do not cover the first tab; if they would, add the top
   band in view.rs and mark it `// OPEN:`.
2. app.rs, fonts: the app registers the four fonts and the two family names of plodo_ui::fonts through `AppSpec`.
3. app.rs, sample tick: while a session exists, `dispatch(s, Intent::Sample { t }, tx)` runs every half second,
   with `t` in seconds on Rune's clock. When no session exists nothing is armed (an idle tray app must not wake
   twice a second). Use the poll hook and a keyed wake; the first tick is armed when a session appears (also a
   restored one).
4. app.rs, quit path: one function that calls `crate::persist::flush()` and then quits. The tray's Quit item uses
   it, and every other way the app quits (OS quit, Cmd+Q, logout) reaches `flush()` too, through Rune's quit hook.
   `flush()` runs once per quit and may block for a short write; that is accepted here.
5. app.rs, tray hooks for the update task of the next wave. Both are public, callable from any thread, and safe
   before the tray exists and in a headless run (they then do nothing):
   - `pub fn set_tray_update_action(action: Box<dyn Fn() + Send + Sync>)`: what the tray item `tray::ID_UPDATE`
     runs. Until one is set the item does nothing (as today).
   - `pub fn set_tray_menu(items: &[crate::tray::MenuItem])`: replaces the tray's menu (through
     `tray::to_rune`). Find in the Rune source how a live tray's menu is replaced; if it cannot be replaced at
     this rev, keep the function, make it rebuild the tray, or report why not.
6. app.rs, the overlay seam: `App::overlay` takes `&mut App`, so the overlay is added in `run()`, after the
   installers and before the tray. Make the `App` value mutable there and leave exactly this comment line at the
   place: `// MARK overlay-attach` followed by a second comment line that says the next wave puts
   `crate::overlay_wire::attach(&mut app);` here. Do not call it: that function is being written now.
   `build_app()` keeps its signature and runs no installer.
7. Tests. Update `app_headless_runtime_shows_the_app_name` to the new view: the keys `root`, `tabs`, `footer` and
   `pill` are on screen and the route is Setup. New tests in app.rs: the tick is not armed without a session and
   advances the sample clock with one (pose the state as scenes.rs `session_live` does, run frames over 2
   seconds of virtual time, compare what the stat history shows); the tray update action runs when set and
   nothing happens when it is not; the quit function reaches `flush` (make the flush call a function pointer
   argument of a private helper so that a test can count it: the real OS credential store must never be touched
   by a test). In view.rs: every scene of `scenes::SCENES` builds a frame without a panic at both content sizes.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- Something the three other modules should offer (for example the net thread told to stop at quit): do not call
  it, report it. The next round adds it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib app
- cargo test -p plodo-app --lib view
- cargo test -p plodo-app --test cli
- cargo run -p plodo-app -- --snap /srv/dev/tmp/t62-setup3.png --scene setup-3     (report the file size; look at
  the picture once and say in one line what it shows)
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name the
  file, leave it)
- rustfmt --edition 2024 crates/plodo-app/src/app.rs crates/plodo-app/src/view.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the signatures of the two tray hooks and of the quit function; where the MARK
line is; result of each acceptance command with test counts; how the tray menu is replaced in Rune; every
difference between the plan and the Rune source; every `// OPEN:`; free disk; blockers. Never paste other code.
```

---

## T42 — the net thread: API calls and the vote stream wired to the app (Sonnet)

```text
You are wiring the network into the plodo presenter app. plodo is a small tray app: a presenter starts a feedback
session, the audience votes with emoji on their phones, the votes arrive over a server-sent event stream. The
rewrite is Rust on a GUI library named Rune. Everything about the network already exists and is tested without
Rune: the session state machine in the crate plodo-core, the REST and stream clients and a "driver" in the crate
plodo-api, and a stub server in the crate plodo-mock. What is missing is the piece that runs the driver on its
own thread inside the app and passes commands and events between it and the UI thread. That piece is your file.
Three other agents work beside you now in other files. This box is Linux without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/src/net.rs and presenter/crates/plodo-app/Cargo.toml. In the manifest you add
  `plodo-api.workspace = true` and `tokio = { workspace = true, features = [...] }` under [dependencies] and
  `plodo-mock.workspace = true` under [dev-dependencies]; nothing else changes there. You edit no other file: not
  app.rs, effects.rs, lib.rs, persist.rs, nothing in plodo-api, plodo-core or plodo-mock, not presenter/Cargo.toml.
- Other agents edit other files of this crate and of plodo-ui (which this crate builds) now. Save only what
  compiles. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib net`, `cargo clippy -p plodo-app --all-targets`, `cargo tree -p plodo-app`,
  `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other
  package. Before the first cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 324-337 (one thread named `plodo-net` with a
  current-thread tokio runtime; the UI thread never blocks and never sees a future).
- presenter/crates/plodo-api/src/driver.rs: `DriverInput` (and `from_effect`), `EventSink`, `Driver`,
  `DriverHandle`, `ApiTransport::from_endpoints`, `SystemEnvironment`; config.rs: `Endpoints::from_env`.
- presenter/crates/plodo-api/tests/driver.rs and tests/common/ (how a test starts the stub and waits for a step).
- presenter/crates/plodo-app/src/effects.rs (`register`, `Group::Network`, `dispatch`), app.rs (`Install`), and
  persist.rs lines 471-500: the pattern you follow (a handler registered on the UI thread through
  `ctx.app.update`, results brought back with `app.update(|s, tx| dispatch(s, intent, tx))`).
- presenter/crates/plodo-core/src/app/mod.rs: `AppEffect::{Net, StartRetryTimer, CancelRetryTimer}`,
  `Intent::Session(Event)`, `Intent::Restore`; machine.rs: `NetCmd`, `Event`.
- Rune: /srv/dev/repos/rune-src/docs/api-index.md (search `AppHandle::update`, `task::spawn`).

BUILD
1. `pub fn start(...) -> ...`: starts the thread `plodo-net` with a current-thread tokio runtime that runs the
   driver, and returns a handle that sends to it. You choose the arguments, with these needs: a test can call it
   with the stub's endpoints and with its own way of bringing events back; `install` calls it with
   `Endpoints::from_env()`, the app version and the app handle. Put the "bring an event back" part behind a small
   trait or closure, so that the thread code is the same in both.
2. The event side: an `EventSink` whose every event becomes `dispatch(s, Intent::Session(event), tx)` on the UI
   thread.
3. The command side: a handler for `Group::Network` that turns `AppEffect::Net(cmd)`, `StartRetryTimer` and
   `CancelRetryTimer` into the driver's input. The handler never blocks. If the thread is gone, the effect is
   logged with `crate::log::warn` and dropped; no panic.
4. A restored session: after `Intent::Restore` the model asks to connect, and the driver must know the session's
   id and token before that `Connect` (decision D21 of the project: "Restore before Connect"). Find in driver.rs
   the input that carries a restored session's token and send it first; the token comes from the state the
   handler is given. Never write a token to the log.
5. `pub fn install(ctx: &Install)`: nothing in a headless run (`ctx.headless`); otherwise `start` and the
   registration. A wrong `PLODO_API` or `PLODO_STREAM` value is logged and the app starts without a network (the
   effects then count as unhandled, which effects.rs already records).
6. Tests in `#[cfg(test)] mod tests` of net.rs, named `net_*`:
   - one flow against the stub (plodo-mock started in the test, as plodo-api's tests do): choose an emoji, Start,
     the route becomes Session, the pill becomes Connected, a vote cast through the stub's REST API raises the
     count in the state, End leads back to Setup. Find out whether the headless runtime delivers
     `AppHandle::update` calls from another thread (search rune-headless); if it does not, bring the events back
     over a channel that the test drains on its own thread, and say so in the report.
   - the restored-session order with a recording fake: the token input is sent before Connect.
   - a dropped thread: the handler logs and does not panic.
   Run the stub flow five times in a row; it must pass five times.

IF IN DOUBT
- The driver lacks something you need: do not change plodo-api; work around it in net.rs, mark `// OPEN:`, report.
- Stopping the thread at quit: offer `pub fn shutdown()` (sends the driver its shutdown input, does not wait).
  Nobody calls it yet; say so in the report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib net            (five runs)
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- cargo tree -p plodo-core -e normal | grep -c -E 'rune|tokio|reqwest'      (must print 0)
- rustfmt --edition 2024 crates/plodo-app/src/net.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the full signature of `start`, of the handle's public functions and of
`shutdown` (the next task's tests call them); how a test brings events back (real `AppHandle::update` or a
channel); the manifest lines you added; result of each acceptance command with test counts; every `// OPEN:`;
free disk; blockers. Never paste other code.
```

---

## T45 — the wire to the celebration overlay (Sonnet)

```text
You are wiring the celebration overlay into the plodo presenter app. plodo is a small tray app for presenters:
when somebody in the audience votes with an emoji, that emoji floats up over the presenter's slides, in a
transparent, click-through, always-on-top overlay that covers one display. The rewrite is Rust on a GUI library
named Rune. The overlay's view and frame loop exist (crate plodo-ui, `overlay.rs`: the state `Celebration`, the
functions `view` and `poll`), and the app model already says when to show, hide, move or spawn (crate plodo-core:
the effect `AppEffect::Overlay(OverlayCmd)`). Missing is the piece between them. That piece is your file. Three
other agents work beside you now in other files. This box is Linux without a display: everything is tested with
Rune's headless runtime, never with a real overlay window.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/src/overlay_wire.rs and presenter/crates/plodo-app/tests/overlay_trace.rs
  (new). You edit nothing else: not app.rs (another agent has it now), effects.rs, lib.rs, Cargo.toml (no new
  dependency: report a need), nothing in plodo-ui or plodo-core.
- Other agents edit other files of this crate and of plodo-ui now; one of them changes
  plodo-ui/src/overlay.rs by adding to it (the public items you use keep their signatures). Save only what
  compiles. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib overlay_wire`, `cargo test -p plodo-app --test overlay_trace`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`,
  `cargo doc`, `cargo clean`, any other package. Before the first cargo command run `df -h /srv/dev | tail -1`:
  under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 284-316 (the overlay spec and the displays),
  603-626 (what happens when the overlay cannot do its job) and line 811 (the trace test).
- presenter/spikes/p1-overlay/src/main.rs: an overlay with these options that compiles at this Rune rev. It is
  your model for the spec; the plan's code is a sketch.
- presenter/crates/plodo-ui/src/overlay.rs and overlay/tests.rs (how the overlay is tested in process).
- presenter/crates/plodo-core/src/app/mod.rs (`OverlayCmd`, `Intent::OverlayReported`, `Intent::DisplaysChanged`),
  app/overlay.rs (the degradation rule and `OverlayReport`), app/display.rs (`DisplayKey`, how a saved display is
  found again), particles.rs (`pose`, `CPU_PAINTER_CAP`).
- presenter/crates/plodo-app/src/effects.rs (`register`, `Group::Overlay`), app.rs (`Install`, `build_app`,
  `display_infos`), persist.rs lines 471-500 (the pattern: a handler registered on the UI thread through
  `ctx.app.update`).
- Rune: /srv/dev/repos/rune-src/docs/api-index.md (search `App::overlay`, `OverlaySpec`, `OverlayHandle`,
  `OverlayOptions`, `DisplayTarget`), examples/overlay.

BUILD
1. `pub fn spec() -> OverlaySpec<Celebration>`: named `plodo-celebration`, full screen on one display, no input,
   no keys, the highest level Rune offers, visible in screen sharing, with `plodo_ui::overlay::view` and `poll`.
2. `pub fn attach(app: &mut rune::App<State>)`: adds the overlay to the app (`App::overlay` takes `&mut App`,
   so this cannot happen in `install`) and keeps the handle where the handler of step 4 finds it. Another task
   puts the one call into the app's `run()` in the next wave; `build_app()` does not call it, so your tests call
   it themselves. Calling `attach` twice must not add two overlays.
3. A small trait for what the wire does with an overlay (show, hide, move to a display, spawn an emoji, read the
   capabilities, set the size and the particle cap), with two implementations: Rune's `OverlayHandle`, and a
   recording fake for tests.
4. The handler for `Group::Overlay`: `Show`, `Hide`, `Spawn(id)`, `MoveTo(key)`. `MoveTo` finds the display for
   the `DisplayKey` among Rune's displays (the rule of app/display.rs; a display that is gone means the primary
   one) and also gives the overlay state that display's size. After `Show` the capabilities are read and sent
   back as `Intent::OverlayReported`, through `crate::effects::dispatch`, so that the model can hide a degraded
   overlay and show the reason. A command that arrives before `attach` is logged once and dropped; no panic.
   Hot-plug needs no code of yours beyond this: app.rs already sends `Intent::DisplaysChanged` and the model
   answers with `MoveTo`.
5. `pub fn install(ctx: &Install)`: registers the handler. Decide what a headless tooling run does (the flags
   `--window plodo-celebration --trace` and `--strip` must be able to show the overlay) and say it in the report.
6. Tests in overlay_wire.rs, named `overlay_wire_*`, with the fake: each of the four commands reaches the
   overlay; `Show` leads to exactly one `OverlayReported`; a degraded report makes the model send `Hide`; a
   display that was removed moves the overlay to the primary one; a command before `attach` does not panic.
7. tests/overlay_trace.rs, in process: `let mut app = plodo_app::build_app(); plodo_app::overlay_wire::attach(&mut
   app);`, a headless runtime, three spawns with a fixed seed through the handler, then 300 frames at 60 per
   second: every sprite's rectangle equals `pose()` of plodo-core within 0.5 px in every frame, and after the
   last particle has gone no further frame is armed. Find in rune-headless how a test reaches an overlay's
   runtime from the app's; if it cannot at this rev, test the same through `spec()` alone as overlay/tests.rs
   does and report it.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- The seed of the random source in the real app: from the clock at `attach`; tests pass a fixed one.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib overlay_wire
- cargo test -p plodo-app --test overlay_trace
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-app/src/overlay_wire.rs crates/plodo-app/tests/overlay_trace.rs
  (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the signatures of `spec`, `attach` and the trait; what a headless run does;
how the trace test reaches the overlay; result of each acceptance command with test counts; every difference
between the plan and the Rune source; every `// OPEN:`; free disk; blockers. Never paste other code.
```

---

## T37 — plodo-ui follow-ups: reduce motion in the overlay, the pill text, the select's open flag (Sonnet)

```text
You are making three small changes in the UI crate of the plodo presenter rewrite. plodo is a small tray app for
presenters (Electron and Vue before, now Rust on a GUI library named Rune). Its UI crate, plodo-ui, was written in
the last two rounds by seven agents; the review found three things to finish. Three other agents work beside you
now in another crate (plodo-app) that builds on this one, so the public functions of plodo-ui keep their names
and signatures: you may add, not change. This box is Linux without a display: everything is tested with Rune's
headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own, in presenter/crates/plodo-ui/src/: overlay.rs, overlay/ (its tests), components/pill.rs, and the
  folder screens/. You edit nothing else: not the other components, theme.rs, fonts.rs, lib.rs, Cargo.toml,
  nothing in plodo-core or plodo-app.
- The crate plodo-app is built by three other agents now and depends on this crate: a file of yours that does
  not compile stops all of them. Write a file completely, then save it; run `cargo check -p plodo-ui` after
  every save.
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 764-793 (accessible names; requirement 4 is
  reduce motion) and lines 465-496 (row B9: the pill's states).
- presenter/crates/plodo-ui/src/overlay.rs and overlay/tests.rs; components/pill.rs; screens/mod.rs (the
  thread-local `OPEN_SELECT` and `display_select`), screens/tests.rs; components/switch.rs lines 40-50 and
  120-125 (how this crate reads and tests reduced motion).
- presenter/crates/plodo-core/src/machine.rs lines 76-100 (`Pill` and `Pill::label()`).
- Rune: /srv/dev/repos/rune-src/docs/api-index.md (search `is_reduced_motion`, `Live`, `El::opacity`).

BUILD
1. Reduce motion in the overlay (overlay.rs). When the OS asks for reduced motion, a vote shows no moving
   particle: the emoji appears at its spawn point, fades in and out, and is gone after 600 ms at most; nothing
   moves and nothing scales. The cap and "no frame armed when empty" hold as before. Prefer to read the setting
   where Rune gives it to the view (`Cx::is_reduced_motion()`), so that the app has to call nothing new. If the
   spawn or the poll needs the setting and has no way to read it, add a setter to `Celebration`
   (for example `set_reduced_motion(bool)`), keep every existing signature, and name the setter in the report:
   a later task calls it. Tests in overlay/tests.rs, named `reduced_motion_*`: with the setting on, the
   sprite's rectangle is the same in every frame, its opacity rises and falls, it is gone by 0.6 s, and no
   frame is armed afterwards; with the setting off the existing trace tests still pass unchanged.
2. The pill text (components/pill.rs). Decision of the project: the visible text of the status pill is
   `plodo_core::machine::Pill::label()`, nothing else ("Ready", "Connecting…" with the one-character ellipsis,
   "Connected", "Reconnecting in Ns"). Remove the four `TEXT_*` constants and their OPEN comment. `pill_text`
   keeps its name; if its return type has to change from `&'static str` to `String`, change the callers in
   your own files and say so in the report (grep the workspace for other callers first: there should be none
   outside plodo-ui). The accessible name stays as it is (the plan's word without the seconds), so that a screen
   reader is not told a new name every second. Check that the pill does not change its width each second in a
   way that moves the logo; if the text can be wider than the footer allows, report it, do not shrink the font.
   Adjust the tests that compare the old texts, here and in screens/tests.rs; where that test compares with the
   Vue template of the old app, keep the comparison for the other strings and add a comment that plan row B9
   overrides the old "Connecting...".
3. The open flag of the display select (screens/mod.rs). Decision of the project: the flag stays a thread-local
   (it is view state, not app state). One defect: when the session ends while the list is open, the flag stays
   set and the list is open again when the next session starts. Fix: `root` clears the flag whenever the screen
   it is about to show does not hold the select with that key. Replace the OPEN comment by a plain comment that
   says why the flag is not in `State`. Test in screens/tests.rs: open the list on the Session screen, end the
   session through the model, start a new one: the list is closed.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- The fade curve is yours to choose (linear in and out is fine); mark the durations `// OPEN:` if the plan
  gives none.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib overlay
- cargo test -p plodo-ui --lib components::pill
- cargo test -p plodo-ui --lib screens
- cargo test -p plodo-ui --lib             (the whole crate once, at the end)
- cargo clippy -p plodo-ui --all-targets -- -D warnings
- rustfmt --edition 2024 crates/plodo-ui/src/overlay.rs crates/plodo-ui/src/overlay/*.rs
  crates/plodo-ui/src/components/pill.rs crates/plodo-ui/src/screens/*.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: every public item you added or whose type changed, with its signature; how the
overlay learns of reduced motion and whether the app must call anything; result of each acceptance command with
test counts; every `// OPEN:`; free disk; blockers. Never paste other code.
```

---

# Wave 11b (dispatch only after 11a is reviewed, `cargo fmt --all` and `cargo xtask ci` pass, the three seams exist; cleaned and warmed target, 17 GB or more free)

## T44 — updates: state, tray menu, the check with rune-update, the fallback (Sonnet)

```text
You are writing the update part of the plodo presenter app. plodo is a small tray app (Electron before, now Rust
on a GUI library named Rune). Its tray menu has "Check for updates"; the new app also checks silently once after
start. Updates are read from a signed manifest file (`latest.json`) with Rune's update library `rune-update`; if
that fails for any reason the app falls back to asking the plodo API for the newest version and opening the
download page. A spike of the previous rounds already wired rune-update once, and a tool of this workspace
already writes and signs manifests; you put the pieces into the app. Three other agents write test files for the
same crate now. This box is Linux without a display; no update is ever downloaded or installed here.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo. No network use except the stub
  server on localhost that tests start themselves.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/.
- You own presenter/crates/plodo-app/src/update.rs and tray.rs, a new file
  presenter/crates/plodo-api/src/latest.rs with its one `pub mod latest;` line in plodo-api/src/lib.rs, and a
  fixture folder presenter/crates/plodo-app/tests/fixtures/update/. You edit nothing else: not app.rs, effects.rs,
  lib.rs, net.rs, nothing in xtask, plodo-core, plodo-mock or plodo-ui, not presenter/Cargo.toml. A dependency
  for plodo-app is added with `cargo add -p plodo-app` only (another agent may do the same now: if the lock file
  is busy, retry), and reported.
- Three other agents build this crate now. Save only what compiles; the public items of tray.rs that app.rs uses
  (`ID_*`, `MenuItem`, `UpdateMenuState`, `menu_items`, `to_rune`, `toggle`, `ToggleInput`, `ToggleAction`) keep
  their names and signatures, you may add variants and functions. If cargo fails in a file that is not yours,
  wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib update`, `cargo test -p plodo-app --lib tray`, `cargo test -p plodo-api latest`,
  `cargo clippy -p plodo-app -p plodo-api --all-targets`, `cargo run -p xtask -- manifest ...` (to make the
  fixture), `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`.
  Before the first cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 888-897 (the updater: feed, identity check,
  the dialogs, the silent check, the fallback) and lines 465-496, row B18 (the tray menu follows the update
  state).
- presenter/spikes/p4-update/src/updater.rs (rune-update wired once at this rev) and its lib.rs.
- presenter/xtask/src/manifest.rs (how `cargo xtask manifest` writes, signs and checks `latest.json`, and where
  its test keys are) and presenter/crates/plodo-core/src/channel.rs (`build_channel`, `accepts`,
  `stored_pref_action`: stable builds never take a beta).
- presenter/crates/plodo-app/src/tray.rs (the menu model and its OPEN note), app.rs (`Install`, and the two
  hooks `set_tray_update_action` and `set_tray_menu` written for you in the last wave), effects.rs, log.rs,
  persist.rs lines 471-500 (the pattern for work off the UI thread and the way back with `app.update`).
- presenter/crates/plodo-api/src/rest.rs (the REST client's style) and the stub's answer for `/v1/app/latest`
  (search `latest` in presenter/crates/plodo-mock/src/ and in plodo-mock/README.md).
- Rune: /srv/dev/repos/rune-src/crates/rune-update/src (feeds, `StaticJsonFeed`, the verifier), docs/api-index.md
  (search `MessageDialog`, `request_quit`, `relaunch`), examples/electron-port/src/update_demo.rs.

BUILD
1. update.rs, the state as pure code (no Rune, no clock of its own): Idle, Checking, UpToDate, Available with the
   version, Downloading with progress, ReadyToRestart, Failed with a short reason; one function that takes the
   state and an event and gives the next state and what to do. Rules in it: a check asked for while one runs is
   ignored; after a failed check and after the user answers "No" the state is one in which the tray item can
   be picked again (bug B18 of the old app: the item stayed disabled); while a session exists nothing is installed and the silent check only remembers its result ("never
   during a session"); the silent check is due once, 30 s after start, and shows no dialog when there is nothing
   new. Time and "is there a session" come in as arguments.
2. tray.rs: the menu is made from that state. Either map your state to the existing `UpdateMenuState` or extend
   that enum; remove the OPEN note and the `dead_code` allowance. Test with exactly this name:
   `b18_menu_follows_update_state` (each state gives its item text and whether it can be picked; the version item
   is always there and never pickable).
3. update.rs, the check with rune-update, modelled on the spike: the static JSON feed with the expected identity
   (the app id and the build's channel from `plodo_core::channel::build_channel`), signatures required. The
   public key and the feed URL come from one place in update.rs; a build without a real key (every build until
   the owner creates one) says so in the log and uses the fallback. Mark the placeholder `// OPEN:`.
4. Test the format bridge: make a manifest with `cargo run -p xtask -- manifest ...` and its test keys, keep it
   under tests/fixtures/update/ with a README line that gives the exact command, and check in a test that the
   real rune-update verifier accepts it, refuses it after one flipped byte, and that a stable build refuses a
   beta manifest. If the verifier refuses the untouched file, that is a finding about xtask: report it with the
   reason the verifier gives, do not change xtask.
5. plodo-api/src/latest.rs: `GET {api}/v1/app/latest`, parsed into a small struct (version and the download
   paths), in the style of rest.rs, with a test against the stub named `latest_*`. update.rs, the fallback:
   compare that version with the build's (semver order, a pre-release is older than its release), and when it is
   newer ask to open the download URL with `AppEffect`-free means: bring it to the UI thread and use the same
   check as effects.rs (http and https only).
6. Wiring in `pub fn install(ctx: &Install)`: nothing in a headless run. Otherwise: the tray item runs a check
   (`crate::app::set_tray_update_action`); every state change rebuilds the tray menu
   (`crate::app::set_tray_menu`); the silent check is armed; the dialogs of plan line 894 ("Found updates" with
   Sure and No, then "Restart to update") are shown through the app handle. The download and the restart
   hand-off follow the spike; they cannot run here, so keep them thin and say in the report what was never run.
7. Tests in update.rs, named `update_*`: every transition of step 1, the two session rules, the 30 s rule, the
   version comparison, the fallback against the stub.

IF IN DOUBT
- A rune-update call that differs from the plan's text: the source and the spike win; report the difference.
- Anything that needs a signed build, a real key or macOS or Windows: write the code, do not test it, list it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib update
- cargo test -p plodo-app --lib tray
- cargo test -p plodo-api latest
- cargo clippy -p plodo-app -p plodo-api --all-targets -- -D warnings      (a warning in a file that is not
  yours: name it)
- cargo tree -p plodo-api -e normal | grep -c rune      (must print 0)
- rustfmt --edition 2024 crates/plodo-app/src/update.rs crates/plodo-app/src/tray.rs
  crates/plodo-api/src/latest.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: result of each acceptance command with test counts; whether the real verifier
accepts xtask's manifest; every dependency added; what was written but never run; every difference between the
plan and the rune-update source; every `// OPEN:`; free disk; blockers. Never paste code.
```

---

## T33 — scenes, the overlay in the app, the snapshot harness and the review sheets (Sonnet)

```text
You are building the visual check of the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue, the rewrite is Rust on a GUI library named Rune and
has to look like the old one. Two screenshots of the old app exist. The new app can render itself without a
display (`plodo --snap out.png --scene NAME`) in six named poses called scenes. You make the scenes match the
screenshots' content, compare the two with a tolerant metric, and produce the pictures a human will judge. Three
other agents work in the same crate now (one on update.rs and tray.rs, two on other test files). This box is
Linux without a display and without a GPU driver: Rune paints with its CPU painter here, so your pictures are
not the final goldens (those are made later on a macOS runner).

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/src/scenes.rs, presenter/crates/plodo-app/tests/snapshots.rs (new), the new
  folder presenter/snapshots/, and ONE place in presenter/crates/plodo-app/src/app.rs: the comment line
  `// MARK overlay-attach` in `run()` and the comment line after it, which you replace (step 1). You edit nothing
  else: not view.rs, tests/cli.rs (it lists the six scene names: they stay), nothing in plodo-ui or plodo-core.
  A dev-dependency for plodo-app (a PNG reader, for example) is added with `cargo add -p plodo-app --dev` only
  (another agent may add a dependency now: if the lock file is busy, retry); it must have an MIT, Apache-2.0,
  BSD or Zlib licence; report it. Look first at what the workspace already has (`cargo tree -p xtask`).
- Save only what compiles: two agents run tests of this crate now, and they start the binary with your scenes.
  Do step 1 and step 2 FIRST and save each when it compiles.
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib scenes`, `cargo test -p plodo-app --test snapshots`,
  `cargo test -p plodo-app --test cli`, `cargo run -p plodo-app -- <headless flags>`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`,
  `cargo doc`, `cargo clean`, any other package. Before the first cargo command run `df -h /srv/dev | tail -1`:
  under 12 GB free, stop and report.
- Read-only: everything else (artwork/ in the worktree included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 759-761 (what each scene shows) and 815-827
  (how headless runs are used, and the comparison method with its three parts).
- The two references in the worktree: artwork/screenshots/start-session.png and playing-session.png (look at
  them), and /home/lars/Repos/plodo/docs/migration/06-visual-style.md (measured values).
- presenter/crates/plodo-app/src/scenes.rs, app.rs (`build_app`, `CONTENT`, `run`), overlay_wire.rs (`attach`,
  `spec`), tests/cli.rs, tests/overlay_trace.rs (how a test reaches the overlay).
- presenter/crates/plodo-ui/src/screens/ (the keys of the elements: `root`, `tabs`, `content`, `footer`, `pill`
  and those of each screen) and theme.rs (the colour tokens).
- Rune: /srv/dev/repos/rune-src/docs/api-index.md and crates/rune-headless (search `--snap`, `--scene`, `--tree`,
  `--size`, `--scale`, `--window`, `--strip`, `--at`), examples/site-scenes.

BUILD
1. app.rs, one line: replace the two comment lines at `// MARK overlay-attach` by
   `crate::overlay_wire::attach(&mut app);`. Then `cargo test -p plodo-app --test cli` and
   `cargo test -p plodo-app --test overlay_trace` must still pass. Save.
2. scenes.rs: the six scenes pose what plan lines 759-761 say. `setup-3`: the three emoji of the screenshot (heart,
   thumbs down, grinning face), pill Ready. `session-live`: session id ZIT-JH7, one display named so that the
   select shows `Primary (2560x1440)`, celebration on, counts 6, 14 and 2 with rates and a sparkline that are
   fixed (feed the model fixed vote and sample events at fixed times: the scene must give the same picture on
   every run), pill Connected. `session-reconnecting`, `settings`, `setup-empty` as named. `overlay-burst`: the
   overlay window with a fixed seed and a handful of emoji in flight at 1.0 s; if a scene function cannot reach
   the overlay's state at this Rune rev, find the way the headless flags offer (`--window plodo-celebration`,
   `--at`), and report what you did. Everything goes through `plodo_core::app::apply` or public model functions:
   no field is set from outside. The six names and their order stay. Unit tests `scenes_*`: each scene's state
   has what the list above says; two calls give equal states. Save.
3. presenter/snapshots/reference/: copies of the two screenshots as `setup-3.png` and `session-live.png` (copied,
   the originals stay), and for each a `*.boxes.json`: the rectangle of every keyed element you can find in the
   screenshot (tab bar, each tab, illustration, title, the three slots, reset, the Start button, footer, logo,
   pill; for the session: id row, button group, select, switch, End button, each stat card), measured from the
   picture in pixels. You measure by looking and by reading pixel rows and columns with a small throw-away
   script in /srv/dev/tmp (edges of flat fills are exact; text boxes are estimates). Each entry says
   `"measured": "edge"` or `"measured": "estimate"`. This file is INFERRED until a human accepts it: say so in a
   README.md in presenter/snapshots/ that also explains the folders and the commands.
4. tests/snapshots.rs: for each of the five window scenes at both content sizes (382x674 and 400x715, scale 1),
   render through the built binary (`env!("CARGO_BIN_EXE_plodo")`, as tests/cli.rs does) into a folder under
   /srv/dev/tmp, and check: the PNG has the asked size and is not blank; and, for the two scenes with a reference
   at 382x674: (a) boxes: every keyed element's rectangle from `--tree` is within 2 px of the boxes file, where
   the entry is an `edge`, and within 6 px where it is an `estimate`; (b) flat colours: a pixel inside each flat
   fill named in the boxes file equals the theme token within 2 of 255 per channel; (c) a whole-picture
   difference number against the reference, printed, with no pass limit yet (the plan fixes the limit only
   after a human has looked). A box or colour that is off is a finding about the UI, not a reason to loosen the
   test: put it in a list `KNOWN_DIFFERENCES` in the test file with a one-line `// OPEN:` reason; the test passes
   when every other check holds and fails when a listed difference has disappeared (so the list cannot rot).
5. Review sheets, written by an ignored test (`cargo test -p plodo-app --test snapshots -- --ignored sheets`)
   into presenter/snapshots/review/: for each of the two references one PNG with the reference at the left and
   the new render at the right, same scale, with the scene name; one contact sheet of the overlay (`--strip`, or
   frames at fixed times joined side by side); and the five window scenes at both sizes. Run it once and keep the
   pictures: a human judges them. No golden file is written (`presenter/snapshots/golden/` stays absent: it is
   made on macOS later).

IF IN DOUBT
- A headless flag that works differently from the plan's text: the Rune source wins; report the difference.
- The CPU painter here and a GPU elsewhere may differ at edges: tolerances above are for this box; say in the
  README which checks are expected to hold on any painter (boxes, flat colours) and which are not.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib scenes
- cargo test -p plodo-app --test snapshots
- cargo test -p plodo-app --test snapshots -- --ignored sheets      (once; list the files it wrote, with sizes)
- cargo test -p plodo-app --test cli
- cargo test -p plodo-app --test overlay_trace
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-app/src/scenes.rs crates/plodo-app/tests/snapshots.rs      (formats; run it
  last; never run rustfmt on app.rs)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: result of each acceptance command with test counts; the number of boxes
measured as edge and as estimate; the list of KNOWN_DIFFERENCES (element, by how much); the whole-picture
difference number per scene; how `overlay-burst` is posed; any dependency added; every `// OPEN:`; free disk;
blockers. Never paste code.
```

---

## T34 — accessibility tree assertions for every control (Sonnet)

```text
You are writing the accessibility test of the plodo presenter rewrite. plodo is a small tray app (Electron and
Vue before, now Rust on a GUI library named Rune). In Electron every button had a role and a name for screen
readers for free; in Rune each one is set by hand, so the plan lists every control with its role, its accessible
name and its tooltip, and asks for a test that checks the list. The app can print its accessibility tree without
a display (`plodo --tree --scene NAME`). You write that test. You change no product code: what the test finds
wrong, you report. Three other agents work in the same crate now (one on update.rs and tray.rs, one on scenes.rs
and a snapshot test, one on a flow test). This box is Linux without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own one new file: presenter/crates/plodo-app/tests/tree.rs. You edit nothing else and add no dependency
  (serde_json is in the workspace: if plodo-app lacks it as a dev-dependency, parse the little you need by hand
  or use the runtime's tree in process, and report the need).
- Another agent changes scenes.rs now: which emoji a scene shows and its numbers may change under you, the six
  scene names do not. Write assertions that hold for any emoji of the palette (the names come from
  plodo-core's palette), not for one. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app --tests`,
  `cargo test -p plodo-app --test tree`, `cargo run -p plodo-app -- <headless flags>`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`,
  `cargo doc`, `cargo clean`, any other package. Before the first cargo command run `df -h /srv/dev | tail -1`:
  under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 764-793: the table (15 rows) and the six
  requirements. This table is your specification.
- presenter/crates/plodo-app/tests/cli.rs (how a test starts the built binary), src/app.rs (`build_app`,
  `CONTENT`), src/scenes.rs, src/overlay_wire.rs (`attach`) and tests/overlay_trace.rs (how a test reaches the
  overlay).
- presenter/crates/plodo-ui/src/screens/ and components/ (the keys of the elements, and their own tests: many
  already look at roles and names in process; see how).
- presenter/crates/plodo-core/src/emoji.rs (the palette and the emoji names) and app/mod.rs (`Intent`).
- Rune: /srv/dev/repos/rune-src/docs/api-index.md and crates/rune-headless (search `--tree`, `tree`, `role`,
  `help`), to learn the shape of the tree output.

BUILD
1. A helper that runs the built binary with `--tree --scene NAME` (and the size 382x674) and gives the tree; and
   one that builds the same tree in process from `plodo_app::build_app()` with a headless runtime, for the states
   no scene poses.
2. One test per row of the table, named `tree_<control>`, that checks role, accessible name and tooltip exactly
   as the table gives them: both tabs and their tablist, with the active one reported as selected; an empty
   option slot ("Choose reaction N", has a popup) and a chosen one ("Remove <emoji name>"); a dropdown item
   (open the dropdown in process with `Intent::OpenDropdown`); Reset; Start session (and that it is reported
   disabled in `setup-empty`); the session id button and its copy part; Open in browser; the display select;
   the Show celebration switch with its checked state; End session; a stat card (group, with the name pattern
   "<emoji name>: rate N per minute, total M" and a polite live region); the status pill in `session-live` and
   `session-reconnecting`; the Reconnect button (only when reconnecting); the links of the Settings screen.
3. `tree_every_control_is_named`: in each of the five window scenes, every node that can be pressed or focused
   has a role and a non-empty name.
4. `tree_tab_order_is_visual_order`: in `setup-3` and `session-live`, the focus order the runtime reports (or the
   order Tab walks, driven in process) goes top to bottom, left to right, and reaches every control once.
5. `tree_overlay_has_no_accessible_nodes`: the overlay (in process: `build_app()`, then
   `plodo_app::overlay_wire::attach`, a few spawns) exposes no node to assistive technology and nothing
   focusable.
6. Findings. A row the app does not meet is a defect of the UI, which you must not fix and must not hide. Keep a
   list `KNOWN_GAPS` in the test file: (test name, what is wrong, one line) under a comment `// OPEN:`. A test
   whose row is in the list asserts that the gap is still there (so the list is corrected when the UI is
   fixed); every other test asserts the table. A difference between the table and a deliberate decision is not
   a gap: the status pill's accessible name has no seconds, by decision.

IF IN DOUBT
- The tree output lacks a field the table asks for (tooltip, has-popup): check in process through the runtime;
  if Rune does not expose it at all at this rev, say so in the list and in the report.
- Do not copy expected strings from the product code: copy them from the plan's table.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --test tree
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-app/tests/tree.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: test count and result; which rows are checked through the binary and which in
process; the KNOWN_GAPS list in full (control, expected, found); what Rune's tree does not expose; free disk;
blockers. Never paste code.
```

---

## T35 — headless flow tests, one of them by keyboard only (Sonnet)

```text
You are writing the flow tests of the plodo presenter rewrite. plodo is a small tray app: a presenter picks one
to three emoji, starts a feedback session, shows the session id to the audience, watches the votes come in, and
ends the session. The old app is Electron with Vue; the rewrite is Rust on a GUI library named Rune and is
complete enough to be driven without a display: Rune's headless runtime lays out the real view, takes pointer
and key events and runs the handlers. You write the tests that walk a user's path through the real app. You
change no product code: what a test finds wrong, you report. Three other agents work in the same crate now (one
on update.rs and tray.rs, one on scenes.rs and a snapshot test, one on an accessibility test). This box is Linux
without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo. No network use except the stub
  server on localhost that a test starts itself.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own one new file: presenter/crates/plodo-app/tests/flows.rs. You edit nothing else and add no dependency
  (plodo-mock and tokio are already there for tests; if something is missing, report the need).
- If cargo fails in a file that is not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp. A test that needs a preferences folder sets
  `RUNE_PREFS_DIR` to a fresh folder under /srv/dev/tmp; no test touches the real OS credential store.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app --tests`,
  `cargo test -p plodo-app --test flows`, `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md line 808 (the list of flows; the line is long) and
  lines 786-793 (keyboard rules).
- presenter/crates/plodo-app/src/app.rs (`build_app`, `CONTENT`: `build_app()` runs no installer, so no handler
  is registered until a test registers one), effects.rs (`register`, `Group`, `dispatch`, `unhandled`), the
  tests at the end of effects.rs and net.rs (how they drive a runtime), net.rs (`start`).
- The network entry for tests, written in the last wave:
  `plodo_app::net::start(endpoints: &plodo_api::Endpoints, app_version: &str, deliver: impl Fn(plodo_core::machine::Event) + Send + 'static) -> Result<NetHandle, String>`
  (net.rs:67). `NetHandle` is Clone: `send(DriverInput) -> bool`, `shutdown()`, `handler()` (the `Group::Network`
  handler), `from_sender` for fakes. `deliver` runs on the net thread, once per machine Event, in order, and must
  not block. Tests in net.rs run the whole flow against `plodo_mock` on 127.0.0.1 using a channel drained on the
  test thread (that thread acts as the UI thread); copy that pattern.
- presenter/crates/plodo-ui/src/screens/ (the keys of the controls) and screens/tests.rs (how a test presses a
  key and a control in the headless runtime).
- presenter/crates/plodo-core/src/app/mod.rs (`Intent`, `AppEffect`), machine.rs (`Event`, `NetCmd`).
- presenter/crates/plodo-api/tests/common/ (how a test starts the stub and casts votes).
- Rune: /srv/dev/repos/rune-src/crates/rune-headless/src/headless_tests.rs (pointer and key helpers).

BUILD
All tests are named `flow_*`, drive `plodo_app::build_app().headless_runtime(CONTENT, ..)`, find controls by
key, and act only as a user can (pointer and keys), except where a step says "fake net".
1. Fake net: a `Group::Network` handler that records the commands; the test answers them by dispatching
   `Intent::Session(Event::...)` as the network would.
2. `flow_setup`: pick three emoji through the dropdowns; a fourth cannot be picked; press a chosen slot: it is
   empty again; reset clears all; Start is disabled with none chosen and enabled with one.
3. `flow_session_with_fake_net`: Start shows a busy state, the create command is recorded with the chosen ids;
   the answer leads to the Session screen with the id in the tab; votes raise the counters; the copy button
   asks for the clipboard with the id and the open button asks for the join URL (the runtime records both
   requests: see the last test of effects.rs); the celebration switch gives an overlay Show and then Hide (a
   recording `Group::Overlay` handler) and a save; choosing a display gives a move; End with an ok answer leads
   to Setup with empty slots.
4. `flow_end_outcomes`: End that fails keeps the session and shows a notice that Dismiss removes; End answered
   401 leads to Setup.
5. `flow_reconnect`: the stream ends: the pill shows reconnecting and the Reconnect button is there; pressing it
   records a connect; while connected the button is absent.
6. `flow_create_error`: a create that fails shows the server's title as a notice and stays on Setup.
7. `flow_keyboard_only`: one whole session with key events alone: Tab to a slot, Enter, arrows and Enter in the
   dropdown, Tab to Start, Enter; on the Session screen Tab to the switch and Space, to the select, arrows and
   Enter, Escape closes an open list, Tab to End, Enter. No pointer event in this test. At the end check that
   Tab from the last control goes on (no trap).
8. `flow_against_the_stub`: the real net thread (`net::start`) and plodo-mock: start, the pill reaches Connected,
   three votes cast through the stub's REST API are counted, End leads to Setup. Five runs must pass.
9. Findings. A step the app does not do is a defect you must not fix and must not hide: mark that test
   `#[ignore = "OPEN: <what is wrong>"]`, keep its assertions as the plan asks, and list it in the report. A
   test is never loosened to pass.

IF IN DOUBT
- A control you cannot find by key: read the screen's source for the key; do not search by position.
- The headless runtime cannot do a step (for example deliver an update from another thread): do what net.rs's
  own test does and say so.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --test flows            (five runs)
- cargo test -p plodo-app --test flows -- --ignored      (once: these are expected to fail; give each one's
  first failing step)
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-app/tests/flows.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: test count, how many pass, how many are ignored; for every ignored test the
step that fails and where the defect is (file and function, if you can tell); whether the stub flow passed five
times; what the headless runtime could not do; free disk; blockers. Never paste code.
```

---

# After batch 11: the closing round and the PM's final verification (D32)

**Replaced on 2026-12-20 by `batch-12.md` (PROGRESS.md D35):** the closing round is two waves there, and the final
verification list at its end is the one in force. The text below is kept as written before wave 11b.

**Closing round, one dispatch of at most four** (briefs are written when the reports of 11b are in):

| task | model | what | files |
|---|---|---|---|
| T60 | Haiku | Tray icon from the brand logo with `cargo xtask assets --render`, checksum in the manifest | `xtask/src/assets.rs`, `presenter/assets/`, `plodo-app/assets/tray.png` |
| T61 | Haiku | Gate runbook takes in the spikes' findings (Owner review 25, 54, 55, 56) | `docs/migration/gate-runbook.md` |
| T16b | Sonnet | The three guarded steps of `presenter-ci.yml` get their commands; the binary's own `--window plodo-celebration --trace` run checked against `pose()`; the B18 waiver removed | `.github/workflows/presenter-ci.yml`, `plodo-app/tests/cli.rs`, `xtask/src/bug_table.rs` |
| T63 | Sonnet | Only if 11b reports defects: T34's KNOWN_GAPS, T35's ignored flows, T33's KNOWN_DIFFERENCES that are plain bugs, `net::shutdown` at quit, a reduce-motion setter if T37 left one | named then |

**Final verification by the PM (all DO-HERE, on this box, no agent):**

1. `cargo fmt --all`; `cargo xtask ci` (five steps); `cargo xtask bug-table` (26 ids, waived only B17 and M6, 0
   missing); `cargo xtask assets --check`; `cargo xtask drift`; `cargo deny check licenses`;
   `actionlint .github/workflows/presenter-*.yml`.
2. The exit rows by name: `cargo test -p plodo-app --test flows` (M2-x2), `--test snapshots`, `--test tree`
   (M3-x2), `--test overlay_trace`; `cargo run -p plodo-app -- --list-scenes`; one `--snap` per scene looked at.
3. `cargo check -p plodo-app --target x86_64-pc-windows-gnu` once (the Windows-only code has to keep compiling);
   in `presenter/spikes`: `cargo check --workspace` once, then `cargo clean` in both folders.
4. A sweep of `grep -rn 'OPEN:\|INFERRED:\|#\[ignore' presenter/crates presenter/xtask`: every hit has a line in
   Owner review or a row; `KNOWN_GAPS` and `KNOWN_DIFFERENCES` are empty or each entry is in Owner review.
5. PROGRESS.md: every DO-HERE row with a task is `done` with its evidence; every PARTIAL row names its "here"
   half; counts regenerated with the awk line; `queue.md` closed; `git -C <worktree> status --short` and
   `git status --short --ignored api/ client-app/ presenter-app/` (must show no change of ours).
6. The hand-over note for the owner, at the top of PROGRESS.md: what to commit (Owner review 52), what a first
   push starts (three workflows that have never run), the order of the human steps (answers Q1 to Q11, gate G0,
   the M0a gate with `gate-runbook.md`, release protection), and the review sheets in `presenter/snapshots/review/`
   for M3-x1.

**What is left after that and is still DO-HERE, but not scheduled:** M8-readme (at cut-over), M9-pkg and R4 (Linux,
Q2), R2 and R16 (bookkeeping that closes with the project), DOC-09 and T-RULES (`ongoing`), R12's two checks
(Owner review 45 needs a look at the upstream licence files, 46 needs the owner). Everything else is a PARTIAL
final or HUMAN-BLOCKED.
