# p3-sprites: gate P3 (sprites at the display rate), Rune side

Floating Twemoji in a transparent, click-through, full-screen overlay (the §7.3 view: one element per particle,
moved through `Live` offset/scale from `plodo_core::particles::pose`). One timestamp per **drawn** frame
(`OverlaySpec::on_frame_encoded`, outcome `Drawn`) goes to a file that `frame-check` reads. Written on Linux
without a display; run on the M2 Mac the same day (`evidence/macos-m2/`), not on Windows.

## Build (in `presenter/spikes`)

    cargo build --release -p p3-sprites -p frame-check

## The seven runs (same machine, same display, nothing else animating)

    p3-sprites --sprites=100 --out=rune-frames-100.txt        (then 150, 200, 250, 300, 350, 400)

Options: `--sprites=<n>` (1 to 400, default 300; the seven runs use 100 to 400, P3.4 uses 50), `--seconds=<n>` (default 40: 5 s warm-up + 30 s measured),
`--display=<index>` (default primary), `--out=<file>` (default `rune-frames-<sprites>.txt`), `--refresh=<hz>`
(default 60; only for the P3.4 line), `--wake-ms=<n>` (default 0 = next frame; 16 tests plan S2(a)), `--seed=<n>`.
**Write `--out=<file>` with the `=`**: Rune reads a bare `--out` as its own headless-render flag.
Keep a 60 fps screen recording of every run. The process quits itself and prints the file it wrote.

## Other criteria

- **P3.2, idle:** `p3-sprites --idle --seconds=15`. Nothing is spawned. From the 11th second it prints
  `P3.2 presents in the last 10 s: <n>`; the criterion wants 0.
- **P3.4, too slow:** each second after the 2nd, when the average frame interval of the last second is over twice
  the refresh period, it prints a line starting `P3.4 TOO SLOW`. Run with `--sprites=50` on the GPU-less VM.
- **Diagnostics (not pass/fail):** once a second `SurfaceStats::summary()` (presents, failed acquires, pacing).

## Reading the files

    frame-check --refresh 60 rune-frames-*.txt electron-baseline/frames-*.txt

One line per file (`PASS`, `FAIL` or `TOO-SHORT`), then per app the highest count below which none fails
(`N_rune`, `N_base`). Exit 0 whatever the verdicts.

## Tests (headless, in-process `Runtime`, virtual clock)

`cargo test -p p3-sprites -p frame-check`: five sprites sit where `pose()` says (0.5 px) for 300 frames and are
gone after their end; no wake is armed when the list is empty; the written file parses in `frame-check`.
