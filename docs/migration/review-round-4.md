VERDICT: REVISE

# Review round 4: 00-migration-plan.md (Rune primary, GPUI fallback)

Reviewer: independent, 2026-12-19.

Sources checked:
- `presenter-app/src` at HEAD and at the tags, plus the `yarn.lock` files at the tags.
- `api/` (`ConfigureAuthenticationExtension.cs`, `Program.cs`).
- `gh release list/view -R larsbaunwall/plodo`.
- The released `plodo-Setup-0.7.3.exe`. Its embedded 7z was carved out and `resources/app-update.yml` was extracted. Nothing was executed.
- The npm tarball of `electron-updater` 4.2.5. Every tag from v0.4.0 to v0.7.3 resolves this version.
- A fresh read-only clone of `anomalyco/rune` at `eb4f479589ca25ded8e15c0324ee300c4e393581`.
- GitHub Docs on environments and on immutable releases.

Nothing was built or run.

## Checked and correct (round-3 changes)

- **P3.1 pacing and counters.**
  - On Windows, `pacing_state` returns `DisplayLink` when the overlay is compositor-paced (`rune-host/src/overlay/input/wake.rs:383-391`).
  - The CPU layered path sets `Unpaced` (`overlay/cpu/win32.rs:435`).
  - The `SurfaceCounts` fields are as §22 lists them (`rune-present/src/timing/surface_stats.rs:26-47`).
  - The `Pacing` variants are `Idle/DisplayLink/Unpaced/Vsync/Failed`.
- **The NSIS shim is needed and its flag set is right.**
  - `setup.exe` is the app's own PE with an appended `RNWINSETUP_V1` overlay (`rune-cli/src/bundle/windows/setup.rs:1-11`), so code in our `main()` runs.
  - `parse_action` gives `ParsedAction::None` for an unknown first argument, and also when a known first argument is followed by an unknown one (`win_install/cli.rs:194-236`).
  - `--quiet`, `--no-launch` and `--desktop-shortcut` are valid as first arguments.
  - The Desktop link is written only on `--desktop-shortcut` (`win_install/mod.rs:312-323`).
- **electron-updater 4.2.5 behaves as described.**
  - `doInstall` builds `--updated`, `/S`, `--force-run` and `--package-file=` (`NsisUpdater.js:195-212`).
  - The quit handler calls `install(true,false)`; `quitAndInstall` gives `isForceRunAfter=true` when not silent (`BaseUpdater.js:25-28,104`).
  - `verifySignature` returns `null` when `publisherName` is missing and also on `ENOENT` (`NsisUpdater.js:176-190`).
  - The config is loaded lazily from `app-update.yml`, and an `error` listener is installed (`AppUpdater.js:211,220,587-592`), so the renamed file makes the check fail quietly.
  - `MacUpdater` takes the first zip (`MacUpdater.js:80`).
- **"No `publisherName`" is confirmed.** The `resources/app-update.yml` of 0.7.3 holds exactly `owner: larsbaunwall`, `repo: plodo`, `provider: github` and `updaterCacheDirName: plodo-updater`. I did not re-open 1.0.1; round 3 did.
- **The auto-updating ranges are confirmed.**
  - `checkForUpdatesAndNotify()` is at v0.4.0, v0.4.1, v0.4.2 and v0.5.0 (`background.js:83`), v0.6.1 (`:93`) and v0.7.3 (`:77`). There is none at v0.3.0.
  - The v0.4.0 and v0.4.1 releases carry only `latest.yml` and the exe. `latest-mac.yml` first appears in v0.4.2.
  - So the ranges are 0.4.0–0.7.3 on Windows and 0.4.2–0.7.3 on macOS.
- **`with_scheme("")` is correct at install time.**
  - `normalize_scheme`, then `effective_schemes` filters empty values (`product.rs:241-273`).
  - `apply_overrides` skips an empty metadata scheme (`overlay.rs:406`).
  - `rune bundle` defaults `schemes` to empty (`bundle/config.rs:272`).
  - Finding 1 below covers the update path, where this fails.
- **P1.7 and P1.4a mechanics.**
  - `show()` runs `ShowWindow(SW_SHOWNOACTIVATE)` and `SetWindowPos(HWND_TOPMOST, …SWP_NOACTIVATE)` (`platform/win32/overlay_window.rs:259-268`).
  - The macOS overlay collection behaviour includes `CanJoinAllSpaces | FullScreenAuxiliary` (`platform/macos.rs:586`).
