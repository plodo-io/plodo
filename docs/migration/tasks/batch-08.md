# Batch 08 — two waves: 08a (the four gate spikes) and 08b (UI foundation, app shell, update manifest, marker rule)

Backlog: `../PROGRESS.md`. Queue: `queue.md` (08a = its batch 08, 08b = its batch 09; PROGRESS.md D16, D22–D24). Send each
fenced brief below as it is; each one is complete on its own. Written 2026-12-20 after batch 06 (waves 06a and 06b done;
`cargo xtask ci` passes). `/srv/dev` has 21 GB free (93 % used).

**Rune in this batch.** Every task of 08a compiles Rune in `presenter/spikes/target`; T30 and T40 of 08b compile it in
`presenter/target`. T52 and T57 are Rune-free.
**Disk plan (D24).** The floor is 15 GB free on `/srv/dev` before each wave (`df -h /srv/dev`, PM).

| step | what | expected | free after |
|---|---|---|---|
| now | — | — | 21 GB |
| wave 08a | `spikes/target`: four `cargo check`, ONE Rune debug build shared by T26 (`cargo test`), T24 (one snap) and T27 (lib test) | +6 GB at most | 15 GB |
| PM, after 08a | `cargo clean` in `presenter/spikes` (sources and evidence are outside `target/`) | −6 GB | 21 GB |
| PM, before 08b | `cargo clean` in `presenter/` (target is 5.5 GB of old test binaries; a Rune-free rebuild is 1.6 GB and comes with the wave) | −5.5 GB | 26 GB |
| wave 08b | `presenter/target` with Rune: check, clippy, one debug build, tests | +10 GB at most | 16 GB |

Only plodo's own folders are cleaned: `presenter/spikes/target`, `presenter/target`, and if still short
`presenter/spikes/electron-baseline/node_modules` (0.2 GB, `npm ci` restores it), `/srv/dev/tmp/plodo-api-build`
(42 MB) and `/srv/dev/cache/{dotnet,dotnet-home,nuget}` (1.4 GB, `contract/env.sh` restores them). Nothing else on
the disk is touched. **After 08b the disk is at the floor**: batches 10 and 11 add test binaries that link Rune (about
3–5 GB), so the owner has to free space that is not plodo's before batch 10 (Owner review 31 and 53), or the PM
dispatches batch 10 below the floor on the owner's word.

| wave | task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|---|
| 08a | T24 | Sonnet | SPK-P1 | `presenter/spikes/p1-overlay/` |
| 08a | T25 | Sonnet | SPK-P2 | `presenter/spikes/p2-shell/` |
| 08a | T26 | Sonnet | SPK-P3 | `presenter/spikes/p3-sprites/`, `presenter/spikes/frame-check/` |
| 08a | T27 | Sonnet | SPK-P4, R5-2, R5-3, FX-scheme, PKG-loop-win (try) | `presenter/spikes/p4-update/` |
| 08b | T30 | Sonnet | UI-theme | `presenter/crates/plodo-ui/` (new crate) |
| 08b | T40 | Sonnet | APP-main, UI-titlebar, FX-hide, FX-single, FX-anchor (shell half), F11 (menu model), B17 | `presenter/crates/plodo-app/` (new crate) |
| 08b | T52 | Sonnet | PKG-manifest, PKG-channel, R5-4, S5a-beta (here half) | `presenter/xtask/src/manifest.rs`, `presenter/xtask/Cargo.toml`, one help line in `xtask/src/main.rs`, `presenter/crates/plodo-core/src/channel.rs` and its `pub mod` line in `lib.rs` |
| 08b | T57 | Sonnet | B19-idle, R10 (marker half) | `presenter/crates/plodo-core/src/machine.rs`, `presenter/crates/plodo-api/src/driver.rs`, `presenter/crates/plodo-api/tests/soak.rs` |

## Who has what

- **Frozen in both waves:** `presenter/Cargo.toml`, `presenter/spikes/Cargo.toml`, `deny.toml`, both
  `rust-toolchain.toml`, `presenter/assets/`, `presenter/contract/`, `.github/`. `Cargo.lock` changes through cargo only.
- **08a.** One member crate per task (T26 has two). A dependency is added with `cargo add -p <member>` run in
  `presenter/spikes`; when two agents hit `Cargo.lock` at once the second waits and retries. Rune is taken as
  `rune.workspace = true` with default features by every member, so all four share one build of it.
- **08b.** The PM enabled the Rune lines of `presenter/Cargo.toml` on 2026-12-20 (D23): T30 and T40 write
  `rune.workspace = true` and add no Rune feature in their own manifest. One exception: `rune-update` is used by
  `plodo-app` alone, so T40 may give it features in `plodo-app/Cargo.toml`. `plodo-app` does not depend on `plodo-ui`
  in this wave (the PM adds that line afterwards). `plodo-core` is shared file by file: T57 has `machine.rs`, T52 has
  `channel.rs` and the one line in `lib.rs`. `xtask`: T52 alone.
- `presenter/target` and `presenter/spikes/target` are shared; cargo serialises access. `PROGRESS.md`, `tasks/`: PM only.
- The Rune source at the pinned rev is at `/srv/dev/repos/rune-src` (read-only checkout; `docs/api-index.md`,
  `examples/`). It is the only authority for Rune's API: the plan's code is a sketch written from reading it.

## Between the waves and after the batch

- **After 08a, before 08b (short check, D16):** in `presenter/spikes`: `cargo check --workspace` and
  `cargo test -p frame-check`; read the four reports; copy every Rune defect into `09-spike-results.md` "Defects";
  commit (when the owner has said so, see PROGRESS.md "Not committed yet"); `cargo clean` in `presenter/spikes`; `cargo clean` in
  `presenter/`; `df -h /srv/dev` (floor 15 GB).
- **After 08b (full round):** add `plodo-ui` and `plodo-app` to `[workspace.dependencies]` and `plodo-ui` to
  `plodo-app`; `cargo xtask ci && cargo xtask bug-table`; `cargo run -p plodo-app -- --list-scenes`;
  `for i in 1 2 3 4 5; do cargo test -p plodo-api --test soak --test driver || break; done`; if
  `cargo deny check licenses` fails on a licence of a Rune crate, decide it (D4 is the model) and record it;
  check that the `hashFiles('presenter/crates/plodo-app/Cargo.toml')` guards of `presenter-ci.yml` do not now switch on
  steps whose tests come only with T33, T34 and T36 (fix by a small T16b brief if they do); `du -sh presenter/target`,
  `df -h /srv/dev`; read every `OPEN:` and `INFERRED:`; update PROGRESS.md and `queue.md`; write `batch-10.md`.

