# Batch 12 — the closing round, two waves: 12a (finish the snapshots, links, quit and reconnect, tray icon) and 12b (UI fidelity, CI commands, runbook, notices)

Backlog: `../PROGRESS.md`. Queue: `queue.md` (batch 12; PROGRESS.md D33–D35). Send each fenced brief below as it is;
each one is complete on its own. Written 2026-12-20 after wave 11b (11a: CI green. 11b: the four reports are in,
`cargo fmt --all` applied, **`cargo xtask ci` not yet run**; T33 stopped at the disk floor with uncompiled edits).
`/srv/dev` has 26 GB free after `cargo clean` in `presenter/`.

**Order rule: two tasks that write the same file are never in one wave.** `tests/snapshots.rs`: T33b (12a), then
T64 (12b). `tests/tree.rs`, `tests/flows.rs`, `plodo-ui/src/screens/`: T63 (12a), then T64 (12b). `tests/cli.rs`
and the overlay's scene: T33b wires the scene (12a), T16b tests the binary's trace (12b). `xtask`: T60 has
`assets.rs` (12a), T16b has `bug_table.rs` (12b). `presenter/assets/manifest.json`: T60 (12a), then T66 (12b).

| wave | task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|---|
| 12a | T33b | Sonnet | UI-scenes, TEST-snap, S6-auto, R9, FX-devtools, TEST-motion (contact sheet) | `presenter/crates/plodo-app/src/scenes.rs`, `tests/snapshots.rs`, `presenter/snapshots/`, one line in `src/overlay_wire.rs` |
| 12a | T63 | Sonnet | UI-a11y, F13, TEST-tree, TEST-flows | `presenter/crates/plodo-ui/src/screens/` (all files), `presenter/crates/plodo-app/tests/{tree,flows}.rs` |
| 12a | T65 | Sonnet | APP-net (stop at quit), F5 and B9 (reconnect while connected) | `presenter/crates/plodo-app/src/app.rs`, `presenter/crates/plodo-core/src/machine.rs`, `plodo-core/src/app/tests.rs` |
| 12a | T60 | Haiku | APP-trayicon, F11 | `presenter/xtask/src/assets.rs`, `presenter/assets/brand/`, `presenter/assets/manifest.json`, `presenter/crates/plodo-app/assets/tray.png` |
| 12b | T64 | Sonnet | UI-fidelity, F5 (button on the pill), S6-auto, R9 | `presenter/crates/plodo-ui/src/` (all), `presenter/crates/plodo-app/tests/{snapshots,tree,flows}.rs`, `presenter/snapshots/` |
| 12b | T16b | Sonnet | CI-ci, TEST-motion (binary's trace), B18 (waiver) | `.github/workflows/presenter-ci.yml`, `presenter/crates/plodo-app/tests/cli.rs`, `presenter/xtask/src/bug_table.rs` |
| 12b | T61 | Haiku | PREP-4 (gate runbook), Owner review 25, 54, 55, 56 | `/home/lars/Repos/plodo/docs/migration/gate-runbook.md` |
| 12b | T66 | Haiku | R12 (Owner review 45) | `presenter/THIRD_PARTY_NOTICES.md`, `presenter/assets/licenses/`, `presenter/assets/manifest.json` |

T64 is the one task where a stronger model pays: if its first report leaves more than five box differences, send
the same brief again to Opus with the report attached (the brief is written so a second run continues from the
list in `tests/snapshots.rs`).

## Decisions the briefs rest on (PROGRESS.md D34)

1. **Colours: the tokens are the reference, not the screenshots.** The tokens are the old app's SCSS values with
   file and line (`06-visual-style.md` §2.1: `#22D56D`, `#1B1464`, `#2E3192`; the plan's §9.1 and §9.3 name the
   same). The two screenshots show `#00D972`, `#240062`, `#39218F`: all three more saturated in the same
   direction, the mark of a capture on a wide-gamut display saved without its profile (both PNG files carry an
   `sRGB` chunk and no ICC profile, so the shift cannot be undone). The UI keeps the tokens. In
   `tests/snapshots.rs` the `reference-colour` checks become printed information; they leave `KNOWN_DIFFERENCES`.
2. **Geometry: the screenshots are the reference**, at 382x674, with the tolerances of the test (2 px for an
   `edge` box, 6 px for an `estimate`). Each fix is derived from the old app's CSS (`06-visual-style.md`, the Vue
   files, Bulma 0.7.5) and then confirmed on the picture; no offset is invented to hit a number.
3. **Reconnect button: whenever a session exists** (plan line 110 and bug decision B9, line 479; the screenshot
   shows it beside `Connected`). Briefs T34 and T35 of batch 11 said "only when reconnecting": that was the PM's
   error, and the UI and two tests follow it today. The button shows for Connecting, Connected and Reconnecting,
   not for Ready. Pressing it while connected must reconnect: today the machine ignores `Event::Reconnect` unless
   the stream is retrying or closed (T65 changes that; the driver already replaces an open stream on `Connect`).