- **The baseline spec matches the source.** It matches `CelebrationWindow.js:20-41`, including `simpleFullscreen`, `useContentSize`, `setAlwaysOnTop(true,"screen-saver",1)` and `setIgnoreMouseEvents`, and `background.js:21` (`app.dock.hide()`).
- **G0 and `Request.Path`.** `ConfigureAuthenticationExtension.cs` tests `Request.PathBase`. `Program.cs` maps `/session-stream` with a string and `AuthenticationSchemes = "Bearer"`. The robust G0.3 form is sound.
- **Arithmetic.**
  - Rune total: 0.5+5+6+6+5+8+5+7+5+2 = 49.5.
  - Rune remaining after the gate: 49.5 − 5.5 = 44.
  - GPUI: 58.
  - After a flip: 61–63.5, that is +11.5–14.
  - The M0a boxes sum to 2+0.5+1+1.5 = 5.
- **Screenshot sizes.** The screenshots are 382×674, 381×674, 800×1120 and 800×1127, as §9 states.

## Findings

1. **Major: 2.0 registers `plodo://` at its first in-place update, because the update supervisor rebuilds the product from the registry.**

   Evidence:
   - §4.2 step 3 wires the apply entry as plain `rune_update` `run_if_asked`. `run_if_asked(data_dir)` uses `ApplyHostConfig::new`, whose `windows` supervisor config is `None` (`rune-update/src/apply.rs:433-441,596-598`).
   - With `cfg.product == None`, the supervisor resolves the spec through `registry::find_product_by_root_under` (`windows/recovery.rs:72-90`). That function calls `ProductSpec::new(name, …)`, so `scheme` becomes the slug `plodo` (`win_install/registry.rs:253`, `product.rs:191`).
   - It then overrides the scheme only when the receipt has a non-empty one (`registry.rs:277-279`; `receipt.rs:179` filters `""` to `None`).
   - `refresh_in` then calls `assoc::write_all_under`, which writes every effective scheme (`win_install/mod.rs:353-360`, `assoc.rs:347-349`).
   - Result: `HKCU\Software\Classes\plodo` appears after the first 2.x→2.y update. That contradicts §3, P4.1 and the §11.6 cleanup rule ("delete only if it points into `…\Programs\plodo`").
   - The same reconstruction also drops anything else the host spec sets that the receipt does not carry.

   Fix:
   - Define one `fn product_spec() -> ProductSpec` and use it in both places:
     - the installer entry: `run_if_asked_with_product(|| Some(product_spec()), …)`;
     - the apply entry: `run_if_asked_with(ApplyHostConfig { windows: Some(Box::new(|| SupervisorConfig { product: Some(product_spec()), ..Default::default() })), ..ApplyHostConfig::new(data_dir) })` (field at `apply.rs:428`; the exact builder is **[S]** until the first compile).
   - Add to the P4.3 pass rule: after N→N+1 on Windows, there is no `HKCU\Software\Classes\plodo` key, and the Uninstall entry still points at `plodo-presenter`.