---

# Wave 08a (dispatch with 15 GB or more free)

## T24 — P1 spike: the celebration overlay window (Sonnet)

```text
You are writing a small test program ("spike") for the plodo presenter rewrite. plodo is a tray app whose
"celebration" is a transparent, click-through, always-on-top, full-screen window that shows floating emoji above a
running slideshow. The old app is Electron; the rewrite uses a Rust GUI library named Rune. A person will later run
your spike on a real Mac and a real Windows PC and judge it by a checklist (items P1.1 to P1.7). This box is Linux
without a display: here the program only has to compile and, if possible, paint one headless picture.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). The spikes are one Cargo workspace:
  /srv/dev/worktrees/plodo/slot-1/presenter/spikes. Run every cargo command there, always with `-p p1-overlay`.
- You own presenter/spikes/p1-overlay/ and nothing else. Do not edit presenter/spikes/Cargo.toml (the Rune pin is
  there: use `rune.workspace = true`, default features). Add a dependency with `cargo add -p p1-overlay`.
- Three other agents write the other members now. If cargo fails on THEIR crate or on a locked Cargo.lock, wait
  60 s and retry (up to 10 times). That is why you never use `--workspace`.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: `cargo check` and `cargo clippy` are free. You may run ONE debug build (`cargo run -p p1-overlay --
  ...`, step 6). No `cargo test` that needs Rune, no `--release`. Before the first cargo command run
  `df -h /srv/dev`: under 12 GB free, do not build, only check, and say so in the report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 284-316 (overlay and displays; the lines are
  long) and line 979 (the P1 row of the gate table: the seven criteria).
- /home/lars/Repos/plodo/docs/migration/gate-runbook.md: the P1 section (search "P1."): what the operator does.
- Rune, in /srv/dev/repos/rune-src: examples/overlay/src/main.rs, examples/background/src/main.rs,
  crates/rune-host/src/overlay/options.rs, overlay/handle.rs, and docs/api-index.md (search "Overlay").
  The plan's code is a sketch: where it and the Rune source differ, the source wins and you report the difference.
- presenter/spikes/rune-linux-check/src/main.rs: a spike that compiles and paints headless on this box.

BUILD
1. A program with an ordinary small control window and one overlay made with `App::overlay`: placement full screen,
   no input (every click passes through), no keys (never takes focus), the highest level offered, not excluded from
   screen capture, on a chosen display.
2. The overlay draws six fixed coloured squares of 72 px with a letter each (corners, centre, one off-centre), on a
   fully transparent background. No image files, no animation.
3. The control window lets the operator do everything the checklist needs without a terminal: show and hide the
   overlay; pick the display from the list of displays (re-read on a display change); "re-assert topmost" three
   ways, one button each, in the order of plan line 979 item 7 (hide then show; the macOS level call; the raw
   handle if Rune gives one. A way that does not exist at this rev: leave the button out and say so in the report).
4. Command-line flags for the same: `--display <index>`, `--show` (overlay visible from the start).
5. At start and at every change the program prints and appends to `p1-report.txt` in the current folder: OS, the
   display list (name, position, size, scale, primary), the chosen display, and what the overlay's `capabilities()`
   says, one line per capability (criterion P1.6 asks the operator to copy this next to what they see).
6. Headless, one try: `cargo run -p p1-overlay -- --list-windows`, then a `--snap` of each window Rune lists into
   p1-overlay/evidence/. If the overlay cannot be painted headless, keep the control window's picture and report
   the message in one line. Do not look for another way.
7. p1-overlay/README.md for the operator, at most 40 lines: how to build on macOS and Windows, the flags, and for
   each of P1.1 to P1.7 the button or flag to use. No pass rules: those are in the runbook.

IF IN DOUBT
- A Rune call of the plan that does not exist: use what the source offers for the same purpose, mark the place
  `// OPEN:` and report it. Code for macOS or Windows only goes behind `cfg` and is NOT compiled here: keep it
  short, copy the call shape from the Rune source, and list every such block in the report as "not compiled".
- No `unsafe`. If a criterion can only be served with unsafe code (raw handle), leave it out and report it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter/spikes)
- cargo check -p p1-overlay
- cargo clippy -p p1-overlay -- -D warnings && cargo fmt -p p1-overlay -- --check
- ls p1-overlay/evidence        (the pictures of step 6, or the reason there are none)
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); result of each acceptance command; which criteria
P1.1-P1.7 the spike serves and which it cannot; every difference between the plan's sketch and the Rune source
(one line each, with the source file); every `cfg` block that was not compiled; every OPEN point; whether you
built; target size and free disk; blockers. Never paste code in the report.
```

---

## T25 — P2 spike: tray, hide-to-tray, single instance (Sonnet)

```text
You are writing a small test program ("spike") for the plodo presenter rewrite. plodo is a tray app: an icon in
the Windows notification area or the macOS menu bar, a small window that opens next to the icon, closing the
window only hides it. The old app is Electron; the rewrite uses a Rust GUI library named Rune. A person will later
run your spike on a real Mac and a real Windows PC and judge it by a checklist (items P2.1 to P2.5). This box is
Linux without a display: here the program only has to compile.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). The spikes are one Cargo workspace:
  /srv/dev/worktrees/plodo/slot-1/presenter/spikes. Run every cargo command there, always with `-p p2-shell`.
- You own presenter/spikes/p2-shell/ and nothing else. Do not edit presenter/spikes/Cargo.toml (the Rune pin is
  there: use `rune.workspace = true`, default features). Add a dependency with `cargo add -p p2-shell`.
  You may depend on the project's pure-logic crate by path: `plodo-core = { path = "../../crates/plodo-core" }`.
- Three other agents write the other members now. If cargo fails on THEIR crate or on a locked Cargo.lock, wait
  60 s and retry (up to 10 times). That is why you never use `--workspace`.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: only `cargo check`, `cargo clippy`, `cargo fmt`. No `cargo build`, `run`, `test`, no `--release`.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 223-282 (app shell and tray; long lines) and
  line 980 (the P2 row of the gate table: the five criteria).
