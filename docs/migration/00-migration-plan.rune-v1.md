# 00 — Migration plan: plodo presenter app, Electron → Rust + Rune

Status: revision 1 after review round 1 (`review-round-1.md`), 2026-12-19; changes are mapped in §18. Author: lead architect agent.
Inputs: `docs/migration/01`–`06`, source spot-checks in `presenter-app/src` and `api/`, the Rune repository at `dev` rev `eb4f479589ca25ded8e15c0324ee300c4e393581` (committed 2026-12-19, cloned and read), the official site https://www.plodo.io/#/start, and the screenshots in `artwork/screenshots/` and `client-app/src/assets/artwork/`.

Legend used throughout: **[V]** verified by reading source at the cited location; **[S]** must be proven by a spike before it is relied on; **[U]** unverified claim carried from a mapping doc.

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

1. Feature parity with presenter-app 1.0.2 for every feature in §3 that is marked *keep*.
2. Pixel-faithful main window (§9), checked by headless snapshots against the existing screenshots.
3. Same wire contract to `api/` (REST + SSE), proven by contract tests against a mock server and one run against QA.
4. Windows and macOS at parity or better; Linux added as a new, best-effort platform (the Electron app never shipped on Linux: `presenter-app/package.json:7-10`, no linux target in `vue.config.js`).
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

## 3. Feature parity matrix

Feature ids F1–F16 are from `docs/migration/02` §1. "Rune approach" names the API at the pinned rev; file paths are in the Rune repo.

