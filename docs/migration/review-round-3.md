VERDICT: REVISE

# Review round 3: 00-migration-plan.md (Rune primary, GPUI fallback)

Reviewer: independent, 2026-12-19. Sources checked:
- `presenter-app/src/**` and `api/**`;
- git tags `v0.1.0`–`v1.0.1` and `gh release list/view -R larsbaunwall/plodo`;
- the released `plodo-Setup-0.7.3.exe` and `plodo-Setup-1.0.1.exe`. Their embedded `app-64.7z` was unpacked and `resources/app-update.yml` read;
- the npm tarballs of `electron-updater` 4.2.5 and 4.3.1 (the versions the tags' `yarn.lock` resolves) and of `app-builder-lib` 22.6.0, read only;
- a fresh read-only clone of `anomalyco/rune` at `eb4f479589ca25ded8e15c0324ee300c4e393581`;
- `gh` for `anomalyco/opencode#70702` (its PR file list) and `anomalyco/rune#6142`.

Nothing was built or run.

**Checked and correct, so nobody re-checks it:**
- **Host `ProductSpec` folder fix.** It works as §11.2 says:
  - `run_install_with_overlay` merges the setup metadata onto the host spec (`win_install/cli.rs:306-308`);
  - `apply_overrides` replaces `folder` only when the metadata's value is non-empty (`overlay.rs:397-399`);
  - `build_setup_meta_json` never writes `folder` (`rune-cli/src/bundle/windows/setup.rs:328-366`).
- **Unknown first argument.** It returns `ParsedAction::None` (`cli.rs:194-211`), so the NSIS-argument shim is needed.
- **Update feeds.**
  - `StaticJsonFeed::with_expected_identity(app, artifact, channel)` exists (`feed/static_json.rs:99-110`).
  - Both `GitHubReleasesFeed` modes read `releases/latest` only (`feed/github.rs:18-27`).
  - Absolute asset URLs in a manifest are accepted (`feed/mod.rs:489-500`), so the `channel-beta` manifest can point at versioned assets.
- **Signature defaults.**
  - `SignatureMode::Required` is the default (`trust.rs:14-17`).
  - `WindowsPublisherPolicy` defaults to `Disabled` (`trust.rs:305-309`), so an unsigned P4.3 on Windows does not fail for the wrong reason.
- **App API.**
  - `on_reopen` has the type `fn(&mut S, bool, &mut Tx) -> bool` (`rune-host/src/app/hooks.rs:276-290`). On Windows it also fires on a second launch that carries no link.
  - The §7.3 and §9.7 APIs exist: `El::{live_offset, live_scale, live_region, help}`, `Cx::is_reduced_motion`, `App::{font_smoothing, color_scheme, recover_panics}`.
- **Pins.**
  - The toolchain is 1.99.1.
  - The OpenCode pin `631a7a3bb3acee9ed3a393ad3e5279458b6f9cae` is confirmed in `packages/desktop/Cargo.toml` of opencode#70702. #6142 was closed on 2026-12-13.
- **Backend auth.**
  - `ConfigureAuthenticationExtension.cs:24-26` tests `PathBase`.
  - `Program.cs:91` calls `app.MapServerSentEvents("/session-stream", …)` with a `string`. That argument selects the endpoint-routing overload over the `PathString` one, which supports the §6.1 reasoning.
  - Folding the `Request.Path` fix into G0.3/G0.4 is correct.
- **Arithmetic.**
  - Rune total: 0.5+5+6+6+5+8+5+7+5+2 = 49.5.
  - M0b: 1+0.5+2+1.5+1 = 6.
  - GPUI on two OSes: 13+6+7+10+7+8+5+2 = 58.
  - 58 − 49.5 = 8.5.
- **Round-2 findings.** Findings 1–11 are all in the body of 00, not only in §21.

## Findings

1. **Major: the P3.1 pacing clause would fail a correctly working Windows overlay. The round-2 correction ("Windows is expected to report `Vsync`") is wrong.**
   Evidence:
   - The overlay's `pacing_state` returns `Pacing::DisplayLink` on Windows whenever the overlay is paced by the compositor clock (`crates/rune-host/src/overlay/input/wake.rs:383-391`). It falls back to `Vsync`/`Unpaced` only through `pacing_for_present_mode`.
   - The Windows CPU layered path always sets `Unpaced` (`overlay/cpu/win32.rs:435`).
   - P3.1 (00:943) requires "pacing reported as `DisplayLink` on macOS or `Vsync` on Windows". Read strictly, a healthy GPU overlay on Windows fails P3.1 at every sprite count, and T2 is then computed against a Rune count of 0.
   - P3.1 also asks for "0 failed acquires", but `SurfaceCounts` has no such field. Its fields are `presents`, `skipped`, `occluded`, `timeouts`, `outdated` and `unpaced` (`rune-present/src/timing/surface_stats.rs:26-47`).

   Fix:
   - **Pacing.** Pass on `DisplayLink` (macOS), and on `DisplayLink` or `Vsync` (Windows GPU path). Fail on `Unpaced` or `Failed(_)`. P3.4 on the no-GPU VM expects `Unpaced`, and that is not a failure there.
   - **Counters.** Replace "0 failed acquires and 0 skipped" with: `per_second.timeouts == 0`, `outdated == 0`, `occluded == 0`, `unpaced == 0` while the overlay is visible.

2. **Major: T2 compares two numbers that are measured with different instruments, one of which is not defined.**
   Evidence:
   - T2 (00:177) and the gate decision (00:948) flip when Rune "sustains clearly fewer sprites at the display rate than the Electron baseline (less than about 80 %)".
   - Rune is measured by `surface_stats()`. The baseline is a Chromium window running Two.js on `requestAnimationFrame` and has no `surface_stats`. P3 (00:943) and the Preparation paragraph (00:933) never say how "the baseline sustains N sprites at the display rate" is measured.
   - A flip trigger that rests on an undefined measurement is not falsifiable.

   Fix:
   - Specify the baseline instrument in Preparation: the baseline app logs the `requestAnimationFrame` timestamps to a file, and a pass is "≥ refresh − 1 callbacks in every 1 s window over 30 s, with no interval > 1.5 × the refresh period".
   - Apply the same protocol to Rune (sprites 100/200/300/400, 30 s, same display).
   - Keep a 60 fps screen recording of both runs as the tie-breaker.
   - State that T2 uses only these two numbers.

3. **Major: the Windows hand-over does not stop the re-install loop that §11.6 requirement (3) forbids, and P4.4 cannot fail on it.**
   Evidence:
   - The old installs have a Desktop shortcut. electron-builder's NSIS `createDesktopShortcut` defaults to `true` (`app-builder-lib` 22.6.0 `scheme.json:2933-2934`), and `vue.config.js` at the tags has no `nsis` block that overrides it.
   - Rune's installer writes the Desktop `.lnk` only when `--desktop-shortcut` is passed (`win_install/mod.rs:312`). The shim (00:877, 00:214-215) maps only `/S → --quiet` and "`--no-launch` unless `--force-run`".
   - The Start-menu `plodo.lnk` is overwritten, because it is the same `FOLDERID_Programs` folder and the same name. The Desktop shortcut and any taskbar or Start pin still start the Electron app.
   - A 0.4–0.7.3 user who starts plodo from the Desktop therefore gets the old app. That app downloads the setup again and runs `--updated /S` at every quit (finding 4).
   - P4.4's pass rule (00:944) is "both outcomes are written down, neither leaves the machine without a working plodo". Whether a second start re-downloads is only recorded.
   - The parser makes one more trap: `parse_install_opts` fails on any argument it does not know (`cli.rs:213-236`), and a failure turns into `ParsedAction::None` (`cli.rs:205-208`), which launches the app from the updater cache. If the shim forwards any extra electron-updater argument (for example `--package-file=…`, `NsisUpdater.js:209-212`) after `--quiet`, that happens.

   Fix:
   - **Shim.**
     - Forward only `--quiet` and `--no-launch` and drop every other argument.
     - Add `--desktop-shortcut` when `%USERPROFILE%\Desktop\plodo.lnk` (or the Public Desktop) targets `…\Programs\plodo\plodo.exe`.
   - **Loop breaker.** On 2.0's first run, whether or not the user accepts "Remove the old plodo", neutralise the old updater: rename `…\Programs\plodo\resources\app-update.yml`. electron-updater then fails the check with an ENOENT error and does nothing (4.2.5 `AppUpdater.js:211,478,587`: the provider is built from the file). Also re-target any `plodo.lnk` on the Desktop or under the `TaskBar` pinned folder that points into the old folder.
   - **P4.1 wording.** Change "byte-for-byte untouched" to "untouched by the installer". The loop breaker edits the folder later, on first run.
   - **P4.4 pass rule.** P4.4 passes only if, after the hand-over, starting the old entry points (Desktop shortcut, pin) starts 2.0, and quitting does not download again.

4. **Major: the publisher check §11.6 relies on does not exist on the installed base. The Windows legacy path has no second line of defence, and the Q4 dependency is mis-stated.**
   Evidence:
   - The `resources/app-update.yml` packed into `plodo-Setup-0.7.3.exe` and `plodo-Setup-1.0.1.exe` contains only `owner`, `repo`, `provider` and `updaterCacheDirName: plodo-updater`. There is **no `publisherName`**.
   - `NsisUpdater.verifySignature` returns `null` (no check) when `publisherName` is absent (4.2.5 `out/NsisUpdater.js:175-193`).
   - The cause: with a custom `sign` script, app-builder-lib swallows the certificate-store lookup and gets no certificate info (`winPackager.js:218-233,269-279`, `PublishManager.js:416-421`). That holds although the installers themselves are Authenticode-signed by Thinkability ApS: the PE security directory is present and its certificate table contains "Thinkability".
   - So:
     - §11.6 text (00:877), "check the Authenticode publisher against the name recorded in the installed app's `app-update.yml` (only if the old build was signed)", is wrong.
     - §11.6 row requirement (5) (00:882) and the P4.4 item "whether the publisher check passes or refuses an unsigned setup" are moot.
     - Q4's "whether the legacy update path is even possible" (00:1074) does not apply to Windows; it applies to macOS (Squirrel.Mac designated requirement) only.
   - Consequence for R7: any `setup.exe` whose sha512 matches the `latest.yml` of the current GitHub "latest" release is run silently by every 0.4–0.7.3 install. The only protection is control of the GitHub release.

   Fix:
   - Correct §11.6, P4.4, P4.5 ("repeated with the real publisher" only matters for SmartScreen), Q4 and R7.
   - Tag the file name `resources\app-update.yml` and the cache dir `%LOCALAPPDATA%\plodo-updater` as **[V]**.
   - Add to the §12 release rule: the `latest.yml` for a stable release is produced only by the protected release job, and the release needs two-person approval, because it is unattended code execution on the old installs.

5. **Minor: 2.0 will register `plodo://`, which contradicts §3 and the §11.6 cleanup.**
   Evidence:
   - `ProductSpec::new` defaults `scheme` to the slug `plodo` (`win_install/product.rs:191`). `register_in` writes every effective scheme (`mod.rs:327`), and `repair_scheme` rewrites it when it is missing (`mod.rs:402`). The bundle metadata sends `scheme: ""` unless configured (`setup.rs:331`), and an empty value does not override the host spec.
   - §3 (00:123) says "`plodo://` … drop". §11.6 (00:883) deletes "the `plodo://` protocol keys under `HKCU\Software\Classes`", which after the install is 2.0's own key.
   - electron-builder's NSIS templates do not register `protocols` on Windows (no hit in `templates/nsis`). The Electron key may therefore never have existed.

   Fix:
   - Add `.with_scheme("")` (`product.rs:241`) to the §4.2 `ProductSpec`. Empty values are filtered (`product.rs:264-273`).
   - The cleanup deletes `HKCU\Software\Classes\plodo` only if its command points into `…\Programs\plodo`. Confirm in the P4.4 inventory whether the key exists at all.

6. **Minor: the auto-updating range is 0.4.0–0.7.3, not 0.5–0.7.3.**
   Evidence:
   - `v0.4.0`, `v0.4.1` and `v0.4.2` call `autoUpdater.checkForUpdatesAndNotify()` (`background.js:83`) and were published as normal releases with `latest.yml`.
   - `v0.3.0` and earlier have no updater, so they are stranded and need no handling.

   Fix: change the range in §2.1 (00:92), §11.6, R7, Q10 and `10-gpui-fallback-delta.md` §1 and §2.

7. **Minor: these `[U]` claims are now verified; upgrade them to `[V]`.**
   - **Windows arguments** (00:877, 00:881-882). electron-updater 4.2.5/4.3.1 `BaseUpdater.quitAndInstall` calls `install(isSilent, isSilent ? isForceRunAfter : true)` (`BaseUpdater.js:25-28`). That gives:
     - 1.0.1 manual (`Updater.js` calls `quitAndInstall()`): `--updated --force-run`, not silent;
     - 0.x quit handler: `install(true, false)` (`BaseUpdater.js:104`), that is `--updated /S`;
     - optionally `--package-file=` (`NsisUpdater.js:196-212`).
     The shim mapping in §11.6 is right for both paths.
   - **macOS** (00:856). `MacUpdater` takes `findFile(files, "zip", …)`, which is the first `.zip` with no architecture logic (`MacUpdater.js:80`, `providers/Provider.js:109-123` in 4.3.1). x64-first is correct.
   - **Pre-releases** (00:835, 00:873). `GitHubProvider` uses `releases/latest` unless the running version has a pre-release component (`GitHubProvider.js:104-116`, `AppUpdater.js:240`). Pre-releases are therefore invisible to 0.x and 1.0.1.

8. **Minor: the Electron baseline specification (00:933).**
   - The overlay code is in `views/CelebrationScreen.vue`; there is no `Celebration.vue`.
   - To match `CelebrationWindow.js` the baseline must also use:
     - `simpleFullscreen: true` and `useContentSize`;
     - `setAlwaysOnTop(true, "screen-saver", 1)`, which includes relative level 1;
     - `app.dock.hide()` (`background.js:20`). This sets the accessory activation policy, which changes how the window behaves across Spaces.
   - Electron 8.2.5 has no `darwin-arm64` build (its release assets are `darwin-x64`, `win32-x64` and `win32-arm64` only). On the Apple Silicon gate Mac, install it with `npm_config_arch=x64`. Add a 10-minute check in Preparation that the baseline starts on the gate machines' macOS version.

9. **Minor: the macOS own-Space case is silently made non-gating.**
   - 1.0.1 never calls `setVisibleOnAllWorkspaces` (no hit in `presenter-app/src`), so the baseline will probably not show above a Keynote/PowerPoint slideshow in its own full-screen Space.
   - Rule 2 then turns a Rune failure there into a "product limit", although the cause would be an Electron configuration omission, not an OS rule (Rune sets `CanJoinAllSpaces | FullScreenAuxiliary`).
   - State explicitly whether this case is parity-only (acceptable to ship without) or required for 2.0. If required, exempt it from rule 2 and make it an absolute P1.4 criterion.

10. **Minor: the T3 threshold is internally inconsistent.**
    - Rule 4 (00:172) and the T3 row (00:178) say the tray (1.5 d) and updater (2 d) replacements "cancel".
    - The formula in the same row adds every replacement to the Rune side.
    - The threshold is given as "about 11" while the GPUI remainder is the range 55.5–58, which makes the threshold 11.5–14.
    - Under the formula, overlay module 5–7 + installer 3 + updater 2 + tray 1.5 = 11.5–13.5, which is exactly inside the band, so the two readings decide the named scenario differently.
    - Fix: drop "cancel", count every replacement at its listed extra cost, use GPUI remaining = 58 minus the reuse actually achieved (each item of 10 §3 credited only if done), and send results within ±1.5 d of the threshold to the owner.

11. **Minor: smaller consistency points.**
    - **Signing tool name.** §11.2 (00:822) names `rune_update_sign`; the binary is `rune-update-sign manifest --from-bundle` (`crates/rune-update/tests/bundle_sign_from_bundle.rs:23,121`).
    - **Mirror pin.** R1 (00:1010) says "pin the workspace to the mirror", while §4.1 (00:197-205) pins `anomalyco/rune`. `rune pins sync` moves only `anomalyco/rune` git pins ("pin a mirror … by hand", `rune-cli/src/pins_sync/mod.rs:171`). Pick one. Recommended: pin upstream, keep the mirror as a fallback source, and switch the pin only under T5/R1.
    - **Beta ordering.** §12 (00:902) creates **draft** releases that a human publishes, yet replaces `channel-beta/latest.json` in the same job. Draft assets cannot be downloaded publicly, so beta clients fail until publication. Update the manifest only after the release is published. At 2.0.0, also update `channel-beta` so beta users move to stable.
    - **Release trust policy.** Set `WindowsPublisherPolicy::AnyOf(["Thinkability ApS"])` for release builds, as §11.5 does with `MacTeamPolicy::TeamId`.
    - **Stable feed identity.** The stable `StaticJsonFeed` should use `with_expected_identity(…, "stable")`, so that a beta manifest is never accepted on stable.
    - **Q5 timing.** Q5 is "before M0" (00:1074), while §13 says M0a may start before G0 completes. State that only the G0.1 *answer* is needed before M0a.
    - **§20 note.** §20 still says "+≈10–13 days", "M0b 5.5 d", "total ≈49 (40–62)" and "electron feed" in P4 (00:1170, 00:1176). Add the same "history, superseded" note that §18 carries.
    - **Optional G0.3 hardening.** Test `Request.PathBase.Add(Request.Path).StartsWithSegments("/session-stream")`, which holds under both routing styles.

## Can M0a start tomorrow?

Not as written:
- P3.1 would mark a correctly working Windows overlay as failing, and T2 has no defined baseline measurement (findings 1 and 2), so the overlay half of the gate can flip on a measurement artefact.
- P4.4 can pass while the re-install loop exists, and it is built around a publisher check that the old installs do not perform (findings 3 and 4).

All four are text edits to §4.0, §4.2, §11.6 and §13, about 1–2 hours of work. The framework choice is unaffected, and G0, Q4, Q5, Q11 and Q1 are correctly identified as owner decisions.
