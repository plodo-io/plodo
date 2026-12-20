VERDICT: APPROVE

# Review round 5: 00-migration-plan.md (Rune primary, GPUI fallback)

Reviewer: independent, 2026-12-19.

## Sources checked

- A fresh read-only clone of `anomalyco/rune` at `eb4f479589ca25ded8e15c0324ee300c4e393581`. Its commit time is 2026-12-20 07:39 +11:00, which is 2026-12-19 in UTC. Nothing was built.
- `presenter-app` at `v0.7.3`: `vue.config.js` and `background.js`.
- `api/` with grep: `ConfigureAuthenticationExtension.cs:25` and `Program.cs:50,91`.
- `gh release list -R larsbaunwall/plodo` and `git tag`.
- GitHub Docs, *Immutable releases*.
- `review-round-1..4.md`, plus §18 and §20–§23 of the plan.

## Round-4 changes: checked and correct

### `product_spec()` in both entries (§4.2)

`ApplyHostConfig` has a `pub windows: Option<Box<dyn FnOnce() -> SupervisorConfig>>` field (`crates/rune-update/src/apply.rs:420-429`). `new()` sets that field to `None` (`:431-441`), and `run_if_asked` uses `new()` (`:596-598`).

With `cfg.product` set, the supervisor uses that spec and overrides only the version (`windows/recovery.rs:72-78`). Only without a spec does it call `find_product_by_root_under`, which calls `ProductSpec::new`, whose scheme is the slug (`win_install/registry.rs:253,277-279`).

`SupervisorConfig` derives `Default` and has the `product` field (`windows/supervisor.rs:77-99`). So the struct-update sketch is valid. The fix does what §4.2 says.

### Arithmetic for T2 and T3

- **T2:** `min(300, 0.8 × N_base)` on 50-sprite steps is consistent with the gate's "Go" rule (`00:179`, `00:986`).
- **T3:** every row of the combination table (`00:184-194`) recomputes correctly with `R = 44.5 + Σ` and `G = 55.5–58`, for example "all four" gives −2 … +2.5.
- **"Only all four can flip":** this is true; the largest other row ends at +1.

### Totals

- Gate: 0.5 + 2 + 0.5 + 1 + 1.5 = 5.5.
- M0b: 1 + 0.5 + 2 + 2 + 1 = 6.5.
- Total: 0.5 + 5 + 6.5 + 6 + 5 + 8 + 5 + 7 + 5 + 2 = **50**.
- GPUI: 58, so +8 plan against plan.
- After a flip: 61–63.5.
- Derivation from round 1: the round-1 plan summed to 55.5 ("≈56"); 55.5 − 7 + 1 + 0.5 = 50.
- These figures agree with `10-gpui-fallback-delta.md:62` and `08:44`.

### Per-frame timestamps

`OverlaySpec::on_frame_encoded` runs after every `Drawn`, `Unchanged` and `Skipped` frame (`rune-host/src/overlay/configured.rs:313-319`). `FrameEncoded` carries `at`, `present_returned`, `presents_at` and `outcome` (`rune-present/src/timing/encoded.rs:223-247`). So P3.1 now has one rule for both apps and is falsifiable.

### Release protection

GitHub Docs confirm three points:
- immutable releases lock the assets and the tag;
- a single approval is enough to deploy, and prevent self-review exists;
- an event raised by `GITHUB_TOKEN` starts no workflow run.

`plodo-beta` is also consistent with Rune:
- `StaticJsonFeed::with_expected_identity` is at `feed/static_json.rs:99-110`;
- absolute asset URLs are accepted (`feed/mod.rs:489-500`).

### Split of P4.4

The gate now holds only the half that depends on Rune. The loop breaker moved to S5a-rest (2 d) and M7. The box (1.5 d) and the T-rules are consistent with this.

### Desktop known folder

- Rune: `folders::desktop()` = `FOLDERID_Desktop` (`win_install/folders.rs:69-72`).
- The shim and the loop breaker now name the known folders (`00:905,907`).
- `shortcut::create` ends in `Save(path, 1)` (`win_install/shortcut.rs:249`), so "[V by reading]" for the overwrite is right.

### Unchanged facts re-confirmed

- Releases end at v1.0.1 (Latest, 2020-05-12).
- G0's `PathBase` claim: `ConfigureAuthenticationExtension.cs:25`.
- `MapServerSentEvents("/session-stream", …)` on the `WebApplication`: `Program.cs:91`.

## Findings

No blocker or major findings. All findings below are minor.

1. **Minor (fix during gate preparation): the 0.7.3 VM snapshot will turn into 1.0.1 by itself, and the field population of 0.x is mostly dormant installs.**
   - Evidence:
     - `v0.7.3:presenter-app/vue.config.js` keeps the electron-builder default `runAfterFinish: true` (no override; only `target: "nsis"`).
     - `v0.7.3:background.js:77` calls `autoUpdater.checkForUpdatesAndNotify()` at launch.
     - `gh release list` shows 1.0.1 as Latest since 2020-05-12.
     - So installing `plodo-Setup-0.7.3.exe` on a VM that has network starts 0.7.3, which downloads 1.0.1 from the real repo. 1.0.1 is then installed silently at the next quit or shutdown.
     - The prepared "0.7.3" snapshot can therefore be 1.0.1 before P4.4(b) runs. Case (b), "just started and quit", then downloads nothing, and the result looks inconclusive. That costs an extension day.
     - For the same reason, any 0.4.0–0.7.3 install that was started once after May 2020 is already on 1.0.1. The unattended path only concerns installs that were dormant for about six years.
   - Fix:
     - **Preparation (§13):** install 0.7.3 with networking off. End it from Task Manager, not with Quit. Edit `resources\app-update.yml` to point at the scratch repo, check the version in Apps & features, and only then take the snapshot.
     - **§2.1 and R7:** add one sentence saying that the 0.x population is limited to dormant installs. The design stays as it is: they are still reached unattended.