- /home/lars/Repos/plodo/docs/migration/gate-runbook.md: the P2 section (search "P2.").
- Rune, in /srv/dev/repos/rune-src: examples/background/src/main.rs, crates/rune-shell/src/tray.rs,
  crates/rune-shell/src/tray/handle.rs, crates/rune-shell/src/open_url/instance.rs, docs/api-index.md (search
  "Tray", "single_instance", "on_reopen"). The plan's code is a sketch: the Rune source wins; report differences.
- presenter/crates/plodo-core/src/app/: find the tray placement function (window origin from the tray rectangle:
  under the icon on macOS, above it on Windows, centre of the work area without a rectangle) and use it; do not
  write a second one.

BUILD
1. The shell of plan lines 223-282 without the update, legacy and overlay lines: one window with the content size
   382x674 on Windows and Linux and 400x715 on macOS; the app keeps running when the window closes; no Dock icon
   on macOS; a close request hides the window; a reopen shows it; single instance with the id
   "io.plodo.presenter.spike-p2".
2. The tray with the four items of the plan (Toggle plodo; Check for updates; a disabled version item; Quit) and a
   separator, created where Rune's example creates it. The icon: a 32x32 PNG that you generate in code or check in
   as a file you made yourself (a plain coloured disc). Do not copy an icon from elsewhere.
3. Tray click: toggle the window; when it opens, place it by the tray rectangle with the plodo-core function.
4. The window shows, as plain text lines that update: the last tray event and its time; the tray rectangle or
   "none"; the window origin that was computed; how many reopen events and how many second-launch events arrived;
   whether the window was hidden by a close. The same lines are appended to `p2-report.txt` in the current folder.
5. "Check for updates" only writes a line. Quit ends the process cleanly.
6. p2-shell/README.md for the operator, at most 40 lines: build on macOS and Windows; how to make the bundled
   `.app` that P2.5 needs on macOS (name the Rune command from its README; do not run it); for each of P2.1 to
   P2.5 what to do and which text line to read.

IF IN DOUBT
- A Rune call of the plan that does not exist: use what the source offers, mark it `// OPEN:` and report it.
  Code for one OS goes behind `cfg` and is not compiled here: list every such block in the report. No `unsafe`.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter/spikes)
- cargo check -p p2-shell
- cargo clippy -p p2-shell -- -D warnings && cargo fmt -p p2-shell -- --check
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); result of each acceptance command; which criteria
P2.1-P2.5 the spike serves; every difference between the plan's sketch and the Rune source (one line each, with the
source file); every `cfg` block not compiled; where the tray is created and why; every OPEN point; blockers.
Never paste code in the report.
```

---

## T26 — P3 spike: sprite animation with frame timestamps, and `frame-check` (Sonnet)

```text
You are writing two small programs for the plodo presenter rewrite. plodo shows floating emoji in a transparent
full-screen window. The old app (Electron) animates them with a JavaScript loop; the rewrite uses a Rust GUI
library named Rune. Before the rewrite goes on, a person measures on real hardware whether Rune keeps the display
rate with 100 to 400 moving sprites, and compares with the old technique. Program 1 (`p3-sprites`) is the Rune
side of that measurement. Program 2 (`frame-check`) reads the timestamp file of either side and says pass or fail.
This box is Linux without a display or GPU: here you compile, and test headless that the sprites are where the
model says.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). The spikes are one Cargo workspace:
  /srv/dev/worktrees/plodo/slot-1/presenter/spikes. Run every cargo command there, always with `-p p3-sprites` or
  `-p frame-check`.
- You own presenter/spikes/p3-sprites/ and presenter/spikes/frame-check/ and nothing else. Do not edit
  presenter/spikes/Cargo.toml (use `rune.workspace = true`, default features, in p3-sprites only). Add a dependency
  with `cargo add -p <member>`. The particle model comes by path:
  `plodo-core = { path = "../../crates/plodo-core" }`. frame-check depends on nothing of Rune and nothing of plodo.
- Three other agents write the other members now. If cargo fails on THEIR crate or on a locked Cargo.lock, wait
  60 s and retry (up to 10 times). Never use `--workspace`.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: you are the one task of this wave that builds Rune: `cargo test -p p3-sprites` (about 4 GB of target).
  No `--release`, and no second kind of build (`cargo run` only after the test build exists). Before the first
  build run `df -h /srv/dev`: under 12 GB free, do not build, only `cargo check`, and say so in the report.
- Read-only: everything else in the repository (presenter/assets/ too), /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 547-582 (rendering in Rune; long lines) and
  line 981 (the P3 row of the gate table: read the whole line, it holds the protocol and the pass rule).
- presenter/crates/plodo-core/src/particles.rs: the public items (spawn, `pose`, the cap).
- presenter/spikes/electron-baseline/README.md and renderer.js: the other side of the measurement and the file it
  writes.
- Rune, in /srv/dev/repos/rune-src: examples/overlay/src/main.rs, examples/live-values/, docs/api-index.md (search
  "live_offset", "live_scale", "pixels", "wake_after", "on_frame_encoded", "surface_stats"),
  crates/rune-host/src/overlay/configured.rs. The plan's code is a sketch: the Rune source wins.
- presenter/spikes/rune-linux-check/src/main.rs (its test shows the in-process `Runtime`).

THE TIMESTAMP FILE (fixed; the Electron baseline writes the same)
- UTF-8 text. First line:
  `# plodo-frames v1 app=<name> sprites=<n> width=<px> height=<px> scale=<factor>`
  For this spike `app=rune-p3`; the baseline writes `app=electron-baseline`.
- Then one line per drawn frame: the frame's time in milliseconds as a decimal number, rising.

BUILD, PART 1: frame-check (library and binary)
1. Parse the file (header fields, timestamps; a bad line is an error that names the line number).
2. The pass rule of plan line 981, criterion 1: drop the warm-up (default 5 s from the first timestamp), take the
   next 30 s; the run passes when every whole 1 s window has at least (refresh - 1) frames AND no interval between
   two frames is longer than 1.5 x the refresh period. The refresh rate is an argument (`--refresh 60`); it is not
   in the file. A file shorter than warm-up plus 30 s is "too short", which is neither pass nor fail.
3. Output: one line per file (`<file> app=.. sprites=.. PASS|FAIL|TOO-SHORT worst-window=<n> frames
   longest-interval=<ms>`), and for several files of one app the highest passing sprite count below which no
   count fails (this is N_rune or N_base). Exit 0 when every file was read, whatever the verdicts.
