# Batch 10 — two waves: 10a (components, the app as a library with its effect router) and 10b (screens, overlay view, persistence, logging)

Backlog: `../PROGRESS.md`. Queue: `queue.md` (batch 10; PROGRESS.md D26–D29). Send each fenced brief below as it is;
each one is complete on its own. Written 2026-12-20 after batch 08 (waves 08a and 08b done; `cargo xtask ci` passes).
`/srv/dev` has 26 GB free (91 % used); `presenter/target` and `presenter/spikes/target` are cleaned.

**Rune in this batch.** Every task compiles Rune in the one shared `presenter/target`. Nothing is built in
`presenter/spikes`.
**Disk plan (D28).** A whole-workspace `cargo xtask ci` leaves 11.5 GB in `presenter/target`. The agents of a wave
build less (two crates, no whole-workspace run), the PM's run after the wave brings the target to that size.

| step | who | what | free after |
|---|---|---|---|
| now | — | both targets cleaned | 26 GB |
| before 10a | PM | `df -h /srv/dev` (20 GB or more, else see below); warm the target: `cargo test -p plodo-ui --lib --no-run && cargo test -p plodo-app --no-run` | about 19 GB |
| wave 10a | 4 agents | `cargo test`, `cargo clippy` with `-p plodo-ui` or `-p plodo-app` only | 17 GB or more |
| after 10a | PM | `cargo xtask ci` (peak about 12 GB in the target), then `cargo clean` in `presenter/` | 26 GB |
| before 10b | PM | the same check and warm-up | about 19 GB |
| wave 10b | 4 agents | as 10a | 17 GB or more |
| after 10b | PM | `cargo xtask ci && cargo xtask bug-table`, then `cargo clean` in `presenter/` | 26 GB |

