# Hand-over: plodo presenter in Rust, state on 2026-12-20

For the owner. One page. Details: `PROGRESS.md` (rows, Owner review 1 to 86, decisions D36 to D38), `gate-runbook.md`.

## 1. What is built and verified

Code: `presenter/` on branch `rust-presenter` (pushed 2026-12-20), workflows in `.github/workflows/presenter-*.yml`. See also `presenter/CLAUDE.md`.
**Committed and pushed to `origin/rust-presenter`; not merged.**

- Crates: `plodo-core` (session machine, stats, particles), `plodo-api` (REST and SSE client), `plodo-mock` (stub of the
  backend), `plodo-ui` (Rune screens and overlay view), `plodo-app` (tray, window, overlay, network thread, preferences,
  updater), `plodo-legacy` (hand-over from the old app); `xtask`; the four gate spikes and the Electron baseline in `spikes/`.
- Verified, **on Linux, headless, with Rune's CPU painter, against the stub only**:
  `cargo xtask ci` passed (fmt, clippy `-D warnings`, all tests, Rune check, licence check);
  `cargo xtask bug-table`: 26 ids, 25 with tests, 1 waived (M6), 0 missing; `cargo xtask assets --check` and
  `cargo xtask drift` ok; `actionlint` clean.
- The tests cover: the machine and its bug table, the wire contract against the stub, 7 headless UI flows (one keyboard
  only), the accessibility tree per scene, snapshots at 382×674 and 400×715 against the two old screenshots, the overlay
  trace against `pose()`.

## 2. What is NOT verified, and why

| what | why |
|---|---|
| Anything on macOS or Windows: tray, overlay above a slideshow, click-through, displays, credential stores, installer, update | No such machine, no display. This is the M0a gate (`gate-runbook.md`). **The project may still have to leave Rune.** |
| `plodo-api` and `plodo-app` do not even compile-check for Windows here; nothing was compiled for macOS | `aws-lc-sys` needs `x86_64-w64-mingw32-gcc`, absent on this box. `plodo-core`, `plodo-ui`, `plodo-legacy` check clean for Windows |
| The real backend | It is offline; `api/` as it is does not start (four findings, step 6). Every network test runs against `plodo-mock` |
| GPU rendering, frame rate, pixel parity | No Vulkan driver here. Snapshots are CPU-painted; goldens are not locked |
| The three GitHub workflows | Never run: nothing is pushed. Their "Rune pin check" step is only an `echo` and a `grep` |
| Signed updates | `PUBLIC_KEY_HEX` is empty: only the API fallback path works |
| The spikes and the Electron baseline on a screen | Compiled and unit-tested only; never started |
| The look | 9 known differences from the screenshots (7: the Setup screenshot is cropped by 2.3 px; 2: select width), 3 gaps no test checks (play icon 22 against 16 px, trend arrow margin, select chevron), and on the review sheet: in `setup-empty` the third slot lies under the Start button, in `session-reconnecting` the third card runs under the footer |
| Smaller, known | The tray icon is not a macOS template image; the overlay's clock in a trace run follows wall time; `Intent::Sample` can step the clock back after a scene is posed (harmless) |

## 3. What you must do, in this order

1. **Say the commit word** (Owner review 52). The PM then commits batch by batch on `rust-presenter`, no push. Until then
   twelve batches exist only as untracked files on one disk.
2. **Disk.** `/srv/dev` is 91 % full (26 GB free). A full build needs about 12 GB. The space of other projects is yours
   to free (Owner review 31, 53: `/srv/dev/cargo-targets/default`, `/srv/dev/tmp/b*` and `v*`).
3. **Answer Q1, Q4, Q5, Q11** (`PROGRESS.md` table A). Q11 first: the gate hardware (Apple Silicon Mac, Windows 11 PC,
   external displays, PowerPoint, Keynote, a Windows VM without GPU) and an operator. Q1: may a fired trigger switch to
   GPUI without a new round. Q4: are the signing assets valid ("not yet" is an answer). Q5: are prod and QA meant to run.
4. **Run the gate** on the Mac and the Windows PC: `gate-runbook.md`, 0.5 day of preparation and 5 days. All commands
   are in it now. One decision is yours there (Owner review 86): what a P1.4a failure means when the raw AppKit route
   cannot be tried. Results go into `09-spike-results.md`.
5. **Look at the review sheets** in `presenter/snapshots/review/` (`compare-setup-3.png`, `compare-session-live.png`,
   `scenes-*.png`, `overlay-burst-strip.png`) and accept or reject the look (M3-x1, S6-human). If the screenshots'
   colours are right and the old SCSS is not, say so: three tokens change (Owner review 72).
6. **The four `/api` defects** (rows API-F1 to API-F4; agents must not touch `api/`): `AddApiVersioning` is missing,
   so the API does not start; the swagger XML file is not generated; `Program` is internal; query auth reads
   `PathBase` and not `Path`. The working patch is `presenter/contract/prepare-api-copy.sh`. Then gate G0 (redeploy QA).
7. **The update signing key** (Owner review 73). Make an Ed25519 pair with `rune-update-sign keygen` (install line in
   `gate-runbook.md`, section 3.4). The seed stays in the protected release environment as
   `PLODO_UPDATE_ED25519_KEY`; the 64 hex digits go into `PUBLIC_KEY_HEX` in `crates/plodo-app/src/update.rs:50`.
8. **Brand licence** (Owner review 46): confirm that the logo and the illustration are yours to publish under AGPL.
9. **Wording review:** the Twemoji and Font Awesome attribution sentences differ from the upstream LICENSE wording
   (Owner review 45; `presenter/THIRD_PARTY_NOTICES.md`); the texts written without a source (Owner review 1, 17, 64, 65).
10. **Windows compile check:** install `mingw-w64` on this box, or push and read the first Windows and macOS runner jobs.
11. Later: the first push (starts three workflows), `release-protection-checklist.md`, `manual-test-matrix.md`, Q3 and Q10.

Agents can still do, without you: FU-clock, FU-visual, FU-state-clock, FU-pin-check and the Linux half of
FU-tray-template (`PROGRESS.md` table Q).

## 4. How to run things

In `/srv/dev/worktrees/plodo/slot-1/presenter`, with `unset CARGO_TARGET_DIR` and `TMPDIR=/srv/dev/tmp`. Both `target/`
folders were removed: the first build is cold (some minutes, about 12 GB).

- Everything: `cargo xtask ci`. Also `cargo xtask bug-table`, `cargo xtask assets --check`, `cargo xtask drift`, `cargo xtask --help`.
- Stub server: `cargo run -p plodo-mock -- --demo-votes 2`. It prints `PLODO_API=... PLODO_STREAM=...`. Faults and curl
  examples: `crates/plodo-mock/README.md`.
- The app against the stub (needs a display; never done here): `PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app`.
- Scenes, headless: `cargo run -p plodo-app -- --list-scenes`, then
  `cargo run -p plodo-app -- --snap out.png --scene setup-3 --scale 1 --size 382x674`. Overlay:
  `cargo run -p plodo-app -- --window plodo-celebration --scene overlay-burst --trace`.
- Review sheets again: `cargo test -p plodo-app --test snapshots -- --ignored sheets`.
- Spikes: `presenter/spikes` (own workspace); each spike's `README.md` and `gate-runbook.md`.