2. **Minor: in §4.2, step 2 is redundant, and the builder no longer needs the [S] tag.**
   - Evidence:
     - On Windows, `apply::run_if_asked_with` with `windows: Some(..)` already calls `win_install::run_if_asked_with_product(move || make_win.and_then(|m| m().product), data_dir)` when the first argument is not `--apply-update` (`apply.rs:578-586`).
     - There is a typed builder `ApplyHostConfig::new(d).with_windows(|| SupervisorConfig { … })` (`apply.rs:463-471`).
     - Calling both entries is harmless: the second call parses the arguments again and returns.
   - Fix:
     - Use one call, `rune_update::apply::run_if_asked_with(ApplyHostConfig::new(|| Some(data_dir())).with_windows(|| SupervisorConfig { product: Some(product_spec()), ..Default::default() }))`, or keep both calls with a comment explaining why.
     - Note that the `win-install` feature of `rune-update` must be enabled. `SupervisorConfig::product` and the installer dispatch are both `cfg(feature = "win-install")`.

3. **Minor: `product_spec()` lacks the publisher, and it now decides the channel identity at refresh time.**
   - Evidence:
     - `ProductSpec::new` sets `publisher: name.clone()` (`win_install/product.rs:184`). Apps & features would therefore show the publisher as "plodo", not "Thinkability ApS" (`registry.rs:89-95`). `with_publisher` exists (`product.rs:300`).
     - With a host spec, the supervisor no longer reads `app`, `artifact` and `channel` from the receipt. Only the registry fallback does that (`registry.rs:267-271`). So the spec's default `feed_channel`/`build_channel` = "stable" (`product.rs:199-200`) are used.
   - Fix:
     - Add `.with_publisher("Thinkability ApS")`.
     - Make the channel of `product_spec()` follow the build (stable or beta), so the same function is right for both kinds of build.

4. **Minor: the beta channel is chosen at runtime, which leaves both ends of the beta undefined (§11.3).**
   - Evidence:
     - "The app uses it only when `PLODO_CHANNEL=beta` or a hidden pref is set" (`00:863`).
     - **Start of the beta:** a beta build installed from `plodo-beta` without that pref reads the stable feed. Before 2.0.0 the stable feed has no `latest.json`, so beta.1 never sees beta.2.
     - **End of the beta:** after the hand-over to 2.0.0, a pref that is still set keeps the user on the beta feed. "Their next check uses the stable feed" (`00:863`) is not true then.
   - Fix:
     - Choose the channel at compile time: beta tags build with channel "beta". Make stable builds ignore the pref, or clear it on the first stable run.
     - Alternatively, state that every stable release is also published as a "beta" manifest in `plodo-beta`.
     - The S5a-rest beta cycle should test both ends.

5. **Minor: the release-protection text has one gap and one stale line.**
   - Evidence:
     - GitHub Docs (*Immutable releases*): "You can still … change whether it is marked as a pre-release or as the latest release."
     - So under item 3 (`00:941`), a person with write access can still re-mark an **existing** release as Latest. The residual-risk line (`00:945`) mentions only "create a different release".
     - The same docs recommend this flow for immutable releases: draft, then attach assets, then publish.
     - R8 (`00:1056`) still says "draft release verified before publish", which contradicts §12's statement that there is "no draft for a human".
   - Fix:
     - Add the re-marking of an existing release to the residual-risk line.
     - In item 1, say that the publish job creates the draft, uploads the assets and publishes, all inside the protected job.
     - Reword R8 to "verified by the protected job before it publishes".

6. **Minor: the Desktop shortcut can move into the gate's Rune-dependent half.**
   - Evidence:
     - With `--desktop-shortcut`, Rune's installer writes `plodo.lnk` into `FOLDERID_Desktop` (`win_install/mod.rs:312-323`) under the same name as electron-builder's link.
     - That write overwrites the existing link (`shortcut.rs:249`).
     - P4.4 lists "Desktop … start 2.0" as a loop-breaker item (`00:982`). For the per-user Desktop it is the installer's own work.
   - Fix: add "the user-Desktop `plodo.lnk` starts 2.0 when `--desktop-shortcut` was forwarded" to the P4.4 pass rule. Leave the Public Desktop and the taskbar pins with the loop breaker.

7. **Minor: text.**
   - **Range in §13 (`00:1032`).** The range "41–63" is not derived: the high end is 50 + 13, while the prose says "replacement costs of up to about 10 days". State the composition: replacements of 10 days, plus 2 extension days, plus 1.
   - **§4.0 "Why Rune" (`00:157`).** "Already went through review round 1" is now round 4. Drop it or update it.

## Can M0a start tomorrow?

Yes, as far as the document is concerned. No finding changes what the gate measures or how T1–T5 decide. Findings 1 and 2 are edits to the preparation steps and the spike's `main()`, made on day 0.5.

Only owner inputs that the plan already marks as must-answer block it:
- **Q11:** the Mac and Windows hardware with external displays, PowerPoint/Keynote and the no-GPU VM, plus someone at the screens.
- **Q4:** a "not yet" answer is enough.
- **Q5:** the G0.1 answer.

Q1 is needed only before the gate decision, not before it starts. Findings 3–5 must be closed before M6 and before any beta is published.