4. Tests with made-up timestamp lists: a perfect 60 Hz run; one missing frame in one second (59: pass); two
   missing (fail); one interval of 26 ms at 60 Hz (fail) and of 24 ms (pass); 120 Hz; too short; a bad line; the
   header of the baseline; counts 100-400 where 300 fails and 350 passes (the answer is 250).

BUILD, PART 2: p3-sprites
5. An overlay like the real one (full screen, no input, no keys, top level) whose view is the technique of plan
   lines 547-582: one element per live particle with the emoji bitmap, moved through live values from `pose()` of
   plodo-core in the overlay's poll; a timed wake while particles live; nothing armed when the list is empty.
   The bitmaps are the eight PNG files of presenter/assets/twemoji/png144/, embedded at compile time by relative
   path (do not copy them).
6. A feeder that keeps N particles alive (N from `--sprites`, 100 to 400) by spawning at a steady rate, like the
   baseline's timer; `--seconds` (default 40), `--display <index>`, `--out <file>`. `--idle` spawns nothing for
   the whole run.
7. The instrument: one timestamp per DRAWN frame, taken where plan line 981 says (the overlay's frame-encoded hook;
   check the name and the "drawn" test in configured.rs), written to the file in the format above when the run
   ends. Once a second it prints the surface statistics Rune offers (diagnostics only) and, for `--idle`, the
   number of presents in the last 10 s (criterion P3.2 wants zero). Criterion P3.4: when the average frame
   interval of the last second is more than twice the refresh period, print one line that starts with
   `P3.4 TOO SLOW` and the measured value.
8. A headless test in p3-sprites (in-process `Runtime`, virtual clock, no window): spawn five particles with a
   fixed seed, step some frames, and assert that each sprite's position equals `pose()` at that time within
   0.5 px, that a particle past its end is gone, and that no wake is armed when the list is empty. If the overlay
   view cannot run in the in-process runtime, test the same view function in a plain window runtime and say so.
9. p3-sprites/README.md for the operator, at most 40 lines: build, the seven runs, where the file goes, how to
   call frame-check on the files of both apps.

IF IN DOUBT
- A Rune call of the plan that does not exist: use what the source offers, mark it `// OPEN:`, report it. If the
  frame hook cannot be reached from an overlay at this rev, that is a finding: report it first, and log the
  timestamp in the poll instead, marked `// OPEN:`. No `unsafe`.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter/spikes)
- cargo test -p frame-check
- cargo check -p p3-sprites && cargo test -p p3-sprites
- cargo clippy -p p3-sprites -p frame-check --all-targets -- -D warnings
- cargo fmt -p p3-sprites -p frame-check -- --check
- cargo tree -p frame-check -e normal | grep -ci rune        (prints 0)
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); result of each acceptance command with test counts;
where the timestamp is taken (Rune item and file); what the headless test proves and what it cannot; every
difference between the plan's sketch and the Rune source; every OPEN point (among them: how "detected as too slow"
is shown, Owner question P3.4); target size and free disk; blockers. Never paste code in the report.
```

---

## T27 — P4 spike: install and update entry code, the legacy shim wired in, release script (Sonnet)

```text
You are writing a small test program ("spike") for the plodo presenter rewrite. plodo 1.x is an Electron tray app
for Windows and macOS; 2.0 is a rewrite on a Rust GUI library named Rune, whose companion crate `rune-update`
installs and updates the app. A person will later bundle your spike on real machines, publish two versions of it
to a scratch GitHub repository and watch version N update itself to N+1 (items P4.1 to P4.5), and watch an OLD
Electron install hand over to it. This box is Linux: here the program has to compile, its facts are unit-tested,
and the Windows-only code gets one compile try for the Windows target.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no Windows, no person at a screen. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). The spikes are one Cargo workspace:
  /srv/dev/worktrees/plodo/slot-1/presenter/spikes. Run every cargo command there, always with `-p p4-update`.
- You own presenter/spikes/p4-update/ and nothing else. Do not edit presenter/spikes/Cargo.toml: use
  `rune.workspace = true`; add `rune-update` to your own manifest with `cargo add -p p4-update --git <url> --rev
  <rev>`, URL and rev copied character for character from the `rune` line of presenter/spikes/Cargo.toml.
  The project's shim crate comes by path: `plodo-legacy = { path = "../../crates/plodo-legacy" }` (read-only).
- Three other agents write the other members now. If cargo fails on THEIR crate or on a locked Cargo.lock, wait
  60 s and retry (up to 10 times). Never use `--workspace`.
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: `cargo check`, `clippy`, `fmt` are free. ONE test run: `cargo test -p p4-update --lib`. No
  `cargo build`, no `cargo run`, no `--release`. Before the test run `df -h /srv/dev`: under 12 GB free, skip it.
- No request to GitHub or any other host except what cargo fetches. Do not run the release script. Do not commit.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 223-278 (entry code; long lines), 842-863 and
  888-912 (artefacts, manifest, updater, hand-over from the old app), and line 982 (the P4 row of the gate table).
- /home/lars/Repos/plodo/docs/migration/review-round-5.md lines 89-104 (the two corrections R5-2 and R5-3).
- presenter/crates/plodo-legacy/src/lib.rs and src/loop_breaker.rs: `map_legacy_args`, the trait `LegacyEnv`,
  `run_legacy_shim`, the trait `LoopEnv`, `LoopPaths`, `run`. They are done and tested; you call them.
- Rune, in /srv/dev/repos/rune-src: examples/electron-port/src/update_demo.rs; crates/rune-update/src/lib.rs,
  apply.rs (search `run_if_asked_with`, `ApplyHostConfig`), win_install/ (product.rs, cli.rs, and whatever it has
  for shortcuts and known folders), feed/; crates/rune-update/Cargo.toml (the features). The plan's code is a
  sketch written from reading: the source wins, and every difference goes into the report.

BUILD
1. Library half (no Rune type in its public items, so it is tested on Linux): the product facts as plain data
   (display name "plodo", id "io.plodo.presenter", exe name, install folder "plodo-presenter", publisher
   "Thinkability ApS", URL scheme EMPTY, channel from the build), and the feed settings for the scratch
   repository (owner and name from the environment variables P4_REPO_OWNER and P4_REPO_NAME at build time, with a
   placeholder default; the Ed25519 public key from P4_UPDATE_PUBKEY). Tests: folder is not "plodo"; scheme is
   empty; publisher set; the version is the crate's.
