# Gate runbook: the M0a proof gate (operator's guide)

Changed on 2026-12-20 (after the spikes were written; line numbers are those of the file before this change):
- Section 2, PREP-3 (line 58): first-run line added for the Electron baseline.
- Section 3.1, P1.7 step 1 (line 118): the raw-handle way removed; only two ways can be tried.
- Section 3.3, P3.1 step 2 (line 174): the exact run commands added.
- Section 3.3, P3.1 step 4 (line 176): the exact `frame-check` command added.
- Section 3.3, P3.4 step 5 (line 200): what the spike prints when it is too slow; the open question closed.
- Section 3.4, P4.1 step 4 (line 217): first-run line added for the macOS app.
- Section 3.4, P4.2 step 1 (line 221): exact command still open; first-run line added for the release script.

Changed again on 2026-12-20 (closing round, PM): every "(exact command: filled in ...)" placeholder is replaced by the command of the spike's README (section 1, PREP-3 step 2, the headers of 3.1 to 3.4, P4.2 step 1); P2.5 names the spike's bundle `p2-shell.app`; P3.2 says what the spike prints; "If P1 fails" has two ways, not three, and P1.4a step 4 no longer names a raw AppKit route (no raw window handle at the pinned version, PROGRESS.md Owner review 54).

## 1. What this is

- plodo is an Electron tray app with a transparent full-screen overlay. It is being rewritten in Rust on the Rune UI framework.
- This test decides whether the project stays on Rune or switches to another framework (GPUI). You run four small spike programs and write down pass or fail per criterion.
- Who: you, the operator, at the screens. Where: a real Mac (Apple Silicon, external display) and a real Windows 11 PC (external display), plus one Windows VM without GPU passthrough. No Linux.
- How long: 0.5 day of preparation, then 5 days. One extension day per unfinished item, at most 2 extension days in total.
- What comes out: filled result tables (section 4), the arithmetic sheet (section 5), defect rows (section 7). They go into `docs/migration/09-spike-results.md`.
- Before day 1 you need: the machines above, with PowerPoint and Keynote and a presenter view; PREP-1 to PREP-4 below; the spike programs (folders `presenter/spikes/p1-overlay`, `p2-shell`, `p3-sprites`, `p4-update`, `electron-baseline`, `frame-check`).
- The spikes are written (tasks T23-T27) and their commands are below, copied from each spike's `README.md`. They were compiled and tested headless on a Linux box only: **no spike and no command below has ever been run on a real screen, on macOS or on Windows.** The first run of each is yours; expect to fix small things and note what you changed.
- All `cargo` commands run in `presenter/spikes` (one workspace, one `target/`, about 3.3 GB). The Rune version ("the pin") is the `rev` of the `rune` line in `presenter/spikes/Cargo.toml`: `eb4f479589ca25ded8e15c0324ee300c4e393581`.

Rules that hold everywhere:

- Only failures on Windows or macOS count. Nothing Linux counts.
- A failure needs a written defect (section 7). "Not finished" is not a failure.
- The Electron baseline is run beside the spike for P1.4 and P3.1. A case the baseline also fails is a product limit, not a failure of Rune. One exception: P1.4a (macOS, own full-screen Space) is required whatever the baseline does.
- Try the "if this fails, try in this order" list of an item before you call a failure final.

## 2. Preparation (0.5 day, any machine, before the hardware days)

### PREP-1: scratch GitHub repo for P4

