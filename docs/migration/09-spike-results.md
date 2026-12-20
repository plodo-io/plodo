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