2. Binary: `main` in the order of plan lines 240-262. First the legacy argument shim (Windows only), then the ONE
   update and installer entry call with the product (R5-2: `run_if_asked_with` with the Windows supervisor config
   that carries the product; the `win-install` feature of rune-update on, for Windows), then single instance, then
   one small window that shows: the running version, the install folder of the running exe, the last update state.
   Buttons: "Check for updates" (check, download, verify with the signature REQUIRED, apply, relaunch; each state
   shown as a text line and appended to `p4-report.txt`), "Quit".
3. `product_spec()` for Windows built from the facts of step 1 (R5-3), used by the entry call. It is Windows-only
   code and is not compiled by a Linux check.
4. The Windows side of the two traits, behind `cfg(windows)`, with what rune-update's `win_install` offers at this
   rev (shortcut creation, known folders, shortcut targets): an implementation of `LegacyEnv` (Desktop-link lookup,
   re-exec, marker folder, and `after_successful_install` calling the loop breaker) and of `LoopEnv` (exists,
   rename, list `plodo.lnk` files, read a shortcut's target, set it, create a shortcut), and the `LoopPaths` for
   the real folders. A method that rune-update has no public, safe helper for: leave its body as an error
   ("not available") marked `// OPEN:`, and list it in the report with the Windows facility it needs. No `unsafe`,
   no `windows` or `winapi` crate of your own.
5. One try, no more: `cargo check -p p4-update --target x86_64-pc-windows-gnu` (the target is installed). If it
   fails outside your crate (a C compiler or a Windows library that is missing), copy the first error line into the
   report and go on. If it fails inside your crate, fix it (that is the point of the try).
6. p4-update/release.sh: what plan line 982 item 2 calls "CI-like steps", for a person with a token: bundle
   version N for the current OS, write and sign `latest.json` (key from the environment, never from a file in the
   repository), create a NORMAL release (not a draft, not a pre-release) in the scratch repository and upload.
   Every `rune` and `gh` command is taken from the Rune README and `gh help`, not from memory; the script refuses
   to run without P4_REPO_OWNER, P4_REPO_NAME and the key, and it never names the real plodo repository.
   `bash -n release.sh` must pass. Do not run it.
7. p4-update/README.md for the operator, at most 50 lines: the build per OS, the environment variables, the order
   N then N+1, how to flip one byte for the refusal check, and for each of P4.1 to P4.4 what to look at.

IF IN DOUBT
- Where the plan's sketch and the Rune source differ, follow the source and mark the place `// OPEN:`.
- Never write a real key, token or repository name into a file. Test keys are generated in the test.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter/spikes)
- cargo check -p p4-update
- cargo test -p p4-update --lib
- cargo clippy -p p4-update -- -D warnings && cargo fmt -p p4-update -- --check
- cargo check -p p4-update --target x86_64-pc-windows-gnu        (one try: pass, or the first error line)
- bash -n p4-update/release.sh
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 18 lines: files written (names only); result of each acceptance command; the exact Rune
items used for the entry call, the product and the feed (name and source file); every difference from the plan's
sketch; for each method of `LegacyEnv` and `LoopEnv` on Windows: "implemented with <helper>" or "open: needs
<Windows facility>"; whether Windows code was compiled at all; every OPEN point; target size and free disk;
blockers. Never paste code in the report.
```

---

# Wave 08b (dispatch only after 08a is reviewed, both targets are cleaned, and with 15 GB or more free)

## T30 — the `plodo-ui` crate: design tokens, fonts, module layout (Sonnet)

```text
You are starting the UI crate of the plodo presenter rewrite: an Electron tray app (Vue, Bulma CSS) is being
rewritten in Rust on a GUI library named Rune. The window is small and fixed in size (382x674 on Windows, 400x715
on macOS), light theme only. Your task is the foundation every later UI task builds on: the crate, the design
tokens (colours, sizes, radii, type scale), the embedded fonts, and the empty module files that later tasks fill
one file each. You build no component and no screen.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver: Rune paints headless with its CPU
  painter. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-ui`.
- You own the new folder presenter/crates/plodo-ui/ and nothing else. Do not edit presenter/Cargo.toml: it already
  has `rune`, `rune-kit` and `plodo-core` under [workspace.dependencies]; write `rune.workspace = true` and add NO
  feature list of your own (every crate must build the same Rune; a missing feature is reported, not added).
  Another dependency: `cargo add -p plodo-ui` (with `workspace = true` if the name is in the workspace table).
  The manifest inherits edition, rust-version, version, license, publish and `[lints] workspace = true`, like
  presenter/crates/plodo-legacy/Cargo.toml. The workspace forbids `unsafe`.
- The workspace takes every folder under crates/ as a member: create Cargo.toml and src/lib.rs in ONE step so that
  the workspace never sees a half-made crate. Three other agents work in the workspace now (a new crate plodo-app,
  plodo-core, plodo-api, xtask). If cargo fails on THEIR files, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: Rune costs 3.3 GB per kind of build. Use `cargo check`, `cargo clippy` and `cargo test -p plodo-ui`;
  no `cargo build`, no `cargo run`, no `--release`. Before the first cargo command `df -h /srv/dev`: under 12 GB
  free, stop and report.
- Read-only: presenter/assets/, presenter-app/, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 659-702 (section 9.1: the token table, the rem
  rule, fonts) and 704-724 (the component list, to name the module files).
- /home/lars/Repos/plodo/docs/migration/06-visual-style.md: only the parts the plan lines point to.
- presenter/assets/manifest.json and the folder presenter/assets/fonts/ (four TTF files, vendored and checksummed).
- Rune, in /srv/dev/repos/rune-src: docs/api-index.md (search "Theme", "font", "register", "Color"),
  examples/hello, examples/settings (how an app sets colours and loads a font from bytes).
- presenter/spikes/rune-linux-check/src/main.rs: a Rune program and an in-process test that work on this box.

BUILD
1. The crate `plodo-ui` (library), depending on `rune` and `plodo-core`.
2. `src/theme.rs`: every token of the plan's table as a named constant or a field of one `Theme` value, in the
   table's order, with the table's values. 1 rem = 14.667 px: a `rem()` function and the derived sizes. Colours in
   one representation that converts to Rune's colour type in one place. Light theme only.
3. Fonts: the four TTF files embedded with `include_bytes!` by relative path from presenter/assets/fonts/ (do not
   copy them), one function that registers them with Rune under the family names the plan uses, and one that
   gives the text style for each role of the type scale.
4. Module layout for the later tasks, each file with a one-line doc comment and nothing else, all declared so that
   the crate compiles: `components/{tabs,button,pill,footer,dropdown,select,switch,group,stat_card,sparkline,emoji,
   icon}.rs`, `screens/{setup,session,settings}.rs`, `overlay.rs`. Later tasks edit only their own file.
5. Tests named `theme_*`: every row of the plan's table against the code, written as a table in the test (value by
   value, so a typo in either place fails); `rem(1.0)`; the derived sizes; each font file parses and has the
   expected family name; one headless in-process test that draws a text line in Quicksand and a filled box in the
   primary colour and finds both (as the rune-linux-check test does).

IF IN DOUBT
- A value the plan's table does not give: do not invent it; leave the token out, mark the place `// OPEN:` and
  report it. A Rune call that does not exist at this rev: use what the source offers and report the difference.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-ui theme
