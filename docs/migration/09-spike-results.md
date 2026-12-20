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
