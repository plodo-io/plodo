VERDICT: REVISE

# Review round 2: 00-migration-plan.md (Rune primary, GPUI fallback)

Reviewer: independent, 2026-12-19. Checked against `presenter-app/src/**`, `vue.config.js`, `api/**`, the git tags `v0.5.0`–`v1.0.1`, the live GitHub release `larsbaunwall/plodo` (feed files downloaded), the screenshots, a fresh read-only clone of `anomalyco/rune` at `eb4f479589ca25ded8e15c0324ee300c4e393581`, and `gh` for Rune issues #6142, #6141 and #85 and for `anomalyco/opencode#70702`. Nothing was built or run.

**Checked and correct, so nobody re-checks it.**
- **Rune APIs.** Every Rune API in §4 exists at the pin, with the cited shapes:
  - overlay: `OverlayOptions` fields, `OverlayLevel::AboveOverlays` = 27, `set_macos_level`, `capabilities`, `availability`, `surface_stats`, `surface_description`;
  - overlay spec: `OverlaySpec::{poll, on_displays, on_availability, renderer, compositor, release_gpu_when_hidden}`;
  - app and tray: `Tray::{rect, host_shown}`, `single_instance` (Windows, Linux, macOS), `Prefs::open` with `RUNE_PREFS_DIR`, `Credentials::system`, `rune::task::{spawn, spawn_after, serve}`, `displays()`, `AppHandle::{set_position, activate, request_quit_then}`;
  - headless tooling: `--frames`, `--fps`, `--strip`, `--window`, and the `Runtime` test API;
  - `rune bundle`: formats, env vars, `--bin-path`, `--notarize`, default `LSMinimumSystemVersion` 13.0;
  - toolchain: Rust 1.99.1 and the MIT licence.
- **Overlay native behaviour.** On Windows, `show()` re-applies `HWND_TOPMOST` with `SWP_NOACTIVATE` (`platform/win32/overlay_window.rs:259-270`), so hide followed by show is a real way to get topmost back. The macOS panels set `CanJoinAllSpaces | FullScreenAuxiliary` (`platform/macos.rs:586`).
- **Re-score arithmetic.** The 08 re-score sums check out: Rune 240.5, GPUI 214, Slint 217, Tauri 244.5, and the 214.5 sensitivity figure.
- **Round-1 findings.** Findings 1–3, 5–15 of round 1 are present in the body of 00, not only in §18. Finding 4 is not; see finding 3 below.
- **Backend still down.** All API hosts still answer 503 at review time, as G0 states.

## Findings

1. **Major: the installed base is 1.0.1 and 0.5–0.7.x, not 1.0.2, and the 0.x installs update themselves automatically. Gate item P4.4 cannot be run as written.**
   Evidence:
   - `gh release list -R larsbaunwall/plodo`: the latest release is **v1.0.1** (2020-05-12). There is no v1.0.2 tag or release.
   - `releases/latest/download/latest.yml` says `version: 1.0.1`, `path: plodo-Setup-1.0.1.exe`.
   - `git diff v1.0.1 HEAD -- presenter-app` touches only the version bump and `vue.config.js`.
   - `git tag --contains e691a27` (the commit "Turn off automatic updates") returns only v1.0.1.
   - `v0.5.0`, `v0.6.1` and `v0.7.3` run `autoUpdater.checkForUpdatesAndNotify()` at every launch (`background.js:83/93/77`) with no `autoDownload = false` (`Updater.js` does not exist in v0.7.3). Those installs download whatever `latest.yml` names and install it when the app quits, with no user action.
   - The plan says "1.0.2 installs" throughout. §11.6 says "auto-check is off". P4.4, S5a-rest and Q11 require "a Windows VM … holding plodo 1.0.2". §10.2 itself says the Electron build cannot be reproduced, so a 1.0.2 install cannot be produced.

   Fix:
   - Rename the legacy baseline to "1.0.1 (released) and 0.x (auto-updating)" in §2, §11.6, P4.4, S5a-rest, Q10, Q11 and R7. Keep "parity with the HEAD source" as the functional target.
   - P4.4 and the M7 VM tests use the released `plodo-Setup-1.0.1.exe` / `plodo-1.0.1-mac.zip`, plus one `v0.7.3` install.
   - Add the unattended path (0.x downloads `setup.exe` and runs it with NSIS arguments on quit) as its own row in §11.6 and as a P4.4 case. The first-run "Remove old plodo" prompt must cope with having been launched by that path.

