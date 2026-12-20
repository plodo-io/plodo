# Spike results

Results of spikes and gate items for the presenter rewrite, one row per criterion. Each section names the date, machine, rev and toolchain, so a result can be repeated.

## L0 - Rune on Linux, headless (tier 2, not a gate item)

- Date: 2026-12-20. Machine: Linux 7.0.0-44-generic x86_64, AMD Ryzen 7 255 (Radeon 780M iGPU), no Vulkan loader/ICD installed, no display server (DISPLAY and WAYLAND_DISPLAY unset).
- Rev: `eb4f479589ca25ded8e15c0324ee300c4e393581` (dev). Toolchain: 1.99.1 (the rev's `rust-toolchain.toml` says 1.99.1 and adds clippy, rustfmt, wasm32 target).
- Spike: `presenter/spikes/rune-linux-check/` (own workspace, rune by git URL + rev, one 382x674 window: a coloured box and one text line).

| # | Step (command) | Result | Time | Evidence |
|---|---|---|---|---|
| 1 | `git clone --mirror https://github.com/anomalyco/rune`; `cat-file -t <rev>`; `git show <rev>:LICENSE` | commit exists; MIT, (c) 2026 Anomaly; upstream HEAD `f89a243c` | 28 s | `/srv/dev/repos/rune-mirror.git` |
| 2 | `git clone --shared --no-checkout` + detached checkout at the rev | read README, docs/api-index.md, examples/hello | - | `/srv/dev/repos/rune-src` |
| 3 | spike written from examples/hello | compiles | - | `presenter/spikes/rune-linux-check/src/main.rs` |
| 4 | `cargo check` | exit 0, no warnings in tail; 162 MB target | 1 m 58 s cold | - |
| 5a | `cargo build` (debug) | ok; 3.3 GB target | 2 m 02 s | - |
| 5b | `--snap snap.png --size 382x674 --scale 1` (no display vars) | PNG 382x674, not blank (dark bg, blue box, text, read by eye) | 0.24 s | `spikes/rune-linux-check/evidence/snap.png` |
| 5c | `--tree tree.json` | contains "plodo rune check", 3 layout nodes | <1 s | `evidence/tree.json` |
| 5d | `--list-windows` | prints `main` | <1 s | - |
| 6a | `cargo test` (in-process `Runtime`) | 1 passed (`find("swatch")` found) | 3 s | - |
| 6b | `cargo check` with rune-kit + rune-update | not run | - | - |
| 6c | where the `rune` CLI lives | `crates/rune-cli`; install by `cargo install --git ... --rev <rev> rune-cli`; not installed here | - | `rune-src/README.md` l.85-95 |

**Outcome: A (PASS).** Check is clean, and headless `--snap` and `--tree` give a correct, non-blank PNG and a tree with our text, with no display server.

Note (not a defect): headless found no GPU (no Vulkan loader/driver: `libvulkan` and `/usr/share/vulkan/icd.d` absent) and fell back to Rune's `CpuPainter` by itself, with a log line. Snapshots from this box are therefore CPU-rendered; pixel parity with GPU output on macOS/Windows is not established. Installing `libvulkan1` + `mesa-vulkan-drivers` (Ubuntu) would be needed to test the GPU path.

API names of plan lines 344-348 against source: all matched (`--snap/--tree/--list-windows/--size/--scale`, `Runtime::new(state, view, (w,h), Env::new(dark, scale))`, `rt.frame`, `rt.find`). `AppSpec::new(title, size, State::default, view)` and `rune::run` are the entry points; `App::headless_runtime` not compiled.

Sizes: mirror 347 MB; spike target 4.1 GB after check, build and test; /srv/dev had 25 GB free at the end.

**Disk and rebuild (2026-12-20, T55)**

- Target before the clean: 4.1 GB (`presenter/spikes/rune-linux-check/target`). Removed with `cargo clean` to free disk.
- Kept: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `src/`, `evidence/` in the spike folder; the mirror `/srv/dev/repos/rune-mirror.git` (347 MB) and the checkout `/srv/dev/repos/rune-src` (320 MB), both still needed.
- Rebuild: `cargo build` in the spike folder, about 2 minutes, 3.3 GB of target, as rows 4 and 5a of the table say.
- Rule: one debug build of Rune costs 3.3 GB of target; check free space before building.

### Defects

| id | date | OS | build | what was done | what happened | trigger candidate |
|---|---|---|---|---|---|---|

## M0a gate, P1 Overlay on macOS (2026-12-20; P1.5 and the Windows half are open)

- Machine: MacBook with Apple M2, macOS 27.0.1 (26A434), one built-in Liquid Retina display (2940x1912 px, scale 2, the only display). Rune rev `eb4f479589ca25ded8e15c0324ee300c4e393581`, toolchain 1.99.1. Spike: `presenter/spikes/p1-overlay` run as `target/debug/p1-overlay --show --display 0` (debug build).
- Evidence: `presenter/spikes/p1-overlay/evidence/macos-m2/` (`p1-report*.txt`, `p1_2_square_over_button.png`, `clicktarget.swift`, `p1_4_keynote_*.png`, `p1_4_powerpoint_*.png`). Captures that show the operator's desktop or terminal (P1.1, the switch-away frames, P1.7) are not in the repo. Run with the operator present: a Keynote deck and a PowerPoint deck of three slides were built by AppleScript, played, and closed again.

| # | Criterion | Result | What was seen |
|---|---|---|---|
| P1.1 | Per-pixel transparent | PASS at scale 2 (Retina); the "150 %" case is OPEN (macOS has no such setting; the plan's question to the owner stays open) | Six squares A to F drawn over a desktop picture, a terminal window, the spike's own window, the menu bar and the Dock; no opaque or black frame anywhere |
| P1.2 | Click-through and hover | PASS | A test window (`clicktarget.swift`) with a button was placed so square E lay directly over it (`p1_2_square_over_button.png`); a synthesized hover and click reached the button (`hover.txt`, `clicked.txt` written) |
| P1.3 | No activation | PARTIAL | With the overlay on screen, keys and clicks reached the running slideshow in Keynote and in PowerPoint (P1.4), so the overlay does not take keyboard focus or mouse clicks. The overlay's own effect on the frontmost app, the app switcher and the Dock is still NOT SEPARABLE from the spike's control window, which is a normal app window and appears in the Dock. A clean test needs the overlay shown from a trigger that does not activate the spike. The product overlay (`plodo`) drew over other apps without taking focus (Owner review 88) |
| P1.4 | Above a running slideshow | PASS for Keynote and PowerPoint on macOS (spike cell); the baseline cell was not run (the spike passes, so the baseline cannot change the result) | Overlay on before the show started. Keynote 16.0 and PowerPoint (Danish UI) slideshows: overlay above in the first frame, after advancing by key (Keynote: two Left arrows; PowerPoint: Right arrow), after advancing by a click at the screen centre (directly under square E: the click went through and advanced the slide, in PowerPoint to the end screen), and after switching to Warp and back by activation. Evidence: `evidence/macos-m2/p1_4_keynote_*.png`, `p1_4_powerpoint_*.png`. Not tested: switching with a real Cmd-Tab (synthesized Cmd-Tab does not open the macOS app switcher) |
| P1.4a | macOS own full-screen Space | PASS for Keynote; NOT PROVEN for PowerPoint | Keynote played in a full-screen Space (black bars, the Dock hidden); the overlay was above it, and when another app was activated the squares were also over that Space's desktop. PowerPoint's show window showed the Dock at first, so it was probably not a native full-screen Space; the overlay was above it in every frame, but this is not the P1.4a case. The raw-AppKit route was not needed |
| P1.5 | External display | NOT RUN | The Mac has only its built-in display |
| P1.6 | `capabilities()` agrees with what was seen | PASS for what was tested | Report: `always_on_top`, `click_through`, `placement`, `global_pointer` Supported; `nonactivating_keys`, `idle_inhibit`, `shortcuts_inhibit`, `outside` Unsupported; `capture_exclusion` Unknown. Observed: topmost (above the menu bar and Dock) and click-through agree. `placement` and `global_pointer` were not exercised; the Unsupported and Unknown lines were not tested |
| P1.7 | Way to get topmost back | PASS ("not needed", the first way tried once on purpose) | Topmost was never lost. Pressing "1 hide then show" and then "2 macOS level 1000" in the control window each logged a `re-assert` block in `p1-report.txt`, the overlay was visible afterwards and its window number changed (42192 to 42211). Nothing was lost, so nothing was shown to be recovered |

Overlay surface reported by Rune: `Metal on Apple M2 (IntegratedGpu), PostMultiplied, Bgra8Unorm`, window number 42192.

## M0a gate, P2 Tray and shell on macOS (2026-12-20; the Windows half is open)

- Machine: MacBook with Apple M2, macOS 27.0.1, one built-in display. Rune rev `eb4f479589ca25ded8e15c0324ee300c4e393581`. Spike `presenter/spikes/p2-shell`, run as `target/debug/p2-shell` (P2.1 to P2.3) and as the bundle `target/bundle/p2-shell.app` (P2.4, P2.5).
- Bundle: `cargo install --git ... rune-cli` fails here (`could not find rune-cli ... with version *`, the crate is not found by a git install at that rev). It builds from the checkout: `cargo install --path ~/.cargo/git/checkouts/rune-c9b805e9ed8a3730/eb4f479/crates/rune-cli --root <dir> --target-dir <dir>` (27 s), then `rune bundle` in `presenter/spikes/p2-shell` gives `target/bundle/p2-shell.app` (a 20 MB zip is made too). The runbook's `cargo install --git` line should say this (not edited yet).
- Evidence: `presenter/spikes/p2-shell/evidence/macos-m2/`. The first run's `p2-report.txt` was deleted by mistake; `p2-report-excerpt.txt` is a transcript of what was read from it and says so.

| # | Criterion | Result | What was seen |
|---|---|---|---|
| P2.1 | Icon and menu | RECORDED (the plan sets no pass number on macOS) | The blue disc shows in the menu bar when there is room (the operator's menu bar was full and hid it until an item was closed). Left click: an `Activate` event, the window toggles. Right click: a menu with Toggle plodo, Check for updates, a greyed `plodo v0.0.0`, a separator and Quit. Choosing Check for updates appends one line, no network |
| P2.2 | Tray rectangle and anchoring | PASS, with one quirk | `Tray::rect()` gave `[902, 12, 76, 44]` (physical pixels, so 38 x 22 pt) and the window opened with its top at the menu bar's bottom (y 66 px) and centred under the icon (x 540 px for an 800 px wide window, icon centre 940 px). Content size 400 x 715 pt. Quirk: on the very first click, which hid the window, the rectangle was `none` and the origin "not computed"; from the second click on it was present |
| P2.3 | Close hides, Quit exits | PASS | Close button: window hidden, process still there, icon still there; a tray click brought the window back. Quit from the menu: process gone, icon gone, no error dialog |
| P2.4 | No Dock icon (bundled) | PASS | No Dock icon; the system lists the process as `UIElement` and System Events reports `background only: true`. The OPEN question is answered: the bundle's `Info.plist` has no `LSUIElement` key (keys: CFBundleName, CFBundleIdentifier, CFBundleExecutable, CFBundlePackageType APPL, LSMinimumSystemVersion 13.0, NSHighResolutionCapable and the version keys); Rune sets the accessory policy at run time |
| P2.5 | Second launch raises the first | PASS | With the window hidden by a close, `open p2-shell.app` a second time brought the window up (`last tray event: reopen`, `reopen events: 1`), and one process remained. `second-launch events` stays 0 on macOS (it counts Windows second starts) |

Not done: the Windows half of every item; P2.1's question to the owner (is "recorded" enough on macOS?) stays open. The bundled run starts in `/`, so `p2-report.txt` is not written there; the window's status lines were the evidence.

## M0a gate, P3 Sprites on macOS, and the overlay optimization (2026-12-20; the Windows half is open)

- Machine: MacBook with Apple M2 (integrated GPU, Metal), macOS 27.0.1, one built-in display, 2940x1912 px at scale 2 (1470x956 pt), 60 Hz as Rune reports it (`pacing: display link`, 60 presents per second). Rune rev `eb4f479`, toolchain 1.99.1, release build of `presenter/spikes/p3-sprites`. Evidence: `presenter/spikes/p3-sprites/evidence/macos-m2/`.
- **Not run, by the owner's decision (2026-12-20): the Electron baseline** (P3.1's second cell, `N_base`, and so trigger T2's comparison). The x64 build of Electron 8.2.5 installed, but the run was dropped to put the effort into the Rust version. The runs were made while the operator's terminal (a streaming Claude Code session) and the menu bar were drawing, which the runbook asks to avoid.

| # | Criterion | Result |
|---|---|---|
| P3.2 | Zero presents when idle | PASS: `P3.2 presents in the last 10 s: 0` (the run printed it for seconds 11 to 15; `rune-frames-idle.txt`) |
| P3.1 | 300 sprites at the display rate, rule: every 1 s window has at least refresh minus 1 frames and no interval over 1.5 periods | FAIL at every count as built (seven runs, 100 to 400, 40 s each). The median interval is 16.68 ms (60 Hz) in all of them; the worst 1 s window is 55 to 59 frames; the longest interval 35 to 42 ms. `frame-check`: "no passing count". Late frames (over 25 ms) in 40 s: 100: 4, 150: 7, 200: 17, 250: 32, 300: 61, 350: 100, 400: 111. So the strict rule fails because of occasional single missed frames, and they grow with the count |
| P3.3 | Twemoji looks right | Not compared with a reference screenshot. Seen by eye on the live overlay: eight Twemoji bitmaps at 72 pt, sharp at scale 2. The owner judges |
| P3.4 | Windows VM without GPU | Not run (Windows) |

### What the late frames are (measured)

- **Not the animation code.** `poll` takes 0.05 ms and a view rebuild 0.4 ms (max about 1 ms) at 400 sprites.
- **A rebuild on nearly every frame, though.** With a steady count, sprites die about as often as frames are drawn, so the 400-child view was rebuilt about 57 times a second. A fixed pool (the elements built once; a finished sprite restarts in place with a new flight, so the view is never rebuilt) cut the encode time at 400 sprites from median 3.7 ms and maximum 11.4 ms to median 3.0 ms and maximum 4.3 ms, and late frames from 66 to 30 (25 s windows, same run length).
- **What is left is the GPU or compositor, not the CPU.** Late frames have normal encode times (3.3 ms against 3.0 ms). Halving the sprite size (a quarter of the pixels) took late frames at 400 sprites from about 30 to 4. So it is fill-rate: full-screen transparent window, 400 blended 72 pt bitmaps at scale 2.
- **Rune cannot cap an overlay's frame rate** (`ambient_fps` is ignored for overlays; a 33 ms wake still presented about 58 frames a second). The levers are the number and size of the sprites.

### Adaptive limit (built, `--adaptive` in the spike; `plodo_core::throttle`, wired into the product overlay)

Every second: if more than 1 % of the frames were late, the limit falls by 20 % (floor 20); after 5 clean seconds it rises by 10 % up to the cap. Spike, cap 400, 60 s: the limit settled at about 150 to 215 sprites, nearly every second had 60 frames and 0 late, and 4 late frames in the whole run (a fixed 400 has about 30 in 25 s). The product overlay applies the limit as a soft limit on new spawns (nothing vanishes at once).

### CPU and memory of the spike (top, samples 2 to 5 of 3 s, percent of one core; this Mac has 8 cores)

| mode | CPU | memory |
|---|---|---|
| overlay shown, nothing drawn | 0.0 % | 60 MB |
| original design, 100 sprites | 17.8 % | 97 MB |
| original design, 400 sprites | 23.2 % | 113 MB |
| pool, 100 sprites | 11.4 % | 94 MB |
| pool, 400 sprites | 19.0 % | 109 MB |
| adaptive, cap 400 (about 150 to 215 in flight) | 16.1 % | 100 MB |
| adaptive, cap 150 | 12.4 % | 95 MB |

About 60 MB of the memory is the bare full-screen overlay (its surface at scale 2 is 2940x1912 px). A smaller overlay window (`OverlayPlacement::Rect`) or a lower backing scale would cut it, but the particles' start positions are relative to the full screen, so that is a larger change; not done. Decision for the owner: the default cap (400, plan B7) is above what this Mac holds at 60 frames per second; with the throttle it settles by itself.

### P3 addendum: native emoji, rotation, area, hiding (2026-12-20, Apple M2, release build of `p3-sprites`, 100 sprites, pool mode, percent of one core, samples 2 to 5)

| variant | CPU | memory |
|---|---|---|
| bitmap sprites | 10.3 % | 94 MB |
| bitmap, animated opacity | 10.5 % | 95 MB |
| native emoji as text | 12.9 % | 102 MB |
| native text, animated opacity | 13.2 % | 102 MB |
| native text, opacity and live rotation | 14.1 % | 102 MB |
| overlay at 65 % of the width | 10.9 % | 69 MB |
| overlay at 40 % of the width | 11.1 % | 52 MB |
| overlay shown, idle | 0.0 % | 60 MB |
| overlay hidden after 4 s, idle | 0.0 % | 38 MB |
| overlay never shown | 0.0 % | 11 MB |

So native text, fading and tilt cost about 3 to 4 points together; the area changes memory and not CPU; hiding a shown overlay saves 22 MB. Updating the live values at 30 or 20 Hz (`P3_HZ`) left the presented rate at 60 and the CPU unchanged (14.2, 14.0, 13.8 %).