4. **Links.** The plan's row "Open issue, GitHub, PayPal, plodo.io links: role `link`" lists the app's four
   links, not four links on Settings. Their places stay those of the old app: Open issue and GitHub on Settings
   (`SettingsScreen.vue:30,44`), PayPal and plodo.io on Setup (`SetupScreen.vue:27-29`). Open issue keeps its
   button look and gets the role `link` (the plan's table). All four take focus and open with Enter.

## Steps of the PM

| step | what | free after |
|---|---|---|
| before 12a | `unset CARGO_TARGET_DIR`; `df -h /srv/dev` (26 GB; under 20 GB after warming: two halves, T33b + T60, then T63 + T65) | 26 GB |
| warm | in `presenter/`: `cargo test -p plodo-core --no-run && cargo test -p plodo-ui --lib --no-run && cargo test -p plodo-app --no-run && cargo check -p xtask` (this is also the first compile of T33's last edits: if `scenes.rs` or `tests/snapshots.rs` do not compile, dispatch anyway, T33b's step 1 is that) | about 19 GB |
| wave 12a | four briefs | 15 GB or more |
| after 12a | `cargo fmt --all`; `cargo xtask ci && cargo xtask bug-table && cargo xtask assets --check` (this is also the CI of wave 11b); the four test targets by name (`flows`, `tree`, `snapshots`, `overlay_trace`); read the reports; commit when the owner has said so; `cargo clean`; warm again | 26 GB, then 19 GB |
| wave 12b | four briefs (T61 and T66 build almost nothing; under 20 GB send T64 alone first) | 15 GB or more |
| after 12b | `cargo fmt --all`; then the final verification below | 26 GB |

## Who has what

- **Frozen in both waves:** `presenter/Cargo.toml`, `deny.toml`, `rust-toolchain.toml`, `presenter/contract/`,
  `presenter/spikes/`, `plodo-mock`, `plodo-legacy`, `plodo-api`, and in `plodo-app`: `lib.rs`, `main.rs`,
  `effects.rs`, `persist.rs`, `log.rs`, `win.rs`, `net.rs`, `update.rs`, `tray.rs`, `view.rs`,
  `tests/overlay_trace.rs`, `Cargo.toml` (no new dependency in this batch). `Cargo.lock` changes through cargo only.
- `/api`, `/client-app`, `/presenter-app` are read-only for everybody, always.
- `presenter/target` is shared; cargo serialises access. `PROGRESS.md`, `tasks/`: PM only.
- The Rune source at the pinned rev is at `/srv/dev/repos/rune-src` (read-only; `docs/api-index.md`, `examples/`).
  It is the only authority for Rune's API.

---

# Wave 12a (dispatch with a cleaned and warmed target and 19 GB or more free)

## T33b — finish the snapshot task: compile, run, the overlay's scene, the review sheets (Sonnet)

```text
You are finishing a half-done task in the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue, the rewrite is Rust on a GUI library named Rune and
has to look like the old one. The app can render itself without a display (`plodo --snap out.png --scene NAME`)
in six named poses called scenes. An agent before you wrote the scenes, a snapshot test that compares two scenes
with two screenshots of the old app, and reference files; it ran out of disk before its last edits were
compiled. You make it compile, run it, wire the overlay's scene, and produce the pictures a human will judge.
You do not fix the UI: where the UI differs from a screenshot, the difference stays in a list for the next
task. Three other agents work beside you now: one changes plodo-ui/src/screens/ and two test files, one changes
app.rs and plodo-core, one changes xtask. This box is Linux without a display and without a GPU driver: Rune
paints with its CPU painter.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/src/scenes.rs, presenter/crates/plodo-app/tests/snapshots.rs, the folder
  presenter/snapshots/, and ONE line in presenter/crates/plodo-app/src/overlay_wire.rs (step 2). You edit nothing
  else: not app.rs, view.rs, tests/cli.rs, nothing in plodo-ui or plodo-core. No new dependency.
- Other agents edit other files of this crate, of plodo-ui and of plodo-core (which this crate builds) now. If
  cargo fails in a file that is not yours, wait 60 s and retry (up to 10 times); do not touch their file. Save
  only what compiles.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app --all-targets`,
  `cargo test -p plodo-app --lib scenes`, `cargo test -p plodo-app --lib overlay_wire`,
  `cargo test -p plodo-app --test snapshots`, `cargo test -p plodo-app --test cli`,
  `cargo test -p plodo-app --test overlay_trace`, `cargo run -p plodo-app -- <headless flags>`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`,
  `cargo doc`, `cargo clean`, any other package. Before the first cargo command and before step 5 run
  `df -h /srv/dev | tail -1`: under 12 GB free, stop and report. Delete what you rendered under /srv/dev/tmp when
  you are done.
- Read-only: everything else (artwork/ in the worktree included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- presenter/crates/plodo-app/tests/snapshots.rs (751 lines; the list `KNOWN_DIFFERENCES` at line 38 has 34
  entries), src/scenes.rs, presenter/snapshots/README.md and reference/*.boxes.json: all written by the agent
  before you; the last edits to snapshots.rs and scenes.rs were never compiled.
- /home/lars/Repos/plodo/docs/migration/tasks/batch-11.md lines 579-637: the original brief (BUILD steps 2 to 5
  and the acceptance); it still holds except where this brief says otherwise.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 759-761 and 815-827.
- presenter/crates/plodo-app/src/overlay_wire.rs (`spec`, line 54), tests/overlay_trace.rs, tests/cli.rs.
- Rune: /srv/dev/repos/rune-src/docs/api-index.md (search `OverlaySpec::scenes`, `--window`, `--strip`, `--at`).

BUILD
1. Make it compile: `cargo check -p plodo-app --all-targets`. Then `cargo clippy -p plodo-app --all-targets --
   -D warnings`: scenes.rs line 131 (`OVERLAY_SCENES`) trips `clippy::type_complexity`; give the function
   pointer a named type alias. No `#[allow]`.
2. overlay_wire.rs, one line: in `spec()` add `.scenes(crate::scenes::OVERLAY_SCENES)` (check the method's name
   and argument type in the Rune source first). Remove the `// OPEN:` comment above `OVERLAY_SCENES` in
   scenes.rs. Then `cargo run -p plodo-app -- --window plodo-celebration --scene overlay-burst --at 1.0 --snap
   /srv/dev/tmp/<your folder>/burst.png` must write a picture with emoji in it (look at it), and
   `cargo test -p plodo-app --lib overlay_wire` and `--test overlay_trace` must still pass.
3. Colours, a decision of the project manager: the theme tokens are the reference for colour, the screenshots
   are not (the tokens are the old app's SCSS values; the screenshots were captured on a wide-gamut display and
   saved without a profile, so their greens and indigos are more saturated: #00D972 for the token #22D56D,
   #240062 for #1B1464, #39218F for #2E3192). So: the check "render against the token" stays a pass or fail
   check; the check "screenshot against the token" (`reference-colour`) is printed and never fails; its five
   entries leave `KNOWN_DIFFERENCES`. Write the decision and the three pairs into presenter/snapshots/README.md.
4. Run `cargo test -p plodo-app --test snapshots` and make the test honest: every box or colour of the render
   that is off is in `KNOWN_DIFFERENCES` with its measured amount, nothing that passes is in it, no tolerance is
   changed (2 px edge, 6 px estimate, 2 of 255 per channel). Group the list by cause, one `// OPEN:` line per
   cause (the tab bar's height, the slot row, the vertical positions on Setup, the id row, the select, the
   switch, the cards, the pill and its missing reconnect button). Another agent fixes the UI after you from this
   list: each entry's text must say what the screenshot has and what the UI has, in pixels.
5. Review sheets: `cargo test -p plodo-app --test snapshots -- --ignored sheets` once, into
   presenter/snapshots/review/: for each of the two references one PNG with the screenshot at the left and the
   render at the right; a contact sheet of the overlay; the five window scenes at both sizes. Look at each
   picture you wrote. No golden file (`presenter/snapshots/golden/` stays absent).

IF IN DOUBT
- A scene that cannot be posed as batch-11.md line 583 asks: pose what the model allows and report it.
- A headless flag that works differently from the plan's text: the Rune source wins; report the difference.
- The numbers of an entry changed because another agent changed a screen meanwhile: run the test once more at
  the end and report the last numbers.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib scenes
- cargo test -p plodo-app --lib overlay_wire
- cargo test -p plodo-app --test snapshots
- cargo test -p plodo-app --test snapshots -- --ignored sheets      (once; list the files it wrote, with sizes)
- cargo test -p plodo-app --test cli
- cargo test -p plodo-app --test overlay_trace
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-app/src/scenes.rs crates/plodo-app/tests/snapshots.rs
  crates/plodo-app/src/overlay_wire.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: result of each acceptance command with test counts; what did not compile and
why; `KNOWN_DIFFERENCES` by cause (cause, entries, by how much); the whole-picture difference number per scene;
how `overlay-burst` is posed and whether its picture shows emoji; every `// OPEN:`; free disk; blockers. Never
paste code.
```

---

## T63 — links take keyboard focus; the link rows of the accessibility test (Sonnet)

```text
You are fixing an accessibility defect in the plodo presenter rewrite. plodo is a small tray app (Electron and
Vue before, now Rust on a GUI library named Rune). Its accessibility test found that the three text links of
the app ("supporting", which goes to PayPal, and "https://www.plodo.io" on the Setup screen; "open source",
which goes to GitHub, on the Settings screen) have the role link and a name, but cannot take keyboard focus:
Tab skips them. The plan requires that Tab reaches every control. You fix the links and correct the test rows.
Three other agents work beside you now: one on scenes.rs and a snapshot test, one on app.rs and plodo-core, one
on xtask. This box is Linux without a display: everything is tested with Rune's headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, with `-p plodo-ui` or `-p plodo-app`.
- You own presenter/crates/plodo-ui/src/screens/ (mod.rs, setup.rs, session.rs, settings.rs, tests.rs) and
  presenter/crates/plodo-app/tests/tree.rs and tests/flows.rs. You edit nothing else: nothing in
  plodo-ui/src/components/, theme.rs, plodo-core, no other file of plodo-app. No new dependency.
- Another agent renders these screens into pictures now and compares positions: your change must not move or
  resize anything (a focus ring is drawn outside the layout). Save only what compiles. If cargo fails in a file
  that is not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib screens`, `cargo check -p plodo-app --tests`,
  `cargo test -p plodo-app --test tree`, `cargo test -p plodo-app --test flows`,
  `cargo run -p plodo-app -- <headless flags>`, `cargo clippy -p plodo-ui --all-targets`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`,
  `--release`, `cargo doc`, `cargo clean`, any other package. Before the first cargo command run
  `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs, presenter-app/ (the old
  app). Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 764-793: the table of controls and the six
  requirements (1 keyboard, 2 focus ring).
- presenter/crates/plodo-ui/src/screens/mod.rs (the type `Seg` and the paragraph builder near line 147: a link
  is a text element with `.href(url)`), setup.rs lines 185-205, settings.rs (the `Open issue` button at line 60
  and the link at line 119).
- presenter/crates/plodo-app/tests/tree.rs: the list `KNOWN_GAPS` (two entries) and the tests `tree_links`,
  `tree_links_settings_links`, `tree_every_control_is_named`, `tree_tab_order_is_visual_order`.
- presenter/crates/plodo-app/tests/flows.rs: `flow_keyboard_only` (line 473 on) and its helper that presses Tab
  until a key has focus.
- presenter-app/src/views/SetupScreen.vue lines 27-29 and SettingsScreen.vue lines 30 and 44 (where the old app
  has its links).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `href`, `focusable`, `focus_ring`, `on_press`,
  `open_url`, `role`), and how one of its examples makes a link that takes focus.

BUILD
1. The three text links take focus with Tab in visual order, show the keyboard focus ring of the other controls
   (requirement 2: `0 0 0 0.125em rgba(46,49,146,.25)`; see how components/button.rs sets it), open their URL
   with Enter and with Space, keep the role `link`, the name equal to the link text, their colour and their
   place in the wrapped paragraph. Use what Rune offers for a link first; if a text element with `href` cannot
   take focus at this Rune rev, build the link as a pressable element that opens the URL the way the
   `Open issue` button does, and report it. Each link has a stable key (`setup-link-support`,
   `setup-link-site`, `settings-link-github`).
2. `Open issue` keeps its look (an outlined button) and gets the role `link`: the plan's table lists it with
   the links, because it opens a web page. If the button component (not your file) gives no way to set the
   role from outside, wrap or re-role it in settings.rs; if that is impossible, leave it a button, keep one
   entry in `KNOWN_GAPS` and report it.
3. plodo-ui/src/screens/tests.rs: a test `screens_links_take_focus_and_open` (Tab reaches each link, Enter asks
   for the URL; see how the existing tests read a recorded open-URL request).
4. tests/tree.rs: the plan's row lists the app's four links, it does not say all four are on Settings. Correct
   the two tests to: Setup has `supporting` (PayPal) and `https://www.plodo.io`; Settings has `Open issue` and
   `open source` (GitHub); each has the role `link`, its text as name, and is focusable.
   `tree_tab_order_is_visual_order` includes the links. `KNOWN_GAPS` ends empty (keep the list and its
   mechanism) unless step 2 left an entry.
5. tests/flows.rs: the links are new stops for Tab. `flow_keyboard_only` must still pass with the same meaning
   (it finds controls by key, so it may need nothing); change only what the new stops break. Do not touch
   `flow_reconnect`: another task changes it later.

IF IN DOUBT
- Do not copy expected strings from the product code into tree.rs: they come from the plan's table.
- Anything that would change a position or a size on a screen: do not do it; report it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib screens
- cargo test -p plodo-app --test tree
- cargo test -p plodo-app --test flows            (three runs)
- cargo clippy -p plodo-ui --all-targets -- -D warnings
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-ui/src/screens/*.rs crates/plodo-app/tests/tree.rs
  crates/plodo-app/tests/flows.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 12 lines: result of each acceptance command with test counts; how a link takes focus
(Rune's own way or a pressable element); the role `Open issue` has now; what is left in `KNOWN_GAPS`; what
changed in flows.rs; whether any box moved; free disk; blockers. Never paste code.
```

---

## T65 — stop the net thread at quit; Reconnect works while connected (Sonnet)

```text
You are closing two small gaps in the plodo presenter rewrite. plodo is a small tray app: a presenter starts a
feedback session and watches votes arrive over a long-lived HTTP stream. The rewrite is Rust: plodo-core holds
the session state machine (no GUI code), plodo-app the shell on a GUI library named Rune, with a network
thread. Gap 1: when the app quits, the network thread is not told to stop. Gap 2: the plan says the user can
press Reconnect whenever a session exists, but the machine ignores the event unless the stream is already
down. Three other agents work beside you now: one on scenes.rs and a snapshot test, one on plodo-ui's screens
and two test files, one on xtask. This box is Linux without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, with `-p plodo-core` or `-p plodo-app`.
- You own presenter/crates/plodo-app/src/app.rs, presenter/crates/plodo-core/src/machine.rs and
  presenter/crates/plodo-core/src/app/tests.rs. You edit nothing else: not net.rs, not the driver in plodo-api,
  no test file under plodo-app/tests/, nothing in plodo-ui. No new dependency.
- plodo-core is built by every other crate, and three agents build now: save machine.rs only when
  `cargo test -p plodo-core` passes. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo test -p plodo-core`,
  `cargo check -p plodo-app`, `cargo test -p plodo-app --lib app`, `cargo test -p plodo-app --lib net`,
  `cargo test -p plodo-api driver`, `cargo clippy -p plodo-core --all-targets`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`,
  `--release`, `cargo doc`, `cargo clean`, any other package. Before the first cargo command run
  `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- presenter/crates/plodo-app/src/app.rs lines 50-105 (`flush_once`, `on_quit`, `quit`) and the test
  `app_quit_flushes_once`; src/net.rs lines 115-130 (`net::shutdown()`: "Nobody calls it yet").
- presenter/crates/plodo-core/src/machine.rs: `Event::Reconnect` (line 469), the test `b9_pill_and_reconnect`
  (near line 620), `Pill`, `StreamState`.
- presenter/crates/plodo-api/src/driver.rs line 277: on `NetCmd::Connect` the driver drops a stream that is
  still open and starts one attempt ("a still open stream or attempt is replaced").
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md line 110 (F5), lines 392-436 (the machine) and
  line 479 (B9: "reconnect button whenever a session exists").

BUILD
1. app.rs: both quit paths (`on_quit` and `quit`) call `crate::net::shutdown()` after the flush, once per quit,
   behind the same once-guard as the flush. The order is flush, then net shutdown, then quit. Extend the test
   to `app_quit_flushes_and_stops_net_once` (inject both functions as the existing test injects the flush).
   Change nothing else in app.rs.
2. machine.rs: `Event::Reconnect` with a session and the stream open or connecting gives the same as today's
   case: state `Connecting`, effects `CancelRetryTimer` and `Net(Connect)`. Without a session it stays a no-op.
   The retry counter and backoff: a manual reconnect from an open stream starts from the first step (as after
   an open); from a retrying stream keep what the code does today. The marker for possibly missed votes (bug
   decision B19; see how `StreamEnded` and the client-ended case set it, Owner review rule "no marker when the
   client ended the stream itself, marker only if that connect fails") must follow the same rule here.
3. Tests in machine.rs: extend `b9_pill_and_reconnect` (Reconnect from Open and from Connecting; the pill after
   each; no session: nothing), and add `b9_manual_reconnect_while_connected_keeps_counts` (the vote counts are
   unchanged by a manual reconnect). If a test in plodo-core/src/app/tests.rs asserts the old no-op, correct it.

IF IN DOUBT
- A press during `Connecting` that would start a second attempt each time: one press, one attempt; the driver
  replaces the running attempt. If you see a way this can loop or stack timers, do not build it; report it.
- The driver needs a change for this to work: do not make it; report exactly what.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-core
- cargo test -p plodo-app --lib app
- cargo test -p plodo-app --lib net
- cargo test -p plodo-api driver
- cargo clippy -p plodo-core --all-targets -- -D warnings
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 crates/plodo-core/src/machine.rs crates/plodo-core/src/app/tests.rs      (formats; run
  it last; never run rustfmt on app.rs: the project manager formats the workspace)
- df -h /srv/dev | tail -1

REPORT BACK in at most 10 lines: result of each acceptance command with test counts; what Reconnect now does in
each stream state (one line per state); what happens to the retry counter and the marker; whether the driver
needs a change; free disk; blockers. Never paste code.
```

---

## T60 — the tray icon from the brand logo (Haiku)

```text
You are replacing a placeholder picture in the plodo presenter rewrite (a small tray app in Rust). The tray
icon is today a plain disc, 436 bytes: presenter/crates/plodo-app/assets/tray.png. It has to be made from the
brand's logo by a command, so that anybody can make it again. A tool for this kind of work exists: `cargo xtask
assets`, which already renders eight emoji from SVG to PNG and keeps a manifest of every asset with its
checksum. You add the tray icon to that tool. Three other agents work in other files now.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p xtask` (or as `cargo xtask assets ...`).
- You own presenter/xtask/src/assets.rs, presenter/assets/brand/, presenter/assets/manifest.json and
  presenter/crates/plodo-app/assets/tray.png. You edit nothing else: no other file of xtask, nothing in
  presenter/crates/*/src. No new dependency (xtask already has `resvg`).
- If cargo fails in a file that is not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. Allowed: `cargo check -p xtask`, `cargo test -p xtask assets`, `cargo xtask assets --render`,
  `cargo xtask assets --check`, `cargo xtask assets --update-manifest`, `cargo clippy -p xtask --all-targets`,
  `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`, `--release`, `cargo clean`, any other package. Before
  the first cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else. Do not commit.

READ FIRST
- presenter/xtask/src/assets.rs: the functions `render_svg` (line 225) and `render` (line 244), how an entry of
  the manifest is made, what `--check` checks, and the tests at the end.
- presenter/assets/brand/plodo-logo.svg (viewBox 363.58 x 119.34: the wordmark "plodo"; the first letter "p" is
  a vertical bar, colour #1B1464, and a ring, colour #2E3192) and presenter/assets/manifest.json (the entries
  under brand/).
- presenter/crates/plodo-app/src/app.rs line 26: the app embeds the file with `include_bytes!`; read the lines
  that use `TRAY_ICON_PNG` to see which size it expects.
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md line 392: the old icon is a white "p" on a
  dark-indigo square.

BUILD
1. A new file presenter/assets/brand/tray-icon.svg, written by hand: a square with viewBox 0 0 64 64, rounded
   corners (radius 12), fill #1B1464, and on it a white letter "p" built from the same two shapes the logo uses
   for its "p" (a vertical bar and a ring; copy their proportions from plodo-logo.svg, scale and centre them
   with 10 units of margin). Only `rect`, `circle` and `path` elements: no text element, no font.
2. assets.rs: `cargo xtask assets --render` also renders brand/tray-icon.svg to
   presenter/crates/plodo-app/assets/tray.png, at the size the app expects (if app.rs asks for none: 64x64),
   and to presenter/assets/brand/tray-icon.png (the same bytes). Both the SVG and the PNG get a manifest entry
   with checksum, licence (the same licence id as the other brand files) and a source text that names the
   command. `--check` fails when tray.png in plodo-app is not byte-equal to brand/tray-icon.png, with a message
   that names the command to run.
3. Tests in assets.rs, named `assets_tray_*`: the rendered picture has the expected size; its centre pixel
   column contains white and its corner pixel is transparent or #1B1464; `--check` on a copy of the tree with a
   changed tray.png fails (see how the existing tests build a temporary tree).
4. Run `cargo xtask assets --render`, then `cargo xtask assets --check`. Open the PNG with the Read tool and
   look at it: a white "p" on dark indigo, not cut off.

IF IN DOUBT
- The render command changes the eight emoji PNG files too: they must come out byte-equal (check with
  `git status --short presenter/assets` before and after: the folder is untracked, so compare `sha256sum`
  outputs you saved before). If they differ, stop and report.
- macOS wants a black-and-transparent template image for its menu bar: not now; write one line about it in the
  report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p xtask assets
- cargo xtask assets --check
- cargo clippy -p xtask --all-targets -- -D warnings
- cargo check -p plodo-app            (the embedded file still loads; wait and retry if another agent's file fails)
- rustfmt --edition 2024 xtask/src/assets.rs      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 8 lines: result of each acceptance command with test counts; the PNG's size in pixels
and bytes; what the picture shows; whether the emoji PNG files stayed byte-equal; free disk; blockers. Never
paste code.
```

---

# Wave 12b (dispatch only after 12a is reviewed, `cargo fmt --all` and `cargo xtask ci` pass; cleaned and warmed target, 19 GB or more free)

Before sending T64: copy the list of causes from T33b's report into the brief where it says `<CAUSES FROM T33b>`.
If T63 reported that `Open issue` stayed a button, tell T64 so in one line (T64 owns `components/` and can add
the role parameter).

## T64 — the Rust UI looks like the reference: layout, the reconnect button, the pill (Sonnet)

```text
You are making the new plodo presenter look like the old one. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue and the Bulma 0.7.5 CSS framework, the rewrite is
Rust on a GUI library named Rune. A snapshot test renders two screens without a display and compares the
rectangle of every element with two screenshots of the old app. It found about thirty rectangles that are off,
from about eight causes; they are in a list in the test. You fix the UI until the list is empty or every entry
left has a reason a person can accept. Three other agents work beside you now, in other files: a CI workflow,
a document, a notices file. This box is Linux without a display: Rune paints with its CPU painter.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, with `-p plodo-ui` or `-p plodo-app`.
- You own presenter/crates/plodo-ui/src/ (all of it: theme.rs, components/, screens/, their tests),
  presenter/crates/plodo-app/tests/snapshots.rs, tests/tree.rs, tests/flows.rs, and the folder
  presenter/snapshots/. You edit nothing else: nothing in plodo-core, no file of plodo-app/src, not
  tests/cli.rs (another agent edits it now). No new dependency.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib`, `cargo check -p plodo-app --tests`, `cargo test -p plodo-app --test snapshots`
  (also with `-- --ignored sheets`), `cargo test -p plodo-app --test tree`, `cargo test -p plodo-app --test
  flows`, `cargo run -p plodo-app -- <headless flags>`, `cargo clippy -p plodo-ui --all-targets`,
  `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed: `--workspace`, `cargo xtask ci`,
  `--release`, `cargo doc`, `cargo clean`, any other package. Before the first cargo command and after every
  third test run: `df -h /srv/dev | tail -1`; under 12 GB free, stop and report. Delete what you rendered
  under /srv/dev/tmp when you are done.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs, artwork/ and presenter-app/
  in the worktree (the old app's screenshots and source). Do not commit.

READ FIRST
- presenter/crates/plodo-app/tests/snapshots.rs: the list `KNOWN_DIFFERENCES` (grouped by cause), how a box is
  checked (2 px for an entry measured as `edge`, 6 px for an `estimate`), and presenter/snapshots/README.md and
  reference/*.boxes.json (the rectangles measured in the screenshots; marked INFERRED).
- The two screenshots: artwork/screenshots/start-session.png (382x674) and playing-session.png (381x674), and
  the newest side-by-side pictures in presenter/snapshots/review/. Look at them.
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md: the measured CSS values (sections 3 to 6: type,
  layout, components) and /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 704-757 (component
  table and screen layouts).
- The old app's source for whatever you fix: presenter-app/src/views/{MainLayout,SetupScreen,PlayingSession}.vue,
  presenter-app/src/components/{TabMenu,VotingConfigurator,SmileyCounter,SessionHealth,ScreenSelectionDropdown}.vue,
  presenter-app/src/assets/ (the SCSS), and Bulma 0.7.5 under presenter-app/node_modules/bulma/sass if it is
  there (if not: the values in 06-visual-style.md).
- presenter/crates/plodo-ui/src/theme.rs, components/*.rs (constants marked `// OPEN:` are values an agent
  measured or guessed), screens/*.rs.

THE DIFFERENCES (from the last run; the list in snapshots.rs is the truth if they differ)
CAUSES FROM T33b (UI vs reference screenshot, CPU painter, 382x674; measurements are INFERRED, derive each fix from the old CSS and 06-visual-style.md, do not just copy these numbers):
1. Tab bar 52.3 px tall vs 50 (content starts 2.3 px lower).
2. Setup slot row: UI 70 px slots at x 40/117.3/194.7 and a 70 px reset at x 272 (7.3 px gaps, y 365.3-414.8); screenshot 71 px slots at x 48/127/206, 49 px reset at x 285, 8 px gaps, y 372-421.
3. Setup vertical positions: UI is 12-19 px higher (illustration y 102 vs 114, title 278 vs 297, subtitle 323 vs 338, Start 429.4 vs 443, footers 510/522 vs 526/541).
4. Session-id row starts y 67 vs 81 (14 px higher); id/copy/open parts 1-3 px off in x.
5. Select: UI trigger 183 px wide from x 183.5, y 146-179, text from x 193; screenshot 196 px from x 171, y 145-178, text x 213-310.
6. Switch 4 px too far right (x 336-366 vs 332-362).
7. Cards: UI 79 px tall, 91 px stride (y 278/369/460); screenshot 105 px tall, 116 px stride (y 284/400/516). Emoji sit 18-68 px higher. UI sparklines 145x50 from x 207 vs 92x61 from x 253.
8. Pill 22.3 px too far right (x 294.8 vs 273) because the reconnect button (23 px, shown beside Connected) is missing (T65 made Reconnect work while connected).
Also seen on the review sheet, not in KNOWN_DIFFERENCES: the UI draws a divider line under the session-id row and the screenshot has none; the session-live reference is 381 px wide, not 382; `settings` has no reference. Colours: tokens are the reference (D34); the reference-colour checks only print INFO.
Review sheets: presenter/snapshots/review/ (compare-setup-3.png, compare-session-live.png, scenes-382x674.png, scenes-400x715.png, overlay-burst-strip.png).
As measured before: the tab bar is 52.3 px tall, the screenshot's 50. Setup: the slot row (slots 70 px wide; the
screenshot has 71 px slots, a 49 px reset button and 8 px gaps; slots 7 to 13 px off); illustration, title,
subtitle, the two foot lines and the Start button sit 13 to 19 px too high. Session: the id row starts 14 px too
high; the display select is 183 px wide at x 183, the screenshot's 196 px at x 171; the switch is 4 px too far
right; the cards are 79 px tall with a stride of 91 px, the screenshot's 105 px with 116 px (the third card is
82 px off); the sparklines are narrower. Footer: the screenshot has a reconnect button (23 px) beside the
Connected pill, the UI has none, so the pill sits 22 px too far right.

RULES OF THE WORK
- Geometry: the screenshots are the reference. Colour: the theme tokens are the reference (the screenshots'
  greens and indigos are shifted by the capture; decided, do not change a colour token).
- Find the cause in the old app's CSS first (a margin, a line height, a padding that the port left out or
  doubled), fix that, then run the test. A fix is a value with a source: write the source in a comment
  (`// Bulma 0.7.5 title.sass: margin-bottom 1.5rem`). Never add an offset whose only reason is the number in
  the screenshot. Where the CSS and the screenshot disagree by more than the tolerance, do not guess: leave
  the entry in the list and say which says what.
- One cause at a time, top of the screen to the bottom (a fix above moves everything below): tab bar first.
- The window at 400x715 must still lay out without overlap or clipping: look at those renders too.
- Never change a tolerance, a boxes file entry measured as `edge`, or a check. An `estimate` entry of a boxes
  file that you can show to be mismeasured (give the pixel rows) may be corrected, and you report each one.

BUILD
1. The causes above, in order, until `cargo test -p plodo-app --test snapshots` passes with an empty or
   shorter `KNOWN_DIFFERENCES` (the test fails when a listed difference is gone: remove the entry then).
2. Reconnect button (a decision: plan line 110 and bug decision B9 at line 479 say "reconnect button whenever a
   session exists"; today components/pill.rs shows it only while reconnecting). The add-on shows for
   Connecting, Connected and Reconnecting, not for Ready: a square in the border colour (#DBDBDB) with the undo
   icon in the primary colour, joined to the pill as in playing-session.png (bottom right) and
   SessionHealth.vue lines 3-14; role button, name and tooltip "Reconnect". Correct the component's own tests
   (`pill_tag_height_and_addon_only_while_reconnecting` gets the new rule and a new name), tests/tree.rs
   (`tree_reconnect`: present in `session-live` and `session-reconnecting`, absent in the Setup scenes) and
   tests/flows.rs (`flow_reconnect`: the button is there while connected; a press while connected records a
   connect command; the two assertions "connected: no button" go).
3. The pill's width. Its text changes ("Reconnecting in 5s", "in 10s", "in 100s"). In the footer the logo is at
   the left and the pill at the right: the pill must grow to the left only, and the logo must not move or be
   squeezed at any of those texts, at both window sizes. Add a test `footer_logo_does_not_move_with_pill_text`
   in plodo-ui and fix the footer if it fails.
4. presenter/snapshots/: run the sheets once more at the end (`-- --ignored sheets`), look at the two
   side-by-side pictures, and bring README.md up to date (what is fixed, what is left and why).
5. The `// OPEN:` constants in components/ that you settled from the CSS lose their `OPEN:` and get the source.

IF IN DOUBT
- A difference that comes from Rune's text shaping (a text box 1 to 3 px wider or taller than Chromium's): not
  a defect; if it is over the tolerance, leave the entry with that reason.
- A fix needs a change outside your files (a scene, the model): do not make it; report it.
- You run short of time: stop after a finished cause with all tests passing; the list says what is left.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib
- cargo test -p plodo-app --test snapshots
- cargo test -p plodo-app --test snapshots -- --ignored sheets      (once, at the end)
- cargo test -p plodo-app --test tree
- cargo test -p plodo-app --test flows            (three runs)
- cargo clippy -p plodo-ui --all-targets -- -D warnings
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name it)
- rustfmt --edition 2024 on every file you changed      (formats; run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 20 lines: result of each acceptance command with test counts; per cause: what the CSS
says, what was wrong, the fix, the difference before and after in pixels; what is left in `KNOWN_DIFFERENCES`
and why; the whole-picture difference number per scene before and after; every boxes entry you corrected;
anything you saw in the pictures that no check covers; free disk; blockers. Never paste code.
```

---

## T16b — the CI workflow's three steps get their commands; the binary's own overlay trace; the B18 waiver (Sonnet)

```text
You are finishing the CI of the plodo presenter rewrite (a small tray app in Rust on a GUI library named Rune;
workspace presenter/ in the repository). The workflow file has four steps that only print "not wired yet",
because the tests they should run did not exist when it was written. They exist now. You put the real commands
in, add one test that runs the built program's own overlay trace, and remove a waiver that is no longer
needed. Nothing has ever been pushed: no workflow has run, and you cannot run one. Three other agents work
beside you now, in other files. This box is Linux without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display. Do not use sudo. No network use, no `gh`, no push.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own /srv/dev/worktrees/plodo/slot-1/.github/workflows/presenter-ci.yml,
  presenter/crates/plodo-app/tests/cli.rs and presenter/xtask/src/bug_table.rs. You edit nothing else: not the
  other two workflow files, no other test file, no file under src/ of any crate but that one xtask file. No new
  dependency.
- Another agent changes plodo-ui and three other test files of plodo-app now: if cargo fails in a file that is
  not yours, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app --tests`,
  `cargo test -p plodo-app --test cli`, `cargo run -p plodo-app -- <headless flags>`, `cargo test -p xtask
  bug_table`, `cargo xtask bug-table`, `cargo clippy -p plodo-app --all-targets`, `cargo clippy -p xtask
  --all-targets`, `rustfmt`, and `/srv/dev/cache/actionlint/actionlint`. Not allowed: `--workspace`,
  `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first cargo command
  run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- .github/workflows/presenter-ci.yml (all of it: the header comment explains the jobs; the four steps at lines
  86-103 are yours) and presenter/xtask/src/ci.rs (what `cargo xtask ci` runs, read only).
- presenter/crates/plodo-app/tests/cli.rs (one test today), tests/overlay_trace.rs (the same trace taken in
  process: how it compares rectangles with `plodo_core::particles::pose()`), src/overlay_wire.rs (`spec`,
  `NAME`), src/scenes.rs (`OVERLAY_SCENES`, the scene `overlay-burst`: fixed seed, spawns at clock 0).
- presenter/snapshots/README.md (where the snapshot test writes pictures; what holds on any painter).
- presenter/xtask/src/bug_table.rs (`WAIVERS`, line 14) and presenter/crates/plodo-app/src/tray.rs line 244
  (the test `b18_menu_follows_update_state`).
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 811 and 815-827 (the trace test and the
  headless runs), and Rune: /srv/dev/repos/rune-src/docs/api-index.md and crates/rune-headless (search
  `--trace`, `--window`, `--frames`, `--at`, `pins check`).

BUILD
1. tests/cli.rs, a new test `cli_overlay_trace_equals_pose`: run the built binary
   (`env!("CARGO_BIN_EXE_plodo")`) with `--window plodo-celebration --scene overlay-burst --trace` (with the
   flags Rune's headless runner needs for a fixed number of frames at fixed times; output under /srv/dev/tmp
   through `std::env::temp_dir()`), parse the trace, and check for every frame that each emoji's rectangle
   equals what `pose()` gives for the scene's seed and spawn times, within the tolerance tests/overlay_trace.rs
   uses. If the trace's format has no rectangles per frame at this Rune rev, check what it has (count of
   sprites per frame, times) and report the gap. Also `cli_tree_and_snap_run` if no test does it yet: `--tree`
   and `--snap` for one scene exit with 0 and write non-empty output.
2. presenter-ci.yml, the four guarded steps (keep their `if:` conditions, drop the "filled in by task" comments):
   "Rune pin check": the command the Rune source documents for checking pins (search `pins check`); if it needs
   the `rune` CLI, which this project does not install, use `cargo xtask` if it has an equivalent (read
   xtask/src/main.rs), else keep the step as a clear `echo` with the reason and report it.
   "Headless snapshot tests": `cargo test -p plodo-app --test snapshots`.
   "Headless tree and trace tests": `cargo test -p plodo-app --test tree --test flows --test overlay_trace
   --test cli`.
   "Upload diff images": the path where tests/snapshots.rs writes its pictures on a failure (read the test: if
   it writes under the temp dir, give that path as the runner sees it; if it has no stable path, use
   `presenter/snapshots/review/` and say so).
   Bring the header comment of the file up to date ("Switched off today" no longer holds).
   Note for the header, one line: the snapshot test compares boxes and flat colours, which hold on any painter;
   pixel goldens do not exist yet (they are made on macos-15 after a human has accepted the pictures).
3. bug_table.rs: remove the B18 entry from `WAIVERS` (two waivers stay: B17, M6) and correct the tests and any
   count in the file. `cargo xtask bug-table` must then print 26 ids, 2 waived, 0 missing, with B18 found
   through `b18_menu_follows_update_state`.

IF IN DOUBT
- `actionlint` is the only check of the workflow you have: every expression and every `run:` line must pass it.
- The trace test passes here with the CPU painter; if you see a reason it could differ on a GPU (it should
  not: the trace is layout, not pixels), say so.

ACCEPTANCE
- (in presenter/) cargo test -p plodo-app --test cli            (three runs)
- (in presenter/) cargo test -p xtask bug_table
- (in presenter/) cargo xtask bug-table
- (in presenter/) cargo clippy -p plodo-app --all-targets -- -D warnings ; cargo clippy -p xtask --all-targets
  -- -D warnings      (a warning in a file that is not yours: name it)
- (in the worktree) /srv/dev/cache/actionlint/actionlint .github/workflows/presenter-ci.yml
- (in presenter/) rustfmt --edition 2024 crates/plodo-app/tests/cli.rs xtask/src/bug_table.rs      (run it last)
- df -h /srv/dev | tail -1

REPORT BACK in at most 12 lines: result of each acceptance command with test counts; the exact command of each
of the four steps; what the binary's trace contains and what the test compares; the last line of
`cargo xtask bug-table`; what cannot be known before the first push; free disk; blockers. Never paste code.
```

---

## T61 — the gate runbook takes in what the spikes showed (Haiku)

```text
You are bringing one document up to date. The project is the plodo presenter rewrite (a small tray app, from
Electron to Rust on a GUI library named Rune). Before the project commits to Rune, a person runs a list of
checks on real Windows and macOS machines: the "gate". The document gate-runbook.md tells that person, step by
step, what to run and what counts as a pass. It was written before the test programs ("spikes") existed. They
exist now, and five facts about them differ from what the runbook says. You correct the runbook. You run no
program and change no other file.

ENVIRONMENT
- You edit one file: /home/lars/Repos/plodo/docs/migration/gate-runbook.md. Nothing else, anywhere.
- No cargo, no build, no network. Temporary files, if any: /srv/dev/tmp, never /tmp. Do not commit.
- Read-only: /home/lars/Repos/plodo/docs/migration/ and /srv/dev/worktrees/plodo/slot-1/presenter/spikes/.

READ FIRST
- gate-runbook.md, all of it (28 KB).
- The spikes' own instructions, which are the truth about commands and output:
  /srv/dev/worktrees/plodo/slot-1/presenter/spikes/README.md if it exists, and the README.md of each of
  p1-overlay, p2-shell, p3-sprites, p4-update, electron-baseline, and frame-check if it has one.
- /home/lars/Repos/plodo/docs/migration/PROGRESS.md: in the table "Owner review", rows 22 to 28, 49, 54, 55,
  56, 57 (search for `| 54 |` and so on), and the paragraph that starts `- **D26.`.

CHANGE
1. Every command in the runbook that runs a spike or `frame-check` with an output file: the flag is
   `--out=<file>` (with the equals sign). A bare `--out` is Rune's own flag and does something else (row 56).
   Check every command line of the runbook against the spike's README and correct the ones that differ; do not
   invent a flag that no README has.
2. P1.7 (getting the overlay back on top): there are two ways to try, `hide` then `show`, and
   `set_macos_level`. The third way the runbook may name (a raw window handle) cannot be tried: the library
   gives no such handle at the pinned version. P1.7 is judged on the two ways alone (row 54).
3. P3.4 ("detected as too slow"): say exactly what the spike prints when it finds the machine too slow, taken
   from the p3-sprites README (row 25). If the README does not say, write "not specified by the spike" and
   list it in your report: do not guess.
4. P2 (tray and window): three facts as the spike has them (row 55): the tray is created before the app's run
   loop starts; the window's position is computed inside the app's update call; reopening the app from the
   dock goes through a stored app handle. Where a P2 step describes what the operator should see, make sure it
   does not contradict these.
5. The Electron baseline has never been started (row 49), the macOS half of the P4 spike has never been
   compiled and its `release.sh` never run (row 57): where the runbook has the operator use them, add one line
   "first run: expect to fix small things; note what you changed".
6. At the top of the runbook, a short list "Changed on 2026-12-20" with one line per change you made, each with
   the section it is in.
Keep the document's structure, numbering and tables. Do not answer the open questions of rows 22, 23, 24, 26,
27, 28: they are the owner's; leave their text as it is.

WRITING RULES
- Short, plain sentences; a non-native reader runs these steps. One instruction per sentence. Exact command
  lines in code blocks. No new terms.

REPORT BACK in at most 8 lines: the list of changes with section and line; every command you corrected (old,
new); anything a README does not say that the runbook needs; anything in the runbook that contradicts a README
and that you did not change, with the reason.
```

---

## T66 — the copyright lines of the notices, checked against the upstream files (Haiku)

```text
You are checking a legal notices file of the plodo presenter rewrite (a small tray app in Rust). The app ships
other people's work: Twemoji emoji graphics, Font Awesome Free icons, the fonts Quicksand and Courier Prime.
The file presenter/THIRD_PARTY_NOTICES.md names each with its licence and copyright line. The agent who wrote
it had no network and wrote the copyright lines for Twemoji and Font Awesome from memory. Before a release
they must be the upstream projects' own words. You fetch the upstream licence files, compare, and correct.
Three other agents work in other files now.

ENVIRONMENT
- Linux x86_64 dev box. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1, Rust workspace in its folder presenter/.
- You own presenter/THIRD_PARTY_NOTICES.md, the folder presenter/assets/licenses/ and
  presenter/assets/manifest.json. You edit nothing else. Do not commit.
- Network: only HTTPS GET of the public upstream files named below (with `curl -sSfL`), saved under
  /srv/dev/tmp/t66/ (create it; TMPDIR=/srv/dev/tmp, never /tmp). Send nothing: no project name, no token, no
  header of your own.
- Leave CARGO_TARGET_DIR unset. Allowed cargo commands, in presenter/: `cargo xtask assets --check` and
  `cargo xtask assets --update-manifest`. Nothing else.

READ FIRST
- presenter/THIRD_PARTY_NOTICES.md (all of it) and the five files in presenter/assets/licenses/.
- presenter/assets/manifest.json: for each third-party asset the source repository and the pinned tag or commit.

DO
1. For Twemoji and Font Awesome Free, and also for the two fonts: fetch the licence file of the upstream
   repository AT THE PINNED TAG OR COMMIT the manifest names (raw.githubusercontent.com/<owner>/<repo>/<tag or
   commit>/<file>; Twemoji: `LICENSE` and `LICENSE-GRAPHICS` of jdecked/twemoji; Font Awesome: `LICENSE.txt` of
   FortAwesome/Font-Awesome; the fonts: `OFL.txt` of the repositories the manifest names).
2. Compare each fetched file with the copy in presenter/assets/licenses/ (`diff`). A copy that differs from
   upstream at the pin is replaced by the upstream file, byte for byte.
3. In THIRD_PARTY_NOTICES.md make each "Copyright" line the upstream file's own copyright line, copied exactly.
   Where upstream has no copyright line (a licence text only), say "no copyright line in the upstream licence
   file" and keep the attribution the licence asks for. Remove every wording that says a line was written from
   memory or is unchecked. Add under each entry: "Checked against upstream on 2026-12-20: <URL fetched>".
4. If a file in assets/licenses/ changed: `cargo xtask assets --update-manifest`, then `cargo xtask assets
   --check` must pass.
5. Do not touch the entry for the project's own brand files (logo, illustration): whether they are the owner's
   to license is the owner's question.

IF IN DOUBT
- A URL gives 404 at the pinned commit: try the file names the repository has at that commit (fetch the
  repository's file list page is not needed: try `LICENSE`, `LICENSE.txt`, `LICENSE.md`, `OFL.txt`); if none
  works, leave the entry as it is, and report it. Never write a copyright line you did not read in a fetched
  file.
- The Settings screen of the app shows one attribution sentence per work; a string test compares it with this
  file. If you had to change an "Attribution sentence", do not: report the difference instead (the screen is
  not yours).

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo xtask assets --check
- grep -n -i 'from memory\|unchecked\|not verified' THIRD_PARTY_NOTICES.md      (no hit)

REPORT BACK in at most 8 lines: per work: the URL fetched, whether the local licence copy was equal, the
copyright line before and after; any attribution sentence that would have to change; the result of the check
command; blockers.
```

---

# After batch 12: the PM's final verification (all DO-HERE, on this box, no agent)

1. `cargo fmt --all`; `cargo xtask ci` (five steps); `cargo xtask bug-table` (26 ids, waived only B17 and M6, 0
   missing); `cargo xtask assets --check`; `cargo xtask drift`; `cargo deny check licenses`;
   `actionlint .github/workflows/presenter-*.yml`.
2. The exit rows by name: `cargo test -p plodo-app --test flows` (M2-x2), `--test snapshots`, `--test tree`
   (M3-x2), `--test overlay_trace`, `--test cli`; `cargo run -p plodo-app -- --list-scenes`; one `--snap` per
   scene looked at, and `--window plodo-celebration --scene overlay-burst --at 1.0 --snap`.
3. `cargo check -p plodo-app --target x86_64-pc-windows-gnu` once (the Windows-only code has to keep compiling;
   T44's `make_platform` for Windows is first compiled here, the macOS one only on a runner); in
   `presenter/spikes`: `cargo check --workspace` once, then `cargo clean` in both folders.
4. A sweep of `grep -rn 'OPEN:\|INFERRED:\|#\[ignore' presenter/crates presenter/xtask`: every hit has a line in
   Owner review or a row; `KNOWN_GAPS` is empty; every entry left in `KNOWN_DIFFERENCES` is in Owner review with
   its reason.
5. PROGRESS.md: every DO-HERE row with a task is `done` with its evidence; every PARTIAL row names its "here"
   half; counts regenerated with the awk line; `queue.md` closed; `git -C <worktree> status --short` and
   `git status --short --ignored api/ client-app/ presenter-app/` (must show no change of ours).
6. The hand-over note for the owner, at the top of PROGRESS.md: what to commit (Owner review 52), what a first
   push starts (three workflows that have never run), the order of the human steps (answers Q1 to Q11, gate G0,
   the M0a gate with `gate-runbook.md`, release protection, the update signing key of Owner review 73), and the
   review sheets in `presenter/snapshots/review/` for M3-x1.

**What is left after that and is still DO-HERE, but not scheduled:** M8-readme (at cut-over), M9-pkg and R4 (Linux,
Q2), R2 and R16 (bookkeeping that closes with the project), DOC-09 and T-RULES (`ongoing`), R12's second check
(Owner review 46 needs the owner). Everything else is a PARTIAL final or HUMAN-BLOCKED.