- cargo clippy -p plodo-ui --all-targets -- -D warnings && cargo fmt -p plodo-ui -- --check
- cargo deny check licenses        (report the result; if a licence of a Rune crate fails, copy the lines, change
                                    nothing: deny.toml is not yours)
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 15 lines: files written (names only); token count and test count; result of each acceptance
command; how fonts are registered (Rune item and source file); tokens left out and why; Rune features you missed;
every OPEN point; target size and free disk; blockers. Never paste code in the report.
```

---

## T40 — the `plodo-app` crate: `main()`, tray, hide-to-tray, single instance, headless entry (Sonnet)

```text
You are starting the application crate of the plodo presenter rewrite: an Electron tray app is being rewritten in
Rust on a GUI library named Rune. plodo lives in the tray (Windows notification area, macOS menu bar); its small
window opens next to the icon; closing the window hides it; a second launch brings up the first one. Your task is
the program's shell: `main()`, the window, the tray and its menu, and the headless entry that tests use. The real
screens, the network, the update check and the celebration overlay are later tasks: you leave one empty file for
each. This box is Linux without a display; a Windows or macOS machine is not available.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. No display, no GPU driver. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
  Run cargo in presenter/, always with `-p plodo-app`.
- You own the new folder presenter/crates/plodo-app/ and nothing else. Do not edit presenter/Cargo.toml: it has
  `rune`, `rune-update`, `rune-kit`, `plodo-core`, `plodo-api`, `plodo-legacy` under [workspace.dependencies].
  Write `rune.workspace = true` with NO feature list of your own (every crate must build the same Rune; a missing
  feature is reported, not added). `rune-update` is used by this crate alone: you may give it features in your
  manifest, Windows-only ones under `[target.'cfg(windows)'.dependencies]`. Do NOT depend on `plodo-ui` (another
  agent creates it now; the project manager joins the two afterwards).
  The manifest inherits edition, rust-version, version, license, publish and `[lints] workspace = true`, like
  presenter/crates/plodo-legacy/Cargo.toml. The binary is named `plodo`. The workspace forbids `unsafe`.
- Create Cargo.toml and src/main.rs in ONE step so that the workspace never sees a half-made crate. Three other
  agents work in the workspace now (a new crate plodo-ui, plodo-core, plodo-api, xtask). If cargo fails on THEIR
  files, wait 60 s and retry (up to 10 times).
- Leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp.
- DISK RULE: Rune costs 3.3 GB per kind of build. `cargo check`, `cargo clippy`, `cargo test -p plodo-app` and
  `cargo run -p plodo-app -- <headless flag>` are allowed; no `--release`. Before the first cargo command
  `df -h /srv/dev`: under 12 GB free, stop and report.
- Read-only: everything else in the repository, /srv/dev/repos/rune-src, /home/lars/Repos/plodo/docs. Do not commit.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 223-282 (shell and tray; long lines), 338-348
  (headless testing) and line 750. The code there is a sketch written from reading Rune: the Rune source wins.
- /home/lars/Repos/plodo/docs/migration/review-round-5.md lines 89-104 (the entry call and `product_spec`).
- presenter/crates/plodo-core/src/app/: the app model (State, Route, intents, reducers, strings, the tray
  placement function, display labels). You use it; you do not change it.
- presenter/crates/plodo-legacy/src/lib.rs: `run_legacy_shim` and the trait `LegacyEnv`.
- presenter/spikes/p2-shell/ and presenter/spikes/p4-update/ (written in the wave before yours): the same shell
  and the same entry call as small programs, with their `// OPEN:` notes about what Rune really offers. Take the
  call shapes from them.
- Rune, in /srv/dev/repos/rune-src: examples/background/src/main.rs, examples/electron-port/, docs/api-index.md.

BUILD
1. `src/main.rs`: `main()` in the order of plan lines 240-262: the legacy shim (Windows only, through
   `plodo-legacy`; the Windows implementation of `LegacyEnv` is copied in shape from spikes/p4-update and stays
   behind `cfg(windows)`), the one update and installer entry call with `product_spec()` (Windows), single
   instance "io.plodo.presenter", the app with the content size per OS, keep running, no Dock icon, close hides,
   reopen shows, the display-change hook, then run. State is plodo-core's app state.
2. The title bar per OS as plan lines 223-282 and line 750 say (macOS: hidden title bar with the traffic lights
   inset and a drag region at the top; Windows: the standard frame, not resizable), behind `cfg`.
3. The tray: icon from presenter/assets/brand/ if a PNG fits, else rendered from the logo at build time is NOT
   wanted: then use a plain placeholder PNG made by you and report it. Menu as a MODEL first, a pure function
   from the update state of plodo-core (or a small enum of your own if the model has none yet) to a list of items
   (id, label, enabled, separator): Toggle plodo; Check for updates; the disabled version item; separator; Quit.
   The Rune tray is built from that list. Tray click toggles the window and places it with plodo-core's placement
   function.
4. B17 ("a tray click before the window exists must not fail"): the toggle is a function that takes "is there a
   window, is it visible, the tray rectangle" and returns what to do; it is total (no unwrap, no index), and has a
   test for every combination.