2. **Major: `ElectronYamlFeed` is oversold, and P4.3 would pass while proving nothing.**
   Evidence:
   - The feed always emits `signature: None` (`crates/rune-update/src/feed/electron_yaml.rs:147`). The default `SignatureMode` is `Required` (`trust.rs:14-17`), so using this feed means turning off the Ed25519 check.
   - On Windows it picks the `.exe` when that is the only entry (`electron_yaml.rs:490-497`). `infer_payload_format` maps `.exe` to `Installer` (`feed/mod.rs:575-582`), and staging handles only `TarZst` and `Zip`; anything else returns `unsupported archive payload format` (`engine/stage.rs:255-327`). The compat `latest.yml` in §11.4 lists only `plodo-2.0.0-setup.exe`, so a 2.0 client reading it would find an update and then fail to apply it.
   - The feed does nothing for 1.0.x clients, which run electron-updater. Yet §4.0 "Why Rune" and 08 (packaging 2.5) count it as "exactly the feed the 1.0.2 installs … use".
   - §11.5 defers "which feed verifies signatures end to end" to S5a. The source already answers it: `GitHubReleasesFeed` or `StaticJsonFeed` with a signed manifest.

   Fix:
   - Drop `ElectronYamlFeed` from the "Why Rune" bullet. Re-state 08's packaging cell honestly, or note that it does not move the score.
   - Decide now: the primary feed is a signed manifest (`latest.json`).
   - Name the **update payload per OS** in §11.2. Windows: `win-zip` (or `.tar.zst`), never `setup.exe`. macOS: `app-zip`.
   - Rewrite P4.3 as "a 2.0 build can **apply** an update found through the chosen feed". Alternatively, delete P4.3 and keep P4.4, the real legacy test.

3. **Major: the round-1 finding 4 fix (install to `…\Programs\plodo-presenter`) is not reachable through `rune bundle`. With the defaults, 2.0 lands in 1.0.1's folder or refuses to install.**
   Evidence:
   - The `win-setup` metadata written by `rune bundle` has no `folder` key (`crates/rune-cli/src/bundle/windows/setup.rs:328-366`).
   - The bundle config has no folder option either (`bundle/config.rs:100-120`).
   - The installer builds `ProductSpec::new(name, …)`, whose folder defaults to `folder_of(name)` (`win_install/overlay.rs:368`, `product.rs:181,433`). For the product name `plodo` that is `%LOCALAPPDATA%\Programs\plodo`, the electron-builder directory.
   - `check_install_contents` (`win_install/location.rs:95-115`) then does one of two things. If the folder contains a file named like our exe (`plodo.exe`), it installs **into the 1.0.1 directory**. Otherwise it fails with "`… is not an empty folder or a plodo install`".
   - In the first case, §11.6's cleanup ("deletes … the install directory") would delete 2.0 itself.
   - The only override found is a host `ProductSpec` passed through `win_install::cli::run_if_asked_with_product` (`win_install/cli.rs:95`). Whether the setup overlay path honours it is unverified. §4.2 never calls it, although `win-setup` refuses a binary without the win-install marker (`setup.rs:709-716`).

   Fix:
   - Call `run_if_asked_with_product` first in `main` with `ProductSpec::…with_folder("plodo-presenter")` (or choose a product name whose `folder_of` differs), and add it to the §4.2 sketch.
   - Add to P4.1 and P4.4: "the install root is `Programs\plodo-presenter`; the 1.0.1 folder is untouched".
   - If the overlay ignores the host spec, patch the mirror so `folder` is part of SetupMeta. That is a fork patch, not a T3 replacement.