| # | Feature today | Decision | Rune approach | Risk |
|---|---|---|---|---|
| F1 | Create session with 1–3 emoji from a palette of 8 | keep | View with 3 option slots; dropdown via `rune-kit` `Select`/`Popover` or a hand-built `El::anchored` menu; `POST /v1/sessions` on the net thread | Low |
| F2 | Session id: show, copy, open in browser | keep | `Tx::copy(text)`, `Tx::open_url("https://www.plodo.io/#/start/<id>")` | Low |
| F3 | Counter cards: rate per minute, total, trend arrow, 60-point sparkline | keep, with bounded history (§6.2 B6) | Plain `El` card; sparkline as a vector path (`Shape`/`LiveShape`) or `rune-kit` `LineChart` **[S]** for the gradient stroke | Medium (sparkline fidelity) |
| F4 | Live votes over SSE | keep | `reqwest` + `eventsource-stream` on a dedicated tokio thread; `AppHandle::update` into state | Low |
| F5 | Connection pill + manual reconnect | keep, fix states (§6.2 B8, B9) | `Connected` / `Connecting…` / `Ready` pill; reconnect always available when a session exists | Low |
| F6 | End session | keep, fix navigation on failure (B10) | `DELETE /v1/sessions/{id}` then reset state | Low |
| F7 | Celebration overlay with floating emoji | keep | `App::overlay` full-screen, `OverlayInput::None`; particles as elements driven by `Live` values (§7) | **High** (per-OS transparency, click-through, above full-screen slideshows) |
| F8 | "Show celebration" switch, default off, persisted | keep, fix C3 | `OverlayHandle::show()/hide()`; `Prefs` | Low |
| F9 | Choose celebration display | keep, add hot-plug handling | `rune::displays()`, `OverlayHandle::set_display(DisplayTarget::Id(..))`, `App::on_displays` | Medium (GNOME/XWayland targeting **[S]**) |
| F10 | Audience counter (state only, never shown, event never sent by server) | **drop** | — | None |
| F11 | Tray: click toggles window; menu Toggle / Check for updates / version / Quit | keep | `Tray::new(TraySpec…)`, `TrayEvent::Activate`, `TrayEvent::Menu(id)`, `TrayItem::action`, disabled version item via `.enabled(false)` | Medium (GNOME needs an extension; fallback in §8) |
| F12 | Manual update check with dialogs | keep, add optional startup check | `rune-update` (`UpdaterService`, `GitHubReleasesFeed` or `ElectronYamlFeed`), `MessageDialog` | **High** (new subsystem, downstream validation still open upstream: rune issue #6142) |
| F13 | Settings screen: display picker, issue link, about, GitHub/PayPal links | keep | Plain view; `Tx::open_url` | Low |
| F14 | Session survives restart; stream reconnects on launch | keep; token moves to the OS credential store | `rune::prefs::Prefs` + `rune::credentials` | Low |
| F15 | Error-report dialog (dead code) and file logging | logging kept; report dialog replaced by `App::recover_panics` + a "Report issue" link | `rune-log` or `tracing` + file appender **[S]**; `App::on_panic` | Low |
| F16 | Dev/prod endpoint switch by `NODE_ENV` | keep, by build profile + env override | `cfg!(debug_assertions)` default, `PLODO_API`, `PLODO_STREAM` env overrides | Low |
| — | Hide to tray on close; macOS no Dock icon | keep | `App::keep_running()`, `App::on_close_request` → hide, `App::accessory()` | Low |
| — | Window anchored to tray icon | keep on macOS/Windows | `Tray::rect()` → `AppHandle::set_position((x, y))` | Medium (`rect()` availability per host **[S]**) |
| — | Single instance | **new** (Electron app had none) | `rune::single_instance("io.plodo.presenter")`; second launch opens the window | Low |
| — | `plodo://` protocol registration | **drop** (it was only the internal asset scheme of the Electron build) | — | None |
| — | DevTools tray item | replaced | Rune headless flags in debug builds (`--snap`, `--tree`) | None |
| — | `enforceMacOSAppLocation` | drop unless the updater requires it **[S]** | — | Low |

---

## 4. Rune: verified APIs to build on

Pinned rev for the project start: `eb4f479589ca25ded8e15c0324ee300c4e393581`. Rune requires Rust `1.99.1` (`rust-toolchain.toml`). All snippets below are shaped from code in the Rune repo at that rev; they are sketches to be compiled in the spikes, not finished code.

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
- Bump cadence: at most once per milestone, on a branch, gated by the full snapshot suite.

### 4.2 App shell, tray, hide-to-tray, single instance

```rust
fn main() {
    if !rune::single_instance("io.plodo.presenter") { return; } // forwards activation to the first process
    let mut app = App::new(AppSpec::new("plodo", (400.0, 715.0), init, view))
        .keep_running()            // closing the window does not quit (tray app)
        .accessory()               // macOS: no Dock icon (background.js:21)
        .on_close_request(|_s, _tx| CloseResponse::Close) // with keep_running: window hides, app stays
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

Sources: `examples/background/src/main.rs:200-320` (keep_running, accessory, overlay, tray, `AppHandle::{open, show, hide, focus, set_position, is_visible, quit, activate}`), `crates/rune-shell/src/tray.rs:89-272`, `crates/rune-shell/src/tray/handle.rs:10-188` (`Tray::rect()`, `host_shown()`), `crates/rune-shell/src/open_url/instance.rs:73`.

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
| End | `DELETE {api}/v1/sessions/{id}`, `Authorization: Bearer <jwt>` | 200 empty. 401/403 → treat as "session no longer ours": reset locally with a notice. Other failures: stay active + notice. |
| Stream | `GET {stream}/session-stream`, `Accept: text/event-stream`, `Authorization: Bearer <jwt>` | events `vote` (data = emoji), `terminate` (data empty). Any other event name is ignored. No `id:`/`retry:` are sent, so no `Last-Event-ID`. |
| Errors | — | Parse `application/problem+json` `title`/`status` when present; tolerate empty bodies (401/403/404) |

Endpoints (unchanged): prod `https://api.plodo.io` + `/v1`, stream `https://prod-plodo-eus2.azurewebsites.net/session-stream`; dev `https://api-qa.plodo.io`, stream `https://qa-plodo.azurewebsites.net/session-stream` (`presenter-app/src/static/config.*.json`). REST and stream are different hosts and both must stay configurable.

**Stream auth.** Header only: `Authorization: Bearer <jwt>` (the default JwtBearer path). The query-string route that 1.0.2 uses is very likely dead on the net8 API:

- `ConfigureAuthenticationExtension.cs:23-31` **[V]** copies `?access_token=` into the token only when `context.HttpContext.Request.PathBase.StartsWithSegments("/session-stream")`. It tests **PathBase**, not Path.
- `Program.cs:91` maps the stream with `app.MapServerSentEvents("/session-stream", …)` on a `WebApplication`, which is endpoint routing. Endpoint routing does not move the matched prefix into PathBase, so PathBase stays empty and the condition is false. The pre-net8 `Startup.cs:109` made the same call on an `IApplicationBuilder`, where the library branches the pipeline with `Map` and PathBase does become `/session-stream` (review round 1, finding 2; the library internals were not re-read here, so this is **[S]**: proven on day 1 of S3 by sending header-only and query-only requests to each deployed host).
- Consequence 1: no `PLODO_STREAM_AUTH=query` fallback is planned. A debug-only switch may exist for talking to a pre-net8 server and is labelled as such.
- Consequence 2: whether the installed 1.0.2 app can still receive votes depends on which build is deployed on each host (gate G0). If prod runs net8, 1.0.2 creates sessions but its stream gets 401 and it reconnects forever. That changes the urgency of 2.0 and is recorded in §11.6.

`appVersion` query param is dropped (server ignores it); `X-App-Version` header is sent on the stream request too.

**Emoji strings.** Option ids are sent exactly as the Electron palette has them, including U+FE0F where present (`❤️` = U+2764 U+FE0F, `☕️` = U+2615 U+FE0F: `components/VotingConfigurator.vue:73-82`). The server lowercases (no effect on emoji) and echoes votes as sent by the audience client, which got them from the server, so a byte-exact match with the option id is expected. `record_vote` still compares after stripping U+FE0F on both sides, to be robust.

**TLS.** Always verified, including debug builds (Electron disabled verification in development: `ApiService.js:23`).

### 6.2 Known bugs and mismatches: preserve or fix

"Fix" means the Rust app behaves correctly; "preserve" means same observable behaviour as 1.0.2. Ids B* are app-side, M* are from `docs/migration/03` §12.3.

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
| B21 | Rate history lives in the card component: it resets when the user visits Settings and returns, and does not advance while the window is hidden (rAF throttled) (`SmileyCounter.vue:88-97`) | **Change, deliberate** | History is owned by app state and sampled by a timer, so it survives tab switches and keeps running while the window is hidden. The sparkline after a tab switch therefore shows real history where 1.0.2 showed a flat line |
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
9. Fix the query-token check to test `Request.Path` instead of `PathBase` (`ConfigureAuthenticationExtension.cs:25`) if 1.0.2 clients are to keep working against net8 (§6.1).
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

Tier 1 = release-blocking, tier 2 = best effort with documented limits. "Slideshow" = overlay visible above PowerPoint/Keynote/Google Slides in presentation mode, which is the product's core scenario and is **not** covered by any mapping doc; it is a first-class spike item.

| Capability | Windows 10/11 (tier 1) | macOS 13+ (tier 1) | Linux X11 (tier 2) | Linux Wayland wlroots/KDE (tier 2) | Linux GNOME Wayland (tier 2, limited) |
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
| Packaging | `win-setup` (per-user setup.exe) + `msix` + `win-zip` | notarized `dmg` + `app-zip` (updates), per architecture unless S5a proves a universal build | `deb`, `appimage`, `tar-gz` | same | same |
| Auto-update | `rune-update` in place | `rune-update` `.app` swap | AppImage self-update; `.deb` users notified only | same | same |

Overlay degradation rule, all platforms: after `show()`, read `OverlayHandle::capabilities()` and `availability()`. If `click_through`, `always_on_top` or `placement` is `Unsupported`/`Failed`, hide the overlay again, set `overlay_status = Unavailable(reason)`, and show the reason next to the "Show celebration" switch. An opaque or click-blocking full-screen window over a live presentation is the worst possible failure and must be impossible.

---
### 8.1 Machines without a usable GPU

Presenters do run plodo inside VMs, over RDP/VDI, and on laptops whose GPU driver is blocked; the release process itself tests on VMs (M7). Rune has a CPU painter (`RendererKind::Cpu` on `OverlaySpec::renderer`, `crates/rune-host/src/overlay/configured.rs:269`; "visible opaque and transparent windows fall back to `CpuPainter` when no Vulkan driver is present", `crates/rune/README.md`), and a 4K transparent full-screen surface is the worst case for it.

| Case | Expected | Decided behaviour (thresholds fixed in S2) |
|---|---|---|
| Main window on CPU painter | fine (382×674, mostly idle) | no change |
| Overlay on CPU painter, ≤1080p | probably usable | particle cap lowered to 100; overlay surface rendered at 1× scale |
| Overlay on CPU painter, 1440p–4K | likely too slow for 60 Hz | measured in S2. If a frame costs more than 12 ms with 50 particles: overlay disabled with the notice "Celebration needs graphics acceleration on this display", switch shown but inert |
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
- Text rendering differs from Chromium by design (Parley shaping, Rune's own rasteriser). Set `App::font_smoothing` per platform to the closest match in spike S6 and accept sub-pixel differences (§10.3 thresholds).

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
| Snapshot (visual) | §10.3 | `plodo --snap` | every push, Linux runner (no display server needed) |
| Overlay motion | `--window plodo-celebration --trace run.jsonl --frames 300 --fps 60` with a fixed seed; assert element rects per frame equal `pose()`; plus `--strip` contact sheet as a review artefact | CLI + small checker | every push |
| End-to-end, live (needs gate G0) | One scripted run against **QA** (`api-qa.plodo.io`): create session, join as audience over REST, cast 10 votes, see 10 `vote` events, delete, see `terminate`. Uses only public endpoints | `cargo test -p plodo-api --features live -- --ignored` | manual + nightly, never blocking PRs |
| Manual matrix | §10.4 | checklist in `docs/migration/manual-test-matrix.md` (to be created in M2) | before each beta/release |

### 10.2 How Rune headless runs serve as characterization tests

1. **State poses, not screenshots of a running Electron app.** The Electron app cannot be built reproducibly any more (Electron 8, node-sass 4, unpinned Node). The surviving ground truth is the two 1× screenshots plus the source. Each Rune scene reproduces the exact state visible in a reference screenshot, and `--snap` must match it within thresholds.
2. **Behavioural characterization** comes from source-derived oracles: the JS physics loop, the backoff loop, the Vue templates' strings and conditions. Each is transcribed once into a test oracle with a `file:line` comment pointing at the JS it mirrors.
3. **Determinism**: headless runs use a virtual clock and one virtual display (1920×1080 at 2× by default; override with `--size`, `--scale`); RNG is seeded in scenes; `RUNE_PREFS_DIR` isolates prefs. No display server, so they run on plain Linux CI runners (`mesa-vulkan-drivers` not required for `--snap` per Rune's README; verify in S6).
4. If an old Electron build can be resurrected in a container (stretch task in M0, time-boxed to half a day), capture extra reference screenshots (Settings, dropdown open, disconnected) and a 60 fps screen recording of the overlay for a side-by-side motion check. Not a dependency.

### 10.3 Visual regression method

- References: `snapshots/reference/setup-3.png` ← `artwork/screenshots/start-session.png`; `session-live.png` ← `artwork/screenshots/playing-session.png` (copied, not moved). Render with `--size 382x674 --scale 1` (and 381×674 for the second).
- Comparison is **not** byte equality: the references were rendered by Chromium/DirectWrite. Metric per region with tolerances: (a) layout boxes — every keyed element's rect from `--tree` within ±2 px of boxes measured once from the screenshot and stored in `snapshots/reference/*.boxes.json`; (b) flat colours — sampled pixels inside fills equal the token ±2/255; (c) whole-image perceptual diff (SSIM or `dssim`) above a threshold fixed in S6 after the first honest attempt, with text regions masked more loosely than shapes.
- Once the Rune rendering is accepted by a human against the references (M3 exit), the Rune output itself becomes the golden (`snapshots/golden/*.png`, exact match per OS-independent headless renderer) and guards against regressions, including Rune rev bumps.
- The 2× site screenshots (`screenshot-setup.png`, `screenshot-session.png`) are used for human side-by-side review at `--scale 2`, not for automated diffing (they include margins and differ in content).

### 10.4 Manual test matrix (release gate)

Rows: Windows 11 (100 % and 150 % scale, 1 and 2 monitors), Windows 10, macOS 14/15 (Apple Silicon; built-in + external display; one Intel run), Ubuntu 24.04 GNOME Wayland (with and without AppIndicator extension), Fedora KDE Wayland, one X11 session (with compositor).
Columns: tray icon + menu; tray click toggles and positions window; hide on close; quit; create/end session against QA; 50 votes from two phones; overlay transparent; click-through (click a button under the overlay); overlay above PowerPoint slideshow / Keynote / browser full-screen, including after advancing slides by click, key and clicker and after alt-tab (S1 criteria); presenter view on display 1 with slides + overlay on display 2; overlay visible in a Teams or Zoom screen share; display picker moves overlay; unplug the chosen display mid-session; sleep/wake reconnect; network drop 30 s → backoff → recovery; restart with active session resumes; update from N−1 to N; second launch focuses the first; uninstall leaves no tray ghost; one pass with Narrator and one with VoiceOver (§9.7); OS reduce-motion on; one run in a VM without GPU acceleration (§8.1); 10 silent minutes mid-session, then a vote arrives.

---

## 11. Packaging, signing, auto-update and migration of existing users

### 11.1 Identity

Keep `appId` / bundle id `io.plodo.presenter`, product name `plodo`, publisher "Thinkability ApS", Apple team `BDGTWK6TNS` (`presenter-app/vue.config.js:27-57`). First Rust release is **2.0.0**.

### 11.2 Artefacts per release

| OS | Artefact | Built by | Signing |
|---|---|---|---|
| Windows x64 (arm64 later) | `plodo-2.0.0-setup.exe` (per-user, self-extracting). Install root **`%LOCALAPPDATA%\Programs\plodo-presenter`**, deliberately not `…\Programs\plodo`, which is where electron-builder's one-click NSIS put 1.0.2 (§11.6) | `rune bundle --format win-setup` (`crates/rune-cli/src/bundle/mod.rs:193`; built on `rune-update`'s `win_install`) **[S]** | Authenticode on inner exe and setup exe. Existing cert lives in Azure Key Vault and is used through AzureSignTool (`build/sign.js`); plug it in via `WINDOWS_SIGN_CMD` (custom command hook) or migrate to Azure Trusted Signing via `WINDOWS_SIGN_DLIB`/`WINDOWS_SIGN_DMDF` **[S]** |
| Windows | `plodo-2.0.0.msix` (Store and sideload), `plodo-2.0.0-win-x64.zip` (portable) | `rune bundle --format msix,win-zip` | `signtool` through the same hook |
| macOS arm64 and x64, **separate artefacts** | `plodo-2.0.0-arm64.dmg`, `plodo-2.0.0-x64.dmg`, and `plodo-2.0.0-arm64-mac.zip` / `-x64-mac.zip` (`app-zip`, update payloads) | `rune bundle --format dmg,app-zip --sign-identity "Developer ID Application: …" --notarize`, once per target. No universal-binary support was found in `crates/rune-cli/src/bundle/macos.rs` (no `lipo`). S5a tries `lipo -create` on the two binaries + `rune bundle --bin-path`; only if that passes is a single universal dmg shipped instead | hardened runtime, `notarytool` with an App Store Connect API key (`APPLE_NOTARY_KEY`, `_KEY_ID`, `_ISSUER_ID`) replacing the Apple-ID password flow of `build/notarize.js` |
| Linux x64 | `plodo-2.0.0-x86_64.AppImage`, `plodo_2.0.0_amd64.deb`, `.tar.gz` | `rune bundle --format appimage,deb,tar-gz` | AppImage GPG signature optional; `.deb` unsigned |
| all | `latest.json` (Ed25519-signed `rune-update` manifest), `*.bundle.json` receipts | `rune_update_sign` | Ed25519 private key in CI secrets; public key compiled into the app |
| compat | `latest.yml`, `latest-mac.yml` | generated by a CI script (§11.4) | — |

Entitlements: the Electron ones (`allow-jit`, `allow-unsigned-executable-memory`, `allow-dyld-environment-variables`) exist for V8 and are **dropped**; only `com.apple.security.network.client` matters, and only under sandbox. A non-sandboxed Developer ID build needs none.

### 11.3 Channels

| Channel | 1.0.2 | 2.0 plan |
|---|---|---|
| GitHub Releases direct download | yes | yes — primary |
| Windows Store (AppX) | yes (`appx` target, `thinkabilityApS.plodo`) | MSIX is produced; store submission is a manual step after M8 if the listing is still wanted (Q3). Store builds disable the in-app updater (`UpdaterConfig` off when running packaged, detected via package identity) |
| Mac App Store | yes (`mas` target) | **not in 2.0**: needs sandbox + provisioning profile + App Store packaging that `rune bundle` does not document, and the full-screen non-activating overlay under sandbox is unproven. Revisit after 2.0 (Q3) |
| Linux | none | new: AppImage + `.deb` on GitHub Releases |
| Pre-release | none | GitHub pre-releases tagged `v2.0.0-beta.N`; the updater's beta channel reads them only when `PLODO_CHANNEL=beta` or a hidden pref is set |

### 11.4 The `/v1/app/latest` contract (must not break the website)

`api/…/AppController.cs:26-62` **[V]** downloads `latest.yml` and `latest-mac.yml` from `https://github.com/larsbaunwall/plodo/releases/latest/download/` and reads: `latest.yml` → `version`, `path`, `releaseDate`; `latest-mac.yml` → `releaseDate` and the first `files[].url` ending in `dmg`. The audience site's download buttons use the result (`client-app/src/components/DownloadButtons.vue`). If either file is missing the endpoint returns 404 and the site falls back to a plain GitHub link.

Decision: the release workflow **generates both files** in electron-builder's shape so the unchanged API keeps working:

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
`latest-mac.yml` likewise with `files:` listing `plodo-2.0.0-mac.zip` and `plodo-2.0.0.dmg`, `path: plodo-2.0.0-mac.zip`.

With separate macOS artefacts, `AppController` picks the **first** `files[].url` ending in `dmg`, and the site has one macOS button. `latest-mac.yml` therefore lists the arm64 dmg first (current Macs), then the x64 dmg; Intel users get the x64 link from the GitHub release page until the site/API learn about architectures (§6.3 item 6). A universal dmg, if S5a proves it, removes this wart.

A CI test deserialises the generated files with the same access pattern as `AppController` (keys `version`, `path`, `releaseDate`, `files[].url`).

### 11.5 Updater in the Rust app

- Feed: `rune-update` `GitHubReleasesFeed` on `larsbaunwall/plodo` with the signed `latest.json` as primary **[S]**. `ElectronYamlFeed::new("https://github.com/larsbaunwall/plodo/releases/latest/download")` is the alternative that reuses the compat YAML; choose in S5a based on which one supports signature verification end to end.
- UX: tray "Check for updates" (as today) → `MessageDialog` "Found updates — Sure / No" → download with progress in the window → "Restart to update". Plus a silent check once per launch after 30 s, notification only, never auto-install during a session (`stream != Idle` defers).
- Install hand-off: `AppHandle::request_quit_then(QuitReason::Update, …)` → `tx.relaunch()` as in `examples/electron-port/src/update_demo.rs`.
- Risk: `rune-update` is large and new, and upstream still tracks downstream validation (#6142). S5a is therefore a go/no-go spike. **Fallback updater** (2 days): on "Check for updates", GET `{api}/v1/app/latest`, compare `version` with `CARGO_PKG_VERSION`, and open the download URL in the browser. That is honest parity with what most 1.0.2 users experience today.

### 11.6 Existing 1.0.2 users

Facts: auto-check is off; users update only by clicking "Check for updates" (electron-updater 4.3.1, `autoDownload=false`) or by downloading from plodo.io. electron-updater reads the same `latest.yml` / `latest-mac.yml`.

Open fact (gate G0): if the deployed API is the net8 build, 1.0.2's query-string stream auth is very likely rejected (§6.1), so existing installs cannot receive votes at all and the legacy bridge matters less than getting 2.0 out; if a pre-net8 build is deployed, 1.0.2 works and 2.0 must be verified against that build too.

| Path | What happens with the files from §11.4 | Plan |
|---|---|---|
| Windows NSIS install → "Check for updates" → "Sure" | Downloads `path` (`plodo-2.0.0-setup.exe`), checks sha512, checks the Authenticode publisher against the installed app's `publisherName`, then runs it with NSIS-style arguments (`--updated`, possibly `/S`, `--force-run`) **[U: electron-updater 4.3.1 behaviour from memory]**. Nothing uninstalls 1.0.2: that was a step of the NSIS installer itself, which the Rune setup is not | 1.0.2 lives in `%LOCALAPPDATA%\Programs\plodo` (electron-builder one-click per-user default). 2.0 installs to **`…\Programs\plodo-presenter`**, so the two never share a directory. The old **uninstaller is never run** by 2.0 (it would be safe now that the directories differ, but it is interactive and its key is not what an earlier draft assumed: electron-builder registers under a GUID derived from the appId, not the literal `io.plodo.presenter`). Instead, at first run 2.0 offers "Remove the old plodo 1.0" and, if accepted, deletes exactly the items inventoried from a real 1.0.2 install: the install directory, the `HKCU\…\Uninstall\<guid>` key, the `plodo://` protocol keys under `HKCU\Software\Classes`, Start-menu/desktop shortcuts, and `%APPDATA%\plodo` (electron-store + logs). **That inventory is taken in M0 (S5a) on a VM with 1.0.2 installed**, not in M7; names above are expectations until then. The setup exe is signed with the same certificate subject and ignores unknown arguments. If the legacy path cannot be made reliable: publish 2.0.0 with `latest.yml` pointing at the setup exe anyway (site downloads work) and accept that the in-app update of 1.0.2 shows its error box; document on the site |
| macOS dmg/zip install → "Check for updates" | Squirrel.Mac downloads the zip and swaps the bundle if the code-signing designated requirement matches (same bundle id + team) **[U]** | Keep bundle id and Developer ID team; test in M7. Same fallback as above |
| Windows Store / MAS installs | Updater item hidden; store updates only | Store listing either gets the MSIX (Windows) or stays on 1.0.2 (MAS) until Q3 is decided |
| Persisted state of 1.0.2 (`electron-store` `vuex` JSON with token, session, celebrate, display) | Different location and format | One-time import at first run of 2.0 **only** of `celebrate`; the session is not migrated (token lifetime ≈60 h, and the old `celebrationScreen` object is Electron-specific). Location of the old file per OS to be confirmed **[U]**; if not found, start clean. Low value: can be cut without user impact |
| Site copy | "Download the Presenter's app" buttons for Windows and macOS | Unchanged for 2.0. Adding a Linux button needs a `client-app` + API change (out of scope; §6.3 item 6) |

---

## 12. CI/CD

GitHub Actions under `.github/workflows/` (today the repo has none: `docs/migration/04` §4.1). The API's Azure DevOps pipeline is untouched.

| Workflow | Trigger | Jobs |
|---|---|---|
| `presenter-ci.yml` | PR and push touching `presenter/**` | `fmt` + `clippy -D warnings`; `rune pins check`; `cargo test --workspace` on `ubuntu-24.04`, `windows-2025`, `macos-15`; headless snapshots + tree + trace on Ubuntu; upload diff images on failure; `cargo deny` (licences, advisories) |
| `presenter-contract.yml` | PR touching `api/**` or `presenter/crates/plodo-api/**` | `dotnet build` the API, export swagger, run the drift guard (§10.1) |
| `presenter-nightly.yml` | cron | live QA end-to-end (§10.1; enabled once gate G0 is passed); build against Rune `dev` HEAD (allowed to fail, opens an issue) as an early-warning for API churn |
| `presenter-release.yml` | tag `v2.*` | matrix build (win x64, mac arm64 and x64 as separate artefacts, linux x64) → `rune bundle` → sign/notarize → generate `latest.json` (Ed25519), `latest.yml`, `latest-mac.yml` → verify with the AppController-shaped test → create **draft** GitHub Release with all artefacts; a human publishes it |

Details:
- Toolchain from `presenter/rust-toolchain.toml` (1.99.1, matching Rune). `Swatinem/rust-cache` keyed on the Rune rev; first cold build of Rune is the cost driver, so cache aggressively.
- Linux runners need `libxkbcommon0 libwayland-client0` for windowed tests only; headless snapshot runs need no display server (Rune README, "Linux system packages").
- Secrets: `APPLE_SIGN_IDENTITY` + imported `.p12`, `APPLE_NOTARY_KEY`/`_KEY_ID`/`_ISSUER_ID`, Key Vault credentials for Windows signing (`KV_URL`, `KV_LOGIN`, `KV_PASSWORD`, `KV_KEYNAME` as today), `PLODO_UPDATE_ED25519_KEY`. Release job runs only on tags from the default branch with a protected `release` environment requiring manual approval.
- Local development on this machine: worktrees and builds on `/srv/dev` (`dev-worktree NAME`), `CARGO_TARGET_DIR` unset, `TMPDIR=/srv/dev/tmp`, sccache as configured. Put these paths in every sub-agent brief.

---

## 13. Milestones

Estimates are engineer-days for one senior Rust developer with agent assistance, including tests. Each spike is time-boxed; hitting the box without a pass triggers the listed fallback decision, not more time.

### G0 — Backend gate (before M0; calendar time, outside the engineering estimate)

On 2026-12-19 ≈21:00 UTC, and again at revision time, `https://api-qa.plodo.io/health`, `https://prod-plodo-eus2.azurewebsites.net/health` and `https://api.plodo.io/v1/app/latest` returned Azure App Service `503` (probed with `curl`; github.com and www.plodo.io answered 200 from the same machine). The product is currently not usable by anyone, and S3, the M1/M2 exits, the nightly end-to-end run and the M8 check all need a live backend.

| Step | Owner | Estimate | Done when |
|---|---|---|---|
| G0.1 Confirm intent: are prod and QA supposed to be running? Is the Azure subscription/App Service plan still paid and the Cassandra/Cosmos account alive? | Lars (repo and Azure owner) | 1 h, answer to Q5 | Written answer |
| G0.2 Identify what is deployed on each host: App Service deployment centre / container tag / Azure DevOps pipeline run → git revision. The repo cannot answer this: `api/Dockerfile` still targets .NET Core 3.1 images while the csproj is net8 (`e95ba5d`), and the pipeline YAML is not in the repo (`docs/migration/04` §4.1) | Lars, or an agent with Azure read access | 0.5 d | Revision per host recorded in `07-spike-results.md` |
| G0.3 If QA is down: redeploy `api/` at `master` (net8) to QA from `api/plodo.Backend.API/Dockerfile` or the Azure DevOps pipeline; set `Jwt:SigningSecret` (new value, not the committed one) and Cassandra settings; `/health` returns 200 and a manual create → join → vote → SSE → delete round trip works with header auth | Lars for credentials and approval; an agent can prepare the Dockerfile/pipeline change as a PR | 1–2 d of work, plus whatever Azure provisioning takes | Round trip passes; URL and revision recorded |
| G0.4 Decide prod: bring it back now (the public site promises a working product) or with the 2.0 release | Lars | decision | Recorded; M8 depends on it |

Rules: M0 may start on S1, S2, S4, S5a and S6 before G0 completes (they need no backend). **S3, the M1 exit and the M2 exit may not be signed off until G0.3 is done.** If QA cannot be restored, the only alternative is a local run of `api/` in a container against a Cassandra container; that is acceptable for S3's protocol questions but cannot answer the Azure front-end idle-timeout question, which then moves to M7 against whatever is deployed.

### M0 — Spikes (de-risk first). 14 days, go/no-go at the end

All spikes live in `presenter/spikes/*` as throwaway binaries; findings go to `docs/migration/07-spike-results.md`.

| Spike | Question | Pass criteria | Box | If it fails |
|---|---|---|---|---|
| S1 Overlay | Does `App::overlay` + `FullScreen` + `OverlayInput::None` give a transparent, click-through, always-on-top surface on the chosen display that **stays** above a running slideshow, and is it visible in screen share? | On Windows 11 and macOS, with PowerPoint and Keynote (macOS) / PowerPoint and a browser in full-screen (Windows): (a) overlay stays on top after advancing slides by mouse click, by keyboard, and by a presenter clicker, and after alt-tab/cmd-tab away and back — PowerPoint's slideshow window is itself topmost and can rise above other topmost windows on activation; (b) presenter view on display 1, slideshow + overlay on display 2 (the normal projector setup), and on macOS with the slideshow in its own full-screen Space; (c) determine whether topmost can be re-asserted: try `hide()`+`show()`, `set_placement`, `set_macos_level`, and on Windows the raw handle from `on_created` (`SetWindowPos(HWND_TOPMOST)`) on each spawn; record what works. If Rune offers no supported way, file a Rune issue and keep the raw-handle workaround behind a `cfg(windows)` module; (d) click-through proven by clicking a control under the overlay; (e) visible in a Teams or Zoom share of that screen. Then the same basic checks (transparent, click-through, on top) on KDE Wayland, X11, GNOME Wayland (single display acceptable). `capabilities()` recorded per OS | 5 d | Try `WindowOptions::overlay` + `set_click_through`; then per-OS native window code behind a trait with Rune rendering into it; if Windows or macOS cannot pass (a) and (b) at all → stop and ask (Q1: F-A or F-B, §14) |
| S2 Emoji + particles | §7.3 questions (a)–(d); colour SVG `Icon` vs `Pixels` quality at 30/44/72 pt | 400 particles at 60 Hz on integrated GPU at 4K without dropped frames; zero frames when idle; Twemoji visually identical to the screenshots. **No-GPU case (§8.1)**: overlay + main window on a Windows VM without GPU passthrough (WARP / Rune CPU painter) and on Linux with llvmpipe, at 1080p and 4K; record per-frame cost at 10/50/100 particles and fix the degradation thresholds | 2.5 d | Timer-thread `Live` updates → `Compositor` pass → wgpu overlay. No-GPU: overlay disabled with notice |
| S3 SSE + REST (needs G0.3) | reqwest + eventsource-stream against the deployed hosts. Day 1: header-only vs query-only auth on each host (settles §6.1). Then a soak that includes **silent gaps of 5, 10 and 20 minutes** (a real talk has minutes without a reaction), plus sleep/wake and a network drop: measure exactly when the server or the Azure front end closes an idle stream and whether any keep-alive bytes arrive (the SSE library only sends keep-alives behind IIS/ANCM by default) | Header auth works; every vote sent while connected is received; the idle-close time is measured and written down; client read-timeout and proactive-reconnect interval are derived from it (e.g. reconnect at 80 % of the measured idle limit when no bytes arrived); time-to-recover after a gap is < 5 s; votes cast during a reconnect window are counted as lost and the UI marker (B19) shows | 2 d | Hand-rolled SSE line parser (≈80 lines) on `reqwest::Response::chunk()`. If idle closes are frequent and short: ask for backend recommendation §6.3 item 8 (`KeepaliveMode = Always`) to be deployed to QA and re-measure |
| S4 Tray + shell | Tray icon, menu, left-click activate, `Tray::rect()` placement, hide on close, `accessory()`, single instance, on all OS incl. GNOME without extension | Works on Windows and macOS; Linux fallback rule (§8) demonstrated | 1.5 d | Use the `tray-icon` crate for the tray only |
| S5a Bundle + update, unsigned (no credentials needed) | `rune bundle --format win-setup,msix,win-zip` / `dmg,app-zip` / `appimage,deb,tar-gz` produce installable artefacts; `rune-update` performs N→N+1 on Windows and macOS from a GitHub pre-release in a **scratch repo** (unsigned / ad-hoc signed, Gatekeeper and SmartScreen bypassed by hand); universal-mac attempt (`lipo` + `--bin-path`); **legacy inventory**: install plodo 1.0.2 (NSIS) on a Windows VM and record install dir, uninstall key name, `plodo://` registry keys, shortcuts, data dirs; then run the 2.0 spike setup beside it and via 1.0.2's own "Check for updates" | One full unsigned update cycle per tier-1 OS; inventory written to `07-spike-results.md`; 2.0 and 1.0.2 coexist without touching each other's files | 2.5 d | Fallback updater (§11.5); package Windows with Inno Setup or WiX and macOS with `create-dmg` |
| S5b Signing + notarization (**only if Q4 is answered with working credentials; otherwise moves to M6**) | Key Vault Authenticode through `WINDOWS_SIGN_CMD`; Developer ID `codesign` + `notarytool` through `rune bundle --notarize`; signed update cycle | Signed setup.exe passes SmartScreen reputation prompt as the known publisher; notarization ticket stapled; signed N→N+1 | 1.5 d | Sign as a separate CI step over final artefacts; Azure Trusted Signing |
| S6 Look | Setup screen built with tokens + Quicksand; `--snap` vs `start-session.png`; sparkline gradient stroke; font smoothing choice; fix SSIM thresholds | Human reviewer cannot tell layout apart at 1×; thresholds written down | 0.5 d (+ M3) | Hand-build any kit component that fights the look |

M0 budget: S1 5 + S2 2.5 + S3 2 + S4 1.5 + S5a 2.5 + S6 0.5 = **14 days**. S5b (1.5 d) is counted in M6 unless Q4 is answered before M0. S1 grew from 3 to 5 days: five desktop environments, two slideshow applications, a second display and screen share, on real hardware.

Exit: `07-spike-results.md` reviewed; Rune rev re-pinned to the rev the spikes passed on; go/no-go recorded. S3 may be signed off later than the others if G0.3 is late, but before the M1 exit.

### M1 — Core and contract. 6 days
`plodo-core`, `plodo-api`, `plodo-mock` complete with unit and contract tests (§10.1). Exit: all §6.2 rows have a named test; live QA test passes (requires gate G0.3 and S3 sign-off); SSE fixture recorded and checked in; no Rune dependency in these crates.

### M2 — App shell. 5 days
`plodo-app` with tray, window show/hide/position, single instance, prefs + credentials, net thread, state machine wiring, logging, panic recovery. Functional but unstyled screens. Exit (requires G0.3): full session flow works against QA on Windows and macOS from `cargo run`; headless flow tests green; manual matrix file created.

### M3 — Visual port and accessibility. 8 days
Theme, components, three screens, scenes, snapshot suite. Exit: `setup-3` and `session-live` accepted against the reference screenshots by a human and locked as goldens; both content sizes snapshot-tested; §9.7 table fully asserted in `--tree`; keyboard-only flow test green.

### M4 — Celebration overlay. 5 days
Overlay wiring, particles, display picker, hot-plug, degradation rule, trace test. Reduce-motion variant and no-GPU degradation (§8.1) implemented. Exit: S1 matrix (incl. slideshow criteria a–e) re-run with the real app; motion side-by-side with `demo-recording.gif` accepted; idle overlay draws zero frames.

### M5 — Linux tier-2 hardening. 3 days
No-tray fallback, GNOME limits surfaced in UI, AppImage/deb smoke tests. Exit: Linux columns of the manual matrix pass or are documented as limits in the README.

### M6 — Packaging, signing, updater, CI release. 7.5 days (6 if S5b was done in M0)
S5b if deferred; `rune bundle` configs, release workflow, compat YAML generator + test, updater UI. Exit: tagged `v2.0.0-beta.1` pre-release produced entirely by CI; install + update beta.1 → beta.2 on Windows and macOS.

### M7 — Beta and legacy bridge. 5 days elapsed-effort (plus calendar time for feedback)
Public beta via GitHub pre-release; 1.0.2 → 2.0 update and old-install removal verified on VMs using the M0 inventory (§11.6); full manual matrix; fix list. Exit: zero open tier-1 blockers; decision on legacy in-app update path recorded.

### M8 — Cut-over. 2 days
Requires G0.4 (prod running). Publish 2.0.0; verify `https://api.plodo.io/v1/app/latest` returns the new assets and the site buttons work; delete `presenter-app/` in a separate PR; update root `README.md`. Exit: site download → install → session → celebration works on Windows and macOS from a clean machine.

**Total: ≈56 engineer-days (11–12 weeks for one developer), range 45–70**, plus gate G0 as calendar time outside the estimate (it depends on the owner's Azure access and decisions, not on engineering effort). The low end assumes every spike passes on the primary path; the high end assumes native per-OS overlay code and the fallback packaging route. Rune's "agent builds, checks headlessly" workflow can compress M1–M4 substantially when work is parallelised across agents; the spikes and the manual matrix need real machines for each OS and do not compress.

---

## 14. Risk register

| Id | Risk | L | I | Mitigation | Fallback / trigger |
|---|---|---|---|---|---|
| R1 | **Rune maturity**: created 2026-10-22, no releases or tags, no external PRs accepted, two main committers plus bots, public reviews advise against shipping products on it (`05`). Project could stall, relicense, or disappear | M | H | Pin a rev; mirror the repo (`git clone --mirror`) into the plodo org at M0 and on every bump; MIT licence allows a fork; keep all Rune use inside `plodo-ui` and `plodo-app` (two of five crates); `cargo vendor` snapshot attached to each release tag so any release can be rebuilt offline | Maintain the fork at the pinned rev for bug fixes only. If abandoned before 2.0: fallback F-A below |
| R2 | **Rune API churn** (CHANGELOG is 1.2 MB after two months) | H | M | Bump at most once per milestone; nightly canary build against `dev` HEAD; `rune pins check` in CI; wrap the ~10 Rune entry points we depend on (overlay, tray, prefs, credentials, updater, displays) in thin modules so a rename touches one file | Stay on the last good rev; no obligation to follow `dev` |
| R3 | Overlay not transparent / not click-through / not above slideshows on some OS | M | H | S1 first; degradation rule (§8) guarantees no opaque overlay; capability report in UI | Native window per OS behind a trait; worst case F-B |
| R4 | GNOME Wayland: no layer-shell, no tray without extension, uncertain multi-monitor targeting | H | L | Tier 2; documented limits; XWayland path; no-tray fallback | Recommend X11 session or KDE in README |
| R5 | `rune-update` not production-proven (upstream #6142) | M | M | S5 go/no-go; Ed25519 verification tests; never update during a session | Fallback updater (§11.5) |
| R6 | Windows signing with Key Vault certificate does not fit `rune bundle` hooks | M | M | S5b; `WINDOWS_SIGN_CMD` custom command; sign binaries before bundling via `--bin-path` | Azure Trusted Signing; or keep AzureSignTool as a separate CI step over final artefacts |
| R7 | Legacy 1.0.2 in-app update to 2.0 fails or bricks the install | M | M | VM tests in M7; setup exe tolerant of NSIS args; same signer; old install removed only after the new one runs | Leave 1.0.2 updater to fail with its own error box; site download is the supported path |
| R8 | `/v1/app/latest` breaks at release (missing/odd YAML) → site buttons degrade | L | M | CI test mirroring `AppController`'s parsing; draft release verified before publish; post-publish smoke check in M8 | Site already falls back to a GitHub Releases link |
| R9 | Pixel fidelity: text rendering differs from Chromium; sparkline gradient stroke not available | M | L | Tolerance-based comparison; human acceptance then Rune goldens; S6 | CPU-drawn sparkline into `Pixels` |
| R10 | Idle SSE connections are dropped: the API sends no keep-alive outside IIS/ANCM and Azure's front end closes idle connections after ≈4 min; a talk routinely has longer gaps between reactions. Each drop is a window in which votes are lost for good (B19) | **H** | M | S3 soak with 5/10/20-minute silent gaps; client read-timeout and proactive reconnect derived from the measurement; gap marker in the UI; backend recommendation §6.3 item 8 | If the reconnect window proves lossy in practice, the keep-alive fix on the server stops being optional — escalate to the owner |
| R11 | Secrets store unavailable (Linux without Secret Service) | M | L | Memory-only token; session not resumable after restart; notice | — |
| R12 | Licence compliance: Twemoji CC-BY, Font Awesome CC-BY, Quicksand OFL, Rune third-party notices | L | M | `THIRD_PARTY_NOTICES.md`, attribution in Settings, `cargo deny` | — |
| R13 | Toolchain: Rune needs Rust 1.99.1; CI images and contributors may lag | L | L | `rust-toolchain.toml` in `presenter/` | — |
| R14 | Mac App Store / Windows Store users stranded on 1.0.2 | M | L | Q3 decision; MSIX can ship to the Store; MAS postponed | Keep 1.0.2 listed until a sandboxed build exists |
| R15 | Performance on low-end presenter laptops with a 4K transparent surface | L | M | S2 on integrated graphics; overlay idle = zero frames; `release_gpu_when_hidden` on the overlay | Cap particle count lower; render overlay at 1× scale |
| R17 | **No usable GPU** (VM, RDP/VDI, blocked driver, device loss): Rune falls back to its CPU painter, and a 4K transparent full-screen surface on the CPU may be too slow or behave differently for transparency/click-through | M | M | S2 no-GPU cases (WARP VM, llvmpipe; 1080p and 4K); §8.1 degradation table; manual-matrix VM row | Overlay disabled with a clear notice; counters keep working |
| R18 | Overlay loses topmost to the slideshow (PowerPoint's show window is topmost and re-raises on click/advance/alt-tab); 1.0.2 had the same exposure and never re-asserted | M | H | S1 criteria (a)–(c); re-assert on every spawn through a supported API or the raw window handle; manual matrix | Rune issue; `cfg(windows)` raw-handle workaround; worst case F-B |
| R19 | **Backend not running** (all hosts 503 on 2026-12-19) and deployed revision unknown; signing credentials may have lapsed | H (observed) | H | Gate G0 before M0 sign-off; Q4/Q5 must be answered before M0; S5 split so M0 needs no credentials | Local containerised API for protocol work; unsigned betas until credentials exist |
| R16 | The mapping docs contain unverified items that this plan relies on | M | L | Every relied-on item is tagged **[U]** or **[S]** here and owned by a spike or milestone | — |

**Framework fallback plans** (decided now so a failed spike does not start a debate):

- **F-A, Rune unusable as a whole** (S1 fails on Windows or macOS with no native workaround, or the project is withdrawn): keep `plodo-core`, `plodo-api`, `plodo-mock` unchanged (≈40 % of the code, 100 % of the contract tests) and build the shell with **Tauri 2**: tray, single-instance, updater and bundler plugins are mature; main window UI in a small web front-end restyled from the existing SCSS; overlay as a transparent, always-on-top Tauri window with `set_ignore_cursor_events(true)` and a canvas port of the particle model. Cost estimate ≈ +15 days over the Rune plan from the point of switching. This contradicts the user's stated objective (Rune UI) and therefore requires the user's decision (Q1).
- **F-B, only the overlay fails in Rune**: keep Rune for the main window; implement the overlay as a `winit` + `wgpu` window in the same process (transparent surface, instanced textured quads, per-OS click-through: `WS_EX_TRANSPARENT|WS_EX_LAYERED`, `NSWindow.ignoresMouseEvents`, X11 empty input shape, layer-shell empty input region). ≈ +6 days. Note Rune already runs winit internally; sharing the event loop needs checking, else the overlay runs as a child process driven over stdin.

---

## 15. Effort summary

| Block | Days |
|---|---|
| G0 backend gate | calendar time, not counted (≈1.5–2.5 d of work if a redeploy is needed) |
| M0 spikes | 14 |
| M1 core + contract | 6 |
| M2 app shell | 5 |
| M3 visual port + accessibility | 8 |
| M4 overlay | 5 |
| M5 Linux | 3 |
| M6 packaging/updater/CI (incl. S5b) | 7.5 |
| M7 beta + legacy bridge | 5 |
| M8 cut-over | 2 |
| **Total** | **≈56** (range 45–70) |

Not included: backend recommendations (§6.3), Mac App Store build, Store submissions, any `client-app` change.

---

## 16. Open questions for the user
**Q1, Q4 and Q5 must be answered before M0 starts; they have no default.** Q1 decides what a failed S1 means, Q4 decides whether S5b runs in M0 or M6 and whether the legacy update path is even possible, Q5 is gate G0. The other questions have workable defaults.


| # | Question | Default if unanswered |
|---|---|---|
| Q1 **(before M0)** | Rune is two months old, pre-release, with no tagged versions. Is shipping the public plodo app on a pinned `dev` rev acceptable? And if spike S1 fails on Windows or macOS, which fallback is allowed: Tauri 2 for the whole shell (F-A), or Rune for the window plus a hand-written winit/wgpu overlay (F-B), or neither? | **None — must be answered.** Work on S1 can start, but its failure branch cannot be taken without this |
| Q2 | Is Linux wanted as an official platform (new) or should 2.0 stay Windows + macOS like 1.0.2? | Linux as tier 2, AppImage + `.deb`, documented GNOME limits |
| Q3 | Are the Mac App Store and Microsoft Store listings still live and wanted? The plan drops MAS for 2.0 and produces an MSIX without committing to Store submission | Direct download only for 2.0 |
| Q4 **(before M0)** | Do the signing assets still exist and are they valid: Thinkability ApS code-signing certificate in Azure Key Vault, Apple Developer ID and notarization key (team `BDGTWK6TNS`), and who holds `GH_TOKEN`/release rights on `larsbaunwall/plodo`? | **None — must be answered.** "Not yet" is a valid answer: S5b then moves to M6, betas ship unsigned, and renewal lead time is the owner's calendar item |
| Q5 **(before M0; gate G0)** | Every API host returned 503 on 2026-12-19: `api-qa.plodo.io`, `qa-plodo.azurewebsites.net`, `prod-plodo-eus2.azurewebsites.net`, and `api.plodo.io/v1/app/latest`. Are **prod and QA** meant to be running? Which `api/` revision is deployed on each? Who redeploys (and with which pipeline), and is production to be restored now or with 2.0? | **None — must be answered.** Without a running QA, S3 and the M1/M2 exits cannot be signed off |
| Q6 | Bug decisions in §6.2 fix behaviour rather than preserve it (notably: overlay works without restart, time-based animation, unknown votes ignored, end-session stays on failure). Any that must stay bug-compatible? | Fix all as listed |
| Q7 | Fixed-size main window (382×674 content on Windows/Linux, 400×715 on macOS) and light theme only — acceptable? | Yes |
| Q8 | Should 2.0 check for updates automatically at launch (notify only), or stay manual-only as 1.0.2 does since `e691a27`? | Automatic check, notify only, never during a session |
| Q9 | May the backend recommendations in §6.3 be scheduled later, in particular rotating the committed JWT signing secret? | Tracked separately; not blocking |
| Q10 | Is in-place upgrade of existing 1.0.2 installs via their own "Check for updates" a requirement, or is "download 2.0 from plodo.io" enough? | Best effort in M7; website download is the supported path |

---

## 17. Source index

- Mapping docs: `docs/migration/01-presenter-main-process.md`, `02-presenter-ui-and-animation.md`, `03-api-contract.md`, `04-client-app-tests-ci.md`, `05-rune-research.md`, `06-visual-style.md`.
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