- [ ] 1. Create an empty scratch GitHub repo (owner's account).
- [ ] 2. Create a token that works for this repo only. Keep it for the release script (P4.2).
- [ ] 3. Releases in this repo must be published as normal releases: not drafts, not pre-releases. Neither is visible under `releases/latest`.

### PREP-2: the two Windows VM snapshots

Why the order matters: 0.7.3 updates itself to 1.0.1 as soon as it has network (it starts, downloads 1.0.1 from the real repo and installs it silently at the next quit or shutdown). A snapshot taken with network on may already be 1.0.1, and then P4.4 case (b) shows nothing.

Snapshot A: 1.0.1.

- [ ] 1. Install `plodo-Setup-1.0.1.exe` on the VM.
- [ ] 2. Make sure there is a Desktop shortcut and a taskbar pin.
- [ ] 3. Edit `resources\app-update.yml` so that owner and repo point at the scratch repo (PREP-1). Keep the other keys (`provider`, `updaterCacheDirName`) as they are.
- [ ] 4. Check the version in Apps & features: it must say 1.0.1.
- [ ] 5. Take the snapshot. Name it with the version.

Snapshot B: 0.7.3 (follow the order exactly).

- [ ] 1. Switch the VM's networking off (disconnect the adapter).
- [ ] 2. Install `plodo-Setup-0.7.3.exe`. Let it start the app if it wants to.
- [ ] 3. End the app from Task Manager. Do not use Quit.
- [ ] 4. Make sure there is a Desktop shortcut and a taskbar pin.
- [ ] 5. Edit `resources\app-update.yml` to point at the scratch repo (as in A, step 3).
- [ ] 6. Check the version in Apps & features: it must say 0.7.3.
- [ ] 7. Only now take the snapshot. Keep networking off until the snapshot exists. Name it with the version.

Before every later use of snapshot B, check the version again. If it says 1.0.1, the snapshot is spoiled: build it again. [plan §13; review round 5, finding 1]

### PREP-3: the Electron baseline app

- [ ] 1. Take `presenter/spikes/electron-baseline` (Electron 8.2.5, the version 1.0.1 shipped). It is a transparent, frameless, click-through, not-focusable full-screen window, always on top, running the original Two.js sprite loop. Sprite count is settable from 100 to 400 in steps of 50. It writes one timestamp per `requestAnimationFrame` callback to a file.
- [ ] 2. On the Apple Silicon Mac there is no Electron 8.2.5 build for it. It runs under Rosetta, as 1.0.1 does (Rosetta must be installed). In `presenter/spikes/electron-baseline`: macOS `npm_config_arch=x64 npm ci`; Windows 11 (PowerShell) `npm ci`. Use an LTS Node (18 or 20). If `npx electron --version` says Electron failed to install, run `node node_modules/electron/install.js` and check that `node_modules/electron/path.txt` exists.
- [ ] 3. 10-minute start check on each gate machine's OS version: `npx electron . -- --sprites=100 --seconds=15`. The baseline starts, shows sprites floating up over everything, lets clicks through, and writes `frames-100.txt` (a header line, then about 15 times the refresh rate lines). It needs the network on its first run (Twemoji images from a CDN); if the CDN is gone the sprites are blank: write that down.
- [ ] 4. If Electron 8 does not start on the current macOS, use the oldest Electron that does, and write the difference in the note column of every result row that uses the baseline.
- [ ] 5. If the real 1.0.1 can be used as an extra baseline, say so in the notes. It is optional.
- [ ] 6. First run: expect to fix small things; note what you changed.

### PREP-4: this runbook and the result tables

- [ ] Read sections 1 to 9 once. Copy the tables of section 4 into a scratch file per machine.

## 3. The items and their criteria

For every block: do the steps, decide pass or fail, keep the evidence named. "Both" means Windows 11 and macOS. A pass needs the whole pass rule, not part of it.

### 3.1 P1 Overlay (2 days). Spike folder: `presenter/spikes/p1-overlay`

Start the spike on the chosen (external) display. It is a full-screen overlay without input and keys, drawing a few sprites. Start the baseline beside it where a block says so.

- Spike: in `presenter/spikes`, `cargo run -p p1-overlay -- --show --display 0`. `--display <index>` is the index in the spike's display list (default 0); `--show` makes the overlay visible from the start. Start it from the folder where you want `p1-report.txt` (it is appended to at start and at every change).
- The spike opens a control window: Show overlay / Hide overlay, Log capabilities (P1.6), a display list (click a row to move the overlay, P1.5), and two buttons to get topmost back: "1 hide then show" and "2 macOS level 1000" (P1.7). The overlay draws six squares of 72 pt (corners A to D, centre E, off-centre F), not emoji.
- Baseline: in `presenter/spikes/electron-baseline`, `npx electron . -- --sprites=100 --display=<index>` (0 = first display of Electron's list; `--seconds=<n>` sets the run length, default 40; it quits by itself, or Ctrl+C).

**P1.1 Per-pixel transparent.** Both.
1. Put the spike over a busy desktop with windows behind it.
2. Look at the overlay at 100 % display scale. Switch the display to 150 % and look again.
3. Pass: the desktop is visible through every pixel the sprites do not cover. No black, white or opaque frame or background, at 100 % and at 150 %.
4. Evidence: one screenshot per scale per OS. [plan P1 criterion 1] OPEN: macOS has no "150 %" setting under that name. Which scaled resolution counts there? Ask the owner; write what you used in the note.

**P1.2 Click-through and hover under the overlay.** Both.
1. Put a button (any app with a hover effect) under the overlay.
2. Move the mouse over it. Click it.
3. Pass: the hover effect shows and the click reaches the button, with the overlay running above.
4. Evidence: a short screen recording showing hover and click. [P1 criterion 2]

**P1.3 No activation.** Both.
1. Start PowerPoint (Windows) or Keynote (macOS) and put it in focus.
2. Start the overlay. Look at which window has focus. Open alt-tab (Windows) or cmd-tab (macOS). Look at the taskbar (Windows) or the Dock (macOS).
3. Pass: focus stays in PowerPoint or Keynote. The overlay is in none of alt-tab, cmd-tab, taskbar or Dock.
4. Evidence: screenshots of the switcher and of the taskbar or Dock. [P1 criterion 3]

**P1.4 Above a running slideshow, wherever the baseline is.** Both; two result cells (spike, baseline).
1. Cases: PowerPoint on Windows; Keynote and PowerPoint on macOS. Use the same slideshow, machine and display for both programs.
2. For each case run the baseline first, then the spike. Start the slideshow, start the overlay.
3. Advance slides by mouse click, then by key. Switch away from the slideshow (alt-tab or cmd-tab) and back.
4. Pass: the spike's overlay is above the slideshow in every case where the baseline is, and it is still above after advancing by click, by key, and after switching away and back.
5. A case where the baseline is not on top either: write "product limit" in the baseline cell and do not count it against the spike.
6. Evidence: screen recording per case, spike and baseline. [P1 criterion 4]

**P1.4a macOS, own full-screen Space (absolute).** macOS only; two result cells, but the baseline result does not change the rule.
1. Start Keynote and then PowerPoint in full-screen mode, so each slideshow runs in its own full-screen Space.
2. Start the overlay. Look at whether it is above the slideshow.
3. Pass: the overlay is above the slideshow in its own Space, whether or not the baseline manages it. (The baseline probably fails here: it never sets the option that shows a window in all Spaces. That does not excuse the spike.)
4. If it fails, try the alternatives of P1 (end of section 3.1) before you write a defect. The plan's last route, raw AppKit calls, cannot be tried from the spike: it has no raw window handle at the pinned version (Owner review 54). If the two ways of that list fail, write the defect and say that the raw route was not tried. Whether that is an OS limit or a Rune defect is then the owner's decision: there is no automatic flip.
5. Evidence: screen recording per program. [P1 criterion 4a; plan §4.0 rule 2]

**P1.5 External display.** Both.
1. Put the presenter view on the built-in display and the slideshow on the external one.
2. Start the overlay and choose the external display.
3. Pass: the overlay is on the external display, over the slideshow, and not on the built-in one.
4. Evidence: photo or screenshot of both displays. [P1 criterion 5]

**P1.6 `capabilities()` reports what was observed.** Both.
1. Run the spike's report. It prints what Rune says about the overlay (transparency, click-through, topmost and so on).
2. Compare each printed line with what you saw in P1.1-P1.5.
3. Pass: the printed report agrees with what you observed. List each disagreement in the note.
4. Evidence: the printed report, saved as a text file, next to your observations. [P1 criterion 6]

**P1.7 A documented way to get topmost back.** Both.
1. If topmost is lost at any point during P1.4, try, in this order: hide and show the overlay (on Windows this sets topmost again without activating); `set_macos_level` (macOS). Only these two ways can be tried. The library gives no raw window handle at the pinned version.
2. Pass: at least one way brings the overlay back on top, and you wrote down exactly what you did. If topmost is never lost, write "not needed" and try the first way once on purpose.
3. Evidence: the written steps and a short recording. [P1 criterion 7]

**If P1 fails, try in this order** (each only for the failing case):
1. `set_macos_level(1000)` (button 2 of the spike).
2. `WindowOptions::overlay` with `set_click_through` (a code change in the spike; note the diff).
There is no third way. The plan's third way, a raw-handle patch from `on_created`, cannot be built: `OverlayHandle` gives no raw window handle at the pinned version (PROGRESS.md, Owner review 54), the same fact as in P1.7.
Then write a defect. Trigger T1 may fire only if the baseline passes the case (or it is P1.4a), neither of the two works, and the cause is in Rune's windowing. The same holds for transparency, click-through and no-activation, which the baseline is known to deliver.

Extension day: if the item is inconclusive (not finished, or the result is ambiguous), it gets one extension day.

### 3.2 P2 Tray and shell (0.5 day). Spike folder: `presenter/spikes/p2-shell`

The spike has a tray icon with a four-item menu and a window. It keeps running when the window closes. Each change of its six status lines is appended to `p2-report.txt` in the current folder: attach it as evidence. Nothing in it touches the network.

- Windows: in `presenter/spikes`, `cargo build -p p2-shell`, then run `target\debug\p2-shell.exe`. For P2.5 start that exe twice (not `cargo run`).
- macOS: `cargo build -p p2-shell`. P2.4 and P2.5 need a bundled `.app`: install the `rune` tool once with `cargo install --git https://github.com/anomalyco/rune --rev eb4f479589ca25ded8e15c0324ee300c4e393581 rune-cli`, then run `rune bundle` in `presenter/spikes/p2-shell` (it gives `p2-shell.app`). The bundle was never made on the development box. OPEN: the spike sets no `LSUIElement` itself; look into the bundle's `Info.plist` and note whether it is there (it decides P2.4).

**P2.1 Icon and menu.** Both.
1. Start the spike. Look for the tray icon.
2. Left-click it. Right-click it.
3. Pass on Windows: the icon and the four-item menu appear; left click fires `Activate`; right click opens the menu.
4. On macOS: write down exactly what left and right click do. The plan sets no pass number here. OPEN: is "recorded" enough for a pass on macOS, or is there an expected behaviour? Ask the owner; until then write "recorded" in the cell.
5. Evidence: screenshot of icon and menu; the written macOS behaviour. [P2 criterion 1]

**P2.2 Tray rectangle and anchoring.** Both.
1. Open the window from the tray.
2. Pass: `Tray::rect()` returns a rectangle (the spike prints it), and the window opens anchored to it: under the icon on macOS, above it on Windows. Window content size: 382 x 674 on Windows, 400 x 715 on macOS.
3. Evidence: screenshot showing icon and window, and the printed rectangle. [P2 criterion 2]

**P2.3 Close hides, Quit exits.** Both.
1. Close the window with its close button.
2. Check that the process is still running (Task Manager on Windows, Activity Monitor on macOS) and the tray icon is still there.
3. Choose Quit from the menu.
4. Pass: closing hides the window and the app keeps running; Quit exits cleanly (process gone, icon gone, no error dialog).
5. Evidence: screenshots of the process list before and after Quit. [P2 criterion 3]

**P2.4 No Dock icon.** macOS only.
1. Start the bundled spike. Look at the Dock.
2. Pass: no Dock icon appears while the app runs.
3. Evidence: screenshot of the Dock. [P2 criterion 4]

**P2.5 Second launch raises the first.** Both.
1. Windows: start the installed exe (from the P4 install, or a build the spike's README names), then start it a second time.
2. macOS: start the bundled `.app`, then run `open p2-shell.app` again or double-click it in Finder. Do not use `open -n`. Do not use `cargo run` for this test (that only tests the socket path).
3. Pass: the first instance's window comes up (on macOS it arrives as `on_reopen`) and no second process stays.
4. Evidence: process list after the second launch; screenshot. [P2 criterion 5]

**If P2 fails, try in this order:**
1. Use the `tray-icon` crate for the tray only (costs 1.5 days extra, counted in T3).
Extension day: as in 3.1.

### 3.3 P3 Sprites and no-GPU (1 day). Spike folder: `presenter/spikes/p3-sprites`, checker: `presenter/spikes/frame-check`

The spike shows sprites with Twemoji bitmaps. The baseline runs the same counts. Build once, in `presenter/spikes`: `cargo build --release -p p3-sprites -p frame-check` (the programs are then in `target/release/`). The run commands are in P3.1 step 2 (the seven runs), step 4 (`frame-check`), P3.2 (`--idle`) and P3.4 (`--sprites=50`). Other options: `--seconds=<n>` (default 40), `--display=<index>` (default the primary), `--refresh=<hz>` (default 60, used only for the P3.4 line), `--wake-ms=<n>`, `--seed=<n>`. Always write `--out=<file>` with the `=`. Each run quits by itself and prints the file it wrote.

**P3.1 The sprite protocol (target: 300 sprites at the display rate).** Both; two result cells (Rune, baseline). Run on each machine's integrated GPU, at the native resolution (4K on the external display if available).
1. One protocol for both apps. Counts: 100, 150, 200, 250, 300, 350, 400 (seven runs per app per machine).
2. Each run: 5 s warm-up, then 30 s measured. Same machine, same display, nothing else animating. Keep a 60 fps screen recording of every run. Build once in `presenter/spikes` with `cargo build --release -p p3-sprites -p frame-check`. Then run the Rune spike (the `=` after `--out` is required):

   ```
   p3-sprites --sprites=100 --out=rune-frames-100.txt
   ```

   Repeat for 150, 200, 250, 300, 350 and 400. Run the baseline the same way with `npx electron . -- --sprites=100` (its file is `frames-100.txt`), for the same seven counts.
3. Each app writes one timestamp per frame: the baseline per `requestAnimationFrame` callback; the Rune spike per drawn frame (`on_frame_encoded`). The same rule holds for all techniques of Rune (`Live` values, timer thread, `Compositor`).
4. Run `frame-check` once on all timestamp files, in the folder that holds them:

   ```
   frame-check --refresh 60 rune-frames-*.txt electron-baseline/frames-*.txt
   ```

   Use the refresh rate of the display in place of `60`. Adjust the baseline path if its files are in another folder.
5. A count passes when every 1 s window has at least refresh minus 1 frames (59 on a 60 Hz display) and no frame interval is longer than 1.5 times the refresh period.
6. `N_rune` = the highest count Rune passes by its best technique. `N_base` = the highest count the baseline passes. Write both in section 5.
7. Diagnostics, written down but not part of pass or fail: `surface_stats()` once a second (`per_second.presents`, `timeouts`, `outdated`, `occluded`, `unpaced`) and `pacing`. Expected: `DisplayLink` on macOS and on the Windows GPU path (`Vsync` is also healthy). A smooth run that reports `Unpaced` is not failed for that.
8. This is an approximation of "no dropped frames": a drawn frame is not the same as a rAF callback. The recordings are the evidence.
9. Evidence: the seven timestamp files per app, `frame-check` output, recordings. [P3 criterion 1; plan P3.1]

**P3.2 Zero presents when idle.** Both.
1. Start the spike with the sprite list empty: `p3-sprites --idle --seconds=15`. Nothing is spawned.
2. From the 11th second it prints `P3.2 presents in the last 10 s: <n>` (the difference of `totals.presents` over 10 s; the totals are used, not `per_second`, which only falls to zero after two seconds of rest).
3. Pass: the printed number is 0.
4. Evidence: the printed line. [P3 criterion 2]

**P3.3 Twemoji looks right.** Both.
1. Show a sprite at 72 pt.
2. Compare it with the reference screenshots (for example `artwork/screenshots/Session.png`).
3. Pass: it looks like the reference. OPEN: the plan gives no measurable rule for "looks like". Who judges, and what counts as a difference (colour, size, blur)? Write what you see in the note; the owner decides.
4. Evidence: screenshot of the sprite next to the reference. [P3 criterion 3]

**P3.4 Windows VM without GPU.** Windows VM only.
1. Start the spike in the VM with no GPU passthrough. Open the main window.
2. Run the overlay with 50 sprites at 1080p: `p3-sprites --sprites=50 --out=rune-frames-50.txt` (add `--refresh=<hz>` if the VM's display is not 60 Hz). Read the frame rate from the timestamp file.
3. Pass: the app starts; the main window is usable; and the overlay draws at least 30 frames per second with 50 sprites at 1080p, or it is detected as too slow.
4. `Unpaced` is expected here. Write the measured frame rate in the note: it is the input to the plan's thresholds for the no-GPU case (§8.1).
5. "Detected as too slow" means: the spike prints a line that starts with `P3.4 TOO SLOW:`. It checks from the third second on. It prints this line when the average frame interval of the last second is more than twice the refresh period. Write the measured rate too.
6. Evidence: the VM screenshot and the timestamp file. [P3 criterion 4]

**If P3 fails, try in this order:**
1. Timer-thread `Live` updates.
2. A `Compositor` pass.
Then trigger T2 (section 5) decides, using only `N_rune` and `N_base`.
Extension day: as in 3.1.

### 3.4 P4 Bundle and update (1.5 days). Spike folder: `presenter/spikes/p4-update`

Needs PREP-1 (scratch repo) and PREP-2 (VM snapshots). Never use the real plodo repository: `release.sh` refuses it.

Tools, once per build machine (macOS, and Windows in Git Bash): `cargo`; `gh`, logged in to the scratch repo (`gh auth status`); and two tools of the Rune repository at the pin:

   ```
   cargo install --git https://github.com/anomalyco/rune --rev eb4f479589ca25ded8e15c0324ee300c4e393581 rune-cli
   cargo install --git https://github.com/anomalyco/rune --rev eb4f479589ca25ded8e15c0324ee300c4e393581 rune-update --features manifest-sign --bin rune-update-sign
   rune-update-sign keygen
   ```

`keygen` prints a seed (secret: keep it in the environment only, it is `P4_SIGN_KEY`) and `public_key_hex` (`P4_UPDATE_PUBKEY`, compiled into the app; without it the app refuses to check). This is a throwaway key for the scratch repo, not the release key of the product. The macOS half of the spike was never compiled and `release.sh` was never run (only `bash -n`): Owner review 57.

**P4.1 Install.** Windows and macOS.
1. Windows: build the setup (`win-setup`). On a machine that has 1.0.1 in `...\Programs\plodo`, run it. It installs per user.
2. Start the app from the Start menu.
3. Pass on Windows: the install root is `%LOCALAPPDATA%\Programs\plodo-presenter`; the old `...\Programs\plodo` folder is untouched (compare file list and dates before and after); no `plodo://` key is registered.
4. macOS: open the `dmg` and run the `.app`. It is ad-hoc signed; get past Gatekeeper by hand. Pass: the dmg opens and the app runs. (On Windows too, SmartScreen is passed by hand.) First run: expect to fix small things; note what you changed.
5. Evidence: folder listing before and after; registry export or screenshot of `HKCU\Software\Classes`; screenshot of the running app. [P4 criterion 1]

**P4.2 Publish N and N+1.** Both OS payloads.
1. Run the release script against the scratch repo to publish version N and then N+1, once per OS (Windows in Git Bash; on macOS the script signs ad hoc). In `presenter/spikes/p4-update`:

   ```
   P4_REPO_OWNER=<owner> P4_REPO_NAME=<scratch-repo> P4_UPDATE_PUBKEY=<hex> P4_SIGN_KEY=<seed> ./release.sh
   ```

   N: keep `version = "0.1.0"` in `p4-update/Cargo.toml` and run it; install the result (`p4-update-0.1.0-setup.exe` on Windows, the dmg on macOS). N+1: set `version = "0.1.1"` and run it again with the same key and variables. Optional: `P4_CHANNEL=beta` (default `stable`). First run: expect to fix small things; note what you changed.
2. Pass: both are normal releases; a signed `latest.json` names the `win-zip` and `app-zip` payloads.
3. Evidence: the release page URL and the `latest.json` file. [P4 criterion 2]

**P4.3 Apply an update through the signed feed.** Both.
1. Install N. Start it.
2. Pass: N finds N+1 through the signed manifest, downloads the payload, verifies the Ed25519 signature (mode `Required`), swaps and relaunches as N+1.
3. Then publish a copy of the payload with one byte flipped: download the `*.zip` asset of N+1, run `printf '\x00' | dd of=FILE bs=1 seek=1000 conv=notrunc`, upload it over the original with `gh release upload v0.1.1 FILE --clobber --repo OWNER/REPO`, and press "Check for updates" in an installed N. Pass: the check ends in "Update refused or failed" and the app stays on N. Redo the release afterwards. Every state is a line in `p4-report.txt` (Windows `%LOCALAPPDATA%\plodo-presenter-p4`, macOS `~/.local/share/plodo-presenter-p4`).
4. On Windows, after N to N+1: there is no `HKCU\Software\Classes\plodo` key, and the Uninstall entry still points at `...\Programs\plodo-presenter`.
5. macOS runs this with `MacTeamPolicy::Disabled` (the spike is ad-hoc signed).
6. Evidence: the app's version before and after; log of the refusal; registry screenshots. [P4 criterion 3]

**P4.4 Legacy hand-over, Windows, the Rune-dependent half.** Windows VM snapshots only.
Run two cases, each from a fresh restore of its snapshot (check the version first, see PREP-2), with networking on only to the scratch repo, which is what `app-update.yml` now names:
1. Case (a), 1.0.1: start it, "Check for updates", then "Sure".
2. Case (b), 0.7.3: just start it and quit it (the unattended path).
3. For each case write step by step: what is downloaded (expected: our unsigned setup is accepted, because the old installs check no publisher) and the exact arguments our exe receives.
4. Pass, for each case:
   - our exe is started with the flags the argument shim forwards: `--quiet --no-launch [--desktop-shortcut]` for 0.7.3; `[--desktop-shortcut]` for 1.0.1;
   - Rune's setup installs into `plodo-presenter`;
   - in the silent case (b) it shows no window and does not launch the app;
   - the Start-menu `plodo.lnk` now starts 2.0;
   - the old folder is untouched by the installer;
   - the machine is never without a working plodo;
   - plus the addition in section 6.
5. Not part of the gate: the loop breaker (Desktop and pinned shortcuts start 2.0; quitting the old exe downloads nothing). It is not written yet.
6. Start the inventory of the old install: folder, uninstall key, `plodo://` keys, shortcuts, data and cache folders.
7. Evidence: step-by-step notes, the received arguments, before/after folder listing, screenshots of Start menu and Desktop. [P4 criterion 4]

**P4.5 Signed output.** Only if the owner has given working signing credentials (Q4).
1. `rune bundle` makes an Authenticode-signed setup.exe (through `WINDOWS_SIGN_CMD`) and a notarized, stapled dmg. Repeat P4.4 with the signed setup.
2. Pass: both outputs are signed as stated. This matters for SmartScreen and our own publisher policy only: the old Windows installs accept any publisher.
3. Without credentials: write "not run". That does not fail the gate (it stays in a later milestone).
4. Evidence: signature details, notarization result. [P4 criterion 5]

**If P4 fails, try in this order:**
1. The same cycle at OpenCode's Rune revision.
2. The fallback updater.
3. Inno Setup and `create-dmg`.
4. Signing as a separate step.
5. A fork patch for the install folder.
Costs of replacements go into the T3 sums (section 5).
Extension day: as in 3.1.

## 4. Result tables

Fill one table per item. Write PASS, FAIL, "product limit", "not run" or "recorded" in a cell; the number or file name goes in the note or evidence column. The 09-spike-results.md table is `#`, step, result, time, evidence: copy the row's result, evidence and note into those columns.

### P1 Overlay

| id | Windows 11 (spike) | Windows 11 (baseline) | macOS (spike) | macOS (baseline) | evidence file | note |
|---|---|---|---|---|---|---|
| P1.1 | | n/a | | n/a | | |
| P1.2 | | n/a | | n/a | | |
| P1.3 | | n/a | | n/a | | |
| P1.4 | | | | | | |
| P1.4a | n/a | n/a | | | | |
| P1.5 | | n/a | | n/a | | |
| P1.6 | | n/a | | n/a | | |
| P1.7 | | n/a | | n/a | | |

OPEN: the plan runs "every P1 slideshow case" with the baseline, which is P1.4 and P1.4a. Whether P1.1-P1.3 also need a baseline run is not said. The tables leave them "n/a".

### P2 Tray and shell

| id | Windows 11 | macOS | evidence file | note |
|---|---|---|---|---|
| P2.1 | | | | |
| P2.2 | | | | |
| P2.3 | | | | |
| P2.4 | n/a | | | |
| P2.5 | | | | |

### P3 Sprites and no-GPU

| id | Windows 11 (Rune) | Windows 11 (baseline) | macOS (Rune) | macOS (baseline) | Windows VM without GPU | evidence file | note |
|---|---|---|---|---|---|---|---|
| P3.1 (`N_rune` / `N_base`) | | | | | n/a | | |
| P3.2 | | n/a | | n/a | n/a | | |
| P3.3 | | n/a | | n/a | n/a | | |
| P3.4 | n/a | n/a | n/a | n/a | | | |

### P4 Bundle and update

| id | Windows 11 | macOS | Windows VM 1.0.1 | Windows VM 0.7.3 | evidence file | note |
|---|---|---|---|---|---|---|
| P4.1 | | | n/a | n/a | | |
| P4.2 | | | n/a | n/a | | |
| P4.3 | | | n/a | n/a | | |
| P4.4 | n/a | n/a | | | | |
| P4.5 | | | n/a | n/a | | |

## 5. The arithmetic sheet

### T2: sprites (only P3.1 numbers; the recordings are evidence, not a second rule)

Use this on the same machine and display for both numbers, from the protocol of P3.1.

| input | Windows 11 | macOS |
|---|---|---|
| `N_base`: highest count the baseline passes (0 if none) | | |
| `N_rune`: highest count Rune passes by its best technique | | |
| 0.8 x `N_base` | | |
| `min(300, 0.8 x N_base)` | | |

Formula: **T2 fires only if `N_rune < min(300, 0.8 x N_base)`.** Rune must miss both the product target (300) and the relative bar.
- If `N_rune >= 300`: T2 cannot fire whatever the baseline reaches. The result only sets the particle cap.
- If `N_base` is 0: T2 cannot fire. A low result on both is a product limit.

The gate "Go" rule also needs P3.2 to pass and `N_rune >= min(300, 0.8 x N_base)`.

### T3: cost rule (do it after the gate, with the owner)

| input | days | measured / chosen |
|---|---|---|
| base of `R` | 44.5 | fixed |
| tray through the `tray-icon` crate (if the Rune tray must be replaced) | 1.5 | yes / no |
| browser-download updater (if `rune-update` must be replaced) | 2 | yes / no |
| Inno Setup + `create-dmg` instead of `rune bundle` | 3 | yes / no |
| our own overlay module on raw handles (use the figure the P1 findings support) | 5-7 | |
| `Sigma` = sum of the extra costs of every Rune built-in that must be replaced | | |
| base of `G` | 58 | fixed |
| reuse actually achieved (each item credited only if it was really produced; at most 2.5) | | |

Formulas:
- `R = 44.5 + Sigma`
- `G = 58 - reuse achieved` (so `G` is 55.5 to 58)
- **Flip if `R - G > 1.5`; stay if `R - G < -1.5`; anything within +/-1.5 days goes to the owner with both sums.**

| `R` | `G` | `R - G` | outcome |
|---|---|---|---|
| | | | |

OPEN: which items of the GPUI fallback delta (`10-gpui-fallback-delta.md` section 3) count as "reuse", and what each is worth, is not defined in the plan text this runbook was written from. Ask the PM before filling in "reuse achieved".
OPEN: who picks the overlay-module figure inside 5-7 days? The plan says "use the figure the P1 findings support". Ask the PM.

## 6. P4.4 pass rule, with the Desktop shortcut

On top of the pass list in P4.4 (the plan's rule with the addition of review round 5, finding 6):
- When `--desktop-shortcut` was forwarded, the user-Desktop `plodo.lnk` starts 2.0. Rune's installer writes it into the user's Desktop folder under the same name as the old link and overwrites it.
- Public Desktop shortcuts and the taskbar pins stay with the loop breaker, which is not part of the gate. Do not fail P4.4 for them. Write what they start in the note.
- Test: after the hand-over in a case where `--desktop-shortcut` was forwarded, double-click the user Desktop `plodo.lnk`. Pass: 2.0 starts. Case (b) 0.7.3 may not forward the flag; then write "flag not forwarded" and skip this check.

## 7. Defects

Write a row into the "Defects" table of `09-spike-results.md` whenever a criterion fails in a way you can repeat. Columns: id, date, OS, build, what was done, what happened, trigger candidate.

- What was done: the steps, so someone else can repeat them.
- What happened: what you saw, with the evidence file name.
- OS and build: exact OS version, display setup, and the spike's build (git revision or file name).
- Trigger candidate: T1 (overlay), T2 (sprites), T3 (cost), T4 (a Rune defect that blocks a tier-1 requirement, has no in-Rune workaround and cannot be fixed in our fork within about 3 days), T5 (upstream withdrawn or relicensed). Write "none" if you cannot tell.
- A trigger needs a written defect. "Not finished" or a time box running out is never a failure.
- If the Electron baseline fails the same case on the same machine, the row is a product limit: write that in the row. It is not a trigger. The one exception is P1.4a.
- Try the alternatives of the item first (end of each item's section 3 part).
- Not triggers: anything Linux-only; `rune-update` failing alone (a fallback updater exists); signing not fitting `rune bundle` alone (sign as a separate step); a missing option that a small patch in our fork adds (for example the install folder).

## 8. The gate decision

Made at the end of day 5, or after the extension days. Tier 1 only. No Linux result counts, and none is needed.

| outcome | condition | who decides |
|---|---|---|
| Go with Rune | P1.1-P1.3 and P1.5 pass on both OSes; P1.4 passes wherever the baseline passes; P1.4a passes on macOS; P3.2 passes; `N_rune >= min(300, 0.8 x N_base)`; and `R - G < -1.5` | Owner signs it in `09-spike-results.md` |
| Product limit, not a failure | anything the baseline fails too (goes into the README's known limits; for sprites, into the particle cap) | recorded by the operator, confirmed by the owner |
| Go with notes | P2 or P4 items fail but have an absorbed alternative: recorded with its cost, added to the later milestones | Owner |
| Owner's call | `R - G` within +/-1.5 days; or P1.4a fails and no route fixes it (T1) | Owner |
| Inconclusive | an item is not finished, or its result is ambiguous: it gets its one extension day (at most 2 in the whole gate). If still inconclusive: stop, extend again, or flip | Owner (not automatic) |
| Flip to GPUI | a written-down defect that meets T1, T2, T3 or T4; whether it happens without a new review round depends on the owner's answer to question Q1 | Owner, by Q1 |

If the two machines are not available, the gate cannot be run by an agent alone: that is a prerequisite the owner provides (Q11).

## 9. Day plan (suggested)

- Day 0 (0.5 d): PREP-1 to PREP-4. Start check of the baseline on both machines.
- Day 1: P1.1-P1.3 and P1.5-P1.6 on Windows, then P1.4 with the baseline.
- Day 2: P1 on the Mac, including P1.4a; P1.7. Write defects while it is fresh.
- Day 3 morning: P2 on both machines (0.5 d). Afternoon: start P3.1 runs on Windows.
- Day 3 evening to day 4 morning: P3.1 on the Mac, P3.2, P3.3, P3.4 on the VM; run `frame-check`.
- Day 4 afternoon: P4.1 and P4.2 on both OSes.
- Day 5: P4.3 on both OSes, P4.4 on the two VM snapshots, P4.5 only with credentials.
- End of day 5: fill the tables and section 5, then the decision (section 8).
- Extension days: one per inconclusive item, at most 2 in total, taken after day 5.