- Only plodo's folders are ever cleaned (`presenter/target`, `presenter/spikes/target`). No agent runs `cargo clean`.
- **Why four at once is fine.** All agents share one target dir and cargo serialises the builds, so parallel agents
  do not multiply the disk use: the size follows the number of different test binaries (here two or three), not the
  number of agents. What four cold starts would cost is time (three agents waiting on the first one's Rune build):
  hence the PM's warm-up. No brief may run `--workspace`, `cargo xtask ci`, `--release`, `cargo doc` or a build for
  a second target, except the one Windows check of T59.
- **If less than 20 GB are free before a wave** (after cleaning): send the wave as two halves of two briefs
  (10a: T31a + T59, then T31b + T31c; 10b: T32 + T41, then T36 + T43), with no cleaning in between.
- Under 12 GB free an agent stops and reports (rule in every brief).

| wave | task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|---|
| 10a | T31a | Sonnet | UI-comp-1 | `presenter/crates/plodo-ui/src/components/{tabs,button,pill,footer}.rs` |
| 10a | T31b | Sonnet | UI-comp-2 | `presenter/crates/plodo-ui/src/components/{dropdown,select,switch,group}.rs` |
| 10a | T31c | Sonnet | UI-comp-3, F3 (card), Owner review 59 | `presenter/crates/plodo-ui/src/components/{stat_card,sparkline,emoji,icon}.rs` |
| 10a | T59 | Sonnet | APP-effects, PKG-channel and R5-4 (`win.rs`) | `presenter/crates/plodo-app/` (whole crate) |
| 10b | T32 | Sonnet | UI-screens, F1, F2, F5, F13 (screen halves) | `presenter/crates/plodo-ui/src/screens/` |
| 10b | T36 | Sonnet | OV-view, TEST-motion (in-process half), B5, M4-x3 | `presenter/crates/plodo-ui/src/overlay.rs`, `presenter/crates/plodo-ui/src/overlay/` |
| 10b | T41 | Sonnet | APP-persist, F8, F14, B13 | `presenter/crates/plodo-app/src/persist.rs` |
| 10b | T43 | Sonnet | APP-log, F15 | `presenter/crates/plodo-app/src/log.rs`, one marked line in `plodo-app/src/win.rs` |

## Who has what

- **Frozen in both waves:** `presenter/Cargo.toml`, `deny.toml`, `rust-toolchain.toml`, `presenter/assets/`,
  `presenter/contract/`, `.github/`, `presenter/spikes/`, `plodo-core`, `plodo-api`, `plodo-mock`, `plodo-legacy`,
  `xtask`, and in `plodo-ui`: `src/lib.rs`, `src/theme.rs`, `src/theme_tests.rs`, `src/fonts.rs`,
  `src/components/mod.rs`, and `src/screens/mod.rs` in 10a. `Cargo.lock` changes through cargo only.
- **`plodo-app` does not depend on `plodo-ui` in this batch (D27).** The PM joins them before wave 11a.
- **10a.** Three agents fill four files each in `plodo-ui/src/components/`; an icon or an emoji is passed into a
  component of T31a or T31b as a ready element, so nobody waits for T31c. T31b and T31c may add a dependency to
  `plodo-ui` with `cargo add -p plodo-ui` (reported); T31a may not. T59 has all of `plodo-app`.
- **10b.** T32 and T36 share `plodo-ui`, T41 and T43 share `plodo-app`, each by file. T59 left an `install`
  function in every module file and calls it from `app.rs`, so T41 and T43 edit only their own file.
- `presenter/target` is shared; cargo serialises access. `PROGRESS.md`, `tasks/`: PM only.
- The Rune source at the pinned rev is at `/srv/dev/repos/rune-src` (read-only; `docs/api-index.md`, `examples/`).
  It is the only authority for Rune's API: the plan's code is a sketch written from reading it.

## Between the waves and after the batch

- **After 10a, before 10b:** in `presenter/`: `cargo xtask ci`; `cargo run -p plodo-app -- --list-scenes`; read the
  four reports; check that every component of plan lines 704–724 has a public function (T32 builds on them) and
  that `plodo_app::effects::dispatch` has the signature `fn(&mut State, Intent, &mut Tx)`; commit (when the owner
  has said so); `du -sh target`; `cargo clean`; `df -h /srv/dev`; warm the target again.
- **After 10b:** `cargo xtask ci && cargo xtask bug-table`; `cargo run -p plodo-app -- --list-scenes`; read every
  `OPEN:` and `INFERRED:`; `cargo clean`; update PROGRESS.md and `queue.md`; add `plodo-ui` to
  `[workspace.dependencies]` and to `plodo-app`; write `batch-11.md` (11a: T42, T44, T45, T37; 11b: T33, T34, T35,
  T60; the half-second sample tick of the stat cards belongs to T33, which owns `app.rs` then).

---

# Wave 10a (dispatch with a cleaned, warmed target and 17 GB or more free)

## T31a — components: tab bar, buttons, status pill, footer (Sonnet)

```text
You are writing four UI components for the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue and the Bulma CSS library, the rewrite is Rust on a GUI
library named Rune. The new UI has to look like the old one, pixel for pixel where possible. The design tokens
(colours, sizes, fonts) already exist in the crate. Two other agents write the other eight components now; a later
task puts all of them together into the three screens. This box is Linux without a display: everything is tested
with Rune's headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own four files in presenter/crates/plodo-ui/src/components/: tabs.rs, button.rs, pill.rs, footer.rs. Today
  each holds one doc comment line. You edit nothing else: not components/mod.rs (it already declares your
  modules), not lib.rs, theme.rs, fonts.rs, not plodo-ui/Cargo.toml (no new dependency: report a need).
- Two other agents edit other files of the SAME crate now. Write a file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch their file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository (the old app in presenter-app/ included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 704-724 (component table: your rows are Tab
  bar, the four button rows, Status pill, Footer; the lines are long) and lines 764-793 (tooltips, accessible
  names, keyboard, focus ring).
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md sections 6.1, 6.4, 6.6, 6.9 (measured values).
- The old components: presenter-app/src/components/TabMenu.vue, SessionHealth.vue, and
  presenter-app/src/views/MainLayout.vue (in the worktree).
- presenter/crates/plodo-ui/src/theme.rs (the tokens: `theme::T`, `rem()`), fonts.rs (`fonts::style(Role)`), and
  theme_tests.rs lines 195-246 (how a test mounts elements in the headless runtime and finds them by key).
- presenter/crates/plodo-core/src/app/strings.rs (the texts) and machine.rs line 76 (`Pill`, the four states of
  the status pill).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `El::on_press`, `El::role`, `El::label`, `El::help`,
  `El::focus_ring`, `El::focus_group`, `El::window_drag`, `El::a11y_selected`), examples/settings, examples/todo.
  The plan's code is a sketch: where it and the Rune source differ, the source wins and you report the difference.

RULES FOR EVERY COMPONENT (the same for the three agents of this wave)
- A component is a `pub fn` that returns `rune::El`. It is generic over the state type (`S: 'static`) and takes
  plain values and handler closures (`impl Fn(&mut S, &mut Tx) + 'static`). It does not know
  `plodo_core::app::State`, never calls `plodo_core::app::apply`, and keeps no state of its own. Plain data types
  of plodo-core (`Pill`, the strings) are fine.
- An icon, an emoji or the logo is an ARGUMENT of type `El` (another agent writes those elements now). In your
  tests pass a coloured box of the right size as a stand-in.
- Every colour, size, radius, shadow and duration comes from `theme::T` and `fonts::style`. A value the theme lacks:
  a private `const` in your file with a comment that starts `// OPEN:`, listed in the report.
- Every control has: a key built from a `key` argument the caller gives, a role, an accessible name, the tooltip
  that plan lines 764-793 name for it, keyboard focus, and the focus ring of plan line 789. A disabled control
  says so to assistive technology and does not run its handler.
- Doc comment on every public item: one line that says what the argument means for the caller.

BUILD
1. button.rs: the pill button (large success "Start session" look and the normal secondary "End session" look:
   one function with a variant enum), the outlined secondary button ("Open issue"), the plain square button
   (option slot and reset: content is an `El`). Each: label, optional leading icon `El`, enabled flag, handler.
   Disabled pill = 50 % opacity.
2. tabs.rs: the tab bar. Two tabs ("Session" with an icon, "Settings" with an icon), which one is active, an
   optional session-id tag beside "Session" (mono, 0.7 rem, grey background), one handler per tab. The whole bar
   is a window-drag region. Left and right arrow keys move between the tabs; roles `tablist` and `tab`, the active
   one is reported as selected.
3. pill.rs: the status pill from `plodo_core::machine::Pill`: text and fill per state, and for the reconnecting
   state the add-on (a grey-lighter square with an icon `El`) that runs a reconnect handler and has the tooltip
   `strings::RECONNECT_TOOLTIP`. The texts come from strings.rs; if a state has no text there, take the wording
   of SessionHealth.vue, mark it `// OPEN:` and report it. The seconds of `Reconnecting` are shown as the old app
   showed them (or not at all, if it did not).
4. footer.rs: the grey band with the logo (`El`, 50 px wide) at the left and the status pill at the right.
5. Tests, in a `#[cfg(test)] mod tests` at the end of each file, with the headless runtime: the laid-out box of
   each variant has the size the tokens give (height of the large pill, 70x49 square button within 1 px, tag
   height); a press runs the handler and a press on a disabled button does not; arrow keys move the active tab
   (the test state holds the active tab); role, name and selected state are what the rules ask (through the
   runtime's accessibility tree if it offers one: search `tree` in rune-headless; if it does not, say so); each
   `Pill` state gives its text. No PNG files are written or compared in this wave.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- A measured value that 06-visual-style.md and the plan give differently: the plan wins; name both in the report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib components::button
- cargo test -p plodo-ui --lib components::tabs
- cargo test -p plodo-ui --lib components::pill
- cargo test -p plodo-ui --lib components::footer
- cargo clippy -p plodo-ui --all-targets -- -D warnings      (a warning in a file that is not yours: name the file,
  leave it)
- rustfmt --edition 2024 --check crates/plodo-ui/src/components/{tabs,button,pill,footer}.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the public functions with their full signatures (one line each: the next task
calls them); result of each acceptance command with test counts; every difference between the plan and the Rune
source; every `// OPEN:`; free disk; blockers. Never paste other code in the report.
```

---

## T31b — components: option dropdown, display select, switch, button group (Sonnet)

```text
You are writing four UI components for the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS); the old app is Electron with Vue, the Bulma CSS library and the Buefy component
library; the rewrite is Rust on a GUI library named Rune. The new UI has to look like the old one, pixel for pixel
where possible. The design tokens (colours, sizes, fonts) already exist in the crate. Two other agents write the
other eight components now; a later task puts all of them together into the three screens. This box is Linux
without a display: everything is tested with Rune's headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own four files in presenter/crates/plodo-ui/src/components/: dropdown.rs, select.rs, switch.rs, group.rs.
  Today each holds one doc comment line. You edit nothing else: not components/mod.rs (it already declares your
  modules), not lib.rs, theme.rs, fonts.rs. One exception: if you decide to use Rune's component kit, add it with
  `cargo add -p plodo-ui rune-kit` (it is in the workspace table; give it no feature list) and report it.
- Two other agents edit other files of the SAME crate now. Write a file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch their file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository (the old app in presenter-app/ included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 704-724 (component table: your rows are
  Dropdown, Select, Switch, Button group; the lines are long), lines 764-793 (tooltips, accessible names,
  keyboard, focus ring, reduce motion) and line 700 (when the kit may be used).
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md sections 6.2, 6.3, 6.7 (measured values).
- The old components: presenter-app/src/components/VotingConfigurator.vue, ScreenSelectionDropdown.vue, and
  presenter-app/src/views/PlayingSession.vue (in the worktree).
- presenter/crates/plodo-ui/src/theme.rs (the tokens: `theme::T`, `rem()`), fonts.rs (`fonts::style(Role)`), and
  theme_tests.rs lines 195-246 (how a test mounts elements in the headless runtime and finds them by key).
- presenter/crates/plodo-core/src/app/strings.rs (the texts) and app/mod.rs lines 36-80 (`SetupDraft`: the open
  dropdown index lives in the app state, so the dropdown gets `open` as an argument).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `El::anchored`, `El::on_escape`, `El::key_layer`,
  `El::focus_group`, `El::checked`, `El::expanded`, `El::has_popup`, `El::help`, `El::focus_ring`,
  `Cx::is_reduced_motion`), examples/settings, crates/rune-kit/README.md.
  The plan's code is a sketch: where it and the Rune source differ, the source wins and you report the difference.

RULES FOR EVERY COMPONENT (the same for the three agents of this wave)
- A component is a `pub fn` that returns `rune::El`. It is generic over the state type (`S: 'static`) and takes
  plain values and handler closures (`impl Fn(&mut S, &mut Tx) + 'static`, or with one more argument such as the
  chosen index). It does not know `plodo_core::app::State`, never calls `plodo_core::app::apply`, and keeps no
  state of its own. Plain data types of plodo-core are fine.
- An icon or an emoji is an ARGUMENT of type `El` (another agent writes those elements now). In your tests pass a
  coloured box of the right size as a stand-in.
- Every colour, size, radius, shadow and duration comes from `theme::T` and `fonts::style`. A value the theme lacks:
  a private `const` in your file with a comment that starts `// OPEN:`, listed in the report.
- Every control has: a key built from a `key` argument the caller gives, a role, an accessible name, the tooltip
  that plan lines 764-793 name for it, keyboard focus, and the focus ring of plan line 789 (the switch has its
  own glow, same line). A disabled control says so to assistive technology and does not run its handler.
- Doc comment on every public item: one line that says what the argument means for the caller.

BUILD
1. dropdown.rs: the option picker's menu. Arguments: the key of the trigger element it hangs under (4 px below),
   `open`, the rows (each an `El`, one remaining emoji per row, plus its accessible name), a handler that gets
   the chosen row index, a close handler. Min width 12 rem, white, radius 4, the menu shadow, hover row fill.
   Keyboard: up and down move, Enter and Space choose, Escape closes and focus returns to the trigger; a press
   outside closes. Roles `menu` and `menuitem` (or what Rune's a11y names them).
2. select.rs: the display picker. Arguments: the labels (for example "Primary (2560x1440)"), the chosen index or
   none (then the placeholder `strings::SCREEN_PLACEHOLDER`), a chevron `El`, a handler that gets the chosen
   index. 1 px border, radius 4. Its open/closed state is the one thing that is not in the app state: use Rune's
   own way to keep it (element-local state, or the kit's `Select` restyled if it can match the look), and if Rune
   offers neither, take `open` and two handlers as arguments like the dropdown and report it. Same keyboard rule.
3. switch.rs: the small Buefy switch (track 2.75em x 1.575em, colours and thumb as plan line 715). Arguments:
   on/off, enabled, accessible name, handler. The thumb moves with the theme's short ease-out; when
   `Cx::is_reduced_motion()` is true it snaps. Space and Enter toggle. Role `switch`, checked state reported.
4. group.rs: the session-id button group: three joined buttons sharing borders. Arguments: the id text (mono,
   bold, secondary colour), a copy icon `El`, an open icon `El`, three handlers (press on the id also copies in
   the old app: check PlayingSession.vue and do what it does), tooltips `strings::SESSION_COPY_TOOLTIP` and
   `strings::SESSION_OPEN_TOOLTIP`.
5. Tests, in a `#[cfg(test)] mod tests` at the end of each file, with the headless runtime: sizes from the tokens
   (switch track, group height, dropdown min width, menu 4 px under its trigger); the dropdown is absent when
   `open` is false; keyboard: down, down, Enter chooses row 2, Escape runs the close handler; the select shows
   placeholder or label and a choice runs the handler with the index; the switch toggles by press and by Space,
   and reports checked; with reduced motion forced the thumb is at its end position in the next frame; each
   group button runs its own handler. No PNG files are written or compared in this wave.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- A measured value that 06-visual-style.md and the plan give differently: the plan wins; name both in the report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib components::dropdown
- cargo test -p plodo-ui --lib components::select
- cargo test -p plodo-ui --lib components::switch
- cargo test -p plodo-ui --lib components::group
- cargo clippy -p plodo-ui --all-targets -- -D warnings      (a warning in a file that is not yours: name the file,
  leave it)
- rustfmt --edition 2024 --check crates/plodo-ui/src/components/{dropdown,select,switch,group}.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the public functions with their full signatures (one line each: the next task
calls them); result of each acceptance command with test counts; how the select keeps its open state; whether
rune-kit was added; every difference between the plan and the Rune source; every `// OPEN:`; free disk; blockers.
Never paste other code in the report.
```

---

## T31c — components: emoji, icons, logo and illustration, sparkline, stat card (Sonnet)

```text
You are writing four UI components for the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS) that shows live emoji votes of an audience; the old app is Electron with Vue and the
Bulma CSS library, the rewrite is Rust on a GUI library named Rune. The new UI has to look like the old one, pixel
for pixel where possible. The design tokens (colours, sizes, fonts) and the image files already exist. Two other
agents write the other eight components now; later tasks use your emoji and icons in the screens and in the
full-screen "celebration" overlay. This box is Linux without a display: everything is tested with Rune's headless
runtime (it paints on the CPU).

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own four files in presenter/crates/plodo-ui/src/components/: emoji.rs, icon.rs, sparkline.rs, stat_card.rs.
  Today each holds one doc comment line. You edit nothing else: not components/mod.rs (it already declares your
  modules), not lib.rs, theme.rs, fonts.rs, not presenter/assets/ (frozen, with checksums). One exception: if Rune
  cannot decode a PNG or draw an SVG itself, add ONE crate with `cargo add -p plodo-ui <name>` and report it with
  its licence.
- Two other agents edit other files of the SAME crate now. Write a file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch their file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository (the old app in presenter-app/ included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 584-599 (emoji rendering), 704-724 (component
  table: your rows are Stat card, Sparkline, Icons, Illustration, Emoji, and the logo in the Footer row; the lines
  are long), 726-744 (what the card's numbers mean).
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md sections 5, 6.5, 7, 8, 9.2, 11.
- The old component: presenter-app/src/components/SmileyCounter.vue and Twemoji.vue (in the worktree).
- presenter/assets/: twemoji/png144/ (8 PNG, 144 px, the palette), twemoji/svg/ (10 SVG: the palette and two more
  that appear inside text), icons/solid/ (12) and icons/regular/ (heart), brand/plodo-logo.svg,
  brand/communication.svg, manifest.json.
- presenter/crates/plodo-ui/src/theme.rs (line 116: the card radius is OPEN), fonts.rs, and theme_tests.rs lines
  195-246 (how a test mounts elements in the headless runtime).
- presenter/crates/plodo-core/src/: emoji.rs (`PALETTE`), stats.rs (`Sparkline`, `Trend`, `RateHistory`),
  format.rs (count format), app/strings.rs (texts; lines 94-100: the "votes may be missing" marker).
- presenter/spikes/p3-sprites/src/lib.rs lines 1-60: how the spike embeds the PNG files and makes Rune pixels.
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `El::pixels`, `Pixels`, `Icon`, `icon(`, `Shape`,
  `LiveShape`, `gradient`), examples/shapes. The plan's code is a sketch: where it and the Rune source differ, the
  source wins and you report the difference.

RULES FOR EVERY COMPONENT (the same for the three agents of this wave)
- A component is a `pub fn` that returns `rune::El`. It takes plain values (and handler closures if it has any).
  It does not know `plodo_core::app::State`, never calls `plodo_core::app::apply`, and keeps no state of its own
  apart from decoded images that are made once and shared. Plain data types of plodo-core are fine.
- Every colour, size, radius, shadow and duration comes from `theme::T` and `fonts::style`. A value the theme lacks:
  a private `const` in your file with a comment that starts `// OPEN:`, listed in the report.
- Images are decoration unless they carry meaning: an emoji has an accessible name (its name from `PALETTE`), an
  icon inside a labelled button is hidden from assistive technology.
- Doc comment on every public item: one line that says what the argument means for the caller.

BUILD
1. emoji.rs: the eight palette PNG files embedded and decoded ONCE, shared by every use. Two public things: an
   element (`emoji(id, size_px)`, drawn from the 144 px bitmap) and an accessor that gives the decoded pixels of
   an emoji id, for the overlay task that draws up to 400 of them at 72 pt. An unknown id gives no element (the
   caller decides), never a panic. The two extra emoji that appear inside text have only SVG files: draw them
   through Rune's SVG path if it has one, else leave them out, mark `// OPEN:` and report.
2. icon.rs: the 13 Font Awesome icons as an enum and one function (`icon(which, size_px, colour)`), drawn in one
   colour from the SVG files; the logo (`logo(width_px)`, its own three colours) and the illustration
   (`illustration(width_px)`, 8 flat colours with opacity layers). If Rune cannot draw the two colour SVGs
   faithfully, say what is wrong and keep the best version: do not add files to presenter/assets/.
3. sparkline.rs: from a `plodo_core::stats::Sparkline`: 150 px wide, 2 px stroke, the horizontal gradient of the
   plan (faint at the left, solid at the right), stepped look. An empty or flat series draws a flat line, never a
   panic or a division by zero. If a gradient stroke is not possible, draw into a pixel buffer on the CPU and
   report which way you took.
4. stat_card.rs: one card per vote option: white, shadow, padding 1 rem; emoji at 3x; two centred columns "RATE"
   (value, `/m` unit, optional up arrow in the success colour or down arrow in the danger colour) and "TOTAL";
   the sparkline at the right; the "votes may be missing" marker when asked. Arguments are plain values (emoji id,
   rate, trend, total, sparkline, marker flag); numbers go through `plodo_core::format`. Corner radius: decide it
   from 06-visual-style.md section 5 and 6.5 and the screenshots in artwork/screenshots/ (worktree root), as a `const` marked `// OPEN:` with your
   reason (the owner looks at it later).
5. Tests, in a `#[cfg(test)] mod tests` at the end of each file, with the headless runtime: all eight palette ids
   give an element of the asked size and non-empty pixels, an unknown id gives none; the decoded pixels of one id
   are the same object on a second call; all 13 icons, the logo and the illustration lay out at the asked size
   (logo and illustration keep their aspect ratio: 363.58:119.34 and 256:145.5); sparkline: 150 px wide, an empty
   and a flat series do not panic; card: the box, the texts for a few values (0, 999, 9 995 → what format.rs
   gives), arrow present for up and down and absent for flat, marker text present only when asked. No PNG files
   are written or compared in this wave.

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark `// OPEN:`, report it.
- A measured value that 06-visual-style.md and the plan give differently: the plan wins; name both in the report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib components::emoji
- cargo test -p plodo-ui --lib components::icon
- cargo test -p plodo-ui --lib components::sparkline
- cargo test -p plodo-ui --lib components::stat_card
- cargo clippy -p plodo-ui --all-targets -- -D warnings      (a warning in a file that is not yours: name the file,
  leave it)
- rustfmt --edition 2024 --check crates/plodo-ui/src/components/{emoji,icon,sparkline,stat_card}.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the public functions with their full signatures (one line each: the next tasks
call them); result of each acceptance command with test counts; how SVG and the gradient stroke are drawn; the
card radius you chose and why; any crate added, with its licence; every `// OPEN:`; free disk; blockers. Never
paste other code in the report.
```

---

## T59 — `plodo-app` as a library, and one `dispatch` that carries out effects (Sonnet)

```text
You are reshaping the application crate of the plodo presenter rewrite. plodo is a tray app (an Electron app being
rewritten in Rust on a GUI library named Rune). All app logic is a pure function in the crate plodo-core:
`apply(state, intent)` changes the state and returns a list of effects ("send this to the network", "save",
"show the overlay", "copy this text", "open this URL"). The app crate exists as a shell (window, tray, single
instance), but today it throws the effects away, and it is a binary only, so test files cannot start it in
process. You change both, and you leave a prepared place for five later tasks (logging, saving, network, updates,
overlay), each of which will fill ONE file. This box is Linux without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/ (the whole crate, its Cargo.toml included) and nothing else. Do not edit
  presenter/Cargo.toml. No Rune feature list in your manifest (the one for `rune-update` that is there stays).
  Do NOT add `plodo-ui` or `plodo-api` as a dependency: three agents rewrite plodo-ui now, and the network comes
  with a later task.
- Three other agents work in the crate plodo-ui now. Your crate does not depend on theirs; if cargo still fails on
  their files or on a locked Cargo.lock, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app`, `cargo clippy -p plodo-app --all-targets`, `cargo run -p plodo-app -- --list-scenes`,
  `cargo fmt -p plodo-app`, and ONE try of `cargo check -p plodo-app --target x86_64-pc-windows-gnu`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- presenter/crates/plodo-app/src/: main.rs (327 lines: the shell and its tests), win.rs, tray.rs, scenes.rs,
  view.rs, the five one-line files persist.rs, log.rs, net.rs, update.rs, overlay_wire.rs, and tests/cli.rs.
- presenter/crates/plodo-core/src/app/mod.rs lines 170-290: `Intent`, `AppEffect`, `OverlayCmd`, `apply`.
  presenter/crates/plodo-core/src/channel.rs: `build_channel`, `Channel::identity`.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 392-436 (state and the path of one vote) and
  324-337 (the UI thread never blocks; background work comes back through `AppHandle::update`).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `Tx::copy`, `Tx::open_url`, `AppHandle::update`,
  `App::recover_panics`, `App::on_panic`, `headless_runtime`), examples/background/src/main.rs.

BUILD
1. Library plus thin binary. `src/lib.rs` declares the modules as `pub mod`; `src/main.rs` shrinks to a call of
   `plodo_app::run()`. Everything that is in main.rs today moves to a new `src/app.rs` (the constants, `build_app`,
   the tray start, the `main` body as `run`), with its tests. The binary is still named `plodo`;
   `plodo --list-scenes` and tests/cli.rs behave as before. `build_app()` and the content size are public, so
   that a test file under tests/ can start the app with the headless runtime.
2. `src/effects.rs` with `pub fn dispatch(s: &mut State, intent: Intent, tx: &mut Tx)`. EXACTLY this signature: a
   later task hands this function to the screens as a plain `fn` pointer. It calls `apply` and carries out every
   effect, in order:
   - `CopyText` and `OpenUrl`: done here with the `Tx` (a URL that is not http or https is refused and reported
     to the log function below, never opened).
   - the others go to a handler registered per GROUP: network (`Net`, `StartRetryTimer`, `CancelRetryTimer`),
     overlay (`Overlay`), saving (`SavePrefs`, `SaveSession`). A handler gets the effect, read access to the
     state after the change, and the `Tx`. One handler per group; a second registration replaces the first.
   - a group without a handler: the effect is counted and kept in a small bounded list that a test can read, and
     nothing else happens. `dispatch` never panics and never blocks.
   Handlers run on the UI thread only, so the registry may be thread-local; say in a doc comment which thread may
   register. Every place that changes the state today (the tray handlers, the display hooks, `on_ready`) goes
   through `dispatch`.
3. The prepared place for the five later tasks. In each of log.rs, persist.rs, net.rs, update.rs, overlay_wire.rs
   write `pub fn install(ctx: &Install)` with an empty body and a doc comment "filled in by a later task";
   `Install` (in app.rs or effects.rs) carries what they will need: the `AppHandle<State>`, the data folder, and
   whether this is a headless tooling run. `run()` calls the five in this order: log, persist, net, update,
   overlay_wire, after the app handle exists and before the event loop starts. log.rs gets two more empty
   functions that app.rs already calls: `init_early()` (first line of `run`) and
   `configure(app: App<State>) -> App<State>` (called inside `build_app`; the later task adds panic recovery
   there). With this, the later tasks never edit app.rs.
4. win.rs (Windows only, not compiled here): delete the local `build_channel` and take the channel from
   `plodo_core::channel::build_channel(env!("CARGO_PKG_VERSION")).identity()`. Leave the two other `// OPEN:`
   notes of that file as they are.
5. Tests (in the library, with the headless runtime where a `Tx` is needed): the tests of main.rs still pass after
   the move; for each of the three groups a registered test handler receives the right effect (for example:
   choose one emoji, `Intent::Start` → the network handler gets the create command; `Intent::SetCelebrate(true)`
   → the saving handler gets `SavePrefs`, and the overlay handler what `apply` returns for it); without a handler
   the effect is in the unhandled list and nothing panics; `CopyText` and `OpenUrl` are carried out as far as the
   headless runtime lets a test see it (say how far); a non-http URL is refused; the five `install` functions
   are called once each, in order (count them with a test hook, or test the order function directly).

IF IN DOUBT
- A Rune call that does not exist at this rev: use what the source offers, mark it `// OPEN:` and report it.
- Do not improve the shell beyond the five points: the three differences from the plan that are noted in main.rs
  (tray created before `run`, origin computed inside `update`, the static handle for `on_reopen`) stay as they are.
- The Windows check may fail outside your crate: report its first error line and leave it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app
- cargo run -p plodo-app -- --list-scenes        (six names)
- cargo clippy -p plodo-app --all-targets -- -D warnings && cargo fmt -p plodo-app -- --check
- cargo tree -p plodo-app -e normal | grep -c -E 'plodo-ui|plodo-api'        (prints 0)
- cargo check -p plodo-app --target x86_64-pc-windows-gnu        (one try: pass, or the first error line)
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); the signatures of `dispatch`, of the registration
function, of `Install` and of the seven prepared functions; result of each acceptance command with test counts;
how far copy and open-URL can be seen in a headless test; every `// OPEN:`; target size and free disk; blockers.
Never paste other code in the report.
```

---

# Wave 10b (dispatch only after 10a is reviewed and `cargo xtask ci` passes; cleaned, warmed target, 17 GB or more free)

## T32 — the three screens: Setup, Session, Settings (Sonnet)

```text
You are writing the three screens of the plodo presenter rewrite. plodo is a small tray app (window 382x674 on
Windows, 400x715 on macOS) with which a speaker starts a feedback session and watches live emoji votes; the old
app is Electron with Vue, the rewrite is Rust on a GUI library named Rune. The app state and every rule ("what
happens when the user presses X") already exist as pure code in the crate plodo-core; the twelve UI components
(tab bar, buttons, dropdown, switch, stat card, ...) were written in the wave before yours. You put them together.
The screens must look like the old ones and carry the old texts word for word. This box is Linux without a
display: everything is tested with Rune's headless runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own presenter/crates/plodo-ui/src/screens/ (mod.rs, setup.rs, session.rs, settings.rs; you may add files in
  that folder). You edit nothing else: not the components (a fault there is reported, with the file and what is
  wrong, and worked around in your screen), not lib.rs, theme.rs, fonts.rs, Cargo.toml, not plodo-core.
- Another agent edits src/overlay.rs of the SAME crate now. Write a file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch that file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository (the old app in presenter-app/ included), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 746-757 (the screens, element by element; the
  lines are long) and 764-793 (tooltips, accessible names, keyboard order, focus).
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md sections 4, 6.7, 6.8, 6.9 (spacing and the measured
  layout).
- The old screens, in the worktree: presenter-app/src/views/MainLayout.vue, SetupScreen.vue, PlayingSession.vue,
  SettingsScreen.vue and presenter-app/src/components/*.vue.
- presenter/crates/plodo-ui/src/components/*.rs: read the signature and doc comment of every public function.
- presenter/crates/plodo-core/src/app/: mod.rs (`State`, `SetupDraft`, `Intent`, `apply`), strings.rs (every text;
  the ones marked `// OPEN:` have no source in the old app), display.rs (`labels`), overlay.rs (`OverlayStatus`
  and its reason text); machine.rs (`Pill`, `Notice`, the session's options and counts); stats.rs.
- presenter/crates/plodo-app/src/scenes.rs: how the six named poses of the state are made from intents (your
  tests make the same poses; you cannot import that crate).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search `scroll`, `El::href`, `El::focus_group`,
  `El::default_button`), examples/settings.

BUILD
1. screens/mod.rs: `pub type Dispatch = fn(&mut State, Intent, &mut Tx);` and
   `pub fn root(s: &State, cx: &mut Cx<State>, dispatch: Dispatch) -> El`: the common shell (tab bar at the top
   with 1 rem above it, scrollable content with 1 rem padding, footer with logo and status pill) and the screen
   for `s.route`. EVERY state change goes through `dispatch(state, intent, tx)` inside a handler; a screen never
   calls `plodo_core::app::apply` itself and never opens a URL or the clipboard itself, with one exception:
   plain external links (PayPal, the site, GitHub) may use Rune's link element. The app passes its own dispatch
   later; your tests pass one that records the intent and then calls `apply`.
2. setup.rs: illustration, title, subtitle, the row of three option slots and the reset button (only when at
   least one is chosen), the dropdown of the open slot with the not-yet-chosen emoji, "Start session" (disabled
   until `can_start`), the two footer lines with their links. An empty slot opens the dropdown; a chosen slot
   pressed is unselected.
3. session.rs: the session-id row with the button group (copy, open the join page), the hairline, the display
   row with the select, the celebration row with the switch (and, when the overlay status is not Ok, the reason
   text from plodo-core), "End session", one stat card per option 0.8 rem apart, the "votes may be missing"
   marker where plodo-core says so. The tab shows the id tag. `Intent::EndSession` needs the time: take the
   system clock in the handler.
4. settings.rs: the four headings and their content as plan line 754: display select, the support text with the
   "Open issue" button, About, Get involved with the inline emoji and the link, and the attributions (Twemoji,
   Font Awesome, the two fonts: wording from presenter/THIRD_PARTY_NOTICES.md, marked `// OPEN:` because the old
   app has no such text).
5. The notice line (`State::notice()`): where the old app showed nothing, the plan adds one user-visible error
   line; show it above the content with a way to dismiss it (`Intent::DismissNotice`), announced to assistive
   technology as a live region.
6. Tests, in a `#[cfg(test)] mod tests` (in mod.rs or a file tests.rs beside it), headless, at BOTH content sizes
   (382x674 and 400x715): for the six poses of scenes.rs the expected elements are present and nothing is wider
   than the window; a flow by presses: open slot 1, choose an emoji, the slot shows it, press it again and it is
   empty, choose again, Start → the recorded intents are exactly the expected ones; copy, open, switch, display
   choice, reconnect, End and both tabs each record their intent; one flow with the keyboard only (Tab, arrows,
   Enter, Escape) from an empty Setup to `Intent::Start`; the strings: every text a screen shows is the constant
   of strings.rs, and every such constant that is not marked `// OPEN:` there is found word for word in the Vue
   files (read them at test time, path from `CARGO_MANIFEST_DIR`); if plodo-core already has that second test,
   do not repeat it and say so. No PNG files are written or compared.

IF IN DOUBT
- A component that lacks an argument you need: do not change it; build the missing piece in your screen from
  plain elements, mark `// OPEN:`, and report the component and the argument.
- Layout values that the plan and 06-visual-style.md give differently: the plan wins; name both in the report.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib screens
- cargo clippy -p plodo-ui --all-targets -- -D warnings      (a warning in a file that is not yours: name the file,
  leave it)
- rustfmt --edition 2024 --check crates/plodo-ui/src/screens/*.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); the signature of `root` and of `Dispatch`; result of
each acceptance command with test counts; every component fault or missing argument (file, one line each); every
text that is not from the old app; every `// OPEN:`; free disk; blockers. Never paste other code in the report.
```

---

## T36 — the celebration overlay: view and frame loop (Sonnet)

```text
You are writing the "celebration" view of the plodo presenter rewrite. plodo is a tray app for speakers: when
someone in the audience votes with an emoji, that emoji floats up over the speaker's slides in a transparent,
click-through, full-screen window. The old app (Electron) animated this with a JavaScript loop; the rewrite is
Rust on a GUI library named Rune. The motion itself is already written as a pure, tested model in the crate
plodo-core (where each particle is at time t). Your task is the Rune side: one element per live particle, moved
every frame without rebuilding the view, and a frame loop that stops when nothing is on screen. A small test
program ("spike") did the same thing in the batch before: it is your model. The window itself (transparency,
which display) is a later task. This box is Linux without a display: everything is tested with Rune's headless
runtime.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own presenter/crates/plodo-ui/src/overlay.rs (one doc comment line today) and a new folder
  presenter/crates/plodo-ui/src/overlay/ for child modules (tests). You edit nothing else: not lib.rs (it already
  declares `pub mod overlay`), not the components, theme.rs, fonts.rs, Cargo.toml, not plodo-core.
- Another agent edits src/screens/ of the SAME crate now. Write a file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch that file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-ui`,
  `cargo test -p plodo-ui --lib <filter>`, `cargo clippy -p plodo-ui --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package. Before the first
  cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 513-582 (requirements, the model, rendering in
  Rune: the code there is a sketch), 584-599 (emoji), 790 (the overlay and accessibility).
- presenter/crates/plodo-core/src/particles.rs: `Particle`, `Pose`, `pose()`, `Particles` (spawn, cull, cap,
  `poses`), `Rng`, `DEFAULT_CAP`, `CPU_PAINTER_CAP`. You use it; you do not change it.
- presenter/spikes/p3-sprites/src/lib.rs: the same technique as a spike (state, `view`, `poll`, and from line 210
  its headless tests: positions equal `pose()`, no wake armed when empty). Take the call shapes from it; its
  `// OPEN:` notes say what Rune really offers.
- presenter/crates/plodo-ui/src/components/emoji.rs: the accessor that gives the decoded pixels of an emoji id
  (written in the wave before yours).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md lines 454, 462, 802, 1756 (`El::live_offset`,
  `El::live_scale`, `El::pixels`, `Tx::wake_after`), search `Live`, `El::pin`, `El::a11y_hidden`, `El::inert`;
  examples/overlay/src/main.rs, examples/live-values; crates/rune-host/src/overlay/configured.rs lines 390-410
  (what the return value of `poll` means).

BUILD
1. The overlay's own state, `Celebration`: the particle model of plodo-core, the `Live` values of each particle,
   the clock, the size of the surface in points, the seeded random source. Public functions (names are yours,
   doc comment on each): create (size, seed); spawn one particle for an emoji id (unknown id: nothing happens;
   it arms the first frame); set the size; set the cap (the model's default, or the CPU painter's lower one);
   clear; the number of live particles.
2. `pub fn view(c: &Celebration, cx: &mut Cx<Celebration>) -> El`: a transparent root that fills the surface (no
   fill colour), one 72 pt element per live particle, each with a stable key, drawn from the shared pixels and
   bound to its `Live` offset and scale. Nothing in it is focusable, hit-testable or in the accessibility tree.
3. `pub fn poll(c: &mut Celebration, t: f64, tx: &mut Tx) -> bool`: culls, sets every `Live` value from `pose()`,
   asks for the next frame with `wake_after` ONLY while particles are alive, and returns true only when a
   particle was added or removed (true means "the view must be rebuilt", not "another frame is due").
4. Tests in src/overlay/tests.rs (declared from overlay.rs under `#[cfg(test)]`), with the headless runtime and a
   fixed seed:
   - trace: spawn several particles, run 300 frames at 60 per second, and in every frame the drawn rectangle of
     every particle equals `pose()` at that frame's time (position within 0.5 pt, size from the scale); a
     particle whose pose is gone has no element;
   - idle: with no particles no wake is armed and no frame is asked for; one spawn arms one; after the last
     particle is culled nothing is armed again (bug B5: the old app looped for ever);
   - the view is rebuilt only when a particle is added or removed, not per frame (if the runtime lets a test
     count commits; if not, say so);
   - cap: spawning past the cap keeps the count at the cap, by the model's rule;
   - unknown emoji id: no particle, no panic;
   - the root has no accessible nodes and nothing focusable.
   Give the trace test a name that starts `overlay_trace_` and the idle test one that starts `b5_overlay_`.
5. Not in this task: reduced motion (a later task edits this file for it), the window and its display, wiring to
   votes, any PNG contact sheet.

IF IN DOUBT
- Where the plan's sketch and the spike differ, the spike wins (it compiled against this Rune); where the spike
  and the Rune source differ, the source wins. Report each difference in one line.
- If the headless runtime cannot report a drawn rectangle that includes the `Live` offset, test the `Live` values
  against `pose()` instead and say so.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui --lib overlay
- for i in 1 2 3; do cargo test -p plodo-ui --lib overlay || break; done      (the same result three times)
- cargo clippy -p plodo-ui --all-targets -- -D warnings      (a warning in a file that is not yours: name the file,
  leave it)
- rustfmt --edition 2024 --check crates/plodo-ui/src/overlay.rs crates/plodo-ui/src/overlay/*.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); the public items with their signatures; result of
each acceptance command with test counts; what the trace test compares (drawn rectangles or `Live` values) and
its tolerance; whether view rebuilds could be counted; every difference between plan, spike and Rune source;
every `// OPEN:`; free disk; blockers. Never paste other code in the report.
```

---

## T41 — saving and restoring: preferences on disk, the token in the OS credential store (Sonnet)

```text
You are writing the persistence module of the plodo presenter rewrite. plodo is a tray app (an Electron app being
rewritten in Rust on a GUI library named Rune). A user's choices (show the celebration or not, on which display)
and a running session must survive a restart; the session's secret token must be kept in the operating system's
credential store (Keychain, Credential Manager) and never in a file. WHAT is saved and how it is parsed already
exists as pure, tested code in the crate plodo-core, with a trait for the credential store and fakes for tests.
Your task is the app side: Rune's preferences file and credential store behind that code, the two "save" effects
of the app, and the restore at start. This box is Linux without a display and without a credential service.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own ONE file: presenter/crates/plodo-app/src/persist.rs. Today it holds a doc comment and an empty
  `pub fn install(ctx: &Install)` that the app already calls at start (after the logging module's, before the
  network module's). You edit nothing else: not app.rs, effects.rs, lib.rs, not plodo-core. A dependency you
  need (for example `serde_json`): `cargo add -p plodo-app <name>` (it takes the workspace's version), reported.
- Another agent edits src/log.rs of the SAME crate now. Write the file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch that file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp:
  test folders are made under /srv/dev/tmp and removed by the test.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib <filter>`, `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package or target. Before
  the first cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 318-322 (preferences and secrets).
- presenter/crates/plodo-core/src/persist.rs: `Prefs`, `parse_prefs`, `write_prefs`, the trait `CredentialStore`,
  `MemoryStore`, `FileStoreFake`, `save_session`, `clear_session`, `restore_session`. You use it; you do not
  change it. The saved options are `{emoji, count}` (decided; reword nothing).
- presenter/crates/plodo-core/src/app/mod.rs: `State` (celebrate, `preferred_display()`, `session()`),
  `Intent::Restore(Restored)`, the effects `SavePrefs` and `SaveSession`.
- presenter/crates/plodo-app/src/effects.rs and app.rs (written in the wave before yours): `dispatch`, how a
  handler is registered for the saving group, what `Install` carries.
- Rune, in /srv/dev/repos/rune-src: crates/rune-core/src/prefs.rs (`Prefs::open`, atomic writes, `RUNE_PREFS_DIR`),
  docs/api-index.md (search `credentials`, `Credentials::system`, `task::spawn`).

BUILD
1. The preferences file through Rune's prefs with the app id "io.plodo.presenter", holding the schema of
   plodo-core (one source of truth: go through `parse_prefs` and `write_prefs` if Rune's API lets you store that
   text, else map key by key and report it). A file that cannot be read or parsed gives the defaults and one log
   line, never an error to the user.
2. `CredentialStore` implemented over Rune's credentials. If the system store is not there (this box, Linux
   without a secret service), fall back to memory: the session then cannot be resumed after a restart, and the
   user sees no error (plan line 322).
3. `install`: (a) read the preferences and the session with its token and hand them to the app as ONE
   `Intent::Restore` through `dispatch` (an expired token is dropped by plodo-core's rule; nothing saved: no
   intent, or an empty one, as plodo-core expects); (b) register the handler of the saving group: `SavePrefs`
   writes celebrate and the display choice, `SaveSession` writes the session and the token, or clears both when
   the state has no session. In a headless tooling run (`Install` says so) nothing is read and nothing written.
4. Writes never block the UI thread: the handler takes what it needs from the state and hands it to a worker
   (Rune's task helper or a thread with a channel). A vote produces a `SaveSession` each time: the newest state
   wins and at most one session write happens per second; a `pub fn flush()` writes what is pending (the app
   calls it at quit later).
5. Tests in a `#[cfg(test)] mod tests` in the file, with the preferences folder redirected to a fresh folder
   under /srv/dev/tmp (the environment variable is process-wide: serialise those tests with a lock, or use an
   API that takes the folder): celebrate and display round trip (name the test `f8_...`); a session with its
   token survives a "restart" through `FileStoreFake` and an expired one is dropped (`f14_...`); the token text
   is not in the preferences file after a save (`b13_...`: read the file); a corrupt file gives defaults; ten
   quick `SaveSession` give one or two writes and `flush` writes the last state; the system store on this box:
   one test that accepts "unavailable" and shows the memory fallback works.

IF IN DOUBT
- Not in this task: the old Electron app's settings file (its location is unknown), the window position. If you
  meet them, leave a `// OPEN:` line and go on.
- A Rune call that does not exist at this rev: use what the source offers, mark it `// OPEN:` and report it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib persist
- for i in 1 2 3; do cargo test -p plodo-app --lib persist || break; done      (the same result three times)
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name the
  file, leave it)
- rustfmt --edition 2024 --check crates/plodo-app/src/persist.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the public items with their signatures; result of each acceptance command with
test counts; how the preferences text is stored in Rune's prefs; what the system credential store answered on
this box; any dependency added; every `// OPEN:`; free disk; blockers. Never paste other code in the report.
```

---

## T43 — logging to a file, and what happens after a panic (Sonnet)

```text
You are writing the logging module of the plodo presenter rewrite. plodo is a tray app (an Electron app being
rewritten in Rust on a GUI library named Rune). It runs for hours next to a presentation with no console, so what
goes wrong must end up in a log file that a user can attach to a bug report, and a panic in a handler must not
take the app down silently. The old app had file logging and a dead "report an error" dialog; the plan keeps the
logging and replaces the dialog by Rune's panic recovery plus the existing "Open issue" link. This box is Linux
without a display.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own presenter/crates/plodo-app/src/log.rs. Today it holds a doc comment and three empty functions that
  the app already calls: `init_early()` (first thing at start), `configure(app) -> app` (while the app is built)
  and `install(ctx: &Install)` (once the app handle exists). Keep their signatures. You also own ONE line in
  src/win.rs: the `// OPEN:` in `after_successful_install` that says the log task writes the loop breaker's report
  to the log (that file is Windows-only and is not compiled here: keep the change to that one statement).
  You edit nothing else: not app.rs, effects.rs, lib.rs. A dependency you need: first look whether Rune already
  brings it (its `rune-log` crate, or a re-export); if not, `cargo add -p plodo-app <name>`, reported with its
  licence.
- Another agent edits src/persist.rs of the SAME crate now. Write the file completely, then save it, so that the
  crate compiles after every save. If cargo fails in a file that is not yours, wait 60 s and retry (up to 10
  times); do not touch that file.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp:
  test folders are made under /srv/dev/tmp and removed by the test.
- DISK RULE. The target dir is shared and already warm. Allowed: `cargo check -p plodo-app`,
  `cargo test -p plodo-app --lib <filter>`, `cargo clippy -p plodo-app --all-targets`, `rustfmt`. Not allowed:
  `--workspace`, `cargo xtask ci`, `--release`, `cargo doc`, `cargo clean`, any other package or target. Before
  the first cargo command run `df -h /srv/dev | tail -1`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md line 120 (row F15; the line is long).
- presenter/crates/plodo-app/src/app.rs and effects.rs (written in the wave before yours): where your three
  functions are called, what `Install` carries (the data folder, the headless flag), and the places that print to
  stderr today.
- The old app's logging: search `log` in presenter-app/src/background.js (in the worktree) for what it wrote and
  where.
- Rune, in /srv/dev/repos/rune-src: crates/rune-log/ (README or lib.rs), docs/api-index.md (search
  `App::recover_panics`, `App::on_panic`).

BUILD
1. A log file `plodo.log` in a `logs` folder under the app's data folder; in tests the folder is given, never the
   real one. Lines carry a UTC time, a level and a message. The file is kept small: when it passes 1 MB it is
   renamed to `plodo.log.1` (replacing an older one) and a new file starts (the sizes are ours: mark `// OPEN:`).
   If the folder cannot be made or written, logging goes to stderr and the app runs on.
2. Three public functions for the other modules: info, warn, error (a message each; or macros, if you take the
   `log` facade and Rune already has it). Before `init_early` has run, or in a headless tooling run, they write
   to stderr only and never touch the disk.
3. Secrets never reach the file: a function that masks anything shaped like a session token (three base64url
   parts joined by dots) is applied to every message, and has its own tests.
4. Panics: `init_early` sets a panic hook that writes the message and the place to the log (and then calls the
   previous hook); `configure` switches on Rune's panic recovery for handlers, so that a panic in one handler
   leaves the app running. What the USER sees after a recovered panic is not decided: do the least that Rune
   offers by default, mark `// OPEN:` and say in the report what Rune offers (the plan only says: plus a "Report
   issue" link, which the Settings screen has).
5. `install` writes one start line: app version, operating system, the build's channel from
   `plodo_core::channel`. Nothing about the session.
6. Tests in a `#[cfg(test)] mod tests` in the file, with a fresh folder under /srv/dev/tmp: a line is written
   with its level; rotation at the size limit; an unwritable folder does not panic; a message that contains a
   token is masked in the file (name it `b13_log_...`); the panic hook writes the panic message (run the panic in
   a thread and join it; restore the hook after the test); a headless tooling run writes no file.

IF IN DOUBT
- Do not replace the `eprintln!` calls in app.rs (not your file): count them and name them in the report.
- A Rune call that does not exist at this rev: use what the source offers, mark it `// OPEN:` and report it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-app --lib log
- for i in 1 2 3; do cargo test -p plodo-app --lib log || break; done      (the same result three times)
- cargo clippy -p plodo-app --all-targets -- -D warnings      (a warning in a file that is not yours: name the
  file, leave it)
- rustfmt --edition 2024 --check crates/plodo-app/src/log.rs
- df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: the public items with their signatures; result of each acceptance command with
test counts; which logging crate is used and where it comes from; what Rune offers after a recovered panic; the
stderr prints left in app.rs; that the win.rs line was changed but not compiled; every `// OPEN:`; free disk;
blockers. Never paste other code in the report.
```