5. A placeholder view: the app name and the current route as text. Nothing more: the screens come later.
6. Scenes for the headless flags: the six names `setup-empty`, `setup-3`, `session-live`,
   `session-reconnecting`, `settings`, `overlay-burst`, each putting plodo-core's state into that pose (the
   overlay one may be an empty state for now, marked `// OPEN:`). `plodo --list-scenes` prints the six.
7. Empty module files for the later tasks, one-line doc comment each, declared so the crate compiles:
   `persist.rs`, `log.rs`, `net.rs`, `update.rs`, `overlay_wire.rs`. Later tasks edit only their own file.
8. Tests: the menu model (items, the disabled version item); the toggle function; `--list-scenes` output (run the
   built binary from a test, or call the function behind the flag); one in-process headless test that starts the
   runtime with the placeholder view and finds the app name.

IF IN DOUBT
- A Rune call of the plan that does not exist at this rev: use what the source offers, mark it `// OPEN:` and
  report it. Code behind `cfg(windows)` or `cfg(target_os = "macos")` is not compiled here: keep it short, take
  the call shapes from the spikes and the Rune source, list every such block in the report as "not compiled".
- One try for Windows, no more: `cargo check -p plodo-app --target x86_64-pc-windows-gnu`; a failure outside your
  crate is reported with its first error line and left.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo check -p plodo-app
- cargo test -p plodo-app
- cargo run -p plodo-app -- --list-scenes        (six names)
- cargo clippy -p plodo-app --all-targets -- -D warnings && cargo fmt -p plodo-app -- --check
- cargo tree -p plodo-app -e normal | grep -c plodo-ui        (prints 0)
- cargo check -p plodo-app --target x86_64-pc-windows-gnu        (one try: pass, or the first error line)
- du -sh target; df -h /srv/dev | tail -1

REPORT BACK in at most 18 lines: files written (names only); result of each acceptance command with test counts;
every difference between the plan's sketch and the Rune source (one line each); every `cfg` block not compiled;
the features you gave `rune-update` and any Rune feature you missed; where the tray icon comes from; every OPEN
point; target size and free disk; blockers. Never paste code in the report.
```

---

## T52 — the signed update manifest (`cargo xtask manifest`) and the channel rule (Sonnet)

```text
You are writing release tooling for the plodo presenter rewrite (a desktop tray app, rewritten in Rust on a GUI
library named Rune). The app updates itself with Rune's crate `rune-update`: it downloads a small file,
`latest.json`, that names the newest version and its download files and carries an Ed25519 signature; the app
refuses an update whose signature is wrong. Two things are missing: (1) the tool that WRITES and SIGNS that file
at release time, and checks one; (2) the rule that keeps beta builds and stable builds apart: a stable build must
never accept a beta manifest, whatever a settings file says.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own: presenter/xtask/src/manifest.rs (a placeholder today), presenter/xtask/Cargo.toml, the ONE help line
  for `manifest` in presenter/xtask/src/main.rs; and in presenter/crates/plodo-core: the new file src/channel.rs
  and the one line `pub mod channel;` in src/lib.rs.
- Do not edit anything else. In plodo-core another agent changes src/machine.rs now: do not touch or reformat it
  (run `cargo fmt` only on your own files: `rustfmt --edition 2024 <file>`). Two other agents create the crates
  plodo-ui and plodo-app now: if cargo fails on THEIR files, wait 60 s and retry (up to 10 times).
- `xtask` and `plodo-core` must NOT depend on Rune (a check in `cargo xtask ci` enforces it): you read Rune's
  source to learn the file format and the signing rule, and write them again with ordinary crates.
- A new dependency goes into the crate's own Cargo.toml with `cargo add` (`workspace = true` if the name is in
  [workspace.dependencies] of presenter/Cargo.toml, which you do not edit). Never type a version from memory.
  Prefer the crates Rune itself uses for the signature, if they are ordinary crates.io crates; the choice must pass
  `cargo deny check licenses`. plodo-core gets no new dependency.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- No real key anywhere: test keys are generated inside the tests. Read-only: /srv/dev/repos/rune-src,
  /home/lars/Repos/plodo/docs, api/, client-app/, presenter-app/. Do not commit or push.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 842-863 and 888-897 (artefact names, the
  manifest, signing, channels; the lines are long).
- /home/lars/Repos/plodo/docs/migration/review-round-5.md lines 106-114 (finding R5-4: the channel is fixed at
  compile time).
- Rune, in /srv/dev/repos/rune-src/crates/rune-update/src: lib.rs, feed/ (the static JSON feed: every field of the
  manifest, required or optional, and the identity or channel field), and where the signature is made and checked
  (search "ed25519", "SignatureMode", "verify"): exactly which bytes are signed, how the signature and the public
  key are encoded, and where the signature is stored. Tests and fixtures in that crate are the best evidence.
- presenter/xtask/src/compat_yaml.rs: a finished subcommand of the same kind (argument style, tests, hashing).

BUILD
1. `cargo xtask manifest write`: arguments for version, channel (`stable` or `beta`), the payload files with their
   OS and architecture, the download base URL, and the output file. It computes each payload's size and hash as
   rune-update expects, writes `latest.json` in rune-update's shape, and signs it with the Ed25519 private key
   taken from the environment variable PLODO_UPDATE_ED25519_KEY (never from an argument, never printed). Without
   the variable it refuses.
2. `cargo xtask manifest verify <file> --pubkey <key>`: checks the signature and prints version, channel and
   payloads; exit 1 on a bad signature.
3. Tests named `manifest_*` (test keys generated in the test): round trip write then verify; one flipped byte in
   the manifest is refused; one flipped byte in the signature is refused; the wrong public key is refused; the
   payload hash is the hash of the file; the field names and their order against a fixture or a doc example taken
   from the Rune source (name the source file in a comment); version must be semver; beta versions must carry a
   pre-release part and stable versions must not.
4. `plodo-core/src/channel.rs`, pure code: a `Channel` (Stable, Beta); `build_channel(version)` that derives it
   from the build's own version string at compile time of the caller (a version with a pre-release part that
   starts with `beta` is Beta; everything else is Stable); and the rule
   `accepts(build: Channel, manifest_identity: &str, pref: Option<&str>) -> bool`: a Stable build accepts only a
   manifest whose identity is "stable" and IGNORES the preference; a Beta build accepts "beta" and "stable"
   manifests. Plus a function that says what a Stable build does with a stored beta preference (it is cleared:
   return the action, do not touch a file). Tests named `channel_*` for every combination, and
   `r5_4_stable_ignores_beta_pref`.
