# GPUI fallback: two-OS delta and readiness note

Date: 2026-12-19. Author: lead architect agent. Written for review round 2, finding 6.

**What this is.** `00-migration-plan.gpui-v2.md` is the fallback plan if the Rune proof gate fires a trigger (`00-migration-plan.md` §4.0, T1–T5). It was written before the user's last decisions, for three operating systems and with its own fallback chain. This note lists what changes when it is used as the fallback today. Read the two together; where they disagree, this note and the current `00-migration-plan.md` win.

**Status.** Nothing here has been compiled or run. The GPUI facts were read in source at `gpui` 0.3.0 for the archived plan and have not been re-read since. If the switch happens, the first half day goes to re-checking the pin (0.3.0 or whatever is current) against that plan's §4.

## 1. Scope changes

| Topic | Archived GPUI plan says | Use instead |
|---|---|---|
| Platforms | Windows, macOS, Linux (tier 2) with Linux gates | macOS and Windows are release-blocking; Linux is best-effort after 2.0 and gates nothing (`00-migration-plan.md` §1.4) |
| Linux spike S4 (overlay on KDE, Sway, GNOME; 2 d) | part of M0 | dropped from the 2.0 path |
| Linux parts of S3 (llvmpipe), S5 (`ksni` tray), S6a (AppImage), S8 (Linux snapshot runner) | part of M0, about 3 d together | dropped; snapshot binary runs on the macOS runner |
| M5 Linux hardening (4 d) | milestone | dropped (would become an optional milestone after 2.0) |
| Linux packaging in M6 (0.5 d) | AppImage, `.deb` | dropped |
| Its Q2 default ("Linux as tier 2, AppImage + .deb") | open question | answered: no Linux in 2.0 |
| Its Q1 fallback chain ("F-B or Rune") | if GPUI's overlay spike fails | Rune has by then already failed the gate and F-B is dropped. The chain is: **stop and ask the owner**, with Slint and then Tauri 2 + native overlay as the candidates (`08-alternatives-research.md`); neither has a plan |
| Legacy baseline "1.0.2" | throughout | 1.0.1 (released, manual update check) and 0.4.0–0.7.3 (auto-updating); `00-migration-plan.md` §2.1 |
| Pre-1.0 churn | treated as a risk to manage | accepted by the user; exact pin, upgrade at will |

## 2. Sections of the current Rune plan that override the GPUI plan

These are framework-independent and were corrected in review round 2, after the GPUI plan was archived:

- §2.1 legacy baseline, and §11.6 including the **unattended 0.x update path**. Under GPUI the installer is Velopack's `Setup.exe`, so the question "what does it do when electron-updater starts it with `--updated /S --force-run`" has to be answered for Velopack instead of for Rune's setup; the requirements (silent install, no re-download loop, shortcuts start 2.0, first-run notice, old install removed only on a yes) are the same.
- §11.4 compat `latest.yml` / `latest-mac.yml`, with per-architecture macOS names and the x64-zip-first order.
- §11.3 and §12: betas are published in a separate `plodo-beta` repository, the first stable 2.x release in the main repository reaches every old install, and that release is protected (the protected job publishes, two people, immutable releases). Velopack channels replace the per-channel `rune-update` manifest; the repository split and the release protection stay.
- G0 with the `Request.Path` fix (G0.3, G0.4) and §6 as a whole.
- §4.0 rules for triggers (written defect, Electron baseline, one extension day); they apply to GPUI's own overlay spikes too.
- §10.3 one golden set on one runner.

## 3. What is reused from the Rune gate

| From the gate | Used in the GPUI plan | Days it saves |
|---|---|---|
| Slideshow rig, the list of cases, the Electron baseline results per case, product limits already identified | S1 (Windows overlay) and S2 (macOS overlay) start at "run the criteria", not at "build the rig" | ≈1–1.5 |
| Electron baseline sprite counts per machine | S3 has its floor and target on day one | ≈0.5 |
| Legacy inventory, behaviour of 1.0.1 and 0.7.3 against a scratch feed, VM snapshots, scratch repo | S6a | ≈0.5 |
| `plodo-core`, `plodo-api`, `plodo-mock` and their tests, if M1 ran in parallel | M1 is done or partly done | already counted in both plans |
| Hardware, people, PowerPoint/Keynote setup (Q11) | all overlay work | — |

Not reused: anything built on Rune APIs (the spike binaries), `rune bundle` configuration, the `rune-update` manifest tooling.

## 4. Estimate on the two-OS scope

| Block | Archived (3 OS) | Two OS |
|---|---|---|
| M0 spikes | 18 | 13 |
| M1 core + contract | 6 | 6 |
| M2 app shell | 7 | 7 |
| M3 visual port + accessibility | 10 | 10 |
| M4 overlay | 7 | 7 |
| M5 Linux | 4 | — |
| M6 packaging/updater/CI | 8.5 | 8 |
| M7 beta + legacy bridge | 5 | 5 |
| M8 cut-over | 2 | 2 |
| **Total** | **≈68** | **≈58** |

- Against the Rune plan (50): **+8 days** plan against plan.
- After a flip at the end of the Rune gate: 5.5 days are spent, 58 remain, 0–2.5 come back through §3: **≈61–63.5 days in total, +≈11–13.5** against staying on Rune.
- An earlier figure of "≈62 on two OSes, +10–13" in `00-migration-plan.md` and `08-alternatives-research.md` was an arithmetic slip and has been corrected in both.

## 5. What GPUI needs that Rune provided

Unchanged from the archived plan, listed so the cost comparison of trigger T3 can be made:

| Need | GPUI route | Note |
|---|---|---|
| Click-through, no-activate, topmost overlay | own `overlay_platform` FFI module on raw window handles (Windows ex-styles, macOS `setIgnoresMouseEvents:` and window level) | the largest item; `WM_NCHITTEST → HTTRANSPARENT` is not a cross-process fallback |
| Tray | `tray-icon` crate, events bridged into GPUI | |
| HTTP/SSE runtime | vendored `gpui_tokio` + reqwest | |
| Installer and updates | Velopack (`vpk`, signing through `--signTemplate`) | no reader for electron feeds is needed under either framework |
| Single instance | local socket | Rune has `single_instance`; GPUI does not |
| Prefs | JSON file | |
| Controls | hand-rolled button, switch, dropdown, tabs | |
| Snapshots | `plodo-snap` binary on GPUI's headless capture | not available on Windows at 0.3.0 |

## 6. Readiness checklist for "switch without a new decision round" (Q1)

1. Q1 is answered yes by the owner.
2. A trigger fired under the rules of `00-migration-plan.md` §4.0: a written defect, compared with the Electron baseline, after the extension day.
3. This note has been read with the archived plan and the rows of §1 are applied to it (the archived file itself is not edited; a new `00-migration-plan.md` is produced from it, with the Rune plan archived as `00-migration-plan.rune-v2.md`).
4. The GPUI pin is re-checked against the archived plan's §4.
5. The gate's results file (`09-spike-results.md`) is carried over unchanged.

Until items 1–3 hold, a failed gate ends in a decision meeting, not in a switch.
