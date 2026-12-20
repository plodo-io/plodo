# 00 — Migration plan: plodo presenter app, Electron → Rust + Rune

Status: **final framework decision, 2026-12-19: Rune primary, GPUI fallback** (user decision after the re-score in `08-alternatives-research.md`, "Re-score v2"). Base text is revision 1 after review round 1 (`review-round-1.md`, mapped in §18); the changes for this decision are mapped in §20, and those of review round 2 (`review-round-2.md`, verdict REVISE, framework choice unaffected) in §21, and those of review round 3 (`review-round-3.md`, REVISE, framework choice unaffected) in §22, and those of review round 4 (`review-round-4.md`, REVISE, framework choice unaffected) in §23. Constraints applied throughout: **macOS and Windows are the release-blocking runtime targets; Linux is best-effort and non-blocking; pre-1.0 churn is acceptable** (exact rev pin, upgrade at will). Author: lead architect agent.
Inputs: `docs/migration/01`–`06`, `07-gpui-research.md` (fallback framework), `08-alternatives-research.md` (comparison and re-score), source spot-checks in `presenter-app/src` and `api/`, the Rune repository at `dev` rev `eb4f479589ca25ded8e15c0324ee300c4e393581` (committed 2026-12-19, cloned and read), the official site https://www.plodo.io/#/start, and the screenshots in `artwork/screenshots/` and `client-app/src/assets/artwork/`.

Legend used throughout: **[V]** verified by reading source at the cited location; **[S]** must be proven by a spike before it is relied on; **[U]** unverified claim carried from a mapping doc. **Nothing in this plan has been compiled or run**; every Rune feature it relies on has been read in source, none has been seen working. That is what the proof gate M0a (§13) is for.

`docs/migration/06-visual-style.md` landed while this plan was being written and §9 has been reconciled with it. 06 is the detailed style reference (every Bulma 0.7.5 / Buefy 0.8.17 default with file citations); §9 here is the port plan and records the three points where this plan deliberately departs from 06 (§9.1, "Disagreements with 06").

---

## 1. Goals, non-goals and scope decision

### 1.1 Scope decision

The brief says "client-app", but the Electron app that draws on screen is **`/presenter-app`** (`presenter-app/package.json:26,59`; `docs/migration/04` §0). The rewrite target is `presenter-app`.

| Component | Decision |
|---|---|
| `presenter-app/` (Electron 8 + Vue 2 + Two.js) | **Rewritten** as a Rust + Rune desktop app in a new top-level folder `presenter/`. The old folder stays until cut-over (M8), then is deleted. |
| `client-app/` (Vue audience web app on plodo.io) | **Unchanged.** Used only as a reference and as the vote source in end-to-end tests. |
| `api/` (.NET 8) | **Source unchanged.** The Rust app speaks the existing wire contract (`docs/migration/03`). Backend code fixes are listed in §6.3 as recommendations. **But a running backend is a prerequisite**: on 2026-12-19 every plodo API host answered `503` (gate G0, §13). Getting QA and prod running again is operations work on the unchanged code and comes before M0. |

Product flow that must survive, per the official site: presenter sets up a session and picks the reactions → shares the session code → audience submits reactions in the web app → reactions are counted live and celebrated "also on the big screen". The site also states the presenter app is free and open source, so the rewrite must stay buildable from the public repo without private dependencies.

### 1.2 Goals

1. Feature parity with the presenter-app **source at HEAD** for every feature in §3 that is marked *keep*. HEAD's `package.json` says 1.0.2, which was never released; it differs from the released 1.0.1 only by the version, one entitlement and one `vue.config.js` line (`git diff v1.0.1 HEAD -- presenter-app`), so "1.0.1" below means both the released app and this behaviour. What is installed in the field is §2.1.
2. Pixel-faithful main window (§9), checked by headless snapshots against the existing screenshots.
3. Same wire contract to `api/` (REST + SSE), proven by contract tests against a mock server and one run against QA.
4. **macOS and Windows are the runtime targets** and are release-blocking, at parity or better with 1.0.1. Linux is secondary and best-effort (§1.4); the Electron app never shipped on Linux (`presenter-app/package.json:7-10`, no linux target in `vue.config.js`).
5. One native process, no Chromium, no Node. Removes Electron 8 (unsupported since 2021) and `nodeIntegration: true` from the product.
6. Automated tests where there are none today (`docs/migration/04` §2.1): unit, headless UI, contract, snapshot.
7. Reproducible CI builds and releases from GitHub Actions (today: manual builds on developer machines).
8. Keyboard operability and screen-reader names for every control (§9.7); the Electron app had these implicitly through Chromium, so losing them would be a regression.

### 1.3 Non-goals

- No change to the audience web app or to the API.
- No new product features (audience count, vote history, themes). Dead features are dropped, not completed (§3).
- No Mac App Store build in the first Rust release (§11.3, open question Q3).
- No iOS/Android/web target, although Rune supports them.
- No port of the Vue code structure. The Rust app is designed for Rune's model (single state, plain view functions).

### 1.4 Platform tiers (user constraint, 2026-12-19)

| Tier | Platforms | What it means in this plan |
|---|---|---|
| 1, release-blocking | **macOS 13+** (Apple Silicon and Intel), **Windows 10/11** x64 | Every go/no-go, spike exit, milestone exit, the manual matrix, required CI checks, signing and the 2.0.0 release are defined on these two only. Only a failure here can trigger the framework fallback (§4.0) |
| 2, best-effort, non-blocking | Linux: X11, KDE/wlroots Wayland, GNOME Wayland | Not in M0, not in any exit gate, not in the 2.0.0 release checklist. Linux work and the Linux spike are collected in the optional milestone **M9** after 2.0 (§13). Rune supports Linux, so the code is written portably and the Linux notes in §8 are kept, but as known limits to document, not problems to solve first. **A Linux-only failure never triggers the fallback and never blocks a release** |

---

## 2. Current state in one page

Sources: `docs/migration/01` (main process), `02` (UI and animation), `03` (API), `04` (tests/CI).

- **Process model**: Electron main process owns a Vuex store, the SSE connection, tray and windows; two renderers (main window, celebration overlay) mirror the store through `vuex-electron` IPC.
- **Main window**: 400×715, hidden title bar, hides on close, positioned at the tray icon (`windows/MainAppWindow.js:46-98`).
- **Overlay**: one transparent, frameless, always-on-top (`screen-saver` level), non-focusable, click-through window sized to the chosen display (`windows/CelebrationWindow.js:20-41` **[V]**).
- **Animation**: Two.js canvas; each SSE `vote` spawns one 72 px Twemoji PNG sprite at the bottom-right band that accelerates upward and shrinks (`views/CelebrationScreen.vue:41-87` **[V]**).
- **Backend**: `POST /v1/sessions`, `DELETE /v1/sessions/{id}`, SSE `GET /session-stream?access_token=…` on a different host than REST (`static/config.production.json`).
- **Persistence**: whole Vuex state, including the JWT, in an `electron-store` JSON file.
- **Updates**: manual "Check for updates" in the tray via electron-updater against GitHub Releases; startup check disabled.
- **Packaging**: NSIS, portable, AppX on Windows (AzureSignTool + Key Vault); pkg, dmg, zip, MAS on macOS (notarized). All built by hand.
- **Tests and CI for the app**: none.

Corrections and additions found while verifying:

| # | Finding | Evidence |
|---|---|---|
| C1 | `two.makeSprite(url, 72, 72)`: the two numbers are the initial **position**, overwritten two lines later, not the size. The sprite draws at the PNG's natural size, which is 72×72 for the Twemoji `72x72` set. `02` §4.3 reaches the right size for the wrong reason. | `CelebrationScreen.vue:75,82-83`; Two.js `makeSprite(path, x, y, cols, rows, frameRate)` signature **[U: from memory of Two.js 0.7 API, no `node_modules` to check]** |
| C2 | Gravity is upward. Two.js is y-down, spawn is at `y = H`, `vy ∈ (−1, 0]`, gravity `(0, −0.1)`, and the cull test is `y < 0`. Emoji accelerate from the bottom edge to the top edge. On a 1080 px-high display a particle leaves the top after ≈147 frames (≈2.45 s at 60 Hz) at scale ≈0.23, so the `scale < 0.1` cull (≈229 frames) only triggers on displays taller than ≈2600 px. | `CelebrationScreen.vue:13,47-51,62,73,78` **[V]** by arithmetic |
| C3 | The overlay only opens if "Show celebration" was already on when the app launched, because `subscribeToCelebration()` is only called inside that branch. A first-time user who flips the switch sees nothing until restart. | `background.js:80-84`, `CelebrationWindow.js:57-75` **[V]** |
| C4 | The emoji CDN `twemoji.maxcdn.com` still answered `200 image/png` on 2026-12-19, but the app has a hard runtime dependency on a third-party CDN for its core feature. Offline or blocked networks get no celebration. | `curl -I https://twemoji.maxcdn.com/v/latest/72x72/1f600.png` |
| C5 | `recordVote` throws on an unknown option id (`findIndex` → −1, guard `!= undefined` always true). | `store/index.js:42-50` **[V]** |
| C6 | Rune now has display hot-plug notification (`App::on_displays`, `OverlaySpec::on_displays`, `DisplayEvent::{Added,Removed,Changed}`) and `rune::displays()`. `05` says monitor enumeration is a startup snapshot only; that is true for the `run_windows` factory, not for these hooks. | `crates/rune-host/src/app/hooks.rs:705`, `overlay/configured.rs:308`, `window/displays/watch.rs:19`, `window/displays.rs:164` |
| C7 | Rune has two overlay paths. `05` describes `run_windows` + `WindowOptions::overlay(display)` (winit windows; its README says "compile-checked, not exercised on a desktop"). The better fit is `App::overlay(OverlaySpec, state)` (NSPanel / layer-shell / override-redirect / `WS_EX_NOACTIVATE`), which has `OverlayPlacement::FullScreen`, `DisplayTarget::Id`, `OverlayInput::None` and runtime `set_display`. | `examples/overlay/README.md`; `crates/rune-host/src/overlay/options.rs:20-240`; `overlay/handle/controls.rs:127-157` |
| C8 | Tray on macOS exists at this rev (`Tray::new`, used in `examples/background` with `--accessory --tray`). The "macOS status items are not implemented" sentence in `examples/overlay/README.md` refers to that example only. | `crates/rune-shell/src/tray.rs`, `examples/background/src/main.rs:272-320` |

---

### 2.1 What is actually installed: the legacy baseline **[V]**

Checked on 2026-12-19 with `git tag`, `gh release list -R larsbaunwall/plodo` and the published feed files.

| Fact | Evidence |
|---|---|
| The newest release is **v1.0.1** (2020-05-12). There is no 1.0.2 tag or release; `package.json` at HEAD says 1.0.2 but that build never shipped | `gh release list`; `git diff --stat v1.0.1 HEAD -- presenter-app`: 3 files, 4 lines |
| `releases/latest/download/latest.yml` names `plodo-Setup-1.0.1.exe`; `latest-mac.yml` names `plodo-1.0.1-mac.zip` (first) and `plodo-1.0.1.dmg` | files downloaded |
| **1.0.1 checks for updates only when asked** (`autoDownload = false`, startup check commented out) | `git show v1.0.1:presenter-app/src/common/Updater.js:7`, `background.js:87`; the commit that turned it off (`e691a27`) is contained only in v1.0.1 |
| **0.4.0 – 0.7.3 update themselves at every launch**: `autoUpdater.checkForUpdatesAndNotify()` with electron-updater's default `autoDownload`, so they download whatever `latest.yml` names and install it when the app quits, with no question asked. 0.3.0 and older have no updater: they are stranded and need no handling | `git grep checkForUpdates <tag> -- presenter-app/src` for v0.4.0, v0.4.1, v0.4.2, v0.5.0 (`background.js:83`), v0.6.1 (`:93`), v0.7.3 (`:77`); no hit at v0.3.0; all published as normal releases with `latest.yml` (`gh release list`) |
| All of them are x64-only Electron 8 builds; Windows target is one-click NSIS (plus portable, plus AppX from 1.0.1); macOS targets are dmg, zip, pkg, mas | `vue.config.js` at the tags |
| Installers that can still be downloaded and installed for tests: `plodo-Setup-1.0.1.exe`, `plodo-Setup-0.7.3.exe`, `plodo-1.0.1-mac.zip`, `plodo-1.0.1.dmg`, `plodo-0.7.3-mac.zip` | release assets |
| **The old installs do not check who signed an update.** `resources/app-update.yml` inside both `plodo-Setup-0.7.3.exe` and `plodo-Setup-1.0.1.exe` holds only `owner: larsbaunwall`, `repo: plodo`, `provider: github`, `updaterCacheDirName: plodo-updater`; there is no `publisherName`, and electron-updater then skips the signature check (`NsisUpdater.js:176-182` in 4.2.5: `if (publisherName == null) return null`). The installers themselves are Authenticode-signed ("Thinkability ApS" is in the certificate table) | installers downloaded, the embedded 7z opened and the file read; electron-updater 4.2.5 and 4.3.1 npm tarballs read (the versions `yarn.lock` resolves at v0.7.3 and v1.0.1) |
| Old Windows installs have a Start-menu **and a Desktop** shortcut named `plodo`: electron-builder's NSIS `createDesktopShortcut` defaults to `true` and `vue.config.js` never overrides it | `app-builder-lib` 21.2.0 and 22.6.0 `scheme.json`; `vue.config.js` at the tags |

Consequences used below: (1) every legacy test uses **1.0.1 and 0.7.3**, never "1.0.2"; (2) the first 2.x release that becomes GitHub's "latest" is pushed to every 0.4.0–0.7.3 install without anyone clicking anything, and **nothing but control of that GitHub release decides what they run** (§11.6, §12); (3) the old app can be installed from the released binaries even though it can no longer be built, which gives the proof gate an Electron baseline (§13). The 0.x population that is still reached unattended is limited to installs that have been dormant since May 2020 (any 0.x install started once after that date has already updated itself to 1.0.1); the design is unchanged.

## 3. Feature parity matrix

Feature ids F1–F16 are from `docs/migration/02` §1. "Rune approach" names the API at the pinned rev; file paths are in the Rune repo.