4. **Major: the gate triggers T1 and T3 are not sound decision rules.**
   - **T1 has no baseline.** R18 says "no toolkit removes this OS rule". GPUI's fallback reaches the same Win32 and AppKit calls through raw handles. A slideshow case that defeats topmost on Windows would fail GPUI the same way, yet T1 flips to GPUI on it.
     Fix: in P1, run 1.0.1 (Electron, `screen-saver` level) on the same machines against the same slideshows. A case that Electron also fails is recorded as a product limit, not a T1 trigger. Do the same for T2: measure 1.0.1's sprite throughput as the floor, and make the "300 @ 60 fps" figure a target, not a flip condition, unless Electron meets it.
   - **T3 can flip for nothing.** The GPUI plan needs `tray-icon` + Velopack for tray, installer and updater anyway. If Rune's tray and updater both get replaced, the GPUI path still carries those same costs, plus the overlay FFI module, `gpui_tokio`, single instance, prefs and `plodo-snap`.
     Fix: replace the "≥2 replacements" count with a cost comparison. Flip only if the remaining Rune estimate, replacements included, exceeds the GPUI remaining estimate plus the 5 days already spent.
   - **A time box running out is not a failure.** "Hitting the box without a pass triggers the listed fallback decision" (§13 intro) turns "ran out of time on day 2" into a framework switch.
     Fix: a trigger needs an observed, written-down defect. An inconclusive item gets one fixed extension (for example 1 day) before T1–T4 can fire.

5. **Major: the beta channel and the M6 exit depend on something `GitHubReleasesFeed` does not do.**
   Evidence: both modes read only `releases/latest` (`feed/github.rs:20-22,108,123`), and GitHub excludes pre-releases and drafts from `latest`. §11.3 plans betas as GitHub pre-releases read "when `PLODO_CHANNEL=beta`". M6 exits on "update beta.1 → beta.2". §12 creates only **draft** releases. P4.2 runs "against a scratch GitHub repo".
   Fix:
   - Use `StaticJsonFeed` with a per-channel manifest URL (for example a fixed `channel-beta` release asset, or GitHub Pages) and `with_expected_channel`.
   - Or publish betas as full releases in a separate repo.
   - State that P4.2 publishes **non-pre-release** releases in the scratch repo.
   - Note that publishing any 2.x release as "latest" also moves `latest.yml` for 1.0.1 and 0.x clients (finding 1).

6. **Major: the GPUI fallback is not ready to "switch without a new decision round" (Q1), and it is mis-costed.**
   Evidence:
   - `00-migration-plan.gpui-v2.md` is the three-OS plan. It has Linux gates (M5, S-Linux), its Q2 default is "Linux as tier 2, AppImage + .deb", and its Q1 recommends **F-B or Rune** as fallbacks, a chain this plan drops (§14).
   - §15's GPUI column sums to **58** (13+6+7+10+7+8+5+2), not ≈62. 68 − (M5 4 + M0 5 + M6 0.5) = 58.5. 08 repeats 62.
   - §13's total line says "add ≈10–13 days". §4.0 adds "plus the gate days already spent", so the real delta is about 9.5 + 5 = 14.5.
   - `00-migration-plan.gpui-v2-current.md` is an unreferenced duplicate whose banner says "do not act on framework-specific sections".

   Fix:
   - Before the gate decision, produce a two-OS delta for the GPUI plan: drop Linux, replace its Q1 fallback chain with this plan's, and fix its M0 so it reuses the P1 rig and results.
   - Correct the arithmetic in §4.0, §13, §15 and 08.
   - Delete or clearly archive the `-current` copy.

7. **Major: G0.3 restores a backend that the whole installed base cannot stream from.**
   Evidence: §6.1 argues that net8 ignores `?access_token=` (`ConfigureAuthenticationExtension.cs:25` tests `PathBase`). The 1.0.1 and 0.x clients authenticate only by query string (`ApiService.js:120`). G0.3 redeploys `master` (net8) unchanged. G0.4 may restore prod, which would break every existing user until 2.0 ships. The fix sits only in §6.3 item 9, filed as "not part of this migration".
   Fix: make the `Request.Path` fix (§6.3 item 9) part of G0.3/G0.4 whenever a net8 build goes to prod. Otherwise G0.4 must explicitly accept that 1.x users break until 2.0 ships.