2. **Major: T2 can flip the framework when Rune meets the product target.**

   Evidence:
   - T2 (00:179) fires if `N_rune < 0.8 × N_base`, measured at steps 100/200/300/400.
   - For any `N_base ≤ 400`, a single step down (−100) is below 0.8 × `N_base`. So at this granularity the 80 % margin means "any shortfall".
   - Case: `N_base = 400`, `N_rune = 300`, and Rune fails the intermediate 350.
     - Then 300 < 320, and T2 fires.
     - That flips a 58-day plan although Rune sustains the 300-sprite **target** (00:949). B7 also says 400 "is not reachable in normal use".
   - This contradicts the plan's own statement "'300 sprites at the display rate' is the target, not a flip condition". It is decided inside M0a.

   Fix:
   - T2 fires only if `N_rune < min(300, 0.8 × N_base)`, that is when Rune misses both the target and the relative bar.
   - Use 50-sprite steps from 100 to 400 (seven runs of 35 s each per app and machine, which still fits in P3's day). Drop the ad-hoc "intermediate count" rule.
   - If `N_rune ≥ 300`, the result only sets the particle cap.

3. **Major: the T3 worked example is wrong, and §14 still carries the old count rule.**

   Evidence:
   - The T3 row (00:180) has `R = 44 + Σ` and `G = 55.5–58`.
   - **All four replaced.** `R` = 44+1.5+2+3+(5..7) = 55.5–57.5, so R−G spans −2.5 to +2.0. That covers stay, owner **and flip**. The text says "inside or just under the band".
   - **"Any three leave Rune ahead" is false.**
     - Overlay 7 + installer 3 + updater 2 gives `R` = 56, so R−G = −2.0 to +0.5: the owner's call.
     - Overlay 7 + installer 3 + tray 1.5 gives 55.5, so R−G = −2.5 to 0.
     - Overlay 5 + installer 3 + updater 2 gives 54, so R−G = −4 to −1.5. That is the owner's call at `G` = 55.5.
   - §14 "Fallback order" item 1 (00:1040), "At most one built-in may be replaced", is the count rule that rule 4 abolished. §20 lists it as superseded, but it is still in the body.

   Fix:
   - Replace the worked example with a small table of the combinations, or simply say "all four: anything from stay to flip, depending on the overlay figure and the reuse achieved; any combination including the overlay module and the installer: usually the owner's call".
   - Delete the "At most one built-in" sentence.

4. **Major: the release protection §12, R7 and Q10 rely on cannot be configured as written, and it does not gate the act that reaches old installs.**

   Evidence:
   - **Two approvals.** GitHub environments: "Only one of the required reviewers needs to approve the job for it to proceed" (docs.github.com, *Deployments and environments*, Required reviewers). "Two approvals (the owner plus one other)" (00:908) is not a GitHub setting.
   - **Publication is not gated.** The protected job only creates a **draft**, and "a human publishes it". Anyone with write access can publish a draft, mark another release as Latest, or upload or replace `latest.yml` / `setup.exe` on any release, through the UI or API. None of these passes through the environment.
     - For 0.4.0–0.7.3 installs, publishing (or flipping "Latest") is the code-execution event (§2.1).
     - "Never uploaded by hand" is a policy, not a control.
   - **Default branch.** "Runs only on tags from the default branch" (00:913) is not an environment feature. Environments filter on branch or tag name patterns, not on ancestry.

   Fix:
   - **Who publishes.** The protected job publishes the stable release itself, after approval. Use required reviewers with `prevent_self_review` on: the person who pushes the tag cannot approve, which gives two people.
   - **Immutable releases.** Enable them (GA since 2025-10-28): assets and tag are locked once published.
   - **Tags and access.** Add a tag ruleset on `v*`. Add an explicit step that runs `git merge-base --is-ancestor $GITHUB_SHA origin/master`. Minimise write access to the repo.
   - **Coupling 1: beta trigger.** A release published with `GITHUB_TOKEN` does not trigger the `release: published` workflow that updates `channel-beta`. Do that update in the same job, or use a GitHub App token.
   - **Coupling 2: `channel-beta`.** Immutable releases forbid replacing the `latest.json` asset on the fixed `channel-beta` tag, so move the beta manifest to GitHub Pages or a `plodo-beta` repo. §11.3 already names both as alternatives. Decide it now, not in S5a-rest.
   - **Other sections.** Restate R7 and Q10 accordingly.

5. **Major: P4's box cannot hold its own pass rule, and part of that rule cannot trigger anything.**

   Evidence:
   - P4 is boxed at 1.5 d. In that time it must:
     - bundle on two OSes;
     - publish N and N+1 with a signed manifest;
     - run the full update cycle plus the tamper test on both OSes;
     - run two legacy VM cases.
   - Its pass rule (00:950, case 4) also requires that the Desktop shortcut and taskbar pin **start 2.0** and that the old exe downloads nothing afterwards. That needs the loop breaker to be written first: COM `IShellLink` re-targeting of Desktop, Public Desktop and `User Pinned\TaskBar` links, the yml rename and the marker file.
   - §22 (00:1240) budgets the shim and loop breaker inside M6/M7, not M0a.
   - The loop breaker is our own framework-independent code. A failure there is not a Rune defect and cannot meet T1–T4. It only makes the gate inconclusive, which eats the extension days.

   Fix:
   - **Gate scope.** Limit P4.4 in the gate to the Rune-dependent half:
     - the setup accepts the shim-forwarded flags (`--quiet --no-launch [--desktop-shortcut]`);
     - it installs to `plodo-presenter`;
     - it stays silent and does not launch;
     - it overwrites the Start-menu `plodo.lnk`;
     - the old folder is untouched by the installer.
   - **Later work.** Move the loop-breaker pass rule (shortcuts and pin start 2.0, no re-download) to S5a-rest (+0.5 d) and M7.
   - **Alternative.** Keep the rule in P4 and raise the box to 2.5 d, which changes the estimate to 50.5.

6. **Minor: the P3.1 instruments are still asymmetric, but Rune has a per-frame hook.**

   Evidence:
   - For plan A (`wake_after` poll), the interval rule ("no interval > 1.5 × period") is "replaced by the counters" (00:949). So Rune is held to a weaker criterion than the baseline.
   - `OverlaySpec::on_frame_encoded` runs after each frame (Drawn/Unchanged/Skipped), and `on_frame_drawn` after each Drawn frame (`rune-host/src/overlay/configured.rs:313-326`). Both are available for every technique.
   - **P3.2.** `per_second` is "over the last second the surface was busy; zero once it has rested two seconds" (`surface_stats.rs`). `totals.presents` unchanged over 10 s is the exact test.

   Fix:
   - Log a timestamp in `on_frame_encoded` for Drawn frames, apply the same interval rule to Rune in every technique, and drop the escape clause.
   - Keep `Pacing` and the counters as diagnostics.
   - This also avoids failing a smooth timer-paced macOS run purely because it reports `Unpaced` (the `Pacing::Unpaced` docs: "a frame-interval timer paces it on macOS when no display link is running").
   - Use the `totals.presents` delta for P3.2.

7. **Minor: the Desktop path is wrong on OneDrive-redirected profiles.**
   - The shim condition and the loop breaker use `%USERPROFILE%\Desktop` (00:881, 00:883). On Windows 10/11 with OneDrive backup, the Desktop is `%USERPROFILE%\OneDrive\Desktop`.
   - Rune itself resolves `FOLDERID_Desktop` (`win_install/folders.rs:71`).
   - Fix: use `SHGetKnownFolderPath(FOLDERID_Desktop)` and `FOLDERID_PublicDesktop` in both places.

8. **Minor: a later run of the old uninstaller can remove 2.0's shortcuts; the shortcut overwrite can be upgraded to [V].**
   - **Overwrite.** `shortcut::create` ends in `IPersistFile::Save(path, TRUE)` (`win_install/shortcut.rs:196-245`), which overwrites an existing `.lnk`. So "the Start-menu `plodo.lnk` … is overwritten by ours **[S]**" (00:887) can become **[V by reading]**.
   - **Old uninstaller.** If the user removes the old "plodo" from Windows Settings instead of 2.0's offer, electron-builder's NSIS uninstaller deletes `plodo.lnk` in the Start menu and on the Desktop. Those links now belong to 2.0. **[U: from the electron-builder `uninstaller.nsh` template, not re-read]**
   - **Loop breaker stops too early.** The loop breaker only runs "while `…\Programs\plodo` exists", so it stops when that folder is gone.
   - **Two identical entries.** Apps & features will then list two entries both named "plodo".
   - Fix:
     - 2.0 re-creates its own Start-menu link at every start if it is missing (independent of the old folder).
     - Add "run the old uninstaller after the hand-over" to the S5a-rest inventory.
     - Consider an Uninstall `DisplayName` that tells the two apart.

9. **Minor: text.**
   - **§17.** The reviews list omits `review-round-3.md` (and now this file).
   - **Q4 (00:1089).** "…the owner's calendar item Round 3: the certificate…": a sentence break is missing.
   - **Q10 (00:1095).** "…an M7 exit item either way Also needed here…": a sentence break is missing.
   - **§4.0 (00:180).** The worked example also says "any three", which finding 3 replaces.
   - **§13 total paragraph (00:1000).** "High end assumes one built-in replaced" should use the T3 vocabulary (cost, not count).

## Can M0a start tomorrow?

Not quite.

**Edits needed before M0a starts:**
- Finding 1 changes the entry code the P4 spike builds, and adds a P4.3 check. This is a one-line wiring change plus one pass-rule line.
- Findings 2, 3 and 5 change what the gate measures or decides. They are text edits to §4.0 (T2, T3), §13 (P3, P4) and §14.

**Edits that do not block M0a:**
- Finding 4 concerns M6–M8. It must be fixed before any beta is published, but it does not block the gate.

**Estimate:** all of the above is about 2 hours of editing.

**Unaffected:**
- The framework decision.
- G0 and the `Request.Path` fix.
- The legacy facts (no `publisherName`, ranges, arguments).
- The owner questions: Q1, Q4, Q5 (G0.1 answer), Q10 and Q11 are correctly marked as blocking and actionable.