5. The names of the identity strings and of the manifest field that carries them are rune-update's, not yours:
   take them from the source and say in the report where they are.

IF IN DOUBT
- If the signed bytes or the encoding cannot be settled from the Rune source, do not guess: implement the reading
  that the source's own test or fixture supports, mark the place `// INFERRED:` and report it as the first line.
  A later task checks your file against the real `rune-update` verifier.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p xtask manifest
- cargo test -p plodo-core channel
- cargo clippy -p xtask -p plodo-core --all-targets -- -D warnings
- cargo tree -p xtask -p plodo-core -e normal | grep -ci rune        (prints 0)
- cargo deny check licenses
- cargo xtask manifest --help

REPORT BACK in at most 15 lines: files changed (names only); the dependencies added, with their licence; test
counts; result of each acceptance command; the manifest's fields and where in the Rune source they are defined;
which bytes are signed and how the signature is stored (with the source file); the identity strings; every
INFERRED and OPEN point; blockers. Never paste code in the report.
```

---

## T57 — the "votes may be missing" marker: a stream that the client ended itself (Sonnet)

```text
You are changing one rule in the plodo presenter rewrite (a desktop app, rewritten in Rust). The presenter holds
one event stream (Server-Sent Events) on which the server sends a `vote` event per audience vote. The server does
not replay: votes cast while the stream is down are lost. So the app shows a marker, "votes may be missing", once
the stream has been down. Today the session machine sets that marker on EVERY end of the stream and keeps it
until the session ends. One kind of end is different: the client's own read timeout. It exists so that the client
can close a quiet stream and open a new one BEFORE a proxy cuts it ("proactive reconnect"). With it, every quiet
session would get the marker after a few minutes, and the marker would mean nothing. The timeout is off by
default today; the rule is fixed now, before the UI is wired to the machine.

THE RULE (decided; PROGRESS.md D22)
1. A stream that ended by the client's own read timeout does NOT set the marker. The machine reconnects at once:
   no retry timer, no backoff step used, the stream state is "connecting" (the pill says what it says for any
   connect).
2. If that connect does not open (it ends or is refused before `StreamOpened`), the ordinary path applies: marker
   set, backoff, retry timer. So a real outage is still marked.
3. Every other end of the stream is unchanged: marker set, backoff, retry timer.
4. Once set, the marker stays until the session ends (unchanged).

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own: presenter/crates/plodo-core/src/machine.rs, presenter/crates/plodo-api/src/driver.rs,
  presenter/crates/plodo-api/tests/soak.rs. Nothing else. If another file must change for the code to compile
  (a `match` over the events elsewhere), make the smallest change there and name the file in the report.
- Another agent adds a new file to plodo-core now (src/channel.rs and one line in src/lib.rs): do not touch them,
  and format only your own files (`rustfmt --edition 2024 <file>`, not `cargo fmt -p`). Two more agents create
  the crates plodo-ui and plodo-app: if cargo fails on THEIR files, wait 60 s and retry (up to 10 times).
- No new dependency. plodo-core stays free of tokio, reqwest and Rune.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset. TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only: /home/lars/Repos/plodo/docs, api/, client-app/, presenter-app/. Do not commit or push.

READ FIRST
- presenter/crates/plodo-core/src/machine.rs: the table in the module comment, `Event` (see how `StreamRefused`
  was added next to `StreamEnded`), the `StreamEnded` arm, the `Reconnect` arm, the tests `b19_*`.
- presenter/crates/plodo-api/src/stream.rs (read only): the end reasons of a stream; which one is the read timeout.
- presenter/crates/plodo-api/src/driver.rs: where an ended stream becomes `Event::StreamEnded`.
- presenter/crates/plodo-api/tests/soak.rs: the whole file; the `// OPEN:` near line 375 is this task.

BUILD
1. Machine: a new event for "the stream ended by the client's read timeout" (do not change the fields of
   `StreamEnded`; follow the way `StreamRefused` was added). Its arm implements rule 1 with the effects the
   `Reconnect` arm uses for a connect, and remembers that this connect is the one free try, so that rule 2 holds:
   the next `StreamEnded` or `StreamRefused` takes the ordinary path, and a `StreamOpened` clears the memory.
   Without a session the event does nothing. Update the table in the module comment.
2. Driver: an ended stream whose reason is the read timeout sends the new event; every other reason as today.
3. Tests in machine.rs: `b19_idle_timeout_sets_no_marker` (rule 1: no marker, no retry-timer effect, a connect
   effect, backoff not advanced: the first real failure afterwards still waits the FIRST backoff step);
   `b19_idle_timeout_then_failed_connect_sets_marker` (rule 2); `b19_marker_stays_after_idle_timeout_if_set_before`
   (rule 4); the event without a session; twenty timeouts in a row never set the marker and never grow the delay.
4. Driver test (paused clock, the fake transport that is already there): a read timeout leads to a new connect
   without a waited backoff step.
5. soak.rs: the tests that assert the marker after a silent gap with the timeout ON now assert that it is NOT set
   and that the reconnect follows at once; remove the `// OPEN:` comment. Tests with a real drop keep the marker.
   Change only what the rule changes; every other assertion stays.

IF IN DOUBT
- The rule above decides. If the code makes a case that the rule does not cover (for example a timeout while
  ending a session), choose the behaviour of an ordinary `StreamEnded` for it, mark it `// OPEN:` and report it.

ACCEPTANCE (in /srv/dev/worktrees/plodo/slot-1/presenter)
- cargo test -p plodo-core machine
- cargo test -p plodo-api driver && cargo test -p plodo-api --test driver
- for i in 1 2 3 4 5; do cargo test -p plodo-api --test soak --test e2e_stub || break; done        (five passes)
- cargo clippy -p plodo-core -p plodo-api --all-targets -- -D warnings
- cargo xtask bug-table        (B19 lists the new tests; no id is missing)
- cargo tree -p plodo-core -e normal | grep -ci "rune\|tokio\|reqwest"        (prints 0)

REPORT BACK in at most 12 lines: files changed (names only); the new event's name and fields; how the "one free
try" is remembered; test counts; result of each acceptance command; which soak assertions changed (test names);
any file outside your three that you had to touch; every OPEN point; blockers. Never paste code in the report.
```