| # | Feature today | Decision | Rune approach | Risk |
|---|---|---|---|---|
| F1 | Create session with 1–3 emoji from a palette of 8 | keep | View with 3 option slots; dropdown via `rune-kit` `Select`/`Popover` or a hand-built `El::anchored` menu; `POST /v1/sessions` on the net thread | Low |
| F2 | Session id: show, copy, open in browser | keep | `Tx::copy(text)`, `Tx::open_url("https://www.plodo.io/#/start/<id>")` | Low |
| F3 | Counter cards: rate per minute, total, trend arrow, 60-point sparkline | keep, with bounded history (§6.2 B4) | Plain `El` card; sparkline as a vector path (`Shape`/`LiveShape`) or `rune-kit` `LineChart` **[S]** for the gradient stroke | Medium (sparkline fidelity) |
| F4 | Live votes over SSE | keep | `reqwest` + `eventsource-stream` on a dedicated tokio thread; `AppHandle::update` into state | Low |
| F5 | Connection pill + manual reconnect | keep, fix states (§6.2 B9, B10) | `Connected` / `Connecting…` / `Ready` pill; reconnect always available when a session exists | Low |
| F6 | End session | keep, fix navigation on failure (B11) | `DELETE /v1/sessions/{id}` then reset state | Low |
| F7 | Celebration overlay with floating emoji | keep | `App::overlay` full-screen, `OverlayInput::None`; particles as elements driven by `Live` values (§7) | **High** (per-OS transparency, click-through, above full-screen slideshows) |
| F8 | "Show celebration" switch, default off, persisted | keep, fix C3 | `OverlayHandle::show()/hide()`; `Prefs` | Low |
| F9 | Choose celebration display | keep, add hot-plug handling | `rune::displays()`, `OverlayHandle::set_display(DisplayTarget::Id(..))`, `App::on_displays` | Medium (per-display targeting and hot-plug with mixed DPI on Windows and macOS are unproven **[S]**: P1.5, S1b) |
| F10 | Audience counter (state only, never shown, event never sent by server) | **drop** | — | None |
| F11 | Tray: click toggles window; menu Toggle / Check for updates / version / Quit | keep | `Tray::new(TraySpec…)`, `TrayEvent::Activate`, `TrayEvent::Menu(id)`, `TrayItem::action`, disabled version item via `.enabled(false)` | Medium (click-to-toggle and `Tray::rect()` anchoring unproven on both OSes: P2) |
| F12 | Manual update check with dialogs | keep, add optional startup check | `rune-update` (`UpdaterService`, a signed static manifest read through `StaticJsonFeed` / `GitHubReleasesFeed`; §11.5), `MessageDialog` | **High** (new subsystem, not validated by us. Upstream closed its tracking issue #6142 on 2026-12-13 with `rune-update` reported live in OpenCode Desktop, a product of the same organisation; that is a reference, not proof for our case) |
| F13 | Settings screen: display picker, issue link, about, GitHub/PayPal links | keep | Plain view; `Tx::open_url` | Low |
| F14 | Session survives restart; stream reconnects on launch | keep; token moves to the OS credential store | `rune::prefs::Prefs` + `rune::credentials` | Low |
| F15 | Error-report dialog (dead code) and file logging | logging kept; report dialog replaced by `App::recover_panics` + a "Report issue" link | `rune-log` or `tracing` + file appender **[S]**; `App::on_panic` | Low |
| F16 | Dev/prod endpoint switch by `NODE_ENV` | keep, by build profile + env override | `cfg!(debug_assertions)` default, `PLODO_API`, `PLODO_STREAM` env overrides | Low |
| — | Hide to tray on close; macOS no Dock icon | keep | `App::keep_running()`, `App::on_close_request` → hide, `App::accessory()` | Low |
| — | Window anchored to tray icon | keep on macOS/Windows | `Tray::rect()` → `AppHandle::set_position((x, y))` | Medium (`rect()` availability per host **[S]**) |
| — | Single instance | **new** (Electron app had none) | `rune::single_instance("io.plodo.presenter")`; second launch opens the window | Low |
| — | `plodo://` protocol registration | **drop** (it was only the internal asset scheme of the Electron build). 2.0 must not register it either: Rune's installer registers the product slug as a URL scheme by default, so the `ProductSpec` sets `.with_scheme("")` (§4.2) | — | None |
| — | DevTools tray item | replaced | Rune headless flags in debug builds (`--snap`, `--tree`) | None |
| — | `enforceMacOSAppLocation` | drop unless the updater requires it **[S]** | — | Low |

---

## 4. Rune: verified APIs to build on

Pinned rev for the project start: `eb4f479589ca25ded8e15c0324ee300c4e393581`. Rune requires Rust `1.99.1` (`rust-toolchain.toml`). All snippets below are shaped from code in the Rune repo at that rev; they are sketches to be compiled in the spikes, not finished code.

### 4.0 Framework decision: Rune primary, GPUI fallback

History in one line: the plan started on Rune, was retargeted to GPUI ("more stable"), a Slint retarget was started after the alternatives research, and the user then relaxed two constraints (macOS + Windows only; churn tolerated) and chose **Rune primary, GPUI fallback** on the re-score. Details: `08-alternatives-research.md` "Re-score v2"; §19.

**Scoring summary (08, Re-score v2; of 300; weights favour the macOS/Windows overlay, built-in tray/packaging/updater, effort and a Rust-native UI; API stability and governance weigh 2 each).**

| Tauri 2 + native overlay | **Rune** | Slint | GPUI | iced | egui |
|---|---|---|---|---|---|
| 244.5 | **240.5** | 217 | 214 | 192.5 | 186 |

Tauri leads on points only through packaging and UI reuse and fails the user's wish for a Rust-native UI. Among Rust-native candidates Rune is first by about 25 points.

**Why Rune**

- It is the only candidate that ships, in one framework, everything this app is made of:
  - an **overlay API** (`App::overlay`, `OverlayPlacement::FullScreen`, `OverlayInput::None`, `KeyPolicy::None`, levels, per-display targeting, capability report) with click-through and no-activate on macOS and Windows (§4.3);
  - a **tray** with menu, activate event and icon rectangle for anchoring (§4.2);
  - `single_instance`, prefs and OS credentials (§4.2, §4.5);
  - a **bundler** with signing and notarization hooks (`rune bundle`, §11.2);
  - an **updater** (`rune-update`) with Ed25519-signed manifests, in-place apply and relaunch on Windows and macOS (§11.5). It also has an `ElectronYamlFeed`, but that is **not** an argument for Rune here: it emits no signature (`crates/rune-update/src/feed/electron_yaml.rs:147` **[V]**), so using it means switching off the signature check; it cannot apply an `.exe` payload (§11.5); and it does nothing for the old Electron installs, which run electron-updater and are bridged by a generated `latest.yml` under any framework (§11.4, §11.6);
  - headless `--snap` / `--tree` / `--trace` tooling with a virtual clock (§4.8).
- Least glue of ours: no FFI module, no third-party tray, no separate installer tool. Lowest estimate (§15).
- The Rune version of this plan has been through several review rounds (§17).

**Honest cons**

- **Unproven.** Every item above was read in source at one rev; none has been seen working by us. Rune's overlay example README said "compile-checked, not exercised on a desktop"; the updater's tracking issue (rune #6142) was closed on 2026-12-13 reporting `rune-update` live in OpenCode Desktop (`anomalyco/opencode#70702`, merged the same day, pinned at `anomalyco/rune@631a7a3bb3`), which is the same organisation's product, not an independent one. If the built-ins are half-real, Rune's score falls to about 214 and ties with GPUI and Slint (08 sensitivity note). The proof gate M0a exists to find this out in about five days.
- **Bus factor and governance.** Created 2026-10-22; no releases or tags; no external pull requests accepted; two main committers plus bots; the only product known to ship on it is OpenCode Desktop, from the same organisation. A blocking bug is ours to fix in a fork (R1).
- **Momentum is perception more than adoption.** GPUI's is measurable (Zed, gpui-kit, crates.io releases); for Rune we found visibility, not adopters.
- **Churn** is high (R2). The user accepts that; we pin an exact rev and upgrade only when we want something.
- macOS overlay level: Rune's highest named level is 27 (`OverlayLevel::AboveOverlays`, `crates/rune-host/src/platform/macos.rs:685` **[V]**); Electron used the screen-saver level (1000). `OverlayHandle::set_macos_level(isize)` exists (`overlay/handle/controls.rs:369` **[V]**) to raise it; whether that is needed is a gate item.

**GPUI fallback** (plan: `00-migration-plan.gpui-v2.md`, read together with the two-OS delta `10-gpui-fallback-delta.md`; research: `07-gpui-research.md`)

Only failures on **macOS or Windows** count. Four rules make the triggers falsifiable (review round 2, finding 4):

1. **A trigger needs a written defect.** It fires on an observed, reproducible defect recorded in `09-spike-results.md` (what was done, what happened, on which OS and build), never on "not finished". A time box running out is not a failure: an inconclusive item gets **one fixed extension of 1 day** (at most 2 extension days in the whole gate) before any trigger can fire.
2. **Electron is the baseline.** P1 and P3 are also run with the Electron baseline on the same machines and the same slideshows (§13, "Baseline"). A case the Electron app fails too is a **product limit**: it is documented, and it is not a trigger, because GPUI would reach the same Win32 and AppKit calls through raw handles and fail the same way (R18). **One exemption (decided in round 3): the macOS case "slideshow in its own full-screen Space" is required for 2.0, whatever the baseline does.** The Electron app never calls `setVisibleOnAllWorkspaces` (no hit in `presenter-app/src`), so the baseline will probably fail there because of that omission, not because of an OS rule; Rune's overlay panels set `CanJoinAllSpaces | FullScreenAuxiliary`. A presenter tool that disappears when PowerPoint goes full screen fails its purpose, so this is an absolute P1.4 criterion.
3. **In-Rune alternatives first.** The alternatives listed with each gate item are tried before a trigger fires.
4. **Replacements are compared by cost, not counted, and every one is counted.** Each Rune built-in that has to be replaced is added to the Rune side at its listed extra cost (T3). Nothing "cancels": GPUI's own need for a tray crate, an installer and an updater is already inside its 58 days.

| Trigger | Gate item | Condition that flips to GPUI |
|---|---|---|
| T1 | P1 overlay | On Windows or macOS, a slideshow case **that the Electron baseline passes, or the macOS own-Space case (rule 2)**, cannot be passed by `App::overlay`, nor by `WindowOptions::overlay` + `set_click_through`, nor with a raw-handle patch from `on_created` (`crates/rune-host/src/window/spec.rs:790` **[V]**), and the cause is in Rune's windowing (not in an OS rule). The same applies to transparency, click-through and no-activation, which the baseline is known to deliver. If the own-Space case fails by every route including raw AppKit calls, it is an OS limit that GPUI would share: the decision then goes to the owner, it is not an automatic flip |
| T2 | P3 sprites | Uses **only two numbers**, both produced by the one protocol of P3.1 on the same machine and display, in steps of 50 from 100 to 400: `N_base`, the highest sprite count the Electron baseline passes, and `N_rune`, the highest Rune passes by its best technique (`Live` values, timer thread, or `Compositor` pass). **T2 fires only if `N_rune < min(300, 0.8 × N_base)`**: Rune must miss both the product target and the relative bar. If `N_rune ≥ 300`, T2 cannot fire whatever the baseline reaches, and the result only sets the particle cap (§7). If `N_base` is 0, T2 cannot fire either; a low result on both is a product limit. The screen recordings are evidence for the record, not a second rule |
| T3 | P2 + P4 | **Cost rule.** After the gate: `R = 44.5 + Σ(extra cost of every Rune built-in that must be replaced)` and `G = 58 − reuse actually achieved` (each item of `10-gpui-fallback-delta.md` §3 credited only if it was really produced; at most 2.5, so `G` is 55.5–58). Listed extra costs: tray through `tray-icon` 1.5 d; browser-download updater 2 d; Inno Setup + `create-dmg` instead of `rune bundle` 3 d; our own overlay module on raw handles 5–7 d (use the figure the P1 findings support). **Flip if `R − G > 1.5`; stay if `R − G < −1.5`; anything within ±1.5 days goes to the owner with both sums.** The table under this one shows what the combinations give |
| T4 | any | A written-down Rune defect blocks a tier-1 requirement, has no in-Rune workaround, and cannot be fixed in our fork within about 3 days of work after it was isolated |
| T5 | — | Upstream is withdrawn or relicensed incompatibly before 2.0 (the mirror keeps us building, but the fork would then be ours alone) |

T3 combinations (`R − G` in days; `R = 44.5 + Σ`, `G` = 55.5–58):

| Replaced | Σ | R | R − G | Outcome |
|---|---|---|---|---|
| Tray, updater or installer alone; or all three of them | 1.5 – 6.5 | 46 – 51 | −12 … −4.5 | stay |
| Overlay module alone | 5 – 7 | 49.5 – 51.5 | −8.5 … −4 | stay |
| Overlay + tray + updater | 8.5 – 10.5 | 53 – 55 | −5 … −0.5 | stay, or the owner's call at the costly end |
| Overlay + installer | 8 – 10 | 52.5 – 54.5 | −5.5 … −1 | stay, or the owner's call at the costly end |
| Overlay + installer + tray | 9.5 – 11.5 | 54 – 56 | −4 … +0.5 | stay or the owner's call |
| Overlay + installer + updater | 10 – 12 | 54.5 – 56.5 | −3.5 … +1 | stay or the owner's call |
| All four | 11.5 – 13.5 | 56 – 58 | −2 … +2.5 | anything from stay to flip, depending on the overlay figure and the reuse achieved |

So no combination without the overlay module comes near a flip, and only "all four" can reach one.

Not triggers: anything Linux-only; a product limit under rule 2 (the macOS own-Space case is not one); `rune-update` failing alone (fallback updater, §11.5); signing not fitting `rune bundle` alone (sign as a separate step); a missing option that a small patch in our fork adds (for example the install folder, §11.2).

What carries over to GPUI unchanged: `plodo-core`, `plodo-api`, `plodo-mock` and all their tests; the session state machine; the particle model and sprites; design tokens, component and screen specifications (§9); the slideshow test rig and criteria from P1; gate G0; the compat `latest.yml` files and the legacy-install rules (§11.4, §11.6); the test strategy's intent.

What GPUI needs that Rune gave us (all designed in the archived GPUI plan): an `overlay_platform` FFI module (click-through and no-activate on Windows and macOS through `raw-window-handle`; note `WM_NCHITTEST → HTTRANSPARENT` is not a cross-process fallback), the `tray-icon` crate bridged through `async_channel`, a vendored `gpui_tokio` for reqwest, Velopack for installers and updates (the old Electron installs are bridged through the generated `latest.yml` exactly as here, §11.4 and §11.6; that part is framework-independent), a local-socket single instance, a JSON prefs file, hand-rolled controls, and a `plodo-snap` binary for snapshots.

Extra effort if the switch happens (arithmetic corrected in round 2; details in `10-gpui-fallback-delta.md`): the GPUI plan on the two-OS scope is **≈58 days** (its 68 minus its Linux items), against 50 for this plan, so **+8 days plan against plan**. A flip at the end of the gate has also spent the 5.5 gate days and gets back 0–2.5 of them through reuse (slideshow rig, baseline numbers, legacy inventory), so the project then totals **≈61–63.5 days, that is +≈11–13.5 against staying on Rune**. The archived GPUI plan is a three-OS plan with its own fallback chain; `10-gpui-fallback-delta.md` says what to drop and what to override, and must be read with it.

**Further fallbacks**, in order, if GPUI also fails the overlay criteria: Slint (third on the re-score; winit-based overlay with the same FFI module; 08 §4.1) and then Tauri 2 with a web-view-less overlay (gives up the Rust-native UI; 08 §4.3). Neither has a plan written; either would need one.

### 4.1 Dependency and pin policy

```toml
# presenter/Cargo.toml (workspace root)
[workspace.dependencies]
rune        = { git = "https://github.com/anomalyco/rune", rev = "eb4f479589ca25ded8e15c0324ee300c4e393581" }
rune-update = { git = "https://github.com/anomalyco/rune", rev = "eb4f479589ca25ded8e15c0324ee300c4e393581" }
rune-kit    = { git = "https://github.com/anomalyco/rune", rev = "eb4f479589ca25ded8e15c0324ee300c4e393581" }
```

- Every Rune crate must share one URL and one rev (Rune `crates/rune/README.md`, "Depending on Rune"). CI runs `rune check --pins-only` (`rune pins check`) and commits `.rune-pin.json` via `rune pins sync`.
- `dev` is never rewritten, so a pinned rev stays fetchable. Mirror the repo to `larsbaunwall/rune-mirror` at project start anyway (§14 R1).
- Bump policy: churn is accepted, so there is no cadence. The rev moves when a newer one has something we want (a fix found in M0a, most likely), on a branch, gated by the test and snapshot suite. Nothing obliges us to follow `dev`.
- Fork-ready from day one (R1): the mirror is a real fork we can push to; `cargo vendor` output is attached to every release tag; every defect we find is filed upstream as an issue (PRs are not accepted) and, if we need it, fixed on a branch of the mirror that the workspace pins instead.

### 4.2 App shell, tray, hide-to-tray, single instance

```rust
// Content size differs per OS (§9, §9.5): Windows shows 382×674 inside an OS frame, macOS 400×715 with a hidden title bar.
const CONTENT: (f32, f32) = if cfg!(target_os = "macos") { (400.0, 715.0) } else { (382.0, 674.0) };

// One ProductSpec for the installer and the update dispatch below. If the update entry is left without it, Rune's update supervisor
// rebuilds the product from the registry with ProductSpec::new defaults and the first 2.x -> 2.y update
// registers plodo:// after all (and drops anything else set here).
#[cfg(windows)]
fn product_spec() -> ProductSpec {
    ProductSpec::new("plodo", "io.plodo.presenter", "plodo.exe", env!("CARGO_PKG_VERSION"))
        .with_folder("plodo-presenter").with_publisher("Thinkability ApS")   // folder: not "plodo", the Electron app's; publisher shows in Apps & features
        .with_scheme("")                  // default would register plodo:// (§3: dropped). Channel (feed_channel/build_channel, default "stable") follows the build: "beta" for beta tags, §11.3
}

fn main() {
    // 1. Windows only, ours: electron-updater starts our setup.exe with NSIS arguments (§11.6). Re-exec with
    //    --quiet / --no-launch / --desktop-shortcut only; every other argument is dropped.
    #[cfg(windows)] legacy_nsis_args_shim();
    // 2. One entry call for the installer/uninstaller and the updater apply/supervisor (round 5; replaces the two calls).
    //    On Windows, with `windows: Some(..)`, it hands over to the installer entry when the first argument is not
    //    --apply-update (apply.rs:578-586, with the host ProductSpec: install folder §11.2). Must come first; it also keeps
    //    the RNWININSTALL_V1 marker that `rune bundle --format win-setup` looks for. rune-update's `win-install` feature
    //    must be on (SupervisorConfig::product and the installer dispatch are cfg(feature = "win-install")). On macOS/Linux
    //    drop `.with_windows(..)`; builder as at apply.rs:463-471.
    rune_update::apply::run_if_asked_with(ApplyHostConfig::new(|| Some(data_dir()))
        .with_windows(|| SupervisorConfig { product: Some(product_spec()), ..Default::default() }));
    // (steps 3 and 4 below were once 2 and 3; the numbering of the comments is kept)
    // 4. One instance. Windows: a second launch is forwarded and returns false. macOS: a launch from the .app
    //    bundle always returns true and Launch Services sends a *reopen* to the running app instead.
    if !rune::single_instance("io.plodo.presenter") { return; }
    let mut app = App::new(AppSpec::new("plodo", CONTENT, init, view))
        .keep_running()            // closing the window does not quit (tray app)
        .accessory()               // macOS: no Dock icon (background.js:21)
        .on_close_request(|_s, _tx| CloseResponse::Close) // with keep_running: window hides, app stays
        .on_reopen(|_s, _has_visible, tx| { show_main_window(tx); true }) // macOS second launch / Finder double-click
        .on_displays(on_displays); // hot-plug (C6)
    let overlay = app.overlay(celebration_spec(), Celebration::default());
    let handle = app.handle();     // AppHandle<State>: Send, used from net thread and tray callback
    // Tray must be created on the main thread; Rune recommends App::on_ready (after frame 1).
    // TraySpec::new("io.plodo.presenter", "plodo", TrayIcon::from_png(ICON_PNG)?)
    //     .tooltip("plodo").menu(vec![
    //         TrayItem::action("toggle", "Toggle plodo"),
    //         TrayItem::action("update", "Check for updates"),
    //         TrayItem::action("version", concat!("plodo v", env!("CARGO_PKG_VERSION"))).enabled(false),
    //         TrayItem::Separator,
    //         TrayItem::action("quit", "Quit")])
    // Tray::new(spec, move |ev| match ev {
    //     TrayEvent::Activate { token } => toggle_window(&handle, token),   // AppHandle::open/hide/activate(token)
    //     TrayEvent::Menu(id) => …, _ => {} })
    app.run();
}
```

Sources: `examples/background/src/main.rs:200-320` (keep_running, accessory, overlay, tray, `AppHandle::{open, show, hide, focus, set_position, is_visible, quit, activate}`), `crates/rune-shell/src/tray.rs:89-272`, `crates/rune-shell/src/tray/handle.rs:10-188` (`Tray::rect()`, `host_shown()`), `crates/rune-shell/src/open_url/instance.rs:73`. Added in round 2 **[V] by reading, not run**: `run_if_asked_with_product` (`crates/rune-update/src/win_install/cli.rs:95`), `ProductSpec::{new, with_folder}` (`win_install/product.rs:173,222`), `App::on_reopen` with the shape `fn(&mut S, bool, &mut Tx) -> bool` (mirrored in `crates/rune-devtools/src/tooling/virtual_desktop/window.rs:190`), and the macOS rule for `single_instance` (doc comment at `open_url/instance.rs:66-69`). `on_reopen` is declared at `crates/rune-host/src/app/hooks.rs:276-290` with exactly that type, and on Windows it also fires for a second launch that carries no link. `ProductSpec::with_scheme` is at `product.rs:241`; `new` defaults the scheme to the slug (`:191`) and empty schemes are filtered out (`:264-273`). The exact re-export path of `ProductSpec` is **[S]** until the first compile. Added in round 4 **[V by reading]**: plain `run_if_asked(data_dir)` builds `ApplyHostConfig::new`, whose `windows` supervisor config is `None` (`crates/rune-update/src/apply.rs:420-441,596-598`); without a product the supervisor resolves one through `registry::find_product_by_root_under` (`windows/recovery.rs:72-88`), which calls `ProductSpec::new` (`win_install/registry.rs:253`, scheme = slug) and overrides the scheme only from a non-empty receipt value (`registry.rs:277-279`); the refresh then writes every effective scheme (`win_install/mod.rs:351-358`). `SupervisorConfig::product` is at `windows/supervisor.rs:82`. Hence `product_spec()` in both entries.

Behaviour notes:
- Electron showed the menu on right-click and toggled on left-click. Rune's `TraySpec` does exactly that by default (`menu_on_primary_click` is off). On Linux StatusNotifierItem hosts decide which button opens the menu.
- Tray-anchored placement: on `TrayEvent::Activate`, read `tray.rect()` (`Option<[i32;4]>`, desktop pixels) and compute the window origin (macOS: centred under the icon + 4 px; Windows: centred above the icon; `None`: centre of the primary display's work area via `Display::work_area()`).

### 4.3 Celebration overlay: transparent, click-through, per display

```rust
fn celebration_spec() -> OverlaySpec<Celebration> {
    OverlaySpec::new("plodo-celebration", (1.0, 1.0), celebration_view) // size ignored by FullScreen
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen), // covers taskbar/menu-bar areas too
            display: DisplayTarget::Primary,               // replaced by set_display(DisplayTarget::Id(id))
            input: OverlayInput::None,                     // every click passes through, no hover
            keys: KeyPolicy::None,                         // never takes focus (Electron focusable:false)
            level: OverlayLevel::AboveOverlays,            // highest level offered (macOS level 27)
            exclude_from_capture: false,                   // must be visible in Teams/Zoom screen share
            ..OverlayOptions::default()
        })
        .poll(celebration_poll)                            // fn(&mut T, f64 /*seconds*/, &mut Tx) -> bool
        .on_displays(celebration_on_displays)
        .on_availability(celebration_on_availability)
}
// runtime: overlay.show(); overlay.hide(); overlay.set_display(DisplayTarget::Id(id));
//          overlay.update(|c, _| c.spawn(emoji, now));   overlay.capabilities()
```

Sources: `crates/rune-host/src/overlay/options.rs:20-240` (placement, input, keys, level, capabilities), `overlay/configured.rs:28-60,308,407,437`, `overlay/handle.rs:183-362`, `overlay/handle/controls.rs:127-157`, `overlay/display_id.rs:289`.

Backends, per Rune's own docs (`crates/rune/README.md`, "Windows, trays, overlays"): macOS non-activating `NSPanel` with all-Spaces and full-screen policy; Windows `WS_EX_NOACTIVATE` tool window; X11 override-redirect; Wayland `wlr-layer-shell`; GNOME Wayland (no layer-shell) falls back to XWayland for overlays that take no input, else to a plain toplevel. `OverlayHandle::capabilities()` reports `placement`, `always_on_top` and `click_through` as `Unsupported` on the degraded toplevel fallback, so the app can detect it and tell the user (§8).

Fallback path if `App::overlay` fails a spike on some OS: `rune::open_window` with `WindowOptions::overlay(&display)` and `WindowHandle::set_click_through(true)` (`examples/overlay/src/main.rs`).

### 4.4 Displays

- `rune::displays() -> Vec<Display>` on the UI thread; `Display { id: Option<DisplayId>, name, position: (i32,i32), size: (u32,u32), scale: f64, primary: bool }` in physical desktop pixels (`crates/rune-host/src/window/spec/display.rs:67`).
- Dropdown labels keep the Electron wording: `Primary (WxH)` and `External N: (WxH)` (`components/ScreenSelectionDropdown.vue`), using `size` (physical pixels; Electron showed DIP size — on scaled displays the numbers will differ, noted in §6.2 B15).
- Persist the chosen display as `name` + `position` + `size` (a `DisplayId` is a live OS handle and is not serialisable); re-resolve at start and on every `DisplayEvent`. If the chosen display is `Removed`, move the overlay to primary and update the dropdown (implements the TODO at `common/UIService.js:11`).

### 4.5 Preferences and secrets

- `rune::prefs::Prefs::open("io.plodo.presenter")` → `prefs.json` under `%APPDATA%\io.plodo.presenter`, `~/Library/Application Support/io.plodo.presenter`, `$XDG_CONFIG_HOME/io.plodo.presenter`; atomic writes; `RUNE_PREFS_DIR` redirects it in tests (`crates/rune-core/src/prefs.rs:1-40,135`). Call off the UI thread.
- Keys: `celebrate: bool`, `display: {name, position, size}`, `session: {id, options:[{id, count}]}`, `window: placement`.
- JWT: `rune::credentials` (`Credentials::system`: Keychain / Credential Manager / Secret Service) keyed by session id. If the store is unavailable (Linux without Secret Service), keep the token in memory only and accept that the session cannot be resumed after restart. Decision recorded in §6.2 B13.

### 4.6 Background work and the async runtime

Rune has no async executor of its own for app code; it offers thread-based helpers (`rune::task::spawn(name, work)`, `rune::task::serve(name, rx, each)`: `crates/rune-core/src/task.rs:173,231`) and `AppHandle::update(|state, tx| …)` / `OverlayHandle::update` to get back onto the UI thread. Rule: the UI thread never blocks and never sees a future.

Design: one OS thread named `plodo-net` owns a tokio **current-thread** runtime. The UI sends `NetCmd` over a `tokio::sync::mpsc::UnboundedSender`; the net thread reports with `AppHandle::update`.

```rust
enum NetCmd { CreateSession(Vec<String>), EndSession, Connect, Disconnect, Shutdown }
// UI handler:   s.net.send(NetCmd::CreateSession(ids)).ok();
// net thread:   app.update(move |s, _| s.on_session_created(result));
//               overlay.update(move |c, _| c.spawn(emoji));   // one per vote, only when celebrate is on
```

Only the net thread touches reqwest, so the Rune ↔ tokio boundary is two channel types and is trivially mockable in tests.

### 4.7 Auto-update and bundling (summary; detail in §11)

- `rune-update`: `UpdaterConfig`, `UpdaterService`, feeds `GitHubReleasesFeed`, `ElectronYamlFeed`, `StaticJsonFeed`; Ed25519-signed manifests; Windows per-user install with a self-extracting `setup.exe` (`RNWINSETUP_V1`), macOS `.app` swap, Linux AppImage/unpacked (`crates/rune-update/src/lib.rs:1-20`, `feed/electron_yaml.rs:47`, `win_install/mod.rs:1-30`). Reference wiring: `examples/electron-port/src/update_demo.rs`.
- `rune bundle`: macOS `.app` / `.app.zip` / `.dmg` with `codesign` + `notarytool` + `stapler`; Windows portable dir / `.zip` / `.msix` with `signtool`; Linux FHS dir / `.tar.gz` / `.deb` / AppImage; receipts `<stem>.bundle.json`. Format names accepted by `--format` (`crates/rune-cli/src/bundle/mod.rs:187-199`): `app`, `app-zip`, `dmg`, `win-dir`, `win-zip`, `win-setup`, `msix`, `linux-dir`, `tar-gz`, `deb`, `appimage`. Secrets only from env (`APPLE_SIGN_IDENTITY`, `APPLE_NOTARY_KEY[_ID]`, `APPLE_NOTARY_ISSUER_ID`, `WINDOWS_SIGN_SHA1`, `WINDOWS_SIGN_PFX[_PASS]`, `WINDOWS_SIGN_DLIB`/`DMDF`, `WINDOWS_SIGN_TOOL`, `WINDOWS_SIGN_CMD`, `WINDOWS_SIGN_TIMESTAMP_URL`: `crates/rune-cli/src/bundle/config.rs:72-84`).

### 4.8 Headless testing

- CLI on debug builds (release with `features = ["tooling"]`): `--snap out.png [--scene NAME] [--at SECONDS] [--settle] [--size WxH] [--scale N]`, `--tree tree.json`, `--script file.json`, `--trace run.jsonl`, `--window KEY`, `--list-windows`, `--list-scenes`. Real renderer and layout, deterministic virtual clock, no display server (`crates/rune/README.md`, "Agent tooling").
- In `cargo test`: `Runtime::new(state, view, (w, h), Env::new(dark, scale))`, `rt.frame(t)`, `rt.find("key") -> Option<(x, y)>`, `rt.pointer_down/up`, `rt.state` (`examples/electron-port/src/tests.rs:44-60`); or `App::headless_runtime`.
- Scenes: `AppSpec { scenes: &[("name", |s| …)] }` put the state into a named pose for `--snap --scene`.

---

## 5. Target architecture

### 5.1 Workspace layout

```
presenter/
  Cargo.toml                 workspace; pins rune rev; rust-toolchain.toml = 1.99.1
  .rune-pin.json
  rune.toml                  [dev] and [bundle] defaults (no secrets)
  crates/
    plodo-core/              no Rune, no network. Pure logic, 100 % unit-testable.
      src/session.rs         Session, VoteOption, state machine (§5.3), count formatting
      src/stats.rs           rate/trend/sparkline ring buffer
      src/particles.rs       closed-form particle model (§7.2), spawn RNG, culling
      src/backoff.rs         1→64 s doubling
      src/jwt.rs             unverified claim decode (exp, session_id, role)
      src/emoji.rs           palette of 8, codepoint → asset id
    plodo-api/               wire contract. reqwest + eventsource-stream + serde.
      src/rest.rs            create_session, delete_session, ProblemDetails
      src/stream.rs          SSE connect, event mapping, reconnect loop
      src/config.rs          endpoints per profile, env overrides
      tests/contract.rs      against the mock server
    plodo-mock/              axum mock of api/ (REST + SSE) used by tests and `rune dev`
    plodo-ui/                Rune views, theme tokens, components; depends on plodo-core only
      src/theme.rs           design tokens (§9.1)
      src/components/        tabs, button, select, switch, stat_card, sparkline, pill, emoji
      src/screens/           setup, session, settings
      src/overlay.rs         celebration view + poll
      assets/                Quicksand TTFs, Twemoji SVG/PNG, logo, communication.svg, icons
    plodo-app/               binary. main(), tray, overlay wiring, net thread, prefs, updater
      src/main.rs
      src/net.rs             tokio thread, NetCmd
      src/persist.rs         Prefs + credentials
      src/update.rs          rune-update integration
      tests/                 headless flows, snapshot tests
  snapshots/                 reference PNGs (see §10.3)
```

Dependency rule: `plodo-core` ← `plodo-api`, `plodo-ui` ← `plodo-app`. `plodo-ui` never imports `plodo-api`; it sends intents (`NetCmd`) through a trait object in state, so UI tests need no network.

### 5.2 State

One `State` for the main window (replaces Vuex store + IPC):

```rust
struct State {
    route: Route,                    // Setup | Session | Settings
    setup: SetupDraft,               // up to 3 chosen emoji, open dropdown index
    session: Option<Session>,        // id, options: Vec<VoteOption { emoji, count, stats }>
    stream: StreamState,             // Idle | Connecting | Connected | Retrying { in_secs } | Closed
    pending: Option<Pending>,        // Creating | Ending   (new: UI shows a busy state)
    celebrate: bool,
    displays: Vec<DisplayChoice>, chosen_display: DisplayKey,
    overlay_status: OverlayStatus,   // Ok | Degraded(reason) | Unavailable(reason)
    notice: Option<Notice>,          // user-visible error line (new; Electron showed none)
    update: UpdateUi,
    net: NetSender, overlay: OverlayHandle<Celebration>, app: AppHandle<State>,
}
struct Celebration { particles: Vec<Particle>, clock: f64, size: (f32, f32), rng: SmallRng }
```

### 5.3 Session state machine (explicit, in `plodo-core`)

```
NoSession --create--> Creating --ok--> Active(Connecting) --open--> Active(Connected)
   ^                     | err                 | error                    | error
   |                     v                     v                          v
   |                 NoSession+notice     Active(Retrying n)  <-----------+
   |                                           | timer / manual reconnect -> Connecting
   +--- end ok / terminate / token expired --- Active(*)
            Active(*) --end--> Ending --DELETE ok | terminate | 401/403/404--> NoSession (silent)
                                Ending --other failure--> Active(*) + notice
            end failed -> stay Active + notice
```

`terminate` has two meanings. The server sends it to the whole group *before* it answers the host's own DELETE (`SessionController.cs:57-60` **[V]**), so the presenter always receives `terminate` during a normal End. In `Ending`, `terminate` completes the end silently. In any `Active` state (no End in flight) it means someone else closed the session, or the server did: end locally with the notice "Session was closed".

Pure function `step(&mut SessionMachine, Event) -> Vec<Effect>`; effects are `Net(NetCmd)`, `Persist`, `Overlay(Show|Hide|Spawn)`. Rune also ships `rune::machine` for this pattern; use the plain function first, adopt `rune::machine` only if it reduces code.

### 5.4 Data path for one vote

SSE `event: vote`, `data: <emoji>` → net thread → `app.update(|s,_| s.record_vote(&emoji))` (unknown emoji: ignored for counts, see B1) and, if `celebrate` is on and the overlay is shown, `overlay.update(|c,_| c.spawn(&emoji))`. No shared mutable state between window and overlay beyond the two handles.

---

## 6. Backend contract and bug decisions

### 6.1 Contract the Rust client implements

Verified against `api/plodo.Backend.API` (`Program.cs:40-105`, `Controllers/SessionController.cs:32-116`, `Validation/MultiVoteOptionValidator.cs`, `plodo.Backend.Services/SecurityTokenService.cs:27-53`).

| Call | Request | Response handling |
|---|---|---|
| Create | `POST {api}/v1/sessions`, JSON `{"votingOptions":["❤️","👎","😀"]}`, header `X-App-Version: <semver>` | 200 `{sessionId, userId, accessToken:{token,type,expires}}`. Read `sessionId` and `accessToken.token` only. Accept 200 and 201. |
| End | `DELETE {api}/v1/sessions/{id}`, `Authorization: Bearer <jwt>` | 200 empty. 401/403/404 → the session is no longer ours or no longer exists; the user asked to end it, so reset locally **without a notice** (same rule as §5.3 and B11). Other failures: stay active + notice. |
| Stream | `GET {stream}/session-stream`, `Accept: text/event-stream`, `Authorization: Bearer <jwt>` | events `vote` (data = emoji), `terminate` (data empty). Any other event name is ignored. No `id:`/`retry:` are sent, so no `Last-Event-ID`. |
| Errors | — | Parse `application/problem+json` `title`/`status` when present; tolerate empty bodies (401/403/404) |

Endpoints (unchanged): prod `https://api.plodo.io` + `/v1`, stream `https://prod-plodo-eus2.azurewebsites.net/session-stream`; dev `https://api-qa.plodo.io`, stream `https://qa-plodo.azurewebsites.net/session-stream` (`presenter-app/src/static/config.*.json`). REST and stream are different hosts and both must stay configurable.

**Stream auth.** Header only: `Authorization: Bearer <jwt>` (the default JwtBearer path). The query-string route that 1.0.1 uses is very likely dead on the net8 API:

- `ConfigureAuthenticationExtension.cs:23-31` **[V]** copies `?access_token=` into the token only when `context.HttpContext.Request.PathBase.StartsWithSegments("/session-stream")`. It tests **PathBase**, not Path.
- `Program.cs:91` maps the stream with `app.MapServerSentEvents("/session-stream", …)` on a `WebApplication`, which is endpoint routing. Endpoint routing does not move the matched prefix into PathBase, so PathBase stays empty and the condition is false. The pre-net8 `Startup.cs:109` made the same call on an `IApplicationBuilder`, where the library branches the pipeline with `Map` and PathBase does become `/session-stream` (review round 1, finding 2; the library internals were not re-read here, so this is **[S]**: proven on day 1 of S3 by sending header-only and query-only requests to each deployed host).
- Consequence 1: no `PLODO_STREAM_AUTH=query` fallback is planned. A debug-only switch may exist for talking to a pre-net8 server and is labelled as such.
- Consequence 2: whether the installed 1.0.1 app can still receive votes depends on which build is deployed on each host (gate G0). If prod runs net8, 1.0.1 creates sessions but its stream gets 401 and it reconnects forever. That changes the urgency of 2.0 and is recorded in §11.6.

`appVersion` query param is dropped (server ignores it); `X-App-Version` header is sent on the stream request too.

**Emoji strings.** Option ids are sent exactly as the Electron palette has them, including U+FE0F where present (`❤️` = U+2764 U+FE0F, `☕️` = U+2615 U+FE0F: `components/VotingConfigurator.vue:73-82`). The server lowercases (no effect on emoji) and echoes votes as sent by the audience client, which got them from the server, so a byte-exact match with the option id is expected. `record_vote` still compares after stripping U+FE0F on both sides, to be robust.

**TLS.** Always verified, including debug builds (Electron disabled verification in development: `ApiService.js:23`).

### 6.2 Known bugs and mismatches: preserve or fix

"Fix" means the Rust app behaves correctly; "preserve" means same observable behaviour as 1.0.1. Ids B* are app-side, M* are from `docs/migration/03` §12.3.

| Id | Issue (evidence) | Decision | Rust behaviour |
|---|---|---|---|
| B1 | `recordVote` throws on unknown option (`store/index.js:42-50`) | **Fix** | Unknown vote is logged at debug level, not counted, and not animated |
| B2 | Audience counter `=+`/`=-` (`store/index.js:52,55`), never shown, never sent | **Drop** | No audience state. `audienceJoined` not listened for (M1) |
| B3 | `countFormatted` thresholds unreachable (`SmileyCounter.vue:80-86`) | **Fix** | `<1000` plain; `<10 000` → `1.23K`; `<1 000 000` → `12.3K`; else `1.23M` (the evident intent). Golden-tested |
| B4 | Sample history unbounded, O(n) filters per frame (`SmileyCounter.vue:72,101-125`) | **Fix** | Bounded 2 Hz ring buffer, same rate/trend/sparkline definitions as the original (§9.4) |
| B5 | Cull loop skips elements, cull only on next vote (`CelebrationScreen.vue:59-67`) | **Fix** | Cull every frame; overlay stops requesting frames when empty |
| B6 | Frame-based motion, speed scales with refresh rate (`:41-53`) | **Fix** | Time-based with 60 Hz as the reference rate (§7.2). Looks identical on a 60 Hz display |
| B7 | Unbounded sprite count | **Fix (cap)** | Hard cap 400 live particles; oldest culled first. Not reachable in normal use |
| B8 | Overlay only works if celebrate was on at launch (C3); display change opens overlay while switch is off (`CelebrationWindow.js:68-72`) | **Fix** | Switch shows/hides immediately; display change only moves it |
| B9 | Reconnect button only visible while connected; "Connecting…" unreachable (`SessionHealth.vue`) | **Fix** | Pill: `Ready` (no session), `Connecting…`, `Connected`, `Reconnecting in Ns`; reconnect button whenever a session exists |
| B10 | "Connected" set before the stream opens (`ApiService.js:124`) | **Fix** | `Connected` only after HTTP 200 with `text/event-stream` |
| B11 | End-session navigates to Setup even when DELETE failed (`PlayingSession.vue:101-104`) | **Fix** | Navigate only on success or 401/403/404; otherwise stay with a notice |
| B12 | Create-session has no busy state and swallows errors (`SetupScreen.vue:54-59`) | **Fix** | Button shows busy and is disabled; failure shows the ProblemDetails `title` |
| B13 | JWT in query string and persisted in plain JSON (`ApiService.js:120`, `store/index.js:129`) | **Fix** | Header auth only (§6.1); token in OS credential store |
| B14 | `terminate` closes the stream but leaves the session on screen (`ApiService.js:134-136`) | **Fix** | Outside an End in flight: session ends locally with notice "Session was closed". During the presenter's own End: silent (§5.3) |
| B21 | Rate history lives in the card component: it resets when the user visits Settings and returns, and does not advance while the window is hidden (rAF throttled) (`SmileyCounter.vue:88-97`) | **Change, deliberate** | History is owned by app state and sampled by a timer, so it survives tab switches and keeps running while the window is hidden. The sparkline after a tab switch therefore shows real history where 1.0.1 showed a flat line |
| B15 | Display sizes shown in DIPs by Electron | **Change, accepted** | Physical pixel size from `Display::size`; on unscaled displays identical |
| B16 | Reconnect backoff 1,2,4…64 s, reset on open (`ApiService.js:106-115,139`) | **Preserve** | Same sequence, plus ±10 % jitter |
| B17 | Tray click before the window exists throws (`MainAppWindow.js:23`) | **Fix** | Not possible by construction |
| B18 | Updater menu item stays disabled after error / "No" (`Updater.js:9-12,27-28`) | **Fix** | Menu rebuilt from update state via `Tray::set_menu` |
| B19 | Votes arriving while the stream is down are lost; counts are not recoverable (M7) | **Preserve** (server limitation) | Local counts persist across reconnect and restart as today; while the stream is down the pill shows `Reconnecting in Ns` and each stat card shows a small "votes may be missing" marker for the gap, cleared at session end |
| B20 | Emoji not in the bundled set (M4: server accepts any non-ASCII vote) | **Fix by policy** | Only votes matching a session option count or animate (see B1) |
| M2 | `accessToken.expires` says 3600 "seconds", real lifetime 3600 minutes | **Ignore field** | Lifetime read from the JWT `exp` claim (decoded without verification) |
| M3 | Host token expires (≈60 h), session row never does | **Mitigate** | At launch and before DELETE: if `exp` has passed, drop the session locally with a notice. No server call possible |
| M5 | Server rejects options containing ASCII (keycaps) | **Preserve** | Palette has none; a unit test asserts every palette entry matches `^[^\u0000-\u007F]+$` |
| M6 | SSE CORS `*` + credentials | n/a | Native client; no CORS |
| M11 | Create returns 200 not 201 | **Tolerate** | Accept any 2xx |

### 6.3 Backend recommendations (separate work, not part of this migration)

1. Rotate the committed `Jwt:SigningSecret` (`appsettings.Development.json:9`) and move it to user secrets.
2. Fix `ExpiryDuration` units (M2) and add a session TTL or a token refresh endpoint (M3).
3. Validate votes against the session's options (M4); rate-limit join and vote.
4. Add event ids and replay, or a `GET /v1/sessions/{id}/votes` totals endpoint for hosts (M7).
5. Either emit `audienceJoined` or remove the notion (M1).
6. `GET /v1/app/{appVersion}`: validate `appVersion`; add a Linux asset; stop depending on electron-builder's `latest.yml` shape (see §11.4, which keeps that shape alive until this is done).
7. Narrow the SSE CORS headers (`Program.cs:97-101`).
8. Set `KeepaliveMode = ServerSentEventsKeepaliveMode.Always` (with a 15–30 s interval) in `AddServerSentEvents`. The library's default mode only sends keep-alives behind ANCM/IIS; in a container nothing is sent between votes, and Azure App Service's front end drops idle connections after roughly 4 minutes (review finding 5; measured in S3).
9. Fix the query-token check to test `Request.Path` instead of `PathBase` (`ConfigureAuthenticationExtension.cs:25`). **This one is not optional any more: it is part of gate G0** (G0.3/G0.4, §13). Every installed client (1.0.1 and 0.x) authenticates its stream only by `?access_token=` (`ApiService.js:120`), so a net8 build without this fix lets them create sessions that never receive a vote (§6.1). It is a one-line change in `api/`, outside the presenter rewrite, and needs the owner's approval like any deploy.
10. Replace `api/Dockerfile` (still on the `dotnet/core` 3.1 images) or delete it in favour of `api/plodo.Backend.API/Dockerfile` (8.0), so there is one unambiguous way to build what gets deployed.

---

## 7. Animation and physics design

### 7.1 Requirements taken from the original

From `views/CelebrationScreen.vue` **[V]**, with `W`, `H` the overlay size in logical points and `u1..u3` uniform in [0,1):

| Quantity | Original | Port |
|---|---|---|
| Spawn x | `u1·0.2W + 0.7W` → [0.70W, 0.90W) | same |
| Spawn y | `H` (sprite centre on the bottom edge) | same |
| Initial velocity | `vx = 4(u2 − 0.7)` ∈ [−2.8, 1.2), `vy = −u3` ∈ (−1, 0] px/frame | same, per reference frame |
| Acceleration | `(0, −0.1)` px/frame² (upward) | same |
| Scale | `0.99ⁿ` | same |
| Size | 72 px PNG at scale 1 | 72 logical points (so it is the same physical size on a 1× display and stays proportionate on HiDPI; Electron drew 72 CSS px, which is also DPI-scaled) |
| Cull | `scale < 0.1` or `y < 0` | same, evaluated every frame |
| Easing, rotation, opacity | none | none |
| z-order | insertion order | same (later particles on top) |

### 7.2 Closed-form model (replaces Two.js)

No physics engine is needed. The motion is constant acceleration plus exponential shrink, and Two.js's update order (position += velocity, then velocity += gravity) gives, after `n` frames:

```
n      = (t − t_spawn) · 60                    // reference frames; real-valued
x(n)   = x0 + vx · n
y(n)   = y0 + vy · n + g · n · (n − 1) / 2     // g = −0.1; equals the JS loop exactly at integer n
s(n)   = 0.99ⁿ
alive  = s(n) ≥ 0.1  &&  y(n) ≥ 0
```

`plodo-core::particles` exposes `fn pose(p: &Particle, t: f64) -> Option<Pose>`; `None` means culled. Because the pose is a pure function of time, there is no integrator drift, any frame rate gives the same path, and headless tests can sample any instant.

Characterization test: a 15-line Rust re-implementation of the JS loop (`translation += velocity; velocity += gravity; scale *= 0.99`) is run for 300 frames with fixed `u1..u3`; `pose(p, n/60)` must match it to 1e-4 at every integer `n`.

### 7.3 Rendering in Rune

Chosen technique **[S, spike S2]**: one absolutely positioned element per live particle inside a transparent root, each bound to `Live` values so per-frame motion needs no view rebuild and no layout:

```rust
fn celebration_view(c: &Celebration, _: &mut Cx<Celebration>) -> El {
    let mut root = el().w_full().h_full();                 // no fill: stays transparent
    for p in &c.particles {
        root = root.child(
            el().key(p.key()).size(72.0, 72.0).pin(Some(0.0), Some(0.0), None, None)
                .pixels(&c.atlas[p.emoji])                 // shared decoded Twemoji bitmap
                .live_offset(&p.offset)                    // Live<[f32; 2]>
                .live_scale(&p.scale));                    // Live<f32>, about the centre
    }
    root
}
fn celebration_poll(c: &mut Celebration, t: f64, tx: &mut Tx) -> bool {
    c.clock = t;
    let before = c.particles.len();
    c.particles.retain(|p| match pose(&p.model, t) {
        Some(pose) => { p.offset.set([pose.x - 36.0, pose.y - 36.0]); p.scale.set(pose.s); true }
        None => false });
    if !c.particles.is_empty() {
        tx.wake_after(FRAME);          // ask for the next timed poll; nothing is armed when empty
    }
    c.particles.len() != before        // true = state changed (re-run view); false = only Live values moved
}
```

`poll`'s return value means "state changed", **not** "another frame is due" (Rune `crates/rune-host/src/overlay/configured.rs:396-407`: "True means state changed, not that another frame is due… Use `Tx::wake_after` for the next timed update"). Frames are therefore driven explicitly while particles are alive: `Tx::wake_after(Duration)` (`docs/api-index.md:1756`) re-arms the poll each frame, and nothing is armed once the list is empty, so an idle overlay draws nothing. `overlay.update(|c, tx| { c.spawn(..); tx.wake_after(Duration::ZERO) })` starts the loop on the first vote.

API basis: `El::pixels`, `El::live_offset`, `El::live_scale`, `El::pin`, `Tx::live_only`, `Live::set` (`docs/api-index.md:454,462,802,1520`; `examples/overlay/src/main.rs`). A view commit happens only when a particle is added or removed (at most once per vote plus once per cull), never per frame.

Spike S2 must answer: (a) pacing: does a `wake_after(~16 ms)` loop give smooth, display-rate motion, or is a display-synchronised driver needed (alternatives: a timer thread calling `Live::set` at the display rate as `examples/overlay` does, or Rune motion on `Live` values); and verify **zero frames drawn when the particle list is empty** with `OverlayHandle::surface_stats()` / `--trace`; (b) cost with 100 and 400 simultaneous particles at 4K on integrated graphics (target: no dropped frames at 60 Hz); (c) whether `live_scale` filtering of a 144 px bitmap down to 7 px looks acceptable (else use `El::image_filter`); (d) the no-GPU case of §8.1.

Fallbacks, in order: (1) drive `Live` values from a display-rate timer thread as `examples/overlay` does in windowed mode; (2) a custom `Compositor<Celebration>` GPU pass drawing instanced quads (`OverlaySpec::compositor`); (3) leave Rune for the overlay only and draw it with `wgpu` + `winit` in the same process.

### 7.4 Emoji rendering (Twemoji replacement)

Constraint: the look must stay Twemoji (the screenshots show Twemoji hearts and thumbs), must work offline, and must not depend on the OS emoji font (Segoe UI Emoji / Apple Color Emoji / Noto would each look different).

Decision: **bundle Twemoji assets for the 8 palette emoji** and never fetch at runtime.

| Use | Asset | Rune API |
|---|---|---|
| Overlay particles | PNG rasterised at build time to 144×144 (2×) from the Twemoji SVG, embedded with `include_bytes!`, decoded once into `Pixels::from_rgba` | `El::pixels` |
| Main window (option buttons 30 px, counter cards 3× ≈ 44 px, dropdown items) | Twemoji SVG as a colour `Icon { name, view: 36.0, body }` (Twemoji viewBox is 36×36); Rune rasterises colour icon bodies itself | `icon(&ICON, size)`; fallback `El::pixels` with the same PNG |
| Settings copy emoji (💪 ⭐ ❤) | same SVG route | same |

- Asset source: the maintained community fork `jdecked/twemoji` (the original `twitter/twemoji` is no longer maintained) **[U: confirm the fork and tag when vendoring]**. Files by codepoint without U+FE0F: `1f600`, `1f621`, `2764`, `1f44d`, `1f44e`, `2615`, `1f4a9`, `1f985`, plus `1f4aa`, `2b50`.
- Licence: Twemoji graphics are CC-BY 4.0. Add attribution to the Settings/About text and to `THIRD_PARTY_NOTICES.md`.
- Colour-emoji fonts in `rune-text` exist (lazy system emoji loading; opt-in `Tx::set_emoji_family`: `docs/api-index.md:1689`, `crates/rune-text/src/fonts_tests/system_fonts/emoji_family_tests.rs`) but are **not** used for product emoji, for the consistency reason above. They are the fallback only if both image routes fail in S2.
- Unknown emoji never need rendering (B1/B20), so no general emoji coverage is required.

---

## 8. Platform matrix and fallbacks

Tier 1 = release-blocking: **Windows and macOS only**. Tier 2 = Linux, best-effort and non-blocking (§1.4): the three Linux columns describe expected behaviour and limits for the optional milestone M9; nothing in them is a gate, a spike in M0, or a fallback trigger. "Slideshow" = overlay visible above PowerPoint/Keynote/Google Slides in presentation mode, which is the product's core scenario and is **not** covered by any mapping doc; it is a first-class spike item.

| Capability | Windows 10/11 (tier 1) | macOS 13+ (tier 1) | Linux X11 (tier 2, M9) | Linux Wayland wlroots/KDE (tier 2, M9) | Linux GNOME Wayland (tier 2, M9, limited) |
|---|---|---|---|---|---|
| Overlay backend | `WS_EX_NOACTIVATE` layered tool window | non-activating `NSPanel` | override-redirect + empty input shape | `wlr-layer-shell` overlay layer | XWayland override-redirect (no layer-shell in Mutter) |
| Transparency | DWM, always on | always on | needs a compositing WM; without one Rune falls back to opaque with a diagnostic → **do not show** the overlay, show notice | yes | yes via XWayland |
| Click-through | yes | yes | yes | yes | yes for `OverlayInput::None` |
| Above full-screen slideshow **[S]** | expected for borderless full-screen; exclusive full-screen cannot be overlaid | NSPanel full-screen auxiliary; verify with Keynote in its own Space | WM dependent | layer `overlay` is above full-screen surfaces | override-redirect usually above; verify |
| Per-display targeting | `DisplayTarget::Id` | `DisplayTarget::Id` | `DisplayTarget::Id` | `DisplayTarget::Id` (output) | **[S]** `05` reports the XWayland path ignores `DisplayTarget::Id`; if confirmed: single overlay on the primary output, picker disabled with an explanation |
| Fractional scaling | per-monitor DPI | backing scale | Xft DPI | fractional-scale protocol | XWayland surface sized from actual logical size (Rune handles 125 %: `overlay/xwayland.rs:25-28`) |
| Visible in screen share | yes (`exclude_from_capture: false`) | yes | yes | portal-dependent | portal-dependent |
| Tray | `Shell_NotifyIcon` | `NSStatusItem` | StatusNotifierItem if a host runs | SNI (KDE, waybar) | needs the AppIndicator extension; `Tray::host_shown() == Some(false)` otherwise |
| Tray-anchored window | `Tray::rect()` | `Tray::rect()` | centre on primary | compositor places the window | compositor places the window |
| No-tray fallback | n/a | n/a | When `host_shown()` is `Some(false)`: the window does not hide on close (close quits after confirmation), and Toggle/Update/Quit move into the Settings screen | same | same |
| Single instance | named object + forward | Launch Services / socket | session D-Bus `org.freedesktop.Application` or socket | same | same |
| Secrets | Credential Manager | Keychain | Secret Service if present, else memory-only | same | same |
| Native menus | n/a (tray menu is native) | native | tray menu via dbusmenu; no app menu needed | same | same |
| Global shortcuts | not used | not used | not used | not used | not used |
| Packaging | `win-setup` (per-user setup.exe) + `msix` + `win-zip` | notarized `dmg` + `app-zip` (updates), per architecture unless M0b proves a universal build | not in 2.0.0; `tar-gz` or `appimage` later (M9) | same | same |
| Auto-update | `rune-update` in place | `rune-update` `.app` swap | none in 2.0.0 (M9: notify only) | same | same |

Overlay degradation rule, all platforms: after `show()`, read `OverlayHandle::capabilities()` and `availability()`. If `click_through`, `always_on_top` or `placement` is `Unsupported`/`Failed`, hide the overlay again, set `overlay_status = Unavailable(reason)`, and show the reason next to the "Show celebration" switch. An opaque or click-blocking full-screen window over a live presentation is the worst possible failure and must be impossible.

---
### 8.1 Machines without a usable GPU

Presenters do run plodo inside VMs, over RDP/VDI, and on laptops whose GPU driver is blocked; the release process itself tests on VMs (M7). Tier 1 here means Windows VMs and RDP; macOS always has Metal. Rune has a CPU painter (`RendererKind::Cpu` on `OverlaySpec::renderer`, `crates/rune-host/src/overlay/configured.rs:269`; "visible opaque and transparent windows fall back to `CpuPainter` when no Vulkan driver is present", `crates/rune/README.md`), and a 4K transparent full-screen surface is the worst case for it.

| Case | Expected | Decided behaviour (thresholds fixed in P3) |
|---|---|---|
| Main window on CPU painter | fine (382×674, mostly idle) | no change |
| Overlay on CPU painter, ≤1080p | probably usable | particle cap lowered to 100; overlay surface rendered at 1× scale |
| Overlay on CPU painter, 1440p–4K | likely too slow for 60 Hz | measured in P3. If a frame costs more than 12 ms with 50 particles: overlay disabled with the notice "Celebration needs graphics acceleration on this display", switch shown but inert |
| GPU device lost mid-session (driver reset, RDP attach) | Rune recreates or falls back (`overlay/gpu_loss.rs` exists; behaviour **[S]**) | overlay hides, re-evaluates capabilities, and re-shows only if the degradation rule (§8) still passes |

Detection: `OverlayHandle::surface_description()` / `surface_stats()` after the first presented frame **[S: confirm these expose the painter kind]**; otherwise a one-off timing probe of the first 30 frames.


## 9. Visual design port (pixel-faithful)

Reference targets:

| File | Size | Shows | Used as |
|---|---|---|---|
| `artwork/screenshots/start-session.png` | 382×674 | Setup screen, 3 options chosen, `Ready` pill | primary regression target, 1× |
| `artwork/screenshots/playing-session.png` | 381×674 | Session screen, 3 cards, `Connected` pill + reconnect | primary regression target, 1× |
| `client-app/src/assets/artwork/screenshot-setup.png` | 800×1120 | Setup at ≈2× with window chrome/margins; shows the emoji dropdown open | secondary; the only reference for the open dropdown |
| `client-app/src/assets/artwork/screenshot-session.png` | 800×1127 | Session at ≈2×; shows the switch in its off state | secondary; the only reference for switch-off |
| `client-app/src/assets/artwork/screenshot-feedback.png` | 800×1336 | audience phone view | context only (not in scope) |
| `artwork/screenshots/Session.png`, `Set up.png` | 2880×1800 | full-desktop captures incl. overlay emoji | overlay look reference |
| `client-app/src/assets/artwork/demo-recording.gif`, `artwork/screenshots/plodo-demo-record.gif` | — | celebration motion | motion reference for §7 |

The two primary screenshots are 381–382 px wide although the window is created at 400×715 (`MainAppWindow.js:65-66`): they are client-area captures from Windows, where the frame takes 18×41 px of the outer size. On macOS `titleBarStyle: "hidden"` removes the title bar, so the content is the full 400×715 with the traffic lights inset over the tab bar. The Rust window's **content** size is therefore per platform: **382×674** logical points on Windows and Linux, **400×715** on macOS. The layout is fluid (centred content, flexible card widths), so both sizes use the same view code; both are snapshot-tested (§9.6).

### 9.1 Design tokens

Sources: `presenter-app/src/assets/scss/plodo.scss` **[V]**; `docs/migration/06-visual-style.md` §2–§8 for the Bulma **0.7.5** (the version `yarn.lock` resolves, not 0.8) and Buefy 0.8.17 defaults; the two 1× screenshots for measured sizes.

**Disagreements with 06, to be settled by measurement in spike S6:**

1. *Root font size.* 06 §3.2 converts `rem` with a 16 px root. Bulma applies `$body-size` to `html`, and `plodo.scss:73` sets it to `11pt`, so 1rem = **14.667 px**. The screenshot supports 14.667: the "Start session" button (`is-large`: font 1.5rem, height 2.25em) measures ≈49 px high in `start-session.png` (1.5 × 14.667 × 2.25 = 49.5; with a 16 px root it would be 54). This plan uses 14.667; all px values in 06's tables that derive from `rem` must be scaled by 0.917.
2. *Switch shape.* 06 §6.3 reads the SCSS as a 4 px-radius track and square thumb. `playing-session.png` shows a fully rounded track and a round thumb (Buefy's `rounded` prop defaults to true). The port follows the screenshot.
3. *Card radius.* 06 §6.5 says 4 px; the screenshot shows near-square corners. Measure in S6; default 0–2 px.

Every `rem` below is multiplied by 14.667.

| Token | Value | Origin |
|---|---|---|
| `color.primary` | `#1B1464` | `plodo.scss:11` — switch "on" track, card shadow tint, reconnect icon, logo bars |
| `color.secondary` / link | `#2E3192` | `:14`, `:60` — headings ("Welcome to plodo", "Session ID"), active tab text + underline, End-session pill, session id text, select chevron, focus ring `rgba(46,49,146,.25)`, sparkline stroke, reset/copy/asterisk icons |
| `color.success` | `#22D56D` | `:20` — Start-session button, `Ready`/`Connected` pill (the "#00d173-ish" green seen in screenshots), up-trend arrow; text on it is white per the screenshots |
| `color.danger` | `#F02B5C` | `:17` — down-trend arrow |
| `color.highlight` | `#97F2F1` | `:23` |
| `color.lightblue` / `-darker` | ≈`#E5E3F9` / ≈`#D1CEF5` (06 §2.1, ±1 per channel) | `:25-29` — `?` placeholder icon uses `-darker` |
| `color.bg` | `#FAFAFA` (Bulma `$white-bis`) | `views/MainLayout.vue` style |
| `color.surface` | `#FFFFFF` | cards, buttons, dropdown menu |
| `color.footer` / hairline / tag bg / switch thumb | `#F5F5F5` (`$white-ter`) | footer band (`MainLayout.vue:7`), `<hr>` 2 px, session-id tag, switch thumb |
| `color.switch-off` | `#B5B5B5` (`$grey-light`) | switch off track; also control hover border and footnote text |
| `color.text` | `#4A4A4A`; strong/title `#363636` | Bulma defaults |
| `color.border` | `#DBDBDB` (Bulma `$grey-lighter`), also reconnect tag background | Bulma |
| `color.muted` | `#7A7A7A` (`$grey`) footnote links, open-in-browser icon; footnote text `#B5B5B5` | 06 §2.2 |
| `font.family` | Quicksand 400 and 700 only (Google Fonts import, `plodo.scss:5`). Session id and session tag: CSS `monospace` with no face named, which Chromium on Windows resolves to a Courier-style slab serif — that is what `playing-session.png` shows. For fidelity the port bundles **Courier Prime Bold/Regular** (OFL) and uses it on every OS, so the id looks the same everywhere and close to the reference. (Rune's bundled IBM Plex Mono was the earlier choice and is rejected: visibly different letterforms.) Compare against Cousine in S6 and keep whichever is closer | |
| `font.size` | body 14.67, line-height 1.5; `.title` / `.title.is-3` 2rem = 29.3 (weight 600 → rendered with the 700 face, line-height 1.125, `#363636` unless coloured); `.subtitle` 1.25rem = 18.3 (`#4A4A4A`); `.title.is-5` 1.25rem; `.heading` (RATE/TOTAL) ≈11 px uppercase, letter-spacing 1 px (06 could not verify the exact rule — measure); tag and footnote 0.75rem = 11; session tag and `/m` unit 0.7rem = 10.3; large button 1.5rem = 22 (06 says 1.25rem for "Start session" — measure) | Bulma + `SmileyCounter.vue` style |
| `space` | section padding 1rem = 14.67; card content padding 1rem; card gap 0.8rem = 11.7; footer padding 0.5rem 1rem; tabs top padding 1rem | `plodo.scss:65-68`, component styles |
| `radius` | controls, tags, dropdown menu 4; cards: measure (disagreement 3); pill buttons and switch fully rounded | Bulma 0.7.5 `$radius` |
| `control` | height 2.25em, border 1 px, padding `calc(0.375em − 1px) calc(0.625em − 1px)`; hover border `#B5B5B5`; disabled opacity 0.5 | 06 §5, §6.1 |
| `shadow.menu` | `0 2px 3px rgba(10,10,10,.1), 0 0 0 1px rgba(10,10,10,.1)` | Bulma dropdown |
| `shadow.card` | `0 0.5em 1em -0.125em rgba(27,20,100,0.10), 0 0 0 1px rgba(27,20,100,0.02)` | `plodo.scss:70` |
| `border.tab` | 1 px `#DBDBDB` bottom line; tab padding 0.5em 1em, text `#4A4A4A`; active tab 1 px `#2E3192` underline + `#2E3192` text | Bulma tabs |
| `motion` | Bulma `$speed` 86 ms ease-out on controls; switch thumb slide (Buefy `$speed-slow`, value unverified in 06 — use ≈150 ms ease-out and compare with `demo-recording.gif`); no other UI animation exists | 06 §6.3, §9.3 |

### 9.2 Rune theme mapping

- A local `plodo_ui::theme::Theme` const struct holds the tokens above; views read it directly (`.fill(T.primary)`, `.font(T.title)`). This is the same pattern as Rune's `tok::theme()` in the README snippet, without depending on Rune's default palette.
- Fonts: embed `Quicksand-Regular.ttf` and `Quicksand-Bold.ttf` (OFL) through `AppSpec { fonts: &[QUICKSAND_REGULAR, QUICKSAND_BOLD], .. }` (`crates/rune-host/src/app/spec.rs:31`). No web font fetch.
- `rune-kit` is used only where it can be restyled to match: build a `Kit` with `Kit::from_palette(PaletteSeed { bg, fg, accent })` and `k.metrics` overrides (`crates/rune-kit/README.md`). If a kit component cannot reach the Bulma look within a day, hand-build it from `el()`; the app has only seven component types.
- Colour scheme: light only, `App::color_scheme` forced to light (the Electron app had no dark mode).
- Text rendering differs from Chromium by design (Parley shaping, Rune's own rasteriser). Set `App::font_smoothing` per platform to the closest match in spike S6 and accept sub-pixel differences (§10.3 thresholds). The per-platform setting applies to the windowed app only; headless snapshot scenes pin one fixed value so that there is a single set of goldens (§10.3).

### 9.3 Component inventory

| Component | Seen in | Spec | Rune build |
|---|---|---|---|
| Tab bar | both screens | centred; "Session" (bullhorn icon) and "Settings" (cog); active = primary text + underline; optional session-id tag (mono, 0.7rem, grey bg) beside "Session"; whole bar is a window-drag region (`TabMenu.vue`: `-webkit-app-region: drag`) | `row()` + `El::window_drag()`; or kit `SegmentedControl.as_tabs()` restyled |
| Pill button, success, large | "Start session" | rounded, `#22D56D` fill, white text + play icon, disabled at 50 % opacity when no option chosen | `row().radius(999).fill(T.success)` |
| Pill button, secondary | "End session" | rounded, `#2E3192` fill (`is-secondary`), white text + sign-out icon, normal size | same |
| Outlined button, secondary | "Open issue" (Settings) | white, 1 px `#2E3192` border and text, external-link icon | same |
| Plain square button, large | option slots, reset | white, 1 px `#DBDBDB` border, radius 4, ≈70×49. The template's `is-outline` class is a typo for `is-outlined` and does nothing (06 §6.1) — reproduce the plain look. Content = emoji (30 px), `?` icon (`#D1CEF5`) or undo icon (secondary) | `el().border(1.0, T.border)` |
| Dropdown (option picker) | empty option slot | min-width 12rem, white, radius 4, `shadow.menu`, padding 0.5rem 0, 4 px below trigger; one remaining emoji per row; hover row `#F5F5F5` (visible in `client-app/src/assets/artwork/screenshot-setup.png`) | `El::anchored` popover or kit `Popover` |
| Select (display picker) | Session, Settings | native-looking select, 1 px border, radius 4, chevron in secondary colour, label `Primary (2560x1440)` | kit `Select` restyled, or hand-built |
| Switch | "Show celebration" | Buefy switch `is-small`: track 2.75em × 1.575em, padding 0.2em, fully rounded (disagreement 2), `#1B1464` on / `#B5B5B5` off, thumb `#F5F5F5` 1.175em; focus glow `0 0 0.5em rgba(27,20,100,.8)` | README-style `switch` element with a short ease-out |
| Button group | session id row | three joined buttons sharing borders: id (mono, bold, `#2E3192`), copy icon (secondary), external-link icon (grey `#7A7A7A`) | `row()` with shared border |
| Stat card | Session | white, shadow, padding 1rem; left: emoji 3×; then two centred columns "RATE" (value + `/m` unit, optional ▲ success / ▼ danger arrow) and "TOTAL"; right: 150 px sparkline | `row()` + §9.4 |
| Sparkline | stat card | 150 px wide, 2 px stroke, horizontal gradient `#2E3192` → `#FFFFFF` left-to-right per `SmileyCounter.vue:40-48` (visible result in the screenshot: faint at left, solid at right — match the screenshot, not the prop order, in S6), 60 points, smoothing radius 100 gives the stepped look | `Shape` path with gradient stroke **[S]**; fallback kit `LineChart` or a `Pixels` buffer drawn on the CPU |
| Status pill | footer right | tag 11 px, radius 4, success fill, white text; with add-on: grey-lighter square containing a primary undo icon | `row()` |
| Footer | both | `#F5F5F5` band, padding 0.5rem 1rem, logo 50 px wide at left, pill at right. Logo source of truth: `artwork/logo/SVG/plodo-logo.svg` (viewBox 363.58×119.34; `#1B1464`, `#2E3192`, `#B3B3B3`), not the PNG | `row()` + colour `Icon` |
| Icons | throughout | Font Awesome 5 solid: bullhorn, cog, play, undo, copy, external-link-alt, sign-out-alt, tv, asterisk, angle-up, angle-down, question; regular: heart (`main.js:12-50`) | embed the 13 SVG path bodies as `rune::Icon` statics (FA Free icons are CC-BY 4.0: attribute) |
| Illustration | Setup | `assets/artwork/icons/communication.svg` (viewBox 256×145.5, 8 flat colours, 0.25-unit strokes, opacity layers), drawn at 80 % of content width | colour `Icon` via Rune's SVG rasteriser **[S]**; fallback pre-rasterised PNG at 2× |
| Emoji | everywhere | Twemoji (§7.4) | |
| Native dialogs | updater | message box with OK / Sure / No | `MessageDialog` |

### 9.4 Counter semantics (defines what the card shows)

Original (`SmileyCounter.vue:100-128` **[V]**), once per animation frame:

- `currentRate` = `count` of the newest sample minus `count` of the oldest sample among samples of the last 60 s (`:101-107`): votes received in the last minute.
- `trend` = `changeRate` of the newest minus the oldest sample of the last 5 s (`:109-114`): how the rate moved in 5 s. Arrow up if > 0, down if < 0, none if 0.
- push `{count, timestamp, changeRate: currentRate}` (`:116-120`).
- `spData` = every second sample of the last 60 s, mapped to **`changeRate`** (`:122-125`). The sparkline plots the **rate**, not the cumulative count. At 60 Hz that is about 1800 points; the 60 zeros at `:69-71` are only the initial value before the first frame.

Consequences that the port must reproduce: during the first minute of a session the rate equals the total, so the line climbs in steps exactly like the total (this is what `playing-session.png` shows: 6/6, 14/14, 2/2). After the first minute the line **falls** as old votes leave the 60 s window, and decays to zero when voting stops. A cumulative line would never fall; an earlier draft of this plan got this wrong.

Port (`plodo-core::stats`), per option:

- Ring buffer of 120 samples `(t, count, rate)` taken at **2 Hz** by a timer (a `Tx::wake_after(500 ms)` poll, or `rune::task::spawn_after`), plus one extra sample immediately on each vote so the step edge is sharp. 120 points across 150 px is below one point per pixel-and-a-quarter, enough for the stepped look; S6 compares 120 against 240 points on the reference and keeps the lower count that is indistinguishable.
- `rate(t)` = `count(t) − count(t − 60 s)` (0 before the session's first sample). `trend` = `rate(t) − rate(t − 5 s)`.
- Sparkline = `rate` of every sample in the last 60 s, y-scaled to the window's max (vuetrend auto-scales to the data range), zero-padded on the left until 60 s of history exist.
- Sampling runs while a session is active, whether or not the window is visible (deliberate change B21). With no votes the samples are identical and the view does not re-render (compare before commit), so the idle window still draws zero frames.

Golden tests (unit, no UI): (1) "first minute": votes at t = 5, 10, 20 s → line equals the running total at every sample; (2) "voting stopped": 10 votes in the first 10 s, none after → line holds 10 until t = 65–70 s, steps down to 0 by t = 70 s, stays 0; (3) trend arrow up during a burst, down while the window drains, none when flat; (4) buffer never exceeds its capacity after 10 minutes of simulated time.

### 9.5 Screen-by-screen layout

Common shell (`views/MainLayout.vue`): column, full height, `color.bg`; tab bar (top padding 1rem); scrollable content section (padding 1rem); footer (padding 0.5rem 1rem) with logo left and pill right.

Title bar: Electron used `frame: true` + `titleBarStyle: "hidden"`, i.e. inset traffic lights on macOS and a normal caption on Windows. Port: macOS `App::titlebar` with hidden title and inset traffic lights over the tab bar (drag region = tab bar), content 400×715; Windows and Linux: standard OS-decorated window titled "plodo", non-maximisable, content 382×674. The size is fixed (the Electron window was resizable in principle; nothing in the layout uses it — a deliberate simplification, Q7).

1. **Setup** (`start-session.png`): illustration (80 % width, centred) → title "Welcome to plodo" (`title is-3`: 2rem ≈ 29 px, Quicksand Bold, `#2E3192`, centred, 1rem padding above and below) → subtitle "Set up a new feedback session:" (18 px) → centred row of 3 option slots + reset button (reset only when ≥1 chosen). Slot behaviour (`VotingConfigurator.vue:6-9,12-34,101-110`): an empty slot opens the dropdown of not-yet-chosen emoji; **pressing a chosen slot unselects it** (the slot becomes `?` again); reset clears all three → "Start session" pill (≈200×48) → two muted footer lines with links "supporting" (PayPal) and `https://www.plodo.io`.
2. **Session** (`playing-session.png`): row "✱ Session ID" (`#2E3192`, bold) + button group `[ZIT-JH7][copy][open]` → hairline → row "🖵 Screen" + display select → row "♡ Show celebration" + switch → centred "End session" pill (`#2E3192`) → stat cards, 0.8rem apart, one per option. Tab shows the id tag.
3. **Settings** (`views/SettingsScreen.vue`): three `title is-5` headings (1.25rem, `#363636`) — "Celebration settings" (`:3`), "Support" (`:19`), "About" (`:37`) — and one `title is-6` (1rem) "Get involved" (`:40`). "Celebration settings": tv icon + display select; "Support": text + "Open issue" button; "About" and "Get involved": static copy with GitHub link and inline emoji; plus (new) the Twemoji / Font Awesome / font attributions and, on no-tray Linux, Toggle/Update/Quit actions.
4. **Celebration overlay**: transparent; 72-pt emoji only.

Copy text is taken verbatim from the Vue templates; a test asserts the strings.

### 9.6 Visual regression

See §10.3. Every scene is rendered at both content sizes (382×674 for Windows/Linux, 400×715 for macOS); the reference screenshots only exist for the first. Scenes registered for `--snap`: `setup-empty`, `setup-3` (matches `start-session.png`: ❤️ 👎 😀, `Ready`), `session-live` (matches `playing-session.png`: id `ZIT-JH7`, display `Primary (2560x1440)`, celebrate on, counts 6/14/2 with the same rate values and a fixed sparkline series, `Connected`), `session-reconnecting`, `settings`, `overlay-burst` (overlay window, fixed RNG seed, `--at 1.0`).

---
### 9.7 Tooltips, accessible names and keyboard (requirements)

Electron gave the old app Chromium's keyboard focus handling and screen-reader names for free. In Rune they are explicit (`El::role`, `El::label`, `El::help` for tooltips, `El::focusable`, `El::focus_ring`; accessibility bridges in `rune-a11y`). Every interactive control gets a role, an accessible name, and — where the original had a `title` — the same tooltip text.

| Control | Role | Accessible name | Tooltip (`El::help`) — original `title` |
|---|---|---|---|
| Session tab / Settings tab | `tab` in a `tablist` | "Session" / "Settings" | — |
| Option slot, empty | `button` (has popup) | "Choose reaction N" | — |
| Option slot, chosen | `button` | "Remove <emoji name>" (names from `VotingConfigurator.vue:73-82`: Smile, Pouting, Love, Like, Dislike, Coffee, Poo, Eagle) | — |
| Dropdown item | `menuitem` | emoji name | — |
| Reset | `button` | "Start over" | "Start over" (`VotingConfigurator.vue:48`) |
| Start session | `button` | "Start session" | — |
| Session id button, copy icon | `button` | "Copy session ID <id>" | "Copy to clipboard" (`PlayingSession.vue:15,20`) |
| Open in browser | `button` / link | "Open session in browser" | "Open in browser" (`:27`) |
| Display select | `combobox` | "Celebration screen" | — |
| Show celebration | `switch` with checked state | "Show celebration" | "Toggle celebration on screen" (`:62`) |
| End session | `button` | "End session" | — |
| Stat card | group | "<emoji name>: rate N per minute, total M" (updated politely, `El::live_region`) | — |
| Status pill | `status` | "Connected" / "Reconnecting" / "Ready" | — |
| Reconnect | `button` | "Reconnect" | "Reconnect" (`SessionHealth.vue:10`) |
| Open issue, GitHub, PayPal, plodo.io links | `link` | link text | — |

Requirements:

1. **Keyboard**: Tab/Shift+Tab reach every control in visual order; arrow keys move between the two tabs and inside the open dropdown/select; Enter/Space activate; Escape closes the dropdown. No keyboard trap.
2. **Focus ring**: keyboard-only ring `0 0 0 0.125em rgba(46,49,146,.25)` (06 §5) via `El::focus_ring`; switch uses its own glow `0 0 0.5em rgba(27,20,100,.8)`.
3. **Overlay**: excluded from the accessibility tree and from focus (`KeyPolicy::None`, no roles or labels on particles).
4. **Reduce motion**: when the OS setting is on (`Cx::is_reduced_motion()`), the overlay shows no moving particles; each vote instead fades a static emoji in and out at its spawn point (≤ 600 ms). The switch thumb snaps. A user who wants full motion regardless is not offered an override in 2.0.
5. **Contrast**: unchanged from the original palette (pixel-faithful port); white on `#22D56D` fails WCAG AA for small text and is recorded as a known issue, not fixed in 2.0.
6. **Tests**: the `--tree` assertions (§10.1) check role, name and tooltip of every row above; headless flow tests drive one full session with keyboard events only; the manual matrix (§10.4) includes one pass with Narrator (Windows) and VoiceOver (macOS).


## 10. Testing strategy

There are no existing tests to port (`docs/migration/04` §2.1), so "characterization" means pinning the Electron behaviour from source and from the screenshots before and while writing the Rust code.

### 10.1 Layers

| Layer | What | Tooling | Runs in |
|---|---|---|---|
| Unit | particle model vs JS-loop oracle (§7.2); backoff sequence 1,2,4,…,64,64 and reset; count formatting goldens; rate/trend/sparkline goldens of §9.4 (line equals total in the first minute; line decays after voting stops); JWT `exp` decode; palette matches server regex; session state machine transitions incl. every row of §6.2 | `cargo test -p plodo-core` | every push, all 3 OS |
| Contract | REST + SSE against `plodo-mock` (axum): request line, headers (`X-App-Version`, `Authorization`), exact JSON body, emoji bytes incl. U+FE0F; responses 200/400/401/403/404/500 with and without problem+json; SSE framing `event:`/`data:` incl. empty `data:` for `terminate`, comment lines, split chunks mid-codepoint, server close, 401 on connect; `terminate` arriving before the DELETE response (the real server's order) ends the session silently, `terminate` with no End in flight ends it with a notice; query-string auth is never sent; reconnect timing under a paused tokio clock; client read-timeout fires after the configured silence | `cargo test -p plodo-api` with `tokio::time::pause` | every push |
| Contract drift guard (REST) | The mock's shapes are generated from/compared with the API's `swagger/v1/swagger.json` (built from `api/` in CI with `dotnet`), so a server change breaks the build | small script + snapshot of the swagger file | on changes under `api/` |
| Contract drift guard (SSE) | Swagger does not describe `/session-stream`. Two artefacts pin it: (1) `presenter/crates/plodo-api/tests/fixtures/session-stream.sse` — raw bytes recorded from QA once G0 is passed (connect with header auth, one vote, one terminate, including any keep-alive comments), replayed through the parser in the contract tests and served verbatim by `plodo-mock`; (2) a small test project `presenter/contract/SseContract.Tests` (xUnit + `WebApplicationFactory<Program>`, lives outside `api/`, references it read-only) that boots the real API with an in-memory session repository and asserts: header auth → 200 `text/event-stream`; query-only auth → the status the deployed build gives (documents finding 2); a vote produces `event: vote` + `data: <emoji>`; DELETE produces `event: terminate` before the 200. If stubbing Cassandra through Lamar proves harder than a day, (2) is dropped and (1) alone is the guard | recorded fixture + `dotnet test` | on changes under `api/` or `plodo-api/` |
| Headless UI flows | Drive `Runtime` (or `App::headless_runtime`): pick options → press a chosen slot to unselect it → reset → pick again → Start disabled/enabled → create (fake net) → Session screen → votes increment counters → toggle celebrate emits `Overlay(Show)` → change display → end session (ok / fail / 401) → back to Setup; reconnect button visibility; notices; the same session flow driven by keyboard events only (§9.7) | `cargo test -p plodo-app`, `rt.find(key)`, `rt.pointer_down/up`, `rt.frame(t)` | every push |
| Headless tree | `--tree` JSON for each scene: role, accessible name and tooltip of every control in the §9.7 table; overlay window's tree has no accessible nodes | `plodo --tree` + jq assertions | every push |
| Snapshot (visual) | §10.3 | `plodo --snap` | every push, on the macOS runner (headless; no display server needed on any OS) |
| Overlay motion | `--window plodo-celebration --trace run.jsonl --frames 300 --fps 60` with a fixed seed; assert element rects per frame equal `pose()`; plus `--strip` contact sheet as a review artefact | CLI + small checker | every push |
| End-to-end, live (needs gate G0) | One scripted run against **QA** (`api-qa.plodo.io`): create session, join as audience over REST, cast 10 votes, see 10 `vote` events, delete, see `terminate`. Uses only public endpoints | `cargo test -p plodo-api --features live -- --ignored` | manual + nightly, never blocking PRs |
| Manual matrix | §10.4 | checklist in `docs/migration/manual-test-matrix.md` (to be created in M2) | before each beta/release |

### 10.2 How Rune headless runs serve as characterization tests

1. **State poses, not screenshots of a running Electron app.** The Electron app cannot be *built* reproducibly any more (Electron 8, node-sass 4, unpinned Node), but the released 1.0.1 installers still install (§2.1). The automated ground truth stays the two 1× screenshots plus the source, because driving 1.0.1 into a given state needs a live backend that accepts its query-string auth (G0). Each Rune scene reproduces the exact state visible in a reference screenshot, and `--snap` must match it within thresholds.
2. **Behavioural characterization** comes from source-derived oracles: the JS physics loop, the backoff loop, the Vue templates' strings and conditions. Each is transcribed once into a test oracle with a `file:line` comment pointing at the JS it mirrors.
3. **Determinism**: headless runs use a virtual clock and one virtual display (1920×1080 at 2× by default; override with `--size`, `--scale`); RNG is seeded in scenes; `RUNE_PREFS_DIR` isolates prefs. No display server is needed. They run on **one runner class, `macos-15`** (§10.1, §12), so one renderer build produces and checks the goldens; whether an Ubuntu runner gives byte-identical output is checked once in S6 and, if so, the job may move there to save minutes.
4. Once a backend that accepts 1.0.1's stream auth is up (G0.3 with the `Request.Path` fix), install the released 1.0.1 and capture extra reference screenshots (Settings, dropdown open, disconnected) and a 60 fps screen recording of the overlay for a side-by-side motion check. Not a dependency of the gate: the gate's Electron baseline (§13) needs no backend.

### 10.3 Visual regression method

- References: `snapshots/reference/setup-3.png` ← `artwork/screenshots/start-session.png`; `session-live.png` ← `artwork/screenshots/playing-session.png` (copied, not moved). Render with `--size 382x674 --scale 1` (and 381×674 for the second).
- Comparison is **not** byte equality: the references were rendered by Chromium/DirectWrite. Metric per region with tolerances: (a) layout boxes — every keyed element's rect from `--tree` within ±2 px of boxes measured once from the screenshot and stored in `snapshots/reference/*.boxes.json`; (b) flat colours — sampled pixels inside fills equal the token ±2/255; (c) whole-image perceptual diff (SSIM or `dssim`) above a threshold fixed in S6 after the first honest attempt, with text regions masked more loosely than shapes.
- Once the Rune rendering is accepted by a human against the references (M3 exit), the Rune output itself becomes the golden (`snapshots/golden/*.png`; **one set**, produced and compared on the `macos-15` runner at a fixed `--scale`, with one fixed `font_smoothing` value set by the scenes; exact match there. Goldens are not compared on other OSes: the windowed look per OS, where `font_smoothing` differs, is a human check in the manual matrix) and guards against regressions, including Rune rev bumps.
- The 2× site screenshots (`screenshot-setup.png`, `screenshot-session.png`) are used for human side-by-side review at `--scale 2`, not for automated diffing (they include margins and differ in content).

### 10.4 Manual test matrix (release gate)

Rows (release gate, tier 1): Windows 11 (100 % and 150 % scale, 1 and 2 monitors), Windows 10, macOS 14/15 (Apple Silicon; built-in + external display; one Intel run). Linux rows (Ubuntu 24.04 GNOME Wayland with and without the AppIndicator extension, Fedora KDE Wayland, one X11 session with compositor) are added in M9 and are informational: a failing Linux row becomes a documented limit, never a release blocker.
Columns: tray icon + menu; tray click toggles and positions window; hide on close; quit; create/end session against QA; 50 votes from two phones; overlay transparent; click-through (click a button under the overlay); overlay above PowerPoint slideshow / Keynote / browser full-screen, including after advancing slides by click, key and clicker and after alt-tab (S1 criteria); presenter view on display 1 with slides + overlay on display 2; overlay visible in a Teams or Zoom screen share; display picker moves overlay; unplug the chosen display mid-session; sleep/wake reconnect; network drop 30 s → backoff → recovery; restart with active session resumes; update from N−1 to N; second launch focuses the first; uninstall leaves no tray ghost; one pass with Narrator and one with VoiceOver (§9.7); OS reduce-motion on; one run in a VM without GPU acceleration (§8.1); 10 silent minutes mid-session, then a vote arrives.

---

## 11. Packaging, signing, auto-update and migration of existing users

### 11.1 Identity

Keep `appId` / bundle id `io.plodo.presenter`, product name `plodo`, publisher "Thinkability ApS", Apple team `BDGTWK6TNS` (`presenter-app/vue.config.js:27-57`). First Rust release is **2.0.0**.

### 11.2 Artefacts per release

| OS | Artefact | Built by | Signing |
|---|---|---|---|
| Windows x64 (arm64 later): **installer** | `plodo-2.0.0-setup.exe` (per-user, self-extracting). Install root **`%LOCALAPPDATA%\Programs\plodo-presenter`**, deliberately not `…\Programs\plodo`, which is where electron-builder's one-click NSIS put 1.0.1 and 0.x (§11.6). **How the folder is fixed [V by reading]:** `rune bundle` has no folder option and writes none into the setup metadata (`crates/rune-cli/src/bundle/windows/setup.rs:326-366`, `bundle/config.rs`), and the installer's default is `folder_of(name)` = `plodo` (`win_install/product.rs:173-181,433`), which would either install **into the Electron app's folder** (it contains a `plodo.exe`) or stop with "not an empty folder or a plodo install" (`win_install/location.rs:95-115`). The app therefore passes a host `ProductSpec … .with_folder("plodo-presenter")` to `run_if_asked_with_product` (§4.2). The setup path merges the embedded metadata **onto** that host spec and overrides the folder only when the metadata carries one (`cli.rs:306-308`, `overlay.rs:375-399`), which `rune bundle` never writes, so the host folder wins. Not run: P4.1 checks it. If it does not hold, the fix is a small patch in our fork that adds `folder` to the bundle config and metadata (a fork patch, not a T3 replacement) | `rune bundle --format win-setup` (`crates/rune-cli/src/bundle/mod.rs:193`; built on `rune-update`'s `win_install`) **[S]** | Authenticode on inner exe and setup exe. Existing cert lives in Azure Key Vault and is used through AzureSignTool (`build/sign.js`); plug it in via `WINDOWS_SIGN_CMD` (custom command hook) or migrate to Azure Trusted Signing via `WINDOWS_SIGN_DLIB`/`WINDOWS_SIGN_DMDF` **[S]** |
| Windows: **update payload** and others | **`plodo-2.0.0-win-x64.zip` is the update payload** that 2.x clients download (also usable as a portable build). Never the setup exe: `rune-update` stages only `.zip` and `.tar.zst` payloads and rejects anything else (`engine/stage.rs:255-327`; `.exe` maps to `Installer`, `feed/mod.rs:573-582`) **[V]**. `plodo-2.0.0.msix` for Store and sideload | `rune bundle --format win-zip,msix` | `signtool` through the same hook |
| macOS arm64 and x64, **separate artefacts** | Installers: `plodo-2.0.0-arm64.dmg`, `plodo-2.0.0-x64.dmg`. **Update payloads:** `plodo-2.0.0-arm64-mac.zip`, `plodo-2.0.0-x64-mac.zip` (`app-zip`). These four names are used everywhere below, including the compat files in §11.4 | `rune bundle --format dmg,app-zip --sign-identity "Developer ID Application: …" --notarize`, once per target. No universal-binary support was found in `crates/rune-cli/src/bundle/macos.rs` (no `lipo`). M0b tries `lipo -create` on the two binaries + `rune bundle --bin-path`; only if that passes is a single universal dmg and zip shipped instead | hardened runtime, `notarytool` with an App Store Connect API key (`APPLE_NOTARY_KEY`, `_KEY_ID`, `_ISSUER_ID`) replacing the Apple-ID password flow of `build/notarize.js` |
| Linux x64 (tier 2, **not part of the 2.0.0 release**) | later, in M9: `.tar.gz` first, then AppImage / `.deb` | `rune bundle --format tar-gz,appimage,deb` | none |
| all: **update feed for 2.x** | `latest.json`: one Ed25519-signed `rune-update` manifest per channel, listing the three update payloads above with size, checksum and signature (§11.5); `*.bundle.json` receipts | `rune-update-sign manifest --from-bundle` (the binary's real name; `crates/rune-update/tests/bundle_sign_from_bundle.rs:1,23` **[V]**) | Ed25519 private key in CI secrets; public key compiled into the app; `SignatureMode::Required` (the default, `trust.rs:14-17`) |
| compat, **for the website's API and the old Electron installs only** (2.x clients never read them) | `latest.yml`, `latest-mac.yml` | generated by a CI script (§11.4) | — |

Entitlements: the Electron ones (`allow-jit`, `allow-unsigned-executable-memory`, `allow-dyld-environment-variables`) exist for V8 and are **dropped**; only `com.apple.security.network.client` matters, and only under sandbox. A non-sandboxed Developer ID build needs none.

### 11.3 Channels

| Channel | 1.0.1 | 2.0 plan |
|---|---|---|
| GitHub Releases direct download | yes | yes — primary |
| Windows Store (AppX) | yes (`appx` target, `thinkabilityApS.plodo`) | MSIX is produced; store submission is a manual step after M8 if the listing is still wanted (Q3). Store builds disable the in-app updater (`UpdaterConfig` off when running packaged, detected via package identity) |
| Mac App Store | yes (`mas` target) | **not in 2.0**: needs sandbox + provisioning profile + App Store packaging that `rune bundle` does not document, and the full-screen non-activating overlay under sandbox is unproven. Revisit after 2.0 (Q3) |
| Linux | none | none in 2.0.0; tarball or AppImage may follow (M9, optional) |
| Beta | none | **Decided in round 4: betas live in a separate repository, `larsbaunwall/plodo-beta`**, as normal releases tagged `v2.0.0-beta.N`. The beta channel reads `StaticJsonFeed::new("https://github.com/larsbaunwall/plodo-beta/releases/latest/download/latest.json")` with `.with_expected_identity(app, artifact, "beta")` (`feed/static_json.rs:63,99-110` **[V]**); the channel is chosen **at compile time**: beta tags build with channel "beta" and read this feed; a stable build ignores `PLODO_CHANNEL` and the hidden pref, so a pref left set cannot keep a user on the beta feed (round 5). The S5a-rest beta cycle tests both ends (beta.1 sees beta.2; after the hand-over the user is on the stable feed). Why a second repo: (1) the old installs and the website read only `larsbaunwall/plodo` (`app-update.yml`, §2.1; `AppController`), so nothing published in `plodo-beta` can reach them, without relying on the pre-release flag; (2) the main repo then holds stable releases only and can have **immutable releases** switched on (§12), which a manifest asset replaced on a fixed `channel-beta` tag, the round-2/3 design, would violate; (3) every beta is its own release, so nothing is ever replaced. End of beta: when 2.0.0 is published, a final release in `plodo-beta` carries a `"beta"` manifest that names the 2.0.0 payloads in the main repo (absolute asset URLs are accepted, `feed/mod.rs:489-500`), so beta users move to the stable build, and their next check uses the stable feed. `GitHubReleasesFeed` is not used for either channel (it cannot carry the identity check and reads `releases/latest` only, `feed/github.rs:18-23,106-124` **[V]**) |

### 11.4 The `/v1/app/latest` contract (must not break the website)

`api/…/AppController.cs:26-62` **[V]** downloads `latest.yml` and `latest-mac.yml` from `https://github.com/larsbaunwall/plodo/releases/latest/download/` and reads: `latest.yml` → `version`, `path`, `releaseDate`; `latest-mac.yml` → `releaseDate` and the first `files[].url` ending in `dmg`. The audience site's download buttons use the result (`client-app/src/components/DownloadButtons.vue`). If either file is missing the endpoint returns 404 and the site falls back to a plain GitHub link.

Decision: the release workflow **generates both files** in electron-builder's shape so the unchanged API keeps working. Their only readers are the API (for the website) and the old Electron installs; 2.x clients use `latest.json`. Note the side effect: **whatever release is GitHub's "latest" serves these files to every 1.0.1 and 0.x install too** (§11.6), so the first 2.x release in `larsbaunwall/plodo` (betas live in another repo, §11.3) is also the moment the old installs are offered, or silently given, 2.x.

```yaml
# latest.yml
version: 2.0.0
files:
  - url: plodo-2.0.0-setup.exe
    sha512: <base64 sha512>
    size: <bytes>
path: plodo-2.0.0-setup.exe
sha512: <base64 sha512>
releaseDate: '2027-..-..T..:..:..Z'
```
`latest-mac.yml` likewise, with the per-architecture names of §11.2: `files:` lists `plodo-2.0.0-x64-mac.zip`, `plodo-2.0.0-arm64-mac.zip`, `plodo-2.0.0-arm64.dmg`, `plodo-2.0.0-x64.dmg` in that order, and `path: plodo-2.0.0-x64-mac.zip`.

The order is deliberate and serves two different readers. (1) **Zips, x64 first, and `path` = the x64 zip:** the old installs are x64-only Electron 8 builds (§2.1) with electron-updater 4.2.5 / 4.3.1, whose `MacUpdater` takes the first `.zip` in `files` with no architecture logic (`findFile(files, "zip", ["pkg", "dmg"])`, `MacUpdater.js:80` in 4.3.1) **[V: npm tarball read]**. The x64 build runs on Intel Macs and, under Rosetta, on Apple Silicon Macs (which are running the x64 Electron app under Rosetta already), so x64 is the only choice that cannot hand anyone a bundle that does not start. An Apple Silicon user who arrives this way runs the x64 build until 2.x offers the arm64 one (the app detects translation with `sysctl.proc_translated` and prefers the arm64 target: **[S]**, M6). (2) **Dmgs, arm64 first:** `AppController` picks the **first** `files[].url` ending in `dmg`, and the site has one macOS button, so current Macs get the right download; Intel users take the x64 link from the GitHub release page until the site/API learn about architectures (§6.3 item 6). A universal build, if M0b proves it, removes both warts. Which file 1.0.1 really picks on Intel and on Apple Silicon is a test case in S5a-rest and M7.

A CI test deserialises the generated files with the same access pattern as `AppController` (keys `version`, `path`, `releaseDate`, `files[].url`).

### 11.5 Updater in the Rust app

- **Feed (decided, round 2): a signed static manifest, `latest.json`.** Stable channel: `https://github.com/larsbaunwall/plodo/releases/latest/download/latest.json`, read through `StaticJsonFeed` with `.with_expected_identity(app, artifact, "stable")`, so a beta manifest can never be accepted by a stable build (`GitHubReleasesFeed` in `LatestDownload` mode reads the same URL; use it only if it can carry the same identity check, S5a-rest). Beta channel: the per-channel manifest of §11.3 with `"beta"`. Ed25519 signatures are required (`SignatureMode::Required`, the default).
- **`ElectronYamlFeed` is not used.** It would let 2.x read the compat YAML, but it emits `signature: None` for every target (`feed/electron_yaml.rs:147` **[V]**), so it only works with the signature check switched off, and from our `latest.yml` it would select the setup exe, which the engine cannot stage (§11.2). The source answers what round 1 left to a spike.
- **Payloads:** `win-zip` on Windows, `app-zip` on macOS, per architecture (§11.2).
- **Trust policy of release builds:** macOS `MacTeamPolicy::TeamId("BDGTWK6TNS")`, which also turns on the Gatekeeper assessment by default (`trust.rs:204-217` **[V]**); Windows `WindowsPublisherPolicy::AnyOf(["Thinkability ApS"])` (`trust.rs:303-309` **[V]**). Both default to `Disabled`, and the unsigned gate cycle (P4) must leave them there, or it fails for a reason that has nothing to do with the updater.
- UX: tray "Check for updates" (as today) → `MessageDialog` "Found updates — Sure / No" → download with progress in the window → "Restart to update". Plus a silent check once per launch after 30 s, notification only, never auto-install during a session (`stream != Idle` defers).
- Install hand-off: `AppHandle::request_quit_then(QuitReason::Update, …)` → `tx.relaunch()` as in `examples/electron-port/src/update_demo.rs`.
- **Reference implementation:** OpenCode Desktop adopted `rune-update` and `rune::handoff` in `anomalyco/opencode#70702` (merged 2026-12-13, pinned at `anomalyco/rune@631a7a3bb3`); upstream closed its tracking issue #6142 on that basis. P4 reads that integration first and, if the update cycle fails at our pin, repeats it at that rev before calling anything a Rune defect.
- Risk: `rune-update` is large and new to us. Proof-gate item P4 (§13) is the go/no-go check. **Fallback updater** (2 days): on "Check for updates", GET `{api}/v1/app/latest`, compare `version` with `CARGO_PKG_VERSION`, and open the download URL in the browser. That is honest parity with what 1.0.1 users experience today.

### 11.6 Existing users: 1.0.1 and 0.x

Facts are in §2.1. In short: 1.0.1 updates only when the user clicks "Check for updates"; **0.4.0–0.7.3 check at every launch, download without asking and install when the app quits**. All of them run electron-updater and read the `latest.yml` / `latest-mac.yml` of whatever release is GitHub's "latest". Betas are published in a different repository (§11.3) and cannot reach them; the first 2.x release in `larsbaunwall/plodo` reaches all of them.

Open fact (gate G0): the backend is down today, and a net8 build without the `Request.Path` fix cannot serve these clients' streams (§6.1). G0.3/G0.4 now require that fix whenever a net8 build goes to prod, or an explicit decision that the old installs stay broken until their users are on 2.0.

What electron-updater does with our file on Windows **[V: electron-updater 4.2.5 and 4.3.1 npm tarballs read; to be seen in P4.4]**: it downloads `path` and checks the sha512 from `latest.yml`. **It does not check the publisher**: the old installs' `resources\app-update.yml` has no `publisherName` (§2.1), and `verifySignature` then returns without checking. It starts the downloaded exe with `--updated`, plus `/S` when silent, plus `--force-run` to relaunch, and possibly `--package-file=<path>` (`NsisUpdater.js:196-212`). The two callers: 1.0.1's `quitAndInstall()` runs `install(false, true)`, that is `--updated --force-run`, not silent; the 0.x quit handler runs `install(true, false)`, that is `--updated /S` (`BaseUpdater.js:25-28,104`). The download is kept in `%LOCALAPPDATA%\plodo-updater` (`updaterCacheDirName`). What Rune's setup does with those arguments **[V]**: an unknown first argument makes the installer entry return "not an installer call" (`win_install/cli.rs:194-211`), and so does any argument it does not know after a known one (`cli.rs:205-208,213-236`); the exe then starts **as the app itself, from the updater's cache folder, without installing**. So the legacy path needs code of ours, `legacy_nsis_args_shim()` (§4.2), which runs before Rune's entry: if `--updated` is present it re-executes the same exe with **only** `--quiet` (when `/S` was given), `--no-launch` (unless `--force-run` was given) and `--desktop-shortcut` (when a `plodo.lnk` that points into `…\Programs\plodo` exists in the user's Desktop folder or the Public Desktop, both resolved with `SHGetKnownFolderPath(FOLDERID_Desktop / FOLDERID_PublicDesktop)`, never as `%USERPROFILE%\Desktop`: with OneDrive backup the Desktop is elsewhere, and Rune resolves it the same way, `win_install/folders.rs:69-72`; Rune writes a Desktop shortcut only on that flag, `win_install/mod.rs:312`). **Every other argument is dropped**, `--package-file=` included. It then runs the loop breaker below and exits with the child's exit code.

**Loop breaker (decided in round 3).** A 0.4.0–0.7.3 install that is started again downloads the setup again and reinstalls at every quit, so the old entry points and the old updater must be neutralised without waiting for the user's consent to remove anything. Right after a successful hand-over install, and again at every start of 2.0 while `…\Programs\plodo` exists (which also covers people who installed 2.0 from the website), 2.0 does two small, reversible things: (1) renames `…\Programs\plodo\resources\app-update.yml` to `app-update.yml.disabled`; electron-updater builds its provider from that file and without it the check fails with a file-not-found error and does nothing (4.2.5 `AppUpdater.js:211,478,587`); (2) re-targets every `plodo.lnk` that points into the old folder, in the Desktop and Public Desktop known folders (`FOLDERID_Desktop`, `FOLDERID_PublicDesktop`) and under `%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar`, to the 2.0 exe. Start-menu tiles that cannot be re-targeted are left; they start the old app, which no longer updates, and the first-run notice says so. Deleting the old install remains the user's choice. **Independent of the old folder (round 4):** at every start 2.0 re-creates its own Start-menu shortcut if it is missing. The reason: a user may remove the old "plodo" from Windows Settings instead of through 2.0's offer, and electron-builder's uninstaller is expected to delete `plodo.lnk` in the Start menu and on the Desktop, which by then are 2.0's **[U; checked in S5a-rest]**; the old folder is gone afterwards, so the loop breaker itself no longer runs. Apps & features lists two entries named "plodo" until the old one is removed; whether 2.0 should register a distinguishable `DisplayName` (it is the `ProductSpec` name, `win_install/registry.rs:89`, which also names the shortcut unless `shortcut_basename` is set) is decided in S5a-rest with the inventory in hand.

| Path | What happens | Plan |
|---|---|---|
| **Windows 1.0.1, manual:** tray → "Check for updates" → "Sure" | Downloads `plodo-2.0.0-setup.exe`, checks its sha512 and runs it with `--updated --force-run` **[V]**. No publisher check. Nothing uninstalls the Electron app: that was a step of its own NSIS installer | Shim re-executes with no flags but `--desktop-shortcut` where applicable (not silent, launch afterwards); 2.0 installs to `…\Programs\plodo-presenter` (§11.2), so the two never share a directory. The Start-menu `plodo.lnk` is in the same folder under the same name and is overwritten by ours **[V by reading]** (`shortcut::create` ends in `IPersistFile::Save(path, TRUE)`, `win_install/shortcut.rs:215-251`); the Desktop shortcut and taskbar pin are handled by `--desktop-shortcut` and the loop breaker. First run of 2.0 offers "Remove the old plodo" (below) |
| **Windows 0.4.0–0.7.3, unattended:** the user only starts the old app | At launch the old app downloads the 2.0 setup in the background and shows an OS notification; at quit it runs the setup **silently** (`--updated /S`) **[V]**. The user has clicked nothing and sees no installer. **Nothing verifies who built that setup**; a matching sha512 in the "latest" release's `latest.yml` is enough | Its own case, because it happens to people who did not ask. Requirements: (1) the silent install completes with no window and no prompt (`--quiet --no-launch`); (2) it does not start 2.0 at that moment (the user just quit); (3) **no loop**: afterwards the Start-menu shortcut, the Desktop shortcut and a taskbar pin all start 2.0, and starting and quitting whatever still starts the old app downloads nothing (loop breaker above); (4) on its first run 2.0 knows it arrived this way (the shim leaves a marker file) and words the first-run notice accordingly: "plodo was updated to 2.0. The old version is still on this PC: remove it?"; (5) there is no second line of defence on the client, so the defence is on the publishing side (§12, "Release protection"). Tested with `plodo-Setup-0.7.3.exe`: the installer half in P4.4, the no-loop rule in S5a-rest and M7 |
| **Windows, removing the Electron app** | — | The old **uninstaller is never run** by 2.0 (it is interactive, and electron-builder registers it under a GUID derived from the appId, not under the literal `io.plodo.presenter`). When the user accepts the first-run offer, 2.0 deletes exactly the items inventoried from real 1.0.1 and 0.7.3 installs: the `…\Programs\plodo` directory, the `HKCU\…\Uninstall\<guid>` key, `HKCU\Software\Classes\plodo` **only if** it exists and its command points into `…\Programs\plodo` (electron-builder's NSIS templates do not register protocols on Windows, so the key may never have existed; the inventory settles it), leftover shortcuts, `%APPDATA%\plodo` (electron-store + logs) and the updater cache `%LOCALAPPDATA%\plodo-updater` **[V: name from `app-update.yml`]**. It refuses to delete if its own exe lives under that directory (guards against the folder collision of §11.2 ever coming back). **The inventory is taken in M0 (P4.4, completed in S5a-rest)**; the names above are expectations until then |
| **macOS 1.0.1 (manual) and 0.x (automatic), dmg/zip installs** | electron-updater takes the first `.zip` in `files` (the x64 zip, §11.4) **[V]** and hands it to Squirrel.Mac, which swaps the bundle in place only if the code-signing designated requirement matches (same bundle id + team) **[U]**. This is the one legacy path where signing decides whether the hand-over is possible at all (Q4); macOS feeds (`latest-mac.yml`) exist from the 0.4.x releases on, so the auto-updating range there is 0.4.2–0.7.3 (the 0.4.0 and 0.4.1 releases have Windows assets only) | Keep bundle id and Developer ID team. An in-place swap is the wanted result here: there is no second folder and nothing to remove. Test on an Intel Mac and on an Apple Silicon Mac that the bundle picked is one that starts (S5a-rest for "which file", M7 with real signing for the swap). If the requirement does not match, the old app shows or logs an error and keeps working |
| Windows Store / MAS installs | Updater item hidden; store updates only | Store listing either gets the MSIX (Windows) or stays on 1.0.1 (MAS) until Q3 is decided |
| Persisted state (`electron-store` `vuex` JSON with token, session, celebrate, display) | Different location and format | One-time import at first run of 2.0 **only** of `celebrate`; the session is not migrated (token lifetime ≈60 h, and the old `celebrationScreen` object is Electron-specific). Location of the old file per OS to be confirmed **[U]**; if not found, start clean. Low value: can be cut without user impact |
| Site copy | "Download the Presenter's app" buttons for Windows and macOS | Unchanged for 2.0. Adding a Linux button needs a `client-app` + API change (out of scope; §6.3 item 6) |

**If the legacy path cannot be made safe** (M7 decision, Q10): the website must keep working, and it reads the same `latest.yml`, so the file cannot simply be left out. Two ways out, in order of preference: (a) keep the file and rely on the old clients refusing or failing harmlessly (acceptable only if P4.4 and M7 show that a failed hand-over leaves the old app working and does not loop); (b) change `AppController` to read `latest.json` instead (§6.3 item 6, a small API change and redeploy) and publish 2.x releases **without** `latest.yml` / `latest-mac.yml`, so old clients get a "no update information" error (silent in 0.x, an error box in 1.0.1) and users move by downloading from plodo.io.

---

## 12. CI/CD

GitHub Actions under `.github/workflows/` (today the repo has none: `docs/migration/04` §4.1). The API's Azure DevOps pipeline is untouched.

| Workflow | Trigger | Jobs |
|---|---|---|
| `presenter-ci.yml` | PR and push touching `presenter/**` | **Required:** `fmt` + `clippy -D warnings`; `rune pins check`; `cargo test --workspace` on `windows-2025` and `macos-15`; headless snapshots + tree + trace on macOS; `cargo test -p plodo-core -p plodo-api -p plodo-mock` on `ubuntu-24.04` (pure Rust, free); upload diff images on failure; `cargo deny` (licences, advisories). **Not required (`continue-on-error`):** `cargo build --workspace` on Ubuntu, so a broken Linux build is noticed without blocking |
| `presenter-contract.yml` | PR touching `api/**` or `presenter/crates/plodo-api/**` | `dotnet build` the API, export swagger, run the drift guard (§10.1) |
| `presenter-nightly.yml` | cron | live QA end-to-end (§10.1; enabled once gate G0 is passed); build against Rune `dev` HEAD (allowed to fail, opens an issue): shows what the next rev bump would cost and whether upstream is still alive |
| `presenter-release.yml` | tag `v2.*` | matrix build (win x64; mac arm64 and x64 as separate artefacts; no Linux job until M9) → `rune bundle` → sign/notarize → generate `latest.json` (Ed25519), `latest.yml`, `latest-mac.yml` → verify with the AppController-shaped test → **publish**. Beta tags (`v2.*-beta.*`): the job publishes the release in `larsbaunwall/plodo-beta` itself, in one step with its `latest.json`, using a token scoped to that repo only (§11.3); no second workflow is involved, which matters because a release published with `GITHUB_TOKEN` does not trigger `release: published` workflows. Stable tags: the **publish job runs in the protected `release` environment and publishes the release itself after approval**; there is no draft for a human to publish. See "Release protection" below |

Details:
- Toolchain from `presenter/rust-toolchain.toml` (1.99.1, matching Rune). `Swatinem/rust-cache` keyed on the Rune rev; first cold build of Rune is the cost driver, so cache aggressively.
- Headless snapshot runs need no display server (Rune README). The required Ubuntu job builds no GUI crate; the optional one needs `libxkbcommon0 libwayland-client0`.
- Secrets: `APPLE_SIGN_IDENTITY` + imported `.p12`, `APPLE_NOTARY_KEY`/`_KEY_ID`/`_ISSUER_ID`, Key Vault credentials for Windows signing (`KV_URL`, `KV_LOGIN`, `KV_PASSWORD`, `KV_KEYNAME` as today), `PLODO_UPDATE_ED25519_KEY`. Release protection is described below.
- **Release protection (round 4).** A stable release in `larsbaunwall/plodo` is unattended code execution on every 0.4.0–0.7.3 install, with no signature check on the client (§2.1). The act that reaches them is *publishing a release that becomes "latest"*, so that act is what is gated:
  1. **The protected job publishes.** Build jobs upload artefacts; the `publish` job, in the `release` environment, creates and publishes the release with all assets, including `latest.yml`, `latest-mac.yml` and `latest.json`, in one step: the publish job creates the draft, uploads the assets and publishes, all inside the protected job; no human sees a draft.
  2. **Two people.** The environment has required reviewers with *prevent self-review* switched on. GitHub needs only **one** approval per job (it has no "two approvals" setting), so the two people are the one who pushes the tag and the one who approves; the pusher cannot approve their own run. With a single maintainer this cannot be met: the owner then either names a second reviewer or accepts a 24-hour wait timer on the environment plus a written checklist (Q10).
  3. **Immutable releases** are switched on for the repo: once published, a release's assets and tag cannot be changed or replaced.
  4. **Tags.** A tag ruleset on `v*` restricts who may create, move or delete release tags. The job's first step runs `git merge-base --is-ancestor "$GITHUB_SHA" origin/master` and stops if the tag is not on the default branch (environments filter on tag names, not on ancestry).
  5. **Access.** Write and admin access to the repo is cut to the people who release; old tokens are revoked, in particular the `GH_TOKEN` electron-builder used for publishing (Q4).
  6. **Legacy sign-off.** The M7 legacy sign-off is an item on the approver's checklist.
  - **What this does not close:** anyone with write access can still create a different release by hand and mark it "latest", or re-mark an existing release as Latest (immutable releases still allow that). No client-side fix exists for the old installs; items 4 and 5 shrink the set of people, they do not remove the risk (R7). Getting the old installs onto 2.x, which verifies Ed25519 signatures, is what ends it.
- Local development on this machine: worktrees and builds on `/srv/dev` (`dev-worktree NAME`), `CARGO_TARGET_DIR` unset, `TMPDIR=/srv/dev/tmp`, sccache as configured. Put these paths in every sub-agent brief.

---

## 13. Milestones

Estimates are engineer-days for one senior Rust developer with agent assistance, including tests. Each spike is time-boxed. Running out of time is **not** a failure and triggers nothing by itself: an inconclusive gate item gets one fixed extension of 1 day (at most 2 in the gate), and a fallback is decided only on a written-down defect (§4.0, rules 1–4).

### G0 — Backend gate (before M0; calendar time, outside the engineering estimate)

On 2026-12-19 ≈21:00 UTC, and again at revision time, `https://api-qa.plodo.io/health`, `https://prod-plodo-eus2.azurewebsites.net/health` and `https://api.plodo.io/v1/app/latest` returned Azure App Service `503` (probed with `curl`; github.com and www.plodo.io answered 200 from the same machine). The product is currently not usable by anyone, and S3, the M1/M2 exits, the nightly end-to-end run and the M8 check all need a live backend.

| Step | Owner | Estimate | Done when |
|---|---|---|---|
| G0.1 Confirm intent: are prod and QA supposed to be running? Is the Azure subscription/App Service plan still paid and the Cassandra/Cosmos account alive? | Lars (repo and Azure owner) | 1 h, answer to Q5 | Written answer |
| G0.2 Identify what is deployed on each host: App Service deployment centre / container tag / Azure DevOps pipeline run → git revision. The repo cannot answer this: `api/Dockerfile` still targets .NET Core 3.1 images while the csproj is net8 (`e95ba5d`), and the pipeline YAML is not in the repo (`docs/migration/04` §4.1) | Lars, or an agent with Azure read access | 0.5 d | Revision per host recorded in `09-spike-results.md` |
| G0.3 If QA is down: redeploy `api/` at `master` (net8) **plus the `Request.Path` fix (§6.3 item 9; the robust form tests `Request.PathBase.Add(Request.Path).StartsWithSegments("/session-stream")`, which holds under both routing styles)** to QA from `api/plodo.Backend.API/Dockerfile` or the Azure DevOps pipeline; set `Jwt:SigningSecret` (new value, not the committed one) and Cassandra settings; `/health` returns 200; a manual create → join → vote → SSE → delete round trip works **with header auth (what 2.0 uses) and with query-string auth (what every installed client uses)**, the second checked with `curl` and, once a VM exists, with a real 1.0.1 install pointed at QA | Lars for credentials and approval; an agent can prepare the one-line fix and the Dockerfile/pipeline change as a PR | 1–2 d of work, plus whatever Azure provisioning takes | Both round trips pass; URL and revision recorded |
| G0.4 Decide prod: bring it back now (the public site promises a working product) or with the 2.0 release. **Rule:** a net8 build goes to prod only with the `Request.Path` fix verified on QA first. The alternative, deploying without it, must be written down as an explicit acceptance that every 1.0.1 and 0.x user can create sessions but receives no votes until they are on 2.0 | Lars | decision | Recorded, including which of the two; M8 depends on it |

Rules: the proof gate M0a and S6 may start before G0 completes (they need no backend). **S3, the M1 exit and the M2 exit may not be signed off until G0.3 is done.** If QA cannot be restored, the only alternative is a local run of `api/` in a container against a Cassandra container; that is acceptable for S3's protocol questions but cannot answer the Azure front-end idle-timeout question, which then moves to M7 against whatever is deployed.

### M0a — Rune proof gate. 0.5 day of preparation, then 5 days on real macOS and Windows hardware. **Nothing framework-specific is built before this passes** (M1 has no Rune dependency and may run in parallel)

Purpose: turn "read in source" into "seen working" for the Rune features the decision rests on (§4.0), on a real Mac (Apple Silicon, with an external display) and a real Windows 11 PC (with an external display), plus one Windows VM without GPU passthrough. No Linux. No backend needed.

**Preparation (0.5 d, any machine, before the hardware days):** the scratch GitHub repo for P4; Windows VM snapshots with `plodo-Setup-1.0.1.exe` and with `plodo-Setup-0.7.3.exe` installed (§2.1), each with its Desktop shortcut and a taskbar pin (**the 0.7.3 snapshot is prepared with care, because 0.7.3 updates itself to 1.0.1 as soon as it has network**: install it with networking off; end it from Task Manager, never with Quit; edit `resources\app-update.yml` to point at the scratch repo; check the version in Apps & features; only then take the snapshot); and the **Electron baseline**: a throwaway Electron 8.2.5 app (the version 1.0.1 shipped) that reproduces `presenter-app/src/windows/CelebrationWindow.js` and its surroundings exactly: transparent, frameless, `simpleFullscreen: true`, `useContentSize: true`, `setAlwaysOnTop(true, "screen-saver", 1)` (`:27-28,39`), mouse events ignored, not focusable, and `app.dock.hide()` on macOS (`background.js:21`; it makes the app an accessory, which changes how its windows behave across Spaces). It runs the original Two.js sprite loop from `views/CelebrationScreen.vue`, fed by a timer instead of votes, with the sprite count settable from 100 to 400 in steps of 50, and **writes every `requestAnimationFrame` timestamp to a file** (the baseline's measuring instrument, P3.1). It stands in for 1.0.1, whose own overlay only draws on votes and so needs a backend that is down (G0). Electron 8.2.5 has no `darwin-arm64` build, so on the Apple Silicon gate Mac it is installed with `npm_config_arch=x64` and runs under Rosetta, as 1.0.1 does. **A 10-minute check that the baseline starts on the gate machines' OS versions is part of preparation**; if Electron 8 does not start on the current macOS, the oldest Electron that does is used and the difference is written down. If G0.3 is done in time, the real 1.0.1 is used as well.

**Baseline rule:** every P1 slideshow case and the P3 sprite counts are run with the baseline on the same machine, display and slideshow, and both results are written side by side. A case the baseline also fails is a product limit, not a trigger (§4.0 rule 2), **except the macOS own-Space case, which is required regardless**.

Throwaway binaries in `presenter/spikes/*` on the pinned rev; results in `docs/migration/09-spike-results.md`, one table row per criterion with a screen recording or screenshot as evidence.

| Item | What is built | Exit criteria (each is pass/fail, on **both** Windows and macOS unless stated) | Box | In-Rune alternatives before a trigger |
|---|---|---|---|---|
| P1 Overlay | `App::overlay` with `FullScreen`, `OverlayInput::None`, `KeyPolicy::None`, `AboveOverlays`, on a chosen display, drawing a few sprites. The Electron baseline beside it | 1. Per-pixel transparent: desktop visible through it, no black/white/opaque frame, at 100 % and 150 % scale. 2. Click-through: a button under the overlay is clicked; hover works under it. 3. No activation: focus stays in PowerPoint/Keynote; the overlay never appears in alt-tab/cmd-tab, taskbar or Dock. 4. Above a running slideshow **in every case where the baseline is**: PowerPoint (Windows), Keynote and PowerPoint (macOS); still above after advancing slides by click and by key and after switching away and back. Cases where the baseline is not on top either are listed as product limits. **4a (absolute, macOS): above the slideshow when it runs in its own full-screen Space, whether or not the baseline manages it** (§4.0 rule 2). 5. On the external display while presenter view is on the built-in one. 6. `capabilities()` reports what was observed. 7. If topmost is lost at any point, one documented way to get it back (`hide`+`show`, which re-applies `HWND_TOPMOST` with `SWP_NOACTIVATE` on Windows; `set_macos_level`; raw handle) | 2 d | `set_macos_level(1000)`; `WindowOptions::overlay` + `set_click_through`; raw-handle patch in `on_created`. Then **T1**, under the rules of §4.0 |
| P2 Tray and shell | `Tray::new` with the four-item menu; `keep_running`, `accessory`, `on_close_request`, `on_reopen`; `single_instance` | 1. Icon and menu appear; left click fires `Activate`, right click opens the menu (Windows); macOS behaviour recorded. 2. `Tray::rect()` returns a rectangle and the window (382×674 content on Windows, 400×715 on macOS) opens anchored to it (under the icon on macOS, above it on Windows). 3. Closing the window hides it; the app keeps running; Quit exits cleanly. 4. No Dock icon on macOS. 5. A second launch brings up the first instance's window and no second process stays: on Windows from the installed exe (forwarded by `single_instance`); **on macOS from the bundled `.app`** (`open -n` is not used; a second `open plodo.app` or Finder double-click must arrive as `on_reopen`), not from `cargo run`, where the socket path is exercised instead | 0.5 d | `tray-icon` crate for the tray only (1.5 d extra, counted in T3) |
| P3 Sprites and no-GPU | The §7.3 view with Twemoji bitmaps on `Live` offset/scale. The Electron baseline with the same sprite counts | 1. **Target: 300 sprites at the display rate** on the integrated GPU of each machine at its native resolution (4K on the external display if available). **One protocol for both apps:** sprite counts 100 to 400 in steps of 50 (seven runs); each run 30 s after a 5 s warm-up; same machine, same display, nothing else animating; a 60 fps screen recording of every run is kept. **A count passes when every 1 s window has ≥ refresh − 1 frames** (≥ 59 on a 60 Hz display) **and no frame interval exceeds 1.5 × the refresh period.** **Instruments, one timestamp per frame in both:** the baseline logs every `requestAnimationFrame` callback; the Rune spike logs a timestamp in `OverlaySpec::on_frame_encoded` for every `Drawn` frame (`crates/rune-host/src/overlay/configured.rs:313-319` **[V]**; it runs for every technique, so the same rule applies to `Live` values, timer thread and `Compositor` alike, with no escape clause). The results are `N_rune` and `N_base`, the highest passing counts; T2 uses nothing else. **Diagnostics only, recorded but not part of pass/fail:** `surface_stats()` once a second (`per_second.presents`, `timeouts`, `outdated`, `occluded`, `unpaced`; `surface_stats.rs:26-47`) and `pacing` (expected `DisplayLink` on macOS and on the Windows GPU path, where `Vsync` is also healthy; `overlay/input/wake.rs:383-391`). A smooth run that reports `Unpaced` (a frame-interval timer on macOS when no display link runs) is not failed for that. Still an **approximation** of "no dropped frames": a drawn frame and an rAF callback are not the same event and neither is a photon on the screen; the recordings are kept as evidence. 2. **Zero presents when idle:** with the list empty, `totals.presents` does not change over 10 s (`per_second` is a busy-second rate that only falls to zero after two seconds of rest, so the totals delta is the exact test). 3. Twemoji looks like the reference screenshots at 72 pt. 4. Windows VM without GPU: app starts; main window usable; overlay either draws ≥ 30 frames/s with 50 sprites at 1080p or is detected as too slow (the input to §8.1's thresholds). `Unpaced` is expected here (`overlay/cpu/win32.rs:435` **[V]**) | 1 d | Timer-thread `Live` updates; `Compositor` pass. Then **T2** |
| P4 Bundle and update | `rune bundle` of the spike app (with the §4.2 entry code: `product_spec()` in both the installer and the update entry; the argument shim in its minimal form); `rune-update` against a scratch GitHub repo whose releases are published as **normal releases** (not drafts, not pre-releases: neither is visible under `releases/latest`). OpenCode Desktop's integration is read first (§11.5) | 1. **Install:** `win-setup` installs per-user and the app starts from the Start menu; **the install root is `%LOCALAPPDATA%\Programs\plodo-presenter`**, also on a machine that already has 1.0.1 in `…\Programs\plodo`, and that folder is **untouched by the installer** (the loop breaker edits it later, on purpose, §11.6); no `plodo://` key is registered (`with_scheme("")`). `dmg` opens and the `.app` runs on macOS (ad-hoc signed; Gatekeeper/SmartScreen bypassed by hand). 2. **Publish:** CI-like steps produce N and N+1 with a signed `latest.json` naming the `win-zip` and `app-zip` payloads. 3. **A 2.0 build can apply an update found through the chosen feed** (replaces the round-1 "reads an electron feed" check, which could pass while proving nothing): on each OS the installed N finds N+1 through the signed manifest, downloads the payload, verifies the Ed25519 signature with `SignatureMode::Required`, swaps and relaunches as N+1; a payload with one flipped byte is refused. **On Windows, after N → N+1: there is no `HKCU\Software\Classes\plodo` key, and the Uninstall entry still points at `…\Programs\plodo-presenter`** (this is what `product_spec()` in the update entry is for, §4.2). macOS runs this with `MacTeamPolicy::Disabled` because the spike is ad-hoc signed. 4. **Legacy hand-over, Windows, the Rune-dependent half only** (the rest is our own code and is tested in S5a-rest and M7): on the VM snapshots, the old app's `resources\app-update.yml` (**[V]**: `owner`/`repo`/`provider`/`updaterCacheDirName`, §2.1) is pointed at the scratch repo and two cases are run and recorded step by step: (a) **1.0.1**, "Check for updates" → "Sure"; (b) **0.7.3**, just started and quit (the unattended path). Recorded for each: what is downloaded (expected: our unsigned setup is accepted, because the old installs check no publisher) and the exact arguments our exe receives. **Pass, for each case:** started with the flags the shim forwards (`--quiet --no-launch [--desktop-shortcut]` for 0.7.3; `[--desktop-shortcut]` for 1.0.1), Rune's setup installs into `plodo-presenter`; in the silent case it shows no window and does not launch the app; the Start-menu `plodo.lnk` now starts 2.0; the user-Desktop `plodo.lnk` starts 2.0 when `--desktop-shortcut` was forwarded; the old folder is untouched by the installer; the machine is never without a working plodo. **Not in the gate:** the loop breaker (Public Desktop and pinned shortcuts start 2.0, quitting the old exe downloads nothing). It is framework-independent code, a failure there could not be a Rune defect, and it is not written yet: its pass rule is in S5a-rest and M7. The inventory of the old install (folder, uninstall key, `plodo://` keys, shortcuts, data and cache dirs) is started here. 5. **Signed output**, only if Q4 has been answered with working credentials: `rune bundle` produces an Authenticode-signed setup.exe through `WINDOWS_SIGN_CMD` and a notarized, stapled dmg. Repeating case 4 with the signed setup matters for SmartScreen and for our own `WindowsPublisherPolicy` only: the old Windows installs accept any publisher. On macOS, signing with the old team is what makes the legacy swap possible at all (M7). Without credentials this is recorded as "not run" and stays in M6 (S5b); it does not fail the gate | 1.5 d | The same cycle at OpenCode's Rune rev; fallback updater (§11.5); Inno Setup / `create-dmg`; signing as a separate step; a fork patch for the install folder. Costs go into the T3 comparison |

**Gate decision (end of day 5, or after the extension days), tier 1 only:**

- **Go with Rune:** P1 criteria 1–3 and 5 pass on both OSes; P1.4 passes wherever the Electron baseline passes, and P1.4a passes on macOS; P3.2 passes and `N_rune ≥ min(300, 0.8 × N_base)` under the P3.1 protocol (by plan A or an in-Rune alternative); and the T3 comparison gives `R − G < −1.5`.
- **Product limit, not a failure:** anything the baseline fails too. It goes into the README's known limits and, for sprites, into the particle cap.
- **Owner's call:** a T3 result within ±1.5 days, or a P1.4a failure that no route can fix (§4.0 T1).
- **Inconclusive:** an item that was not finished or whose result is ambiguous gets its one extension day. If it is still inconclusive, the decision is the owner's (stop, extend again, or flip); it is not automatic.
- **Flip to GPUI (Q1):** a written-down defect that meets T1, T2, T3 or T4 (§4.0). The answer to Q1 decides whether this happens without a new round; `10-gpui-fallback-delta.md` is the reading list for it.
- **Go with notes:** P2 or P4 items that fail but have an absorbed alternative are recorded with their cost and added to M2/M6.
- No Linux result is needed or considered. If the two machines are not available, the gate cannot be run by an agent alone: that is a prerequisite the owner must provide (Q11).

Five days is enough for pass/fail on these criteria. It is not enough for the full slideshow matrix, 4K CPU-painter thresholds, the legacy inventory in detail, the macOS legacy case, the beta channel, or SSE; those are M0b.

### M0b — Remaining spikes. 6.5 days (after the gate; may overlap M1)

| Spike | Question | Pass criteria | Box | If it fails |
|---|---|---|---|---|
| S1b Slideshow depth | The rest of the round-1 slideshow criteria on Windows and macOS: presenter clicker; browser full-screen (Google Slides); visible in a Teams or Zoom share of that screen; re-assert topmost on every spawn if P1 showed it can be lost; unplug the external display mid-show | Recorded per case; R18 either closed or documented as a limit | 1 d | Raw-handle workaround behind `cfg`; Rune issue |
| S2b No-GPU thresholds | CPU painter at 1080p and 4K on the Windows VM; per-frame cost at 10/50/100 sprites; `surface_description()` exposes the painter kind?; device loss on RDP attach | §8.1 thresholds written down | 0.5 d | Overlay disabled with notice on CPU painter |
| S3 SSE + REST (needs G0.3) | reqwest + eventsource-stream against the deployed hosts. Day 1: header-only vs query-only auth on each host (settles §6.1). Then a soak that includes **silent gaps of 5, 10 and 20 minutes** (a real talk has minutes without a reaction), plus sleep/wake and a network drop: measure exactly when the server or the Azure front end closes an idle stream and whether any keep-alive bytes arrive (the SSE library only sends keep-alives behind IIS/ANCM by default) | Header auth works; every vote sent while connected is received; the idle-close time is measured and written down; client read-timeout and proactive-reconnect interval are derived from it (e.g. reconnect at 80 % of the measured idle limit when no bytes arrived); time-to-recover after a gap is < 5 s; votes cast during a reconnect window are counted as lost and the UI marker (B19) shows | 2 d | Hand-rolled SSE line parser (≈80 lines) on `reqwest::Response::chunk()`. If idle closes are frequent and short: ask for backend recommendation §6.3 item 8 (`KeepaliveMode = Always`) to be deployed to QA and re-measure |
| S5a-rest Packaging details and legacy hand-over | `msix`; universal-mac attempt (`lipo` + `--bin-path`); **full legacy inventory** of a 1.0.1 and a 0.7.3 install (install dir, uninstall key name, whether a `plodo://` key exists, shortcuts, data and updater-cache dirs) written to `09-spike-results.md`, including **what the old uninstaller removes when it is run after the hand-over** (expected: the `plodo.lnk` files in the Start menu and on the Desktop, which by then belong to 2.0 **[U: from electron-builder's NSIS uninstaller template, not re-read]**); **the loop breaker and full shim, first version** (§11.6), on the VM snapshots with a Desktop shortcut and a taskbar pin; **beta channel**: a release with a `"beta"` manifest in a scratch `-beta` repo read through `StaticJsonFeed` with `with_expected_identity(…, "beta")`: a beta build updates beta.1 → beta.2 from it, a stable build refuses that manifest; **macOS legacy, architecture**: `plodo-1.0.1-mac.zip` installed on an Apple Silicon Mac (Rosetta) and, if one is available (Q11), on an Intel Mac, with its `app-update.yml` pointed at the scratch repo: which zip does it download from a `latest-mac.yml` shaped as in §11.4 (the swap itself needs real signing: M7) | Inventory written. **Loop-breaker pass rule, for the 1.0.1 and the 0.7.3 case:** after the hand-over the Start-menu shortcut, the Desktop shortcut and the taskbar pin start 2.0; the old exe, started directly and quit again, downloads nothing (`%LOCALAPPDATA%\plodo-updater` unchanged, no setup process); apart from the renamed `app-update.yml` the old folder is unchanged; after the old uninstaller has been run, 2.0 still has a Start-menu shortcut at its next start. Beta cycle works. The zip picked by 1.0.1 is known per architecture, and it is one that starts | 2 d | As §11.5; reorder or reduce `latest-mac.yml` to the x64 zip only; a loop breaker that cannot be made reliable sends Q10 to fallback (b) of §11.6 |
| S5b Signing + notarization (**only if Q4 is answered and P4.5 did not already cover it; otherwise in M6**) | Key Vault Authenticode through `WINDOWS_SIGN_CMD`; Developer ID `codesign` + `notarytool` through `rune bundle --notarize`; signed update cycle; 1.0.1 → 2.0 with the real publisher | Signed setup.exe shows the known publisher; notarization ticket stapled; signed N→N+1 | 1.5 d (counted in M6) | Sign as a separate CI step over final artefacts; Azure Trusted Signing |
| S6 Look | Setup screen built with tokens + Quicksand; `--snap` vs `start-session.png`; sparkline gradient stroke; font smoothing choice; colour SVG `Icon` vs `Pixels` at 30/44 pt; fix SSIM thresholds | Human reviewer cannot tell layout apart at 1×; thresholds written down | 1 d (+ M3) | Hand-build any kit component that fights the look |

M0 budget: preparation 0.5 + M0a 5 + M0b (1 + 0.5 + 2 + 2 + 1) 6.5 = **12 days** (was 14 with five desktop environments). Up to 2 extension days in the gate are inside the range, not the estimate. S5b (1.5 d) is counted in M6 unless done earlier. The old spike ids map as: S1 → P1 + S1b; S2 → P3 + S2b; S4 → P2; S5a → P4 + S5a-rest. Text elsewhere that says "S1", "S2", "S4" or "S5a" means those pairs.

Exit of M0: gate decision recorded; `09-spike-results.md` reviewed; Rune rev re-pinned to the rev the gate passed on. S3 may be signed off later if G0.3 is late, but before the M1 exit.

### M1 — Core and contract. 6 days
`plodo-core`, `plodo-api`, `plodo-mock` complete with unit and contract tests (§10.1). Exit: all §6.2 rows have a named test; live QA test passes (requires gate G0.3 and S3 sign-off); SSE fixture recorded and checked in; no Rune dependency in these crates. Framework-independent: it may run in parallel with M0a, because it survives a flip to GPUI unchanged.

### M2 — App shell. 5 days
`plodo-app` with tray, window show/hide/position, single instance, prefs + credentials, net thread, state machine wiring, logging, panic recovery. Functional but unstyled screens. Exit (requires G0.3): full session flow works against QA on Windows and macOS from `cargo run`; headless flow tests green; manual matrix file created.

### M3 — Visual port and accessibility. 8 days
Theme, components, three screens, scenes, snapshot suite. Exit: `setup-3` and `session-live` accepted against the reference screenshots by a human and locked as goldens; both content sizes snapshot-tested; §9.7 table fully asserted in `--tree`; keyboard-only flow test green.

### M4 — Celebration overlay. 5 days
Overlay wiring, particles, display picker, hot-plug, degradation rule, trace test. Reduce-motion variant and no-GPU degradation (§8.1) implemented. Exit: P1 and S1b criteria re-run with the real app on Windows and macOS; motion side-by-side with `demo-recording.gif` accepted; idle overlay draws zero frames.

### M6 — Packaging, signing, updater, CI release. 7 days (5.5 if S5b was done earlier)
S5b if deferred; `rune bundle` configs for Windows and macOS, release workflow, compat YAML generator + test, updater UI. Exit: `v2.0.0-beta.1` produced and published entirely by CI as a release in `larsbaunwall/plodo-beta` (§11.3); install + update beta.1 → beta.2 on Windows and macOS through the beta manifest; a build on the stable channel is not offered the beta; the release protection of §12 is configured on the main repo and shown to work with a dry run (a tag pushed by one person waits for another's approval; a tag off `master` is refused). (There is no M5 in the 2.0 path: it was the Linux milestone and is now M9.)

### M7 — Beta and legacy bridge. 5 days elapsed-effort (plus calendar time for feedback)
Public beta via releases in `larsbaunwall/plodo-beta` (which the old installs and the website never read). Legacy hand-over verified with **signed** builds against the scratch repo, published there as a normal release, on VMs with `plodo-Setup-1.0.1.exe` and `plodo-Setup-0.7.3.exe`, and on macOS with `plodo-1.0.1-mac.zip` on Apple Silicon and Intel: the manual 1.0.1 path, the **unattended 0.x path** (no loop, shortcuts start 2.0, first-run notice), old-install removal using the M0 inventory (§11.6); full tier-1 manual matrix; fix list. Exit: zero open tier-1 blockers; **legacy sign-off recorded**: either the hand-over is safe, or fallback (a)/(b) of §11.6 is chosen before any stable 2.x release is published.

### M8 — Cut-over. 2 days
Requires G0.4 (prod running). Publish 2.0.0 for Windows and macOS; verify `https://api.plodo.io/v1/app/latest` returns the new assets and the site buttons work; delete `presenter-app/` in a separate PR; update root `README.md` (including the Linux status). Exit: site download → install → session → celebration works on Windows and macOS from a clean machine.

**Total to 2.0.0 on macOS and Windows: 50 engineer-days (about 10 weeks for one developer), range 41–63** (the high end is 63 = 50 + 10 for replacements + 2 extension days + 1), plus gate G0 as calendar time outside the estimate (it depends on the owner's Azure access and decisions, not on engineering effort). The low end assumes the gate passes on plan A; the high end assumes replacement costs of up to about 10 days in T3's terms (for example our own overlay module plus Inno Setup packaging, §4.0), which T3 still scores as "stay" or as the owner's call. If the gate flips to GPUI, the project total becomes ≈61–63.5 days, that is ≈11–13.5 more (§4.0, §15). Rune's "agent builds, checks headlessly" workflow can compress M1–M3 when work is parallelised across agents; the gate, the overlay work and the manual matrix need a real Mac and a real Windows machine and do not compress.

### M9 — Linux, best-effort (optional, after 2.0; not in the total). ≈6 days
Not scheduled until asked for (Q2). No exit gate: the outcome is "what works, plus a written list of limits".

| Item | Content | Days |
|---|---|---|
| Linux overlay spike | KDE Wayland (layer-shell), X11, GNOME Wayland (XWayland; single display acceptable): transparent, click-through, on top; `capabilities()` per desktop; per-display targeting under XWayland | 2 |
| Hardening (old M5) | No-tray fallback, GNOME limits surfaced in the UI, Secret Service or memory-only token | 3 |
| Packaging | `tar-gz`, then AppImage / `.deb` smoke tests; README section; optional release job | 1 |

---

## 14. Risk register

| Id | Risk | L | I | Mitigation | Fallback / trigger |
|---|---|---|---|---|---|
| R1 | **Rune bus factor and governance**: created 2026-10-22, no releases or tags, no external PRs accepted, two main committers plus bots, the only product known to ship on it is the same organisation's OpenCode Desktop, public reviews advise against shipping products on it (`05`). Upstream could stall, relicense or disappear, and a blocking bug is ours to fix | M | H | **Fork-ready from day one**: mirror the repo (`git clone --mirror`) into the plodo org at M0a and on every bump, **the workspace keeps pinning upstream `anomalyco/rune`** (the only pin `rune pins sync` moves; `crates/rune-cli/src/pins_sync/mod.rs:168-172`) and is switched to the mirror by hand only for a fork patch or under T5; MIT licence allows a maintained fork; `cargo vendor` snapshot attached to each release tag so any release can be rebuilt offline; file every defect upstream as an issue; keep all Rune use inside `plodo-ui` and `plodo-app` (two of five crates) behind thin modules | Maintain our fork at the pinned rev for bug fixes. A defect we cannot fix in about 3 days, or upstream withdrawn: triggers T4/T5 → GPUI (§4.0) |
| R2 | Rune API churn (CHANGELOG is 1.2 MB after two months). **Accepted by the user**: exact rev pin, upgrade at will | H | **L** | No bump cadence; a bump happens only when we want a fix, on a branch behind the tests; nightly canary shows the cost; the ~10 Rune entry points we depend on sit in thin modules so a rename touches one file | Stay on the last good rev; no obligation to follow `dev` |
| R3 | Overlay not transparent / not click-through / steals focus / not above slideshows on Windows or macOS. Rune's overlay has not been seen on a real desktop by us | M | H | **Proof gate P1 before anything else**; degradation rule (§8) guarantees no opaque overlay; capability report in UI | In-Rune alternatives (P1 column); then trigger T1 → GPUI |
| R4 | (Linux, tier 2: **cannot block a release or trigger a fallback**) GNOME Wayland: no layer-shell, no tray without extension, uncertain multi-monitor targeting | H | — | M9; documented limits; XWayland path; no-tray fallback | Recommend X11 session or KDE in README |
| R5 | `rune-update` is new to us and not validated by us (upstream closed #6142 on 2026-12-13 as live in OpenCode Desktop, the same organisation's product) | M | M | Proof gate P4 (signed manifest, apply cycle per OS, tamper test); OpenCode's integration and Rune rev as reference; Ed25519 verification tests; never update during a session | Fallback updater (§11.5); its cost goes into the T3 comparison |
| R6 | Windows signing with Key Vault certificate does not fit `rune bundle` hooks | M | M | S5b; `WINDOWS_SIGN_CMD` custom command; sign binaries before bundling via `--bin-path` | Azure Trusted Signing; or keep AzureSignTool as a separate CI step over final artefacts |
| R7 | **Legacy hand-over harms existing users.** The first stable 2.x release is installed **unattended** by every 0.4.0–0.7.3 install and offered to 1.0.1 (§2.1, §11.6). **The old Windows installs check no publisher**, so whatever setup matches the sha512 in the "latest" release's `latest.yml` is run silently: the only protection is control of releases in `larsbaunwall/plodo`. Failure modes: a wrong or malicious release made "latest"; our setup starts as an app instead of installing (needs the argument shim); installs into the Electron folder (needs the host `ProductSpec`); a re-download loop at every quit through the Desktop shortcut or a pin (needs the loop breaker); the old uninstaller removing 2.0's shortcuts; an Intel Mac given an arm64 bundle. The 0.x population is limited to installs dormant since May 2020; the design is unchanged | M | **H** | Gate: P4.1 and the Rune-dependent half of P4.4 on VMs with `plodo-Setup-1.0.1.exe` and `plodo-Setup-0.7.3.exe`. S5a-rest: loop breaker with its no-loop pass rule, old-uninstaller case, macOS architecture case. M7: signed repeat and legacy sign-off. Betas live in `plodo-beta` and cannot reach old installs. Release protection (§12): the protected job publishes, pusher and approver are two people, immutable releases, tag ruleset, ancestry check, minimal write access. Old install removed only on the user's yes, never by its uninstaller | §11.6 fallbacks: (a) rely on harmless failure, or (b) API reads `latest.json` and releases ship without `latest.yml`. Residual: a person with write access publishing by hand; ends only when old installs are on 2.x |
| R8 | `/v1/app/latest` breaks at release (missing/odd YAML) → site buttons degrade | L | M | CI test mirroring `AppController`'s parsing; verified by the protected job before it publishes; post-publish smoke check in M8 | Site already falls back to a GitHub Releases link |
| R9 | Pixel fidelity: text rendering differs from Chromium; sparkline gradient stroke not available | M | L | Tolerance-based comparison; human acceptance then Rune goldens; S6 | CPU-drawn sparkline into `Pixels` |
| R10 | Idle SSE connections are dropped: the API sends no keep-alive outside IIS/ANCM and Azure's front end closes idle connections after ≈4 min; a talk routinely has longer gaps between reactions. Each drop is a window in which votes are lost for good (B19) | **H** | M | S3 soak with 5/10/20-minute silent gaps; client read-timeout and proactive reconnect derived from the measurement; gap marker in the UI; backend recommendation §6.3 item 8 | If the reconnect window proves lossy in practice, the keep-alive fix on the server stops being optional — escalate to the owner |
| R11 | (Linux, tier 2) Secrets store unavailable without Secret Service | M | — | Memory-only token; session not resumable after restart; notice | — |
| R12 | Licence compliance: Twemoji CC-BY, Font Awesome CC-BY, Quicksand OFL, Rune third-party notices | L | M | `THIRD_PARTY_NOTICES.md`, attribution in Settings, `cargo deny` | — |
| R13 | Toolchain: Rune needs Rust 1.99.1; CI images and contributors may lag | L | L | `rust-toolchain.toml` in `presenter/` | — |
| R14 | Mac App Store / Windows Store users stranded on 1.0.1 | M | L | Q3 decision; MSIX can ship to the Store; MAS postponed | Keep 1.0.1 listed until a sandboxed build exists |
| R15 | Performance on low-end presenter laptops with a 4K transparent surface | L | M | P3 on integrated graphics; overlay idle = zero frames; `release_gpu_when_hidden` on the overlay | Cap particle count lower; render overlay at 1× scale |
| R16 | The mapping docs contain unverified items that this plan relies on | M | L | Every relied-on item is tagged **[U]** or **[S]** here and owned by a spike or milestone | — |
| R17 | **No usable GPU** (VM, RDP/VDI, blocked driver, device loss): Rune falls back to its CPU painter, and a 4K transparent full-screen surface on the CPU may be too slow or behave differently for transparency/click-through | M | M | P3.4 and S2b (Windows VM; 1080p and 4K); §8.1 degradation table; manual-matrix VM row | Overlay disabled with a clear notice; counters keep working |
| R18 | Overlay loses topmost to the slideshow (PowerPoint's show window is topmost and re-raises on click/advance/alt-tab); 1.0.1 had the same exposure and never re-asserted | M | H | P1 criteria 4 and 7, S1b; re-assert on every spawn through a supported API or the raw window handle; manual matrix | Rune issue; `cfg(windows)` raw-handle workaround; no toolkit removes this OS rule: document the limit |
| R19 | **Backend not running** (all hosts 503 on 2026-12-19) and deployed revision unknown; signing credentials may have lapsed | H (observed) | H | Gate G0 before M0 sign-off; Q4/Q5 must be answered before M0; P4.5 is optional so the gate needs no credentials | Local containerised API for protocol work; unsigned betas until credentials exist |
| R20 | The proof gate needs a real Mac and a real Windows PC, each with an external display, plus PowerPoint and Keynote; an agent on this Linux host cannot run it | M | H | Q11: owner provides the machines (or remote access to them) before M0a; M1 proceeds in parallel meanwhile | Gate slips in calendar time; nothing framework-specific is built until it has run |

**Fallback order** (decided now so a failed gate does not start a debate; triggers and carry-over are in §4.0; choosing is Q1):

1. **Inside Rune:** the alternatives named per gate item (level by FFI, `WindowOptions::overlay`, raw handle, timer thread, `Compositor`, `tray-icon`, fallback updater). How many built-ins may be replaced is not a count; it is the cost comparison of T3 (§4.0).
2. **GPUI** (`00-migration-plan.gpui-v2.md` with `10-gpui-fallback-delta.md`): ≈58 days on the two-OS scope, +8 plan against plan, +≈11–13.5 after a flip at the end of the gate (§15). Keeps the Rust-native UI. `plodo-core`, `plodo-api`, `plodo-mock`, specs, the test rig and the Electron baseline carry over.
3. **Slint**, then **Tauri 2 with a native overlay**: further fallbacks only if GPUI also fails the macOS/Windows overlay criteria; no plan is written for either (08 has the research).

The earlier option "Rune window + hand-written winit/wgpu overlay" (F-B) is dropped: Rune runs winit internally, a second event loop cannot share the macOS main thread (08 §1.3), and a child-process overlay costs about as much as the GPUI switch while keeping Rune's risks.

---

## 15. Effort summary

| Block | Days (Rune, macOS + Windows) | Round-1 Rune plan (3 OS) | GPUI fallback (2 OS; `10-gpui-fallback-delta.md`) |
|---|---|---|---|
| G0 backend gate | calendar time, not counted (≈1.5–2.5 d of work if a redeploy is needed, now including the one-line `Request.Path` fix) | same | same |
| Gate preparation (baseline app, VMs, scratch repo) | 0.5 | — | reused |
| M0a Rune proof gate | 5 | — | — |
| M0b remaining spikes | 6.5 | 14 (all of M0) | 13 (its 18 minus the Linux overlay spike and the Linux share of three others) |
| M1 core + contract | 6 | 6 | 6 |
| M2 app shell | 5 | 5 | 7 |
| M3 visual port + accessibility | 8 | 8 | 10 |
| M4 overlay | 5 | 5 | 7 |
| M5 Linux | — (moved to M9, optional) | 3 | — (its 4 dropped) |
| M6 packaging/updater/CI (incl. S5b) | 7 | 7.5 | 8 (its 8.5 minus Linux packaging) |
| M7 beta + legacy bridge | 5 | 5 | 5 |
| M8 cut-over | 2 | 2 | 2 |
| **Total to 2.0.0** | **50** (range 41–63) | ≈56 (45–70) | **≈58** |
| M9 Linux, optional, after 2.0 | ≈6 | included above | not estimated |

Arithmetic, corrected in round 2 (the earlier text said "GPUI ≈62" and "+10–13"; the column it pointed at summed to 58):

- GPUI on two OSes: 13 + 6 + 7 + 10 + 7 + 8 + 5 + 2 = **58**. From its three-OS 68: minus M5 4, minus about 5 of M0, minus 0.5 of M6 = 58.5.
- Plan against plan: 58 − 50 = **+8 days**.
- After a flip at the end of the gate: 5.5 days are spent (preparation + gate), GPUI's 58 remain, and reuse gives back 0–2.5 (slideshow rig and baseline ≈1–1.5 of its overlay spikes, legacy inventory ≈0.5, sprite baseline ≈0.5): **≈61–63.5 in total, +≈11–13.5** against staying on Rune.
- For T3 (§4.0): after the gate, Rune has 44.5 days left (50 − 5.5) and GPUI 55.5–58.

Against the round-1 Rune plan (≈56): Linux leaves the 2.0 path (M5 3 d, about 3.5 d of M0, 0.5 d of M6 = −7); round 2 adds 1 day (gate preparation 0.5, S5a-rest 0.5 for the beta channel and the macOS legacy case); round 4 adds 0.5 (S5a-rest: the loop breaker's first version and its pass rule, moved out of the gate). Sum: 0.5 + 5 + 6.5 + 6 + 5 + 8 + 5 + 7 + 5 + 2 = 50. Nothing was shaved from tier-1 work.

Not included: backend recommendations (§6.3) other than item 9, which is now part of G0; Mac App Store build; Store submissions; any `client-app` change; Linux (M9).

---

## 16. Open questions for the user
**Q4, Q11 and the G0.1 part of Q5 must be answered before M0 starts, and Q1 before the gate decision at the end of M0a; none has a default.** Q1 decides what a failed gate means. Q4 decides whether signed output is part of the gate (P4.5) or waits for M6, whether the **macOS** legacy swap is possible at all (Squirrel.Mac needs the old team's signature; the old Windows installs check no publisher, so on Windows signing is about SmartScreen and our own update policy), and who can publish a release. Q5 is gate G0: only the **answer** of G0.1 (are the hosts meant to run, who redeploys) is needed before M0a, which uses no backend; G0.3 must be done before S3 and the M1 exit. Q11 is the hardware for the gate. The other questions have workable defaults.


| # | Question | Default if unanswered |
|---|---|---|
| Q1 **(before the M0a gate decision)** | Framework is decided: Rune on a pinned rev, GPUI as fallback. If the proof gate fires a trigger T1–T4 on macOS or Windows (§4.0), may the project switch to the GPUI plan as amended by `10-gpui-fallback-delta.md` (project total then ≈61–63.5 days, ≈11–13.5 more) **without a new decision round**? And if GPUI then fails the same overlay criteria: Slint, Tauri, or stop? | **None — must be answered.** The gate can run without it, but its failure branch cannot be taken. Recommendation: yes to GPUI automatically; stop and talk before Slint or Tauri |
| Q2 | Linux is best-effort and outside the 2.0 path (optional M9, ≈6 days after 2.0, documented limits). Should M9 be scheduled at all? | Not scheduled; the code stays portable |
| Q3 | Are the Mac App Store and Microsoft Store listings still live and wanted? The plan drops MAS for 2.0 and produces an MSIX without committing to Store submission | Direct download only for 2.0 |
| Q4 **(before M0)** | Do the signing assets still exist and are they valid: Thinkability ApS code-signing certificate in Azure Key Vault, Apple Developer ID and notarization key (team `BDGTWK6TNS`), and who holds `GH_TOKEN`/release rights on `larsbaunwall/plodo`? | **None — must be answered.** "Not yet" is a valid answer: S5b then moves to M6, betas ship unsigned, and renewal lead time is the owner's calendar item. Added in round 3: the certificate does **not** gate the Windows legacy hand-over (old installs check no publisher); it gates the macOS one. Because a stable release is run unattended by old installs, also name who has write access to `larsbaunwall/plodo` today, which old tokens exist (the electron-builder `GH_TOKEN`), and who may approve a release (§12) |
| Q5 **(gate G0: the G0.1 answer before M0a; G0.3 before S3 and the M1 exit)** | Every API host returned 503 on 2026-12-19: `api-qa.plodo.io`, `qa-plodo.azurewebsites.net`, `prod-plodo-eus2.azurewebsites.net`, and `api.plodo.io/v1/app/latest`. Are **prod and QA** meant to be running? Which `api/` revision is deployed on each? Who redeploys (and with which pipeline), and is production to be restored now or with 2.0? | **None — must be answered.** Without a running QA, S3 and the M1/M2 exits cannot be signed off |
| Q6 | Bug decisions in §6.2 fix behaviour rather than preserve it (notably: overlay works without restart, time-based animation, unknown votes ignored, end-session stays on failure). Any that must stay bug-compatible? | Fix all as listed |
| Q7 | Fixed-size main window (382×674 content on Windows/Linux, 400×715 on macOS) and light theme only — acceptable? | Yes |
| Q8 | Should 2.0 check for updates automatically at launch (notify only), or stay manual-only as 1.0.1 does since `e691a27`? | Automatic check, notify only, never during a session |
| Q9 | May the backend recommendations in §6.3 be scheduled later, in particular rotating the committed JWT signing secret? | Tracked separately; not blocking |
| Q10 | The first stable 2.x release reaches every old install through `latest.yml`: 0.4.0–0.7.3 install it **unattended**, 1.0.1 offers it on "Check for updates" (§11.6). Is that hand-over wanted (it is the fastest way to move people off a build that cannot receive votes from a net8 backend), or should old installs be left alone (needs the small API change of §11.6 (b)) and users be sent to plodo.io? | Hand-over wanted **if** P4.4 and M7 show it is safe; otherwise (b). The sign-off is an M7 exit item either way. Also needed here: stable releases require two people, one who pushes the tag and one who approves (§12). Who is the second person? If there is none, is a 24-hour wait timer plus checklist accepted instead? And may the `larsbaunwall/plodo-beta` repository be created for betas (§11.3)? |
| Q11 **(before M0)** | The proof gate needs a real Mac (Apple Silicon) and a real Windows 11 PC, each with an external display, with PowerPoint (both) and Keynote (Mac), and one Windows VM without GPU passthrough with snapshots holding the released `plodo-Setup-1.0.1.exe` and `plodo-Setup-0.7.3.exe` installs. An Intel Mac is wanted for one legacy case (S5a-rest, M7) but not for the gate. Who provides them, and who sits at them (the overlay checks need eyes on a screen)? | **None — must be answered.** Without them the gate cannot run and nothing framework-specific is built |

---

## 17. Source index

- Mapping docs: `docs/migration/01-presenter-main-process.md`, `02-presenter-ui-and-animation.md`, `03-api-contract.md`, `04-client-app-tests-ci.md`, `06-visual-style.md`. Framework research: `05-rune-research.md` (Rune, with errata; this plan's §4 is the more precise source), `07-gpui-research.md` (GPUI, the fallback), `08-alternatives-research.md` (comparison; its "Re-score v2" section is the basis of §4.0). Archived plans: `00-migration-plan.rune-v1.md` (this plan before the final decision), `00-migration-plan.gpui-v2.md` (the GPUI fallback plan, three-OS; read with `10-gpui-fallback-delta.md`). Reviews: `review-round-1.md` (log §18), `review-round-2.md` (§21), `review-round-3.md` (§22), `review-round-4.md` (§23). Spike results will go to `09-spike-results.md`.
- Presenter source re-read for this plan: `presenter-app/src/background.js`, `views/CelebrationScreen.vue`, `windows/CelebrationWindow.js`, `common/ApiService.js`, `store/index.js`, `components/SmileyCounter.vue`, `components/SessionHealth.vue`, `components/VotingConfigurator.vue`, `assets/scss/plodo.scss`, component `<style>` blocks.
- API source re-read: `api/plodo.Backend.API/Program.cs`, `Controllers/SessionController.cs`, `Controllers/AppController.cs`, `Validation/MultiVoteOptionValidator.cs`, `api/plodo.Backend.Services/SecurityTokenService.cs`.
- Rune at `eb4f4795…` (paths relative to the Rune repo): `README.md`, `ELECTRON.md`, `rust-toolchain.toml`, `crates/rune/README.md`, `crates/rune-cli/README.md`, `crates/rune-kit/README.md`, `docs/api-index.md`, `examples/overlay/{README.md,src/main.rs}`, `examples/background/src/main.rs`, `examples/electron-port/src/{tests.rs,update_demo.rs}`, `crates/rune-host/src/overlay/{options.rs,configured.rs,handle.rs,handle/controls.rs,display_id.rs,xwayland.rs}`, `crates/rune-host/src/window/{displays.rs,displays/watch.rs,spec/display.rs}`, `crates/rune-host/src/app/{hooks.rs,spec.rs}`, `crates/rune-shell/src/{tray.rs,tray/handle.rs,open_url/instance.rs}`, `crates/rune-core/src/{prefs.rs,task.rs}`, `crates/rune-image/src/pixels.rs`, `crates/rune-update/src/{lib.rs,feed/electron_yaml.rs,win_install/mod.rs}`, `crates/rune-cli/src/bundle/config.rs`, `crates/rune-http/src/lib.rs`.
- Web: https://www.plodo.io/#/start (product flow, FAQ); crates.io / lib.rs pages for `reqwest-eventsource` (0.6.0, last release 2024-03, reqwest 0.12), `eventsource-stream` (0.2.3, parser only, transport-agnostic), `reqwest-sse` (0.2.0, 2026-05, reqwest 0.13), `eventsource-client` (0.18.2, 2026-11, own hyper transport).
- Not done: Context7 lookups (the crates.io pages answered the SSE crate question); Tavily (not needed); `ScreenSelectionDropdown.vue` was not re-read and is cited through `02`; `ConfigureAuthenticationExtension.cs` was read in revision 1.

### SSE crate decision (for the record)

| Option | Verdict |
|---|---|
| `reqwest` + `eventsource-stream` (parser over `bytes_stream()`), own reconnect loop | **Chosen.** We need our own loop anyway (fixed 1→64 s backoff, `terminate` semantics, state reporting, header/query auth switch). Parser crate is tiny, stable and transport-agnostic, so the reqwest version is ours to pick |
| `reqwest-eventsource` | Not chosen: bundles its own retry policy we would have to disable; last release March 2024, tied to reqwest 0.12 |
| `eventsource-client` (LaunchDarkly) | Not chosen: brings a second HTTP stack (hyper transport) beside reqwest; actively maintained, good second choice if the parser crate misbehaves |
| `rune-http` (Rune's blocking HTTP/1.1 client) | Not chosen: requires supplying a TLS connector; it exists to serve `rune-update` |
| Hand-rolled parser | Fallback in S3; the server emits only `event:` and `data:` lines |

JWT handling: no verification on the client (it has no key and needs none). `plodo-core::jwt` splits on `.`, base64url-decodes the payload, and reads `exp`, `session_id`, `role` with `serde_json`. No JWT crate.


---

## 18. Revision log (round 1)

Note: this log is history. Its spike ids (S1–S6, S5a/S5b) are the round-1 ids; §13 now maps them to the proof gate (P1–P4) and M0b. `07-spike-results.md` named in it is now `09-spike-results.md` (07 became the GPUI research).

Each finding of `docs/migration/review-round-1.md` was re-checked before editing. "Verified" names what was re-read or re-run.

| # | Finding | Verified how | Change |
|---|---|---|---|
| 1 | Backend down; plan assumed it up | `curl` at revision time: `api-qa.plodo.io/health`, `prod-plodo-eus2.azurewebsites.net/health`, `api.plodo.io/v1/app/latest` → 503 | New gate **G0** in §13 with owner, estimate and exit per step; §1.1 API row; M1/M2/M8 exits depend on it; Q5 rewritten for prod and QA with no default; R19; §15 |
| 2 | `?access_token=` checks PathBase; dead under endpoint routing | `ConfigureAuthenticationExtension.cs:23-31` read: it does test `Request.PathBase`. `Program.cs:91` read. The library-internal claim (old overload sets PathBase, new one does not) was **not** re-read and stays **[S]**, proven on S3 day 1 | §6.1 rewritten: header only, no query fallback, consequences for 1.0.2; B13; S3 day-1 check and fallback list; §11.6 note; §6.3 item 9; errata in `03` |
| 3 | Sparkline plots rate, not cumulative count | `SmileyCounter.vue:100-128` re-read: `spData` maps `changeRate`. Reviewer is right; the first draft was wrong | §9.4 rewritten (2 Hz, 120 samples, rate per sample, four golden tests); B4 reworded; new B21 (history survives tab switches, deliberate); §10.1 unit row |
| 4 | Windows legacy path would install into 1.0.2's directory, then remove it | `vue.config.js` targets `nsis`; electron-builder per-user default directory and GUID uninstall key are from the reviewer and general knowledge, not from an install → inventory moved to M0 | §11.2 install root `…\Programs\plodo-presenter`; §11.6 Windows row rewritten (never run the old uninstaller; explicit removal list); S5a includes the 1.0.2 VM inventory and coexistence run |
| 5 | Soak hides idle drops | No `KeepaliveMode` anywhere in `api/` (grep). Azure 4-minute figure is the reviewer's; measured in S3 | S3 rewritten with 5/10/20-minute silent gaps and derived timeouts; R10 raised to High likelihood; B19 UI marker specified; §6.3 item 8; manual matrix column |
| 6 | Slideshow criteria incomplete | `CelebrationWindow.js:39` sets the level once (re-read earlier) | S1 pass criteria (a)–(e) incl. click/key/clicker/alt-tab, presenter view on a second display, re-assert topmost; box 3 → 5 d; R18; manual matrix |
| 7 | No-GPU machines | `RendererKind` setter at `overlay/configured.rs:269` and the CPU-painter fallback sentence in Rune's README confirmed | New §8.1; S2 no-GPU cases; R17; manual-matrix VM run |
| 8 | Blocking questions had defaults | — | Q1, Q4, Q5 marked "before M0", defaults removed; S5 split into S5a (no credentials, M0) and S5b (signing, M0 only if Q4 answered, else M6) |
| 9 | `poll` return misread | `overlay/configured.rs:396-407` read: "True means state changed, not that another frame is due… Use `Tx::wake_after`"; `Tx::wake_after` at `docs/api-index.md:1756` | §7.3 sketch and text corrected; S2(a) is now pacing + "zero frames when idle" |
| 10 | Bundle format names; no universal mac | `crates/rune-cli/src/bundle/mod.rs:187-199` read; no `lipo`/`universal` in `bundle/macos.rs` (grep) | §11.2, §8, §12 use `win-setup`, `win-zip`, `tar-gz`, `app-zip`; separate arm64/x64 mac artefacts; `latest-mac.yml` ordering note in §11.4; universal attempt in S5a |
| 11 | Content size derived from Windows only | `MainAppWindow.js:65-76` (via 01/06) | §9 intro and §9.5: 382×674 on Windows/Linux, 400×715 on macOS; both snapshot-tested; Q7 |
| 12 | Visual details | (a) screenshot re-viewed: id is a Courier-style face; (b) `SettingsScreen.vue:3,19,37,40` grep: three `is-5` + one `is-6` (reviewer cites `:44`; the heading is at `:40`); (c) `title=` attributes grepped; (d) unselect seen in `VotingConfigurator.vue:6-9` | Mono font → Courier Prime (compare Cousine in S6); headings fixed; new §9.7 table with role/name/tooltip; unselect in §9.5 and flow tests |
| 13 | `terminate` during own End | `SessionController.cs:57-60` re-read: event sent before `DestroySession` and before the response | §5.3 diagram and paragraph; B14; contract test |
| 14 | Accessibility scope | `El::help`, `El::focus_ring`, `Cx::is_reduced_motion` found in `docs/api-index.md` | Goal 8; §9.7 requirements (keyboard, focus ring, overlay excluded, reduce motion, tests); M3 +1 day; manual matrix |
| 15 | SSE not in drift guard | — | §10.1: recorded fixture + optional .NET `WebApplicationFactory` test outside `api/` |
| Est. | M0 under-boxed | — | M0 11 → 14 d; M3 7 → 8; M6 6 → 7.5 (carries S5b when deferred); total ≈56 (45–70); G0 outside as calendar time |

Not changed, with reason: none of the 15 findings was rejected. Two reviewer statements are carried as unproven rather than as fact: the library-internal PathBase behaviour (finding 2) and the Azure 4-minute idle limit (finding 5); both are measured in S3.

Sibling docs: errata blocks were added at the top of `03-api-contract.md`, `05-rune-research.md` and `06-visual-style.md` for the points this plan contradicts; their bodies were left as written.


---

## 19. Appendix: the GPUI and Slint detours

Between review round 1 and the final decision the target changed twice. Neither detour left text in this file; both left documents that this plan uses.

| Step | What happened | Where it lives |
|---|---|---|
| Retarget to GPUI | User: "GPUI seems more stable". The whole plan was rewritten for GPUI 0.3.0 (own `overlay_platform` FFI, `tray-icon`, vendored `gpui_tokio`, Velopack, `plodo-snap`; ≈68 days on three OSes), with seven corrections to the GPUI research verified in source. Its revision log is §19 of that file | `00-migration-plan.gpui-v2.md` (the fallback plan, §4.0); `07-gpui-research.md` |
| Alternatives research | Slint, Tauri, iced, egui and others compared; first score put Slint ahead | `08-alternatives-research.md` §1–§9 |
| Retarget to Slint | Started on user decision, verified against Slint 1.19.1 source, stopped before any edit when the user's constraints changed | not written; findings summarised in 08's re-score section |
| Re-score | macOS + Windows only, churn tolerated, Rust-native wanted: Tauri 244.5, **Rune 240.5**, Slint 217, GPUI 214 | `08-alternatives-research.md`, "Re-score v2" |

## 20. Revision log (final framework decision)

Note: this log is history, superseded in places by rounds 2 and 3. In particular "+≈10–13 days", "M0b 5.5 d", "total ≈49 (40–62)", "Q15" (now Q11), the "≥2 replacements" rule and the electron-feed item in P4 are no longer the plan; the body, §21 and §22 are.

Trigger: user decision relayed by the coordinator on 2026-12-19: "Rune primary, GPUI fallback", with the constraints macOS + Windows release-blocking, Linux best-effort, pre-1.0 churn acceptable. Base: the round-1-revised Rune plan (`00-migration-plan.rune-v1.md`), restored by the coordinator.

Re-verified at the pinned Rune rev `eb4f4795…` (grep in the scratch checkout, nothing built): `ElectronYamlFeed` (`crates/rune-update/src/feed/electron_yaml.rs:49`), `OverlayHandle::{set_macos_level, capabilities, set_display}` (`crates/rune-host/src/overlay/handle/controls.rs:369,257,157`), `OverlayLevel::AboveOverlays` = macOS level 27 (`platform/macos.rs:685`), `OverlayPlacement::FullScreen` (`overlay/options.rs:39`), `WindowOptions::on_created` (`window/spec.rs:790`), `WindowHandle::set_click_through` (`window/handle.rs:602`), `single_instance` (`crates/rune-shell/src/open_url/instance.rs:73`), `Tray::host_shown` (`tray/handle.rs:188`), `App::keep_running` (`app/run.rs:251`), `Tx::wake_after` (`crates/rune-el/src/el/tx.rs:409`).

| Section | Change |
|---|---|
| Header | Status, inputs (07, 08), statement that nothing has been run |
| §1 | Goal 4 rewritten; new §1.4 platform tiers |
| §4.0 (new) | Framework decision: scoring summary from 08 Re-score v2; why Rune; honest cons; **GPUI fallback with triggers T1–T5**, what carries over, what GPUI adds (`overlay_platform`, `tray-icon`, `gpui_tokio`, Velopack, local-socket single instance, `plodo-snap`), extra ≈10–13 days; Slint and Tauri as further fallbacks |
| §4.1 | No bump cadence (churn accepted); fork-ready mirror, vendored snapshot, upstream issues |
| §8 | Linux columns relabelled tier 2 / M9 and declared non-gating; Linux packaging out of 2.0.0 |
| §10 | Snapshot job on the macOS runner; manual matrix rows tier 1 only, Linux informational |
| §11 | Linux artefacts and channel moved to M9 |
| §12 | Required checks macOS + Windows (+ pure crates on Ubuntu); Linux GUI build non-required; no Linux release job |
| §13 | **New M0a "Rune proof gate"**: 5 days on real macOS and Windows hardware, items P1 overlay, P2 tray/shell, P3 sprites + no-GPU, P4 bundle/update incl. electron feed and optional signed output, each with pass/fail exit criteria and a gate decision; M0b for the remaining spikes (5.5 d); M5 removed; M6 7 d; new optional **M9 Linux** (≈6 d); total ≈49 (40–62) |
| §14 | R1 reframed as bus factor/governance with fork-ready mitigation; R2 churn downgraded to low impact (accepted); R3, R5, R17, R18, R19 point at the gate; R4, R11 marked Linux non-blocking; new R20 (gate hardware); fallback order rewritten (in-Rune → GPUI → Slint → Tauri); F-B dropped with reason |
| §15 | Two-OS estimate beside the round-1 and GPUI figures |
| §16 | Q1 (fallback = GPUI, automatic switch?); Q2 (Linux M9); new Q11 (gate hardware); Q4, Q5 unchanged and still before M0 |
| §17, §18 | References to 05/07/08 and archived plans; spike results file renamed `09-spike-results.md`; note on old spike ids |
| §19 (new) | Appendix pointing at the archived GPUI plan and the re-score |

Carried over from the GPUI revision because it is framework-independent: the spike-results file name (07 is taken); the `HTTRANSPARENT` caveat (in §4.0); keeping `plodo-core`, `plodo-api` and `plodo-mock` free of any UI-framework dependency, which is what makes the fallback cheap. Not carried over: local-socket single instance (Rune has `single_instance`), Velopack, `plodo-snap`, the FFI module; they belong to the fallback only.

Sibling docs: the "superseded" note at the top of `05-rune-research.md` was replaced by a note that Rune is the primary target again; 07 and 08 bodies were left as written.


## 21. Revision log (round 2)

Note: history. Three statements in this log were corrected in round 3 (§22): "Windows is expected to report `Vsync`" (finding 11; a healthy Windows overlay reports `DisplayLink`), "0.5–0.7.3" (the range is 0.4.0–0.7.3) and the publisher check assumed for old installs (there is none).

Trigger: `review-round-2.md`, verdict REVISE, 11 findings (7 major), framework choice unaffected. Every finding's evidence was re-checked on 2026-12-19 before editing: `git tag`, `git grep` at the tags, `gh release list/view`, the published `latest*.yml`, `gh issue view 6142 -R anomalyco/rune`, `gh pr view 70702 -R anomalyco/opencode`, and the Rune checkout at `eb4f4795…` by reading. Nothing was built or run.

| # | Finding | Evidence re-checked (result) | Change |
|---|---|---|---|
| 1 | Installed base is 1.0.1 and auto-updating 0.x, not 1.0.2 | **Confirmed.** Tags end at v1.0.1; `e691a27` only in v1.0.1; `checkForUpdatesAndNotify()` at `background.js:83/93/77` in v0.5.0/v0.6.1/v0.7.3; v1.0.1 has `autoDownload = false` and the startup check commented out; release assets listed; `git diff --stat v1.0.1 HEAD -- presenter-app` = 3 files, 4 lines | New §2.1; goal 1 reworded (parity with HEAD source); "1.0.2" → "1.0.1" throughout the body; §11.6 rewritten with the **unattended 0.x path as its own row**; P4.4, S5a-rest, M7, Q10, Q11, R7 use `plodo-Setup-1.0.1.exe`, `plodo-Setup-0.7.3.exe`, `plodo-1.0.1-mac.zip`. **Found while checking, beyond the finding:** Rune's setup treats an unknown first argument as a normal app launch (`win_install/cli.rs:194-211`), so electron-updater's NSIS arguments would start the app from the cache folder instead of installing; added `legacy_nsis_args_shim()` (§4.2, §11.6) and the re-download-loop requirement |
| 2 | `ElectronYamlFeed` oversold; P4.3 proved nothing | **Confirmed.** `signature: None` at `electron_yaml.rs:147`; `SignatureMode::Required` default at `trust.rs:14-17`; `.exe` → `Installer` at `feed/mod.rs:573-582`; "unsupported archive payload format" at `engine/stage.rs:325` | Removed from "Why Rune" (§4.0) with the reason; §11.5: signed static manifest decided as the feed, `ElectronYamlFeed` not used; §11.2 names the update payload per OS (`win-zip`, `app-zip`, never setup.exe); P4.3 rewritten as "a 2.0 build can apply an update found through the chosen feed" incl. a tamper test; F12 row; 08 note |
| 3 | Install folder not reachable through `rune bundle` | **Confirmed, and the open half answered.** No `folder` in the bundle writer (`setup.rs:326-366`); default `folder_of(name)` (`product.rs:173-181,433`); `check_install_contents` as described (`location.rs:95-115`). The setup path **does** honour a host spec: `run_install_with_overlay` uses `meta.merge_onto(&base)` when both exist (`cli.rs:306-308`) and the metadata overrides the folder only when non-empty (`overlay.rs:375-399`). **One correction to the finding:** a binary without the win-install marker gets a *warning* from `rune bundle`, not a refusal (`setup.rs:705-717`) | §4.2 sketch calls `run_if_asked_with_product` with `ProductSpec…with_folder("plodo-presenter")`; §11.2 explains the mechanism and the fork-patch fallback; P4.1 and P4.4 check the root and that the Electron folder is untouched; cleanup refuses to delete a directory containing its own exe |
| 4 | Triggers T1/T3 unsound; time box as failure | Accepted on the argument (R18 already said no toolkit removes the OS rule) | §4.0: four rules (written defect, Electron baseline, in-Rune alternatives first, cost not count); T1 and T2 relative to the baseline, "300 @ 60" a target; T3 a cost comparison with numbers; T4 needs a written defect; §13 intro and gate decision: one fixed 1-day extension, inconclusive is the owner's call. **Deviation:** the baseline in the gate is a throwaway Electron 8.2.5 app with `CelebrationWindow.js`' window options and the original sprite loop, not 1.0.1 itself, because 1.0.1's overlay draws only on votes and the backend is down (G0); the real 1.0.1 is used too if G0.3 is done |
| 5 | Beta channel and M6 exit rely on what `GitHubReleasesFeed` cannot do | **Confirmed.** Both modes read `releases/latest` (`feed/github.rs:18-23,106-124`). **Correction:** there is no `with_expected_channel`; the method is `StaticJsonFeed::with_expected_identity(app, artifact, channel)` (`feed/static_json.rs:99-110`) | §11.3: per-channel static manifest on a fixed `channel-beta` pre-release tag; §12 release job; P4 uses normal releases in the scratch repo; S5a-rest tests the beta cycle; M6 exit reworded; §11.4 and §12 state that any stable 2.x "latest" release also moves `latest.yml` for 1.0.1 and 0.x, and tie publishing to the M7 legacy sign-off |
| 6 | GPUI fallback not ready to switch to; mis-costed | **Confirmed.** GPUI plan: M0 18 (S4 Linux 2 d), M5 4, M6 8.5, total 68; its Q1 names F-B or Rune, its Q2 defaults to Linux tier 2. §15's column summed to 58, not 62 | New `10-gpui-fallback-delta.md` (two-OS scope, what to drop, this plan's fallback chain, reuse of the P1 rig and baseline, which sections of this plan override the GPUI plan, readiness checklist); arithmetic corrected in §4.0, §13, §14, §15 (58; +8.5 plan against plan; +11.5–14 after a flip) and in 08; the duplicate `-current` file was deleted by the coordinator; Q1 reworded |
| 7 | G0.3 restores a backend the installed base cannot stream from | Consistent with §6.1 (`ConfigureAuthenticationExtension.cs:25` tests `PathBase`; clients use only the query string, `ApiService.js:120`). Not testable while all hosts answer 503 | G0.3 includes the `Request.Path` fix and a query-string round trip; G0.4 rule: net8 to prod only with the fix, or a written acceptance that old installs get no votes; §6.3 item 9 marked as part of G0; §15 note |
| 8 | Stale facts: #6142, opencode#70702, "no external product" | **Confirmed.** #6142 CLOSED 2026-12-13T18:37:42Z; opencode#70702 MERGED 2026-12-13T18:37:32Z. The pinned rev `631a7a3bb3` is the reviewer's reading, not re-checked | §3 F12, §4.0 cons, §11.5, R1, R5 corrected; OpenCode Desktop named as P4's reference implementation and its Rune rev as the comparison point; 08 note |
| 9 | macOS legacy update and architecture | Old `latest-mac.yml` shape confirmed (zip first, then dmg, `path` = zip). electron-updater's choice of zip stays **[U]**, as the finding says | §11.2 and §11.4 use the same four per-architecture names; zips listed x64 first with `path` = x64 zip (runs everywhere), dmgs arm64 first (website); S5a-rest and M7 test 1.0.1 on Apple Silicon and Intel; §11.5 and P4.3 keep `MacTeamPolicy::Disabled` for the ad-hoc cycle (`trust.rs:204-217`) |
| 10 | Internal inconsistencies | Each located in the text | Window size per OS in the §4.2 sketch and P2.2; M0a header "nothing framework-specific"; F3 → B4, F5 → B9/B10, F6 → B11; F9 and F11 rated on macOS and Windows; End on 401/403/404 is silent in §6.1 as in §5.3 and B11; snapshots on one runner (`macos-15`) with one golden set and one fixed `font_smoothing` in scenes (§9.2, §10.2, §10.3); `on_reopen` wired and P2.5 run from the `.app` on macOS; R16 moved before R17 |
| 11 | P3 measurement | `SurfaceStats` is per-second rates with a `Pacing` field (`surface_stats.rs:106-143`). **Correction:** the pacing values are `Idle`, `DisplayLink`, `Unpaced`, `Vsync`, `Failed`; there is no "present queue" value, so Windows is expected to report `Vsync` | P3.1 defined as presents/s ≥ 59 per 1 s window over 30 s with 0 failed and 0 skipped, pacing `DisplayLink` / `Vsync`, stated as an approximation of "no dropped frames"; P3.2 as presents/s = 0 |

Estimate after round 2: ≈50 days (was ≈49): +0.5 gate preparation, +0.5 S5a-rest.

Sibling docs changed because a stated fact was wrong: `08-alternatives-research.md` (a dated correction note under "Re-score v2": #6142 closed, OpenCode Desktop, the electron feed earns no credit, GPUI two-OS figure 58 instead of 62; scores unchanged). New: `10-gpui-fallback-delta.md`.


## 22. Revision log (round 3)

Note: history. Round 4 (§23) changed four things this log states: the beta manifest moved from a `channel-beta` tag to the `plodo-beta` repository; "two approvals" became "pusher and approver are two people"; the P3.1 pass rule uses per-frame timestamps, with pacing and counters as diagnostics; the loop-breaker pass rule moved from P4.4 to S5a-rest and M7. The total is 50, not 49.5.

Trigger: `review-round-3.md`, verdict REVISE, 11 findings (4 major, 7 minor), framework choice unaffected. Evidence re-checked on 2026-12-19 before editing: the Rune checkout at `eb4f4795…`; `git grep` at tags v0.3.0–v0.4.2; `gh release list/view`; the npm tarballs of `electron-updater` 4.2.5 and 4.3.1 and `app-builder-lib` 21.2.0 and 22.6.0 (read only); and `resources/app-update.yml` read out of the 7z embedded in the released `plodo-Setup-0.7.3.exe` and `plodo-Setup-1.0.1.exe` (downloaded, opened with a Python 7z reader, nothing executed). Nothing was built or run. I disagree with none of the findings; two details are added below.

| # | Finding | Evidence re-checked (result) | Change |
|---|---|---|---|
| 1 | P3.1 pacing clause fails a healthy Windows overlay; "failed acquires" does not exist | **Confirmed; my round-2 correction was wrong.** `pacing_state` returns `DisplayLink` on Windows when compositor-paced (`overlay/input/wake.rs:383-391`); CPU layered path sets `Unpaced` (`overlay/cpu/win32.rs:435`); `SurfaceCounts` fields are `redraws, unpaced, presents, skipped, occluded, timeouts, outdated, turns, wakes, configures` (`surface_stats.rs:26-47`) | P3.1: pass on `DisplayLink` (macOS) or `DisplayLink`/`Vsync` (Windows GPU), fail on `Unpaced`/`Failed`; counters `timeouts/outdated/occluded/unpaced == 0`; P3.4 expects `Unpaced` on the no-GPU VM; note added to §21 |
| 2 | T2 compares numbers from different, partly undefined instruments | Accepted on the argument | One protocol in P3.1 for both apps (100/200/300/400, 30 s, ≥ refresh − 1 per 1 s window, no interval > 1.5 × period, 60 fps recordings); baseline logs rAF timestamps (Preparation); T2 uses only `N_base` and `N_rune`, with an intermediate run and the recordings as tie-breaker; gate decision reworded. Stated limit: Rune's instrument is presents per second, and per-frame intervals exist only when the spike drives frames itself |
| 3 | Hand-over does not stop the re-install loop; P4.4 cannot fail on it | **Confirmed.** `createDesktopShortcut` default `true` in `app-builder-lib` `scheme.json` (22.6.0 and also 21.2.0, which is what v0.7.3's lock file resolves); Desktop `.lnk` only on `--desktop-shortcut` (`win_install/mod.rs:312`); unknown argument after a known one → `ParsedAction::None` (`cli.rs:205-208`); `--package-file=` at `NsisUpdater.js:209-212` | Shim forwards only `--quiet`, `--no-launch`, `--desktop-shortcut` and drops everything else (§4.2, §11.6); **loop breaker** (rename old `app-update.yml`, re-target Desktop and taskbar `.lnk`), run after the hand-over and at every 2.0 start while the old folder exists; P4.1 "untouched by the installer"; P4.4 passes only if old entry points start 2.0 and quitting the old exe downloads nothing; VM snapshots get a Desktop shortcut and a pin |
| 4 | No publisher check on the installed base | **Confirmed.** Both installers' `app-update.yml` hold only `owner`, `repo`, `provider`, `updaterCacheDirName: plodo-updater`; `verifySignature` returns null without `publisherName` (`NsisUpdater.js:176-182`); "Thinkability ApS" is in both installers' certificate tables | §2.1 (two new rows); §11.6 text and both Windows rows; P4.4, P4.5; Q4 and the must-answer paragraph (certificate gates the macOS swap, not the Windows hand-over); R7; file and cache-dir names tagged [V]; §12: stable `latest.yml` only from the protected job, two approvals (or a 24 h timer if there is one maintainer, an owner decision added to Q10) |
| 5 | 2.0 would register `plodo://` | **Confirmed.** Scheme defaults to the slug (`product.rs:191`); `with_scheme` at `:241`; empty filtered (`:264-273`); bundle metadata sends `scheme: ""` unless configured (`setup.rs:331`) and an empty value does not override (`overlay.rs:406`) | `.with_scheme("")` in the §4.2 sketch; §3 row; cleanup deletes `HKCU\Software\Classes\plodo` only if it points into the old folder; P4.1 checks no key is registered |
| 6 | Auto-updating range is 0.4.0–0.7.3 | **Confirmed.** `checkForUpdatesAndNotify()` at `background.js:83` in v0.4.0, v0.4.1, v0.4.2; none in v0.3.0. **Added:** the v0.4.0 and v0.4.1 releases have only Windows assets; `latest-mac.yml` first appears in v0.4.2, so the macOS range is 0.4.2–0.7.3 | §2.1, §11.6, §12, R7, Q10, `10-gpui-fallback-delta.md` |
| 7 | Verified [U] claims | **Confirmed** in the tarballs: `BaseUpdater.js:25-28,104`; `NsisUpdater.js:196-212`; `MacUpdater.js:80` (4.3.1); `GitHubProvider.js:104-116` | §11.3, §11.4, §11.6 tags upgraded to [V] with citations. Squirrel.Mac's designated-requirement behaviour stays [U] |
| 8 | Electron baseline specification | **Confirmed.** `views/CelebrationScreen.vue`; `CelebrationWindow.js:27-28,39`; `background.js:21` (the finding says `:20`) | Preparation paragraph rewritten: exact window options, `app.dock.hide()`, x64 Electron through `npm_config_arch=x64`, 10-minute start check with a stated fallback |
| 9 | macOS own-Space case silently non-gating | **Confirmed**: no `setVisibleOnAllWorkspaces` in `presenter-app/src` | **Decided: required for 2.0.** Exempt from rule 2; absolute criterion P1.4a; T1 covers it; if no route at all works it goes to the owner, because GPUI would share an OS limit |
| 10 | T3 threshold inconsistent | Accepted | Rule 4 and T3 rewritten: every replacement counted, `G = 58 − reuse actually achieved`, flip at `R − G > 1.5`, owner within ±1.5, worked example |
| 11 | Smaller points | `rune-update-sign` (`tests/bundle_sign_from_bundle.rs:1,23`); `rune pins sync` message (`pins_sync/mod.rs:168-172`); `WindowsPublisherPolicy` (`trust.rs:303-309`) | §11.2 tool name; R1: pin upstream, mirror as fallback source; §11.3/§12: beta manifest replaced after publication, `channel-beta` moved to 2.0.0 at release; §11.5: `WindowsPublisherPolicy::AnyOf(["Thinkability ApS"])` and stable identity `"stable"`; Q5 timing (G0.1 answer before M0a); history notes on §20 and §21; G0.3 hardening form of the fix |

Numbers after round 3: unchanged (≈50 days, exactly 49.5; GPUI 58; +8.5 plan against plan; +11.5–14 after a flip). The loop breaker and shim are inside M7's 5 days and M6's 7; if P4.4 shows them harder than a day of work, M7 grows and the range, not the estimate, absorbs it.


## 23. Revision log (round 4)

Trigger: `review-round-4.md`, verdict REVISE, 9 findings (5 major, 4 minor), framework choice unaffected. Evidence re-checked on 2026-12-19 before editing: the Rune checkout at `eb4f4795…` by reading, and GitHub Docs fetched for the three platform statements. Nothing was built or run. I disagree with none of the findings.

| # | Finding | Evidence re-checked (result) | Change |
|---|---|---|---|
| 1 | 2.0 registers `plodo://` at its first in-place update | **Confirmed.** `ApplyHostConfig::new` leaves `windows: None` (`apply.rs:420-441`), `run_if_asked` uses it (`:596-598`); supervisor falls back to `find_product_by_root_under` (`windows/recovery.rs:72-88`) → `ProductSpec::new` (`win_install/registry.rs:253`), scheme overridden only from a non-empty receipt (`:277-279`); refresh writes all schemes (`win_install/mod.rs:351-358`); `SupervisorConfig::product` at `windows/supervisor.rs:82` | §4.2: one `product_spec()` used by the installer entry and the update entry (builder tagged [S]); P4.3 pass rule: after N → N+1 no `HKCU\Software\Classes\plodo`, Uninstall entry still at `plodo-presenter` |
| 2 | T2 can flip although Rune meets the target | Arithmetic accepted (one 100-step down is always below 80 %) | T2 fires only if `N_rune < min(300, 0.8 × N_base)`; steps of 50 from 100 to 400; intermediate-run rule dropped; `N_rune ≥ 300` only sets the particle cap; gate decision and Preparation aligned |
| 3 | T3 worked example wrong; §14 still had the count rule | Recomputed with the new `R` base of 44.5: the reviewer's point holds (all four spans stay to flip; three including overlay and installer reach the owner's band) | T3 row plus a table of combinations under the trigger table; "at most one built-in" removed from §14; §13 total paragraph in cost vocabulary |
| 4 | Release protection not configurable as written and not gating publication | **Confirmed in GitHub Docs:** "Only one of the required reviewers needs to approve the job"; prevent self-review exists; immutable releases lock assets and tag; events triggered by `GITHUB_TOKEN` do not start workflow runs | §12 "Release protection": the protected job publishes, pusher ≠ approver gives two people, immutable releases, tag ruleset on `v*`, `merge-base --is-ancestor` step, minimal write access, stated residual risk. **Beta decided now:** separate repo `larsbaunwall/plodo-beta` with normal releases (§11.3), published in the same job with a scoped token; `channel-beta` tag design dropped. R7, Q4, Q10, M6 exit, M7, S5a-rest restated |
| 5 | P4's box cannot hold its pass rule; part of it cannot trigger anything | Accepted | Gate P4.4 limited to the Rune-dependent half (flags accepted, installs to `plodo-presenter`, silent, no launch, Start-menu link overwritten, old folder untouched by the installer). Loop-breaker pass rule moved to S5a-rest (**+0.5 d, now 2 d**) and M7. **Totals: M0b 6.5, M0 12, total 50 (was 49.5); Rune remaining after the gate 44.5; +8 plan against plan; +11–13.5 after a flip**; updated in §4.0, §13, §14, §15, §16, `10-gpui-fallback-delta.md` and the note in 08 |
| 6 | P3.1 instruments asymmetric | **Confirmed.** `OverlaySpec::on_frame_encoded` and `on_frame_drawn` exist (`overlay/configured.rs:313-326`); `per_second` doc: "zero once it has rested two seconds" (`surface_stats.rs:141`) | P3.1: timestamp per `Drawn` frame in `on_frame_encoded`, same two rules for every technique and for the baseline, escape clause removed; pacing and counters are diagnostics only; P3.2 uses the `totals.presents` delta over 10 s |
| 7 | Desktop path wrong with OneDrive | `folders.rs:69-72` resolves `FOLDERID_Desktop` | Shim condition and loop breaker use `SHGetKnownFolderPath(FOLDERID_Desktop / FOLDERID_PublicDesktop)` |
| 8 | Old uninstaller can remove 2.0's shortcuts; overwrite is verifiable | `IPersistFile::Save(path, 1)` at `win_install/shortcut.rs:249`; `DisplayName` = `spec.name` at `registry.rs:89`. The uninstaller's behaviour stays [U] | Start-menu overwrite tagged [V by reading]; 2.0 re-creates its Start-menu link at every start; "run the old uninstaller after the hand-over" added to the S5a-rest inventory and pass rule; distinguishable `DisplayName` left as an S5a-rest decision (it would also rename the shortcut unless `shortcut_basename` is set) |
| 9 | Text | — | §17 lists all four reviews with their log sections; sentence breaks in Q4 and Q10; "any three" and "one built-in replaced" gone (finding 3); history note on §22 |

Renumbering check after this round: sections end at §23; risks R1–R20 and questions Q1–Q11 unchanged in number; the status line names §18 and §20–§23.

## 24. Revision log (round 5)

Trigger: `review-round-5.md`, 7 minor findings, no change to what the gate measures. Nothing was built or run; no line of the plan above moved.

| # | Finding | Change |
|---|---|---|
| 1 | 0.7.3 snapshot turns into 1.0.1; 0.x population is dormant installs | §13 M0a Preparation: networking-off procedure for the 0.7.3 snapshot; §2.1 consequences and R7 (§14): one sentence each, design unchanged |
| 2 | §4.2 step 2 redundant; builder not [S] | §4.2 code block: one `run_if_asked_with(ApplyHostConfig::new(..).with_windows(..))` call, `win-install` feature noted, [S] tag dropped |
| 3 | `product_spec()` lacks publisher; channel | §4.2: `.with_publisher("Thinkability ApS")`; channel follows the build (setter not named: read it from `product.rs` when writing the code) |
| 4 | Beta channel chosen at runtime | §11.3 Beta row: compile-time channel, stable builds ignore the pref, S5a-rest beta cycle tests both ends |
| 5 | Release protection gap and stale R8 | §12 item 1 (draft, upload, publish in the protected job), residual-risk line (re-marking Latest), R8 (§14) |
| 6 | Desktop shortcut in the Rune-dependent half | §13 P4 row, P4.4 pass rule gains the user-Desktop `plodo.lnk`; Public Desktop and pins stay with the loop breaker |
| 7 | Text | §13 estimate: 63 = 50 + 10 + 2 + 1; §4.0 "review round 1" remark replaced by a pointer to §17 |