8. **Minor: stale facts presented as current.**
   Evidence:
   - Rune issue #6142, which §3 F12, §4.0, §11.5 and R5 cite as "downstream validation still open", is **CLOSED** (2026-12-13). Its closing comment reports `rune-update` "live in OpenCode Desktop".
   - `anomalyco/opencode#70702` ("adopt rune-update and rune::handoff") is MERGED and pins `anomalyco/rune@631a7a3bb3`.
   - "No external product known to ship on it" is true only in the narrow sense that OpenCode is in the same organisation.

   Fix: correct these statements. Use OpenCode Desktop's integration as the reference implementation for P4, and its pinned rev as a known-good comparison point.

9. **Minor: macOS legacy update and architecture.**
   1.0.1 is an x64-only Electron 8 build. §11.4 orders the arm64 artefact first in `latest-mac.yml`. If electron-updater 4.3.1 takes the first zip regardless of architecture, Intel users would receive an arm64 app. This is not verified; it is behaviour from memory.
   - Make the §11.4 example consistent with the per-architecture names in §11.2. The example uses `plodo-2.0.0-mac.zip`/`.dmg`, while §11.2 uses `-arm64-mac.zip`/`-x64-mac.zip`.
   - Add a P4.4 or M7 case: 1.0.1 on Intel and on Apple Silicon picks a runnable bundle.
   - For the ad-hoc P4.2 cycle, keep `MacTeamPolicy::Disabled` (the default). Team-ID policies force Gatekeeper (`trust.rs:207-216`) and would fail an unsigned spike for the wrong reason.

10. **Minor: internal inconsistencies.**
    - **Window size.** §4.2 creates the window at `(400.0, 715.0)` on every OS, while §9 and §9.5 require 382×674 content on Windows.
    - **"Nothing else is built".** The M0a header says nothing else is built before the gate passes, while M1 and R20 run M1 in parallel. Change it to "nothing framework-specific".
    - **§3 cross-references are shifted.** F3 cites B6 (should be B4), F5 cites B8/B9 (should be B9/B10), F6 cites B10 (should be B11).
    - **§3 risk ratings still carry Linux reasons.** F9 is "Medium (GNOME/XWayland)" and F11 "Medium (GNOME needs an extension)". Rate them on macOS and Windows only.
    - **End-session 401/403.** §6.1 says "reset locally with a notice", while §5.3 and B11 say silent. Pick one.
    - **Snapshot runner.** §10.2(3) says snapshots run on Linux runners, while §10.1 and §12 say macOS. §10.3 calls the goldens "exact match per OS-independent headless renderer" although §9.2 sets per-platform `font_smoothing`. Either pin the goldens to one runner and one setting, or keep one set per OS.
    - **macOS single instance.** A bundled launch returns `true` and relies on Launch Services reopen. §4.2 does not wire `App::on_reopen`, and P2.5 must be run from a `.app`, not from `cargo run`.
    - **R ids.** R16 is listed after R19; renumber.

11. **Minor: P3 measurement.**
    `--trace` is headless and cannot show dropped frames on a real desktop. `SurfaceStats` reports presents per second and pacing (`rune-present/src/timing/surface_stats.rs:137`), not per-frame misses.
    Fix: define the P3.1 pass as "presents/s ≥ 59 for each 1 s window over 30 s, pacing = display link (macOS) or present queue (Windows)". Record that "no dropped frames" is approximated this way.

## Can M0a start tomorrow?

Not without edits.
- P4.4 and Q11 ask for an install that cannot be obtained (finding 1).
- P4.3 tests the wrong thing (finding 2).
- P4.1 would pass even with the install-folder collision (finding 3).
- The trigger rules can flip the framework on an OS limitation or on a cost both frameworks share (finding 4).

These are text and gate-definition fixes of about half a day. None of them changes the framework choice.
