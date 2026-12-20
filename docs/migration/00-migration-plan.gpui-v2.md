# 00 — Migration plan: plodo presenter app, Electron → Rust + GPUI

Status: **retargeted from Rune to GPUI on 2026-12-19** by user decision, after review round 1 was closed. Changes are mapped in §19; the round-1 log is kept in §18. The Rune version of this plan is archived unchanged as `00-migration-plan.rune-v1.md`. Author: lead architect agent.
Inputs: `docs/migration/01`–`04`, `06`, and **`07-gpui-research.md`** (which supersedes `05-rune-research.md`); source spot-checks in `presenter-app/src` and `api/`; the GPUI repository https://github.com/zed-industries/gpui at tag `v0.3.0` and at `main` `b3503fcd` (2026-12-19), read from the clone the research left in `/srv/dev/tmp/gpui-src/gpui`; the official site https://www.plodo.io/#/start; the screenshots in `artwork/screenshots/` and `client-app/src/assets/artwork/`.

Legend: **[V]** verified by reading source at the cited location (GPUI paths are relative to the GPUI repo at tag `v0.3.0` unless "main" is stated); **[07]** taken from `07-gpui-research.md` and not re-read by this author; **[S]** must be proven by a spike before it is relied on; **[U]** unverified claim carried from a mapping doc. **Nothing in this plan has been compiled or run.** Every code block is a sketch to be compiled in the spikes.

`docs/migration/06-visual-style.md` is the detailed style reference (every Bulma 0.7.5 / Buefy 0.8.17 default with file citations); §9 here is the port plan and records the three points where this plan departs from 06 (§9.1, "Disagreements with 06").

---

## 1. Goals, non-goals and scope decision

### 1.1 Scope decision

The brief says "client-app", but the Electron app that draws on screen is **`/presenter-app`** (`presenter-app/package.json:26,59`; `docs/migration/04` §0). The rewrite target is `presenter-app`.

| Component | Decision |
|---|---|
| `presenter-app/` (Electron 8 + Vue 2 + Two.js) | **Rewritten** as a Rust + GPUI desktop app in a new top-level folder `presenter/`. The old folder stays until cut-over (M8), then is deleted. |
| `client-app/` (Vue audience web app on plodo.io) | **Unchanged.** Used only as a reference and as the vote source in end-to-end tests. |
| `api/` (.NET 8) | **Source unchanged.** The Rust app speaks the existing wire contract (`docs/migration/03`). Backend code fixes are listed in §6.3 as recommendations. **But a running backend is a prerequisite**: on 2026-12-19 every plodo API host answered `503` (gate G0, §13). Getting QA and prod running again is operations work on the unchanged code and comes before M0. |

Product flow that must survive, per the official site: presenter sets up a session and picks the reactions → shares the session code → audience submits reactions in the web app → reactions are counted live and celebrated "also on the big screen". The site also states the presenter app is free and open source, so the rewrite must stay buildable from the public repo without private dependencies.

### 1.2 Goals

1. Feature parity with presenter-app 1.0.2 for every feature in §3 that is marked *keep*.
2. Pixel-faithful main window (§9), checked by headless snapshots against the existing screenshots.
3. Same wire contract to `api/` (REST + SSE), proven by contract tests against a mock server and one run against QA.
4. Windows and macOS at parity or better; Linux added as a new, best-effort platform (the Electron app never shipped on Linux: `presenter-app/package.json:7-10`, no linux target in `vue.config.js`).
5. One native process, no Chromium, no Node. Removes Electron 8 (unsupported since 2021) and `nodeIntegration: true` from the product.
6. Automated tests where there are none today (`docs/migration/04` §2.1): unit, headless UI (`#[gpui::test]`), contract, snapshot.
7. Reproducible CI builds and releases from GitHub Actions (today: manual builds on developer machines).
8. Keyboard operability and screen-reader names for every control (§9.7); the Electron app had these implicitly through Chromium, so losing them would be a regression.

### 1.3 Non-goals

- No change to the audience web app or to the API.
- No new product features (audience count, vote history, themes). Dead features are dropped, not completed (§3).
- No Mac App Store build in the first Rust release (§11.3, open question Q3).
- No iOS/Android/web target, although GPUI has web and experimental iOS backends.
- No port of the Vue code structure. The Rust app is designed for GPUI's model (entities that hold state, `Render` views that observe them).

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
| C6–C8 | Were corrections to the Rune research (`05`). They no longer apply and are kept only in `00-migration-plan.rune-v1.md`. | — |

Corrections to `07-gpui-research.md`, found while verifying it in source (07's body is left as written):

| # | Finding | Evidence |
|---|---|---|
| G1 | 07 §5 and §9 say the theme font is Lato. It is **Quicksand** 400/700. | `presenter-app/src/assets/scss/plodo.scss:5-7` |
| G2 | 07 marks `Application::with_windowing`, `WindowingRequest::Windowed(GraphicalEnvironment{..})` as "main". They exist at `v0.3.0`, as do `App::request_windowing` and `gpui_platform::linux(WindowingModes)`. The GNOME fallback (§8) therefore needs no unreleased API. | `crates/gpui/src/app.rs:307,1473`, `platform.rs:227,310,381`, `crates/gpui_platform/src/gpui_platform.rs` (`pub fn linux`) **[V]** |
| G3 | 07 §5 leaves "does `paint_image` take an alpha" open. It does not: the signature is `(bounds, image_bounds, corner_radii, Arc<RenderImage>, frame_index, grayscale)`. The sprite is multiplied by the current *element opacity*, which only a `div`'s `.opacity()` style sets (`with_element_opacity` is `pub(crate)`). The original animation uses no alpha (§7.1), so this only matters for the reduce-motion variant (§9.7). | `crates/gpui/src/window.rs:5917-5925` (signature), `:5021` (`with_element_opacity`), opacity read near `:6015`; `elements/div.rs:2501,2658` **[V]** |
| G4 | 07 §12 S1 lists `WM_NCHITTEST → HTTRANSPARENT` as a click-through fallback. `HTTRANSPARENT` passes the hit only to windows of the **same thread**, so it cannot hand a click to PowerPoint. It is not a fallback for this app. | Win32 documented behaviour; not from GPUI source |
| G5 | 07 recommends the `single-instance` crate. Its last release is 0.3.3 from **2021-12-16**, and it only detects a second instance; it cannot tell the first one to show its window. §4.3 uses a small local-socket module instead. | crates.io API, 2026-12-19 |
| G6 | 07 §7 says there is no snapshot tooling to reuse. At `v0.3.0` there is `HeadlessAppContext::with_platform(text_system, assets, renderer_factory)` with `capture_screenshot(window) -> RgbaImage` and `advance_clock`, behind the `test-support` feature; `gpui_platform::current_headless_renderer()` returns a renderer on macOS (Metal) and Linux (wgpu), `None` on Windows. That is enough to build the snapshot binary (§10.3). `gpui_visual_tests` is `publish = false` and exists on main only. | `crates/gpui/src/app/headless_app_context.rs:24-70,177`; `crates/gpui_platform/src/gpui_platform.rs:109-128`; main `crates/gpui_visual_tests/Cargo.toml:5` **[V]** |
| G7 | 07 §3 says all three frame-interval limits must be set to `None`. Only `inactive_frame_interval` must be (the overlay is never the active window, so it would be capped at 30 fps for ever). The low-power and thermal limits can stay: motion is a function of time (§7.2), so 30 fps on battery saver only looks less smooth. | `crates/gpui/src/platform.rs:3034-3036`, `window.rs:1663-1680` **[V]** |

---

## 3. Feature parity matrix

Feature ids F1–F16 are from `docs/migration/02` §1. "GPUI approach" names the API at `gpui 0.3.0` or the crate that fills a GPUI gap. GPUI itself has **no** tray, click-through on Windows/macOS, single instance, preferences, bundler or updater; those rows name what replaces them.

| # | Feature today | Decision | GPUI approach | Risk |
|---|---|---|---|---|
| F1 | Create session with 1–3 emoji from a palette of 8 | keep | View with 3 option slots; dropdown hand-built from `anchored()` + `deferred()`; `POST /v1/sessions` on the tokio runtime (§4.8) | Low |
| F2 | Session id: show, copy, open in browser | keep | `cx.write_to_clipboard(ClipboardItem::new_string(id))`, `cx.open_url("https://www.plodo.io/#/start/<id>")` **[V]** | Low |
| F3 | Counter cards: rate per minute, total, trend arrow, 60-point sparkline | keep, with bounded history (§6.2 B6) | `div()` card; sparkline as a `canvas` that paints a stroked `PathBuilder` path with a `linear_gradient` background **[S]** | Medium (sparkline fidelity) |
| F4 | Live votes over SSE | keep | `reqwest` + `eventsource-stream` on tokio; `async_channel` into a foreground `cx.spawn` loop that updates the session entity | Low |
| F5 | Connection pill + manual reconnect | keep, fix states (§6.2 B8, B9) | `Connected` / `Connecting…` / `Ready` pill; reconnect always available when a session exists | Low |
| F6 | End session | keep, fix navigation on failure (B10) | `DELETE /v1/sessions/{id}` then reset state | Low |
| F7 | Celebration overlay with floating emoji | keep | One GPUI window per chosen display: `WindowKind::PopUp` (Windows, macOS, X11) or `WindowKind::LayerShell` (Wayland), `WindowBackgroundAppearance::Transparent`, plus our `overlay_platform` FFI for click-through and no-activate (§4.5); particles painted in one `canvas` (§7.3) | **High** (per-OS transparency, click-through, above full-screen slideshows; Windows DirectComposition) |
| F8 | "Show celebration" switch, default off, persisted | keep, fix C3 | Open / `remove_window()` the overlay window; prefs file | Low |
| F9 | Choose celebration display | keep, add hot-plug handling | `cx.displays()`, `WindowOptions.display_id`, `cx.observe_displays` **[V]**; moving = close and reopen (no `set_bounds` in 0.3.0) | Medium (GNOME/XWayland targeting **[S]**) |
| F10 | Audience counter (state only, never shown, event never sent by server) | **drop** | — | None |
| F11 | Tray: click toggles window; menu Toggle / Check for updates / version / Quit | keep | `tray-icon` 0.28 (`ksni` feature on Linux), events bridged over `async_channel` (§4.3) | Medium (third-party crate inside GPUI's event loop **[S]**; GNOME needs an extension) |
| F12 | Manual update check with dialogs | keep, add optional startup check | Velopack `UpdateManager` on a background task; native prompt via `window.prompt(PromptLevel::Info, ..)` | **High** (new subsystem; bridge from electron-builder installs) |
| F13 | Settings screen: display picker, issue link, about, GitHub/PayPal links | keep | Plain view; `cx.open_url` | Low |
| F14 | Session survives restart; stream reconnects on launch | keep; token moves to the OS credential store | JSON prefs file (`serde` + `directories`); `cx.write_credentials` / `read_credentials` / `delete_credentials` **[V names; S on Linux]**, else the `keyring` crate | Low |
| F15 | Error-report dialog (dead code) and file logging | logging kept; report dialog replaced by a panic hook that logs and a "Report issue" link | `tracing` + `tracing-appender` | Low |
| F16 | Dev/prod endpoint switch by `NODE_ENV` | keep, by build profile + env override | `cfg!(debug_assertions)` default, `PLODO_API`, `PLODO_STREAM` env overrides | Low |
| — | Hide to tray on close; macOS no Dock icon | keep | `Application::with_quit_mode(QuitMode::Explicit)`; closing the window just closes it (state lives in entities) and the tray reopens it; `cx.set_activation_policy(ActivationPolicy::Accessory)` **[V]** | Low |
| — | Window anchored to tray icon | keep on macOS/Windows | icon rect from `tray-icon`'s click event **[07, S]** → `WindowOptions.window_bounds` when the window is opened | Medium |
| — | Single instance | **new** (Electron app had none) | own local-socket module (`interprocess`): second launch sends "show" and exits (§4.3) | Low |
| — | Launch at login | **not in 1.0.2; not in 2.0** unless asked (Q12) | `auto-launch` 0.6.1 would do it in ≈0.5 day | None |
| — | `plodo://` protocol registration | **drop** (it was only the internal asset scheme of the Electron build) | — | None |
| — | DevTools tray item | replaced | `plodo-snap` binary and GPUI's `inspector` feature in debug builds | None |
| — | `enforceMacOSAppLocation` | drop unless Velopack's updater requires the app to sit in `/Applications` **[S]** | — | Low |

---

## 4. GPUI: the decision, the verified APIs, and the glue we must write

### 4.1 Decision: why GPUI over Rune

The user decided this on 2026-12-19 ("more stable lib"). The research in 07 and this author's source check support the decision, with costs that the estimate now carries.

| | GPUI | Rune (previous target) |
|---|---|---|
| Age and use | Years in production under Zed; now also Delta and third-party apps **[07]** | Created 2026-10-22; no product known to ship on it |
| Releases | crates.io `gpui` / `gpui_platform` **0.3.0** (2026-12-09), release notes, migration guide, one-release deprecation window **[07]** | No tags or releases; pin a git rev of `dev` |
| Governance | Zed Industries maintains it and accepts PRs (issue or discussion first) **[07]** | No external PRs accepted |
| Licence | Apache-2.0 | MIT |
| API stability | **Pre-1.0.** README: "releases can include breaking API changes" **[V]**. `release_notes/breaking/` on main already holds **34** fragments, 316 commits after `v0.3.0` **[V: counted]** | Pre-release, heavy churn |
| What the framework gives this app | Windows, rendering, text, input, async executor, display hot-plug, layer-shell, AccessKit, deterministic test scheduler | All of that **plus** tray, overlay with click-through on every OS, single instance, prefs, credentials, bundler, updater with an electron-builder feed, `--snap`/`--tree` CLI |
| What we must add | Tray (`tray-icon`), click-through and no-activate FFI on Windows/macOS/X11, single instance, prefs, installers and updater (Velopack), snapshot binary | Almost nothing |

Honest trade: **less framework risk, more platform glue.** We swap "the framework may vanish or misbehave and we cannot fix it" for roughly 500–800 lines **[07 estimate]** of our own platform code (some of it `unsafe` FFI) plus two third-party subsystems (tray, updater) that GPUI's maintainers do not test against. The estimate rises from ≈56 to ≈68 engineer-days (§15). The risk that remains from GPUI itself is version churn, handled by an exact pin (§4.2).

**Rune as fallback.** Rune is no longer plan A or the first fallback. The first fallback for an overlay failure is F-B (§14): keep GPUI for the main window and draw the overlay with our own `winit` + `wgpu` window. Returning to Rune is considered only if one of these happens, and needs the user's decision (Q1):

1. S1 (Windows) or S2 (macOS) fails on GPUI **and** F-B is also not viable, while Rune's `App::overlay` passes the same slideshow criteria in a one-day check.
2. `tray-icon` cannot run inside GPUI's event loop on Windows or macOS (S5) and no other tray route works.
3. GPUI 0.3.0 has a blocking defect on a tier-1 OS whose fix exists only on main behind breaking changes we cannot absorb in the project's time frame.

If triggered, `00-migration-plan.rune-v1.md` is the plan to resume; `plodo-core`, `plodo-api`, `plodo-mock` and all contract tests carry over unchanged.

### 4.2 Dependency and pin policy

```toml
# presenter/Cargo.toml (workspace root)
[workspace.dependencies]
gpui          = "=0.3.0"
gpui_platform = { version = "=0.3.0", features = ["font-kit", "wayland", "x11"] }
```

- Exact pins for both crates, upgraded together (GPUI README: "Upgrade both crates together" **[07]**). `Cargo.lock` is committed. Feature names `font-kit`, `wayland`, `x11`, `runtime_shaders`, `test-support` are from `crates/gpui_platform/Cargo.toml` **[V]**; without `font-kit` text is invisible on macOS **[07]**.
- **Not** `gpui-kit` / `gpui-component`: it pins `gpui = "=0.3.0"` too **[07]**, so it would decide when we may upgrade, and the app needs only six control types with a custom look (§9.3). Its Apache-2.0 code may be read and borrowed from.
- **Not** a git rev of main: main has 34 breaking changes queued and moves daily.
- Upgrade rule: at most one GPUI upgrade during the project, on a branch, gated by the full test and snapshot suite. The next release is worth taking once if it ships before M4 ends, because it brings `Window::set_input_region` on X11, `Window::set_bounds`, and a Windows headless renderer (`release_notes/added/{x11-input-region,window-set-bounds,windows-headless-renderer}.md` on main **[V]**). Each of those removes glue of ours. After 2.0: upgrade quarterly.
- A nightly CI job builds against GPUI main and is allowed to fail; it exists to show how much the next upgrade will cost.
- Toolchain: GPUI states no MSRV and tracks latest stable Rust **[07]**. `presenter/rust-toolchain.toml` pins the stable release current at M0.
- Build requirements **[07]**: macOS full Xcode (Metal shader compiler) or the `runtime_shaders` feature; Windows MSVC Build Tools + Windows SDK (`fxc.exe`); Linux `build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1`.

### 4.3 App shell, tray, hide-to-tray, single instance

```rust
fn main() {
    velopack::VelopackApp::build().run();              // must be first; may exit or restart the process (Velopack docs)
    let Some(instance) = single_instance::acquire("io.plodo.presenter") else { return }; // told the first process to show
    let env = platform_env::choose();                  // Linux only: GNOME Wayland -> force X11 (§8)
    gpui_platform::application()                       // Linux: .with_windowing(WindowingRequest::Windowed(env))
        .with_quit_mode(QuitMode::Explicit)            // no window open != quit (tray app)
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            cx.set_activation_policy(ActivationPolicy::Accessory);   // macOS: no Dock icon (background.js:21)
            cx.text_system().add_fonts(fonts()).unwrap();
            gpui_tokio::init(cx);                      // vendored, §4.8
            let model = cx.new(|cx| AppModel::load(cx));
            let tray = tray::install(cx, instance);    // tray-icon; must be created here, on the main thread, after the loop started
            cx.observe_displays(move |ev, cx| on_display_event(ev, cx)).detach();
            main_window::open(cx, &model, Placement::Default);
        });
}
```

Verified names **[V]**: `gpui_platform::application()` (`gpui_platform.rs:16`), `Application::with_quit_mode` (`app.rs:296`), `QuitMode::Explicit` (`app.rs:538`), `App::set_activation_policy` (`app.rs:2370`), `App::observe_displays` (`app.rs:2010`), `TextSystem::add_fonts` (`text_system.rs:304`), `Application::with_windowing` (`app.rs:307`).

- **Tray.** GPUI has none (no `NSStatusItem`, `Shell_NotifyIcon` or StatusNotifier anywhere in `crates/`) **[07]**. Use `tray-icon` 0.28.0 with `default-features = false, features = ["ksni"]` on Linux (its default is `libappindicator`, which needs GTK; the `ksni` feature exists per the crates.io metadata, checked 2026-12-19). `TrayIconEvent::set_event_handler` and `MenuEvent::set_event_handler` push into an `async_channel`; one foreground `cx.spawn` loop turns events into model updates. Menu: Toggle plodo / Check for updates / `plodo v<version>` (disabled) / separator / Quit. Left click toggles, right click opens the menu (Electron behaviour). Whether `tray-icon` shares GPUI's Win32 message loop and AppKit run loop without conflict is **[S: S5]**.
- **Hide to tray.** GPUI 0.3.0 has no per-window hide: `Window` offers `remove_window`, `activate_window`, `minimize_window`; `App::hide` hides the whole macOS app, overlay included **[V: `window.rs:3039,7660,7670`, `app.rs:1835`]**. So "hide" = close the main window, "show" = open it again. This is clean in GPUI because all state lives in the `AppModel` entity, not in the window. `Window::on_window_should_close` (`window.rs:7905`) lets close proceed; `QuitMode::Explicit` keeps the process alive.
- **Tray-anchored placement.** On a tray click, compute the origin from the icon rect (macOS: centred under the icon + 4 px; Windows: centred above it; no rect: centre of the primary display) and pass it as `WindowOptions.window_bounds`. Because show = open, no `set_bounds` is needed. The rect comes from `tray-icon`'s click event on macOS/Windows **[07, S: S5]**; KSNI gives none.
- **Activation on macOS.** With the `Accessory` policy the app must call `cx.activate(true)` and `window.activate_window()` when the tray opens the window **[S: S5]**.
- **Single instance.** A module of about 60 lines on the `interprocess` crate (named pipe on Windows, Unix socket elsewhere): try to connect to `io.plodo.presenter`; if it answers, send `show` and exit; otherwise listen, and forward `show` into the same `async_channel` as the tray. Not the `single-instance` crate (G5).
- **Dialogs.** `window.prompt(PromptLevel::Info, message, detail, &["Sure", "No"], cx)` gives native message boxes (`platform.rs:3176`) **[V name; S behaviour with no window open]**.

### 4.4 Celebration overlay window

```rust
fn overlay_options(display: &Rc<dyn PlatformDisplay>, wayland: bool) -> WindowOptions {
    WindowOptions {
        kind: if wayland {
            WindowKind::LayerShell(LayerShellOptions {
                namespace: "plodo-celebration".into(),
                layer: Layer::Overlay,
                keyboard_interactivity: KeyboardInteractivity::None,
                ..Default::default()                    // anchor all edges, exclusive_zone -1: see S4
            })
        } else { WindowKind::PopUp },
        window_background: WindowBackgroundAppearance::Transparent,
        display_id: Some(display.id()),
        window_bounds: Some(WindowBounds::Windowed(display.bounds())),
        titlebar: None, focus: false, show: true,
        is_resizable: false, is_movable: false,
        inactive_frame_interval: None,                  // G7: else 30 fps for ever
        ..Default::default()
    }
}
// after open:  window.set_input_region(Some(&[]));    // Wayland: whole window passes input (v0.3.0)
//              overlay_platform::apply(window)?;       // Windows, macOS, X11: §4.5
```

What `WindowKind::PopUp` does per OS at `v0.3.0` **[V]**:

| OS | GPUI does | Missing for plodo |
|---|---|---|
| macOS | `NSPanel` with `NonactivatingPanel`; `setLevel: NSPopUpWindowLevel` (101); `CanJoinAllSpaces | FullScreenAuxiliary` (`gpui_platform_macos/src/window.rs:96,1078,1323-1329`) | Click-through (`setIgnoresMouseEvents:`); Electron used the `screen-saver` level (1000), so the level may need raising |
| Windows | `WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, style 0, plus `WS_EX_NOREDIRECTIONBITMAP` when DirectComposition is used; shown with `SW_SHOWNOACTIVATE` when `focus: false` (`gpui_platform_windows/src/window.rs:502,523,593`) | Click-through and `WS_EX_NOACTIVATE`. `WM_MOUSEACTIVATE` answers `MA_ACTIVATE` (`events.rs:97`), so without click-through a click would activate the overlay |
| X11 | override-redirect + `_NET_WM_WINDOW_TYPE_NOTIFICATION` (`x11/window.rs:518,628`) | Input region: `set_input_region` is a no-op on X11 in 0.3.0 (implemented on main, `x11/window.rs:1995`) |
| Wayland | PopUp is an ordinary toplevel **[07]**; use `LayerShell` instead. `set_input_region` works (`wayland/window.rs:2191`). Without `zwlr_layer_shell_v1` (GNOME) opening fails with `LayerShellNotSupportedError` (`wayland/window.rs:171`) | — on wlroots/KDE; GNOME: §8 |

Other verified facts: `Window::set_input_region` default impl is an empty function (`platform.rs:1483`), so it silently does nothing on macOS and Windows; default frame limits are `inactive 33.3 ms`, `low_power 33.3 ms`, `thermal 16.7 ms` (`platform.rs:3034-3036`); `gpui::Window` implements `HasWindowHandle` and `HasDisplayHandle` (`window.rs:8607,8613`), which is how `overlay_platform` reaches the native window.

Changing display, or reacting to hot-plug: close the overlay window and open a new one on the target display. `Window::set_bounds` exists on main only.

### 4.5 `overlay_platform`: the FFI module we own

One module in `plodo-app` (`src/overlay_platform/{mod,windows,macos,x11}.rs`), about 250 lines, the only place with `unsafe` window code. Interface:

```rust
pub struct Applied { pub click_through: bool, pub no_activate: bool, pub topmost: bool }
pub fn apply(window: &gpui::Window) -> anyhow::Result<Applied>;   // called once after open
pub fn reassert_topmost(window: &gpui::Window);                    // called on spawn, at most once per second
```

| OS | Handle | Calls | Read-back used by the degradation rule (§8) |
|---|---|---|---|
| Windows | `RawWindowHandle::Win32` → `HWND` | `SetWindowLongPtrW(GWL_EXSTYLE, ex | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)`, then `SetWindowPos(.., SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)`. Re-assert: `SetWindowPos(HWND_TOPMOST, .., SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE)`. Crate: `windows` | `GetWindowLongPtrW` shows the three bits. Transparency cannot be read back; S1 decides whether a pixel probe is needed |
| macOS | `RawWindowHandle::AppKit` → `NSView` → `[view window]` | `setIgnoresMouseEvents: YES`; if S2 shows level 101 is too low: `setLevel:` to the screen-saver level (1000, what Electron used). Re-assert: `orderFrontRegardless`. Crates: `objc2`, `objc2-app-kit` | `ignoresMouseEvents`, `level` |
| X11 | `RawWindowHandle::Xcb` → window id + connection | XShape: `shape_rectangles(SO::SET, SK::INPUT, .., &[])` (empty input region). Crate: `x11rb`. Removed when GPUI ships X11 `set_input_region` | Check that a compositing manager owns `_NET_WM_CM_S<n>`; without one a transparent window is opaque |
| Wayland | — | none: `LayerShell` + `set_input_region(Some(&[]))` | the `open_window` result |

**The main technical risk of the whole plan is the Windows row.** GPUI renders through a DirectComposition swap chain on a `WS_EX_NOREDIRECTIONBITMAP` window. Adding `WS_EX_LAYERED` to such a window is a known way to get a black or invisible window **[07: wails #6088, gpui-kit #4219]**. Order of attempts in S1:

1. The three ex-style bits as above.
2. `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` without `WS_EX_LAYERED` (may not pass clicks to other processes; one test settles it).
3. Start with `GPUI_DISABLE_DIRECT_COMPOSITION=1` (read at `gpui_platform_windows/src/platform.rs:255` **[V]**; the process sets it for itself before creating the app), then 1 again. Whether per-pixel transparency survives without DirectComposition is **[S]**.
4. F-B (§14): our own `winit` + `wgpu` overlay window.

`WM_NCHITTEST → HTTRANSPARENT` is not on the list (G4).

### 4.6 Displays

- `cx.displays() -> Vec<Rc<dyn PlatformDisplay>>`, `cx.primary_display()` (`app.rs:1850,1855`); `PlatformDisplay::{id, uuid, bounds}` (`platform.rs:687`) **[V]**. `cx.observe_displays(|DisplayEvent, &mut App|)` with `DisplayEvent::{Added(id), Removed(id), Changed{id, changes}}` (`app.rs:453-459,2010`); platform hooks exist for macOS, Windows and Linux, and it is a no-op on web **[V]**.
- Dropdown labels keep the Electron wording: `Primary (WxH)` and `External N: (WxH)` (`components/ScreenSelectionDropdown.vue`), from `bounds().size`. GPUI bounds are in logical pixels, which is what Electron showed, so the numbers should match 1.0.2 (§6.2 B15) **[S: confirm on a 150 % display in S5]**.
- Persist the chosen display as `uuid` (when `uuid()` succeeds) plus `bounds` as a second key; re-resolve at start and on every `DisplayEvent`. If the chosen display is `Removed`, move the overlay to primary and update the dropdown (implements the TODO at `common/UIService.js:11`).

### 4.7 Preferences and secrets

- Prefs: one JSON file `prefs.json` under the `directories` crate's config dir for `io.plodo.presenter` (`%APPDATA%`, `~/Library/Application Support`, `$XDG_CONFIG_HOME`), written atomically (temp file + rename) on a background task; `PLODO_PREFS_DIR` redirects it in tests. About 60 lines in `plodo-app/src/persist.rs`.
- Keys: `celebrate: bool`, `display: {uuid, bounds}`, `session: {id, options:[{id, count}]}`.
- JWT: `cx.write_credentials(url, username, password)`, `read_credentials(url)`, `delete_credentials(url)` (`app.rs:2161-2194`) **[V names]**, keyed by `plodo://session/<id>`. Their Linux backend and behaviour without Secret Service are **[S: S5]**; if unsuitable, the `keyring` crate (4.2.0). If no store is available, keep the token in memory only and accept that the session cannot be resumed after restart (§6.2 B13).

### 4.8 Async: GPUI executor plus a tokio runtime

GPUI has its own executor: `cx.spawn` (foreground, UI thread), `cx.background_spawn` / `cx.background_executor()` (thread pool), timers via `BackgroundExecutor::timer` (`executor.rs:200`). It does not provide tokio, and `reqwest` needs tokio. `gpui_tokio` is not published (`publish = false`, stayed in the Zed repo) **[07]**.

Design:

- Vendor the ~60-line `gpui_tokio` (Apache-2.0; `zed/crates/gpui_tokio/src/gpui_tokio.rs` **[07]**) as `plodo-app/src/gpui_tokio.rs` with its licence header: a 2-worker tokio runtime held in a GPUI `Global`, and `Tokio::spawn(cx, fut)` returning a GPUI `Task` that cancels the tokio task when dropped.
- `plodo-api` stays GPUI-free. It exposes `async fn create_session`, `async fn delete_session`, and `fn stream(..) -> impl Stream<Item = StreamEvent>` with the reconnect loop inside.
- `plodo-app/src/net.rs` runs those on tokio and sends `NetEvent`s through an `async_channel` (runtime-agnostic). One foreground task owns the receiving end:

```rust
cx.spawn(async move |cx| {
    while let Ok(ev) = rx.recv().await {
        model.update(cx, |m, cx| { m.apply(ev); cx.notify(); })?;   // exact closure shapes: compile in S7
    }
    anyhow::Ok(())
}).detach();
```

- Tests never touch tokio or the network: they feed the same channel by hand. Real I/O inside `#[gpui::test]` trips "parking forbidden" **[07]**.

### 4.9 Installers and auto-update (summary; detail in §11)

GPUI provides nothing here; Zed uses its own scripts and update server **[07]**. Choice: **Velopack** (`vpk` CLI + `velopack` crate): Windows `Setup.exe` and portable zip, macOS `.pkg` and `.app`, Linux AppImage, delta packages, and an `UpdateManager` that reads a static feed from any HTTP location. Signing hooks fit what plodo already has: `--signTemplate "AzureSignTool.exe sign … {{file}}"` on Windows, `--signAppIdentity` / `--signInstallIdentity` / `--notaryProfile` on macOS (Velopack docs, read 2026-12-19). `vpk` needs the .NET 8 SDK on the build machine; this repo's CI needs .NET for `api/` anyway. Stable crate 1.2.161 (2026-09-29); 1.3.x is pre-release **[07 + crates.io]**.

Alternative kept as fallback: `cargo-packager` + `cargo-packager-updater` (NSIS/WiX, dmg, deb, AppImage; signed JSON feed). Its last release is 0.11.8 from 2025-11-27, so it looks dormant; that is why it is not plan A.

What Rune's updater had and Velopack lacks: a reader for electron-builder's `latest.yml`, and Ed25519-signed manifests. The first is solved from the other side (§11.4 still generates `latest.yml` for the website and for 1.0.2's updater). The second is a real reduction: update integrity rests on HTTPS to GitHub, the checksums in Velopack's feed, and OS code signing of the binaries (R5).

### 4.10 Testing support in GPUI

- `#[gpui::test]` with the `test-support` feature; `TestAppContext`, `VisualTestContext` with `simulate_click`, `simulate_keystrokes`; deterministic scheduler with `run_until_parked` and `advance_clock` (`app/test_context.rs:629,651`, `app/test_app.rs:202,404,448`) **[V names]**.
- Real pixels without a display server: `HeadlessAppContext` + `capture_screenshot` on Linux (wgpu) and macOS (Metal) (G6). Windows gets this on main only.
- `VisualTestPlatform` is macOS-only (`platform/visual_test.rs:1`) **[V]**; not used.
- No CLI snapshot/tree tooling exists. We build `plodo-snap` (§10.3).

---

## 5. Target architecture

### 5.1 Workspace layout

```
presenter/
  Cargo.toml                 workspace; gpui/gpui_platform "=0.3.0"; rust-toolchain.toml
  crates/
    plodo-core/              no GPUI, no network. Pure logic, 100 % unit-testable.
      src/session.rs         Session, VoteOption, state machine (§5.3), count formatting
      src/stats.rs           rate/trend/sparkline ring buffer
      src/particles.rs       closed-form particle model (§7.2), spawn RNG, culling
      src/backoff.rs         1→64 s doubling
      src/jwt.rs             unverified claim decode (exp, session_id, role)
      src/emoji.rs           palette of 8, codepoint → asset id
    plodo-api/               wire contract. reqwest + eventsource-stream + serde. No GPUI.
      src/rest.rs            create_session, delete_session, ProblemDetails
      src/stream.rs          SSE connect, event mapping, reconnect loop
      src/config.rs          endpoints per profile, env overrides
      tests/contract.rs      against the mock server
    plodo-mock/              axum mock of api/ (REST + SSE) used by tests and local runs
    plodo-ui/                GPUI views, theme tokens, hand-rolled components; depends on plodo-core only
      src/theme.rs           design tokens (§9.1)
      src/components/        tabs, button, select, dropdown, switch, tooltip, stat_card, sparkline, pill, emoji
      src/screens/           setup, session, settings
      src/overlay.rs         celebration view: one canvas + frame requests (§7.3)
      assets/                Quicksand + Courier Prime TTFs, Twemoji SVG/PNG, logo, communication.svg, icons
    plodo-app/               binary. main(), windows, tray, net, prefs, updater, platform glue
      src/main.rs
      src/model.rs           AppModel entity; applies plodo-core effects
      src/net.rs             tokio side + async_channel bridge
      src/gpui_tokio.rs      vendored from zed (Apache-2.0)
      src/tray.rs            tray-icon + event bridge
      src/single_instance.rs local socket
      src/overlay_platform/  mod.rs, windows.rs, macos.rs, x11.rs (§4.5)
      src/platform_env.rs    Linux: Wayland / X11 choice (§8)
      src/persist.rs         prefs file + credentials
      src/update.rs          Velopack integration
      tests/                 #[gpui::test] flows
    plodo-snap/              dev-only binary: renders named scenes to PNG (§10.3)
  snapshots/                 reference and golden PNGs
  spikes/                    throwaway binaries for M0
```

Dependency rule: `plodo-core` ← `plodo-api`, `plodo-ui` ← `plodo-app`. `plodo-ui` never imports `plodo-api`; views emit intents (`Intent::CreateSession(..)`, …) through a callback held by the model, so UI tests need no network. GPUI is used by three crates (`plodo-ui`, `plodo-app`, `plodo-snap`); everything that defines behaviour (state machine, stats, physics, wire contract) has no GPUI dependency and survives a framework change.

### 5.2 State

GPUI keeps state in entities; windows are views that observe them. Entities are shared by every window of the one `App`, so the main window and the overlay need no IPC (this replaces the Vuex store + `vuex-electron`).

```rust
struct AppModel {                    // Entity<AppModel>, lives as long as the process
    route: Route,                    // Setup | Session | Settings
    setup: SetupDraft,               // up to 3 chosen emoji, open dropdown index
    machine: SessionMachine,         // plodo-core: session, stream state, pending (Creating | Ending)
    celebrate: bool,
    displays: Vec<DisplayChoice>, chosen_display: DisplayKey,
    overlay_status: OverlayStatus,   // Ok | Unavailable(reason)
    notice: Option<Notice>,          // user-visible error line (new; Electron showed none)
    update: UpdateUi,
    main_window: Option<WindowHandle<MainView>>,     // None while hidden to tray
    overlay_window: Option<WindowHandle<OverlayView>>,
}
struct Celebration {                 // Entity<Celebration>, observed by OverlayView
    particles: Vec<Particle>, epoch: Instant, size: Size<Pixels>, rng: SmallRng,
}
```

Views (`MainView`, `OverlayView`) implement `Render`, hold the entity handles, and call `cx.observe(&model, |_, _, cx| cx.notify())`. Per-option sample history (§9.4) lives in `machine`, not in a view, so it survives the window being closed to the tray.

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

Pure function `step(&mut SessionMachine, Event) -> Vec<Effect>`; effects are `Net(Intent)`, `Persist`, `Overlay(Show|Hide|Spawn)`. `AppModel::apply` runs the effects; the function itself has no GPUI types.

### 5.4 Data path for one vote

SSE `event: vote`, `data: <emoji>` → tokio task in `net.rs` → `async_channel` → the foreground loop of §4.8 → `model.update(cx, |m, cx| m.apply(NetEvent::Vote(emoji)))`, which records the vote (unknown emoji: ignored, see B1) and, if `celebrate` is on and the overlay window exists, calls `celebration.update(cx, |c, cx| { c.spawn(&emoji); cx.notify(); })`. `notify` makes the overlay window render; its canvas then keeps requesting frames while particles are alive (§7.3).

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
- `Program.cs:91` maps the stream with `app.MapServerSentEvents("/session-stream", …)` on a `WebApplication`, which is endpoint routing. Endpoint routing does not move the matched prefix into PathBase, so PathBase stays empty and the condition is false. The pre-net8 `Startup.cs:109` made the same call on an `IApplicationBuilder`, where the library branches the pipeline with `Map` and PathBase does become `/session-stream` (review round 1, finding 2; the library internals were not re-read here, so this is **[S]**: proven on day 1 of S7 by sending header-only and query-only requests to each deployed host).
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
| B15 | Display sizes shown in DIPs by Electron | **Preserve** | `PlatformDisplay::bounds()` is in logical pixels, the same unit; confirm on a scaled display in S5 |
| B16 | Reconnect backoff 1,2,4…64 s, reset on open (`ApiService.js:106-115,139`) | **Preserve** | Same sequence, plus ±10 % jitter |
| B17 | Tray click before the window exists throws (`MainAppWindow.js:23`) | **Fix** | Not possible by construction |
| B18 | Updater menu item stays disabled after error / "No" (`Updater.js:9-12,27-28`) | **Fix** | Menu rebuilt from update state via `TrayIcon::set_menu` |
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
8. Set `KeepaliveMode = ServerSentEventsKeepaliveMode.Always` (with a 15–30 s interval) in `AddServerSentEvents`. The library's default mode only sends keep-alives behind ANCM/IIS; in a container nothing is sent between votes, and Azure App Service's front end drops idle connections after roughly 4 minutes (review finding 5; measured in S7).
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

### 7.3 Rendering in GPUI

Chosen technique **[S, spike S3]**: the overlay view is one full-window `canvas`. Its paint closure computes every live particle's pose from the clock and paints one image per particle. There is no element per particle, no layout, and no per-frame state change.

```rust
impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let celebration = self.celebration.clone();
        let atlas = self.atlas.clone();                       // emoji -> Arc<RenderImage>, decoded once
        canvas(|_, _, _| (), move |bounds, _, window, cx| {
            let t = celebration.read(cx).now();               // seconds since epoch; a Clock trait in tests
            let mut alive = false;
            for p in &celebration.read(cx).particles {
                let Some(pose) = plodo_core::particles::pose(p, t) else { continue };
                alive = true;
                let side = px(72.0 * pose.s);
                let rect = Bounds::centered_at(point(px(pose.x), px(pose.y)), size(side, side));
                let _ = window.paint_image(rect, rect, Corners::default(), atlas[p.emoji].clone(), 0, false);
            }
            if alive { window.request_animation_frame(); }    // nothing is requested when empty: idle = zero frames
        }).size_full()
    }
}
```

API basis **[V]**: `canvas(prepaint, paint)` (`elements/canvas.rs`), `Window::paint_image` (`window.rs:5917`, signature in G3), `Window::request_animation_frame` (`window.rs:3389`), `RenderImage::new(frames)` holding **BGRA** frames (`assets.rs:42,61`). Scale is the size of the destination rect; rotation and alpha are not needed (§7.1).

- Culling: dead particles are removed from `Celebration.particles` when the next vote arrives and by a one-shot timer set to the latest possible death time, so the list is empty soon after the last particle leaves, and the cap of 400 (B7) is enforced at spawn.
- Sprite bitmaps: decode the bundled 144×144 PNGs with the `image` crate at startup, swap RGBA→BGRA, wrap each in `Arc<RenderImage>`.
- Frame pacing: `inactive_frame_interval: None` on the overlay window (G7).

Spike S3 must answer: (a) does `request_animation_frame` from a never-active, click-through window give display-rate frames on each OS, including when another app is full-screen on that display, and are **zero** frames drawn when the list is empty (count paint calls); (b) cost with 100 and 400 particles at 4K on integrated graphics (target: no dropped frames at 60 Hz; a 4K transparent surface is composited every frame); (c) quality of a 144 px sprite drawn at 72 pt down to 7 pt (whether GPUI's sprite atlas is mip-mapped was not checked; if small sizes shimmer, add a second 48 px sprite per emoji and pick by size); (d) the no-GPU case of §8.1.

Fallbacks, in order: (1) one absolutely positioned `img()` child per particle, re-rendered each frame (simple, more per-frame work); (2) F-B: the overlay as our own `winit` + `wgpu` window drawing instanced quads (§14).

### 7.4 Emoji rendering (Twemoji replacement)

Constraint: the look must stay Twemoji (the screenshots show Twemoji hearts and thumbs), must work offline, and must not depend on the OS emoji font (Segoe UI Emoji / Apple Color Emoji / Noto would each look different).

Decision: **bundle Twemoji assets for the 8 palette emoji** and never fetch at runtime.

| Use | Asset | GPUI API |
|---|---|---|
| Overlay particles | PNG rasterised at build time to 144×144 (2×) from the Twemoji SVG, embedded with `include_bytes!`, decoded once into `Arc<RenderImage>` | `Window::paint_image` in the canvas |
| Main window (option buttons 30 px, counter cards 3× ≈ 44 px, dropdown items) | Twemoji SVG through the `AssetSource`; `img()` renders full-colour SVG with resvg (`elements/img.rs:224-227,613-662` **[V: svg is a handled format]**; `svg()` is monochrome-tinted and is for icons only) | `img("emoji/1f600.svg")`; fallback: the same PNG |
| Settings copy emoji (💪 ⭐ ❤) | same SVG route | same |

- Asset source: the maintained community fork `jdecked/twemoji` (the original `twitter/twemoji` is no longer maintained) **[U: confirm the fork and tag when vendoring]**. Files by codepoint without U+FE0F: `1f600`, `1f621`, `2764`, `1f44d`, `1f44e`, `2615`, `1f4a9`, `1f985`, plus `1f4aa`, `2b50`.
- Licence: Twemoji graphics are CC-BY 4.0. Add attribution to the Settings/About text and to `THIRD_PARTY_NOTICES.md`.
- Colour-emoji **text** works in GPUI through the platform text systems (CoreText, DirectWrite, cosmic-text) **[07]**, but depends on the OS font and is **not** used for product emoji, for the consistency reason above.
- Unknown emoji never need rendering (B1/B20), so no general emoji coverage is required.

---

## 8. Platform matrix and fallbacks

Tier 1 = release-blocking, tier 2 = best effort with documented limits. "Slideshow" = overlay visible above PowerPoint/Keynote/Google Slides in presentation mode, which is the product's core scenario and is **not** covered by any mapping doc; it is a first-class spike item.

| Capability | Windows 10/11 (tier 1) | macOS 13+ (tier 1) | Linux X11 (tier 2) | Linux Wayland wlroots/KDE (tier 2) | Linux GNOME Wayland (tier 2, limited) |
|---|---|---|---|---|---|
| Overlay window | `PopUp`: topmost tool window | `PopUp`: non-activating `NSPanel`, level 101 | `PopUp`: override-redirect | `LayerShell`, `Layer::Overlay` | **no layer-shell in Mutter.** The whole app runs on X11 through XWayland: override-redirect `PopUp` |
| Click-through | **our FFI** (`WS_EX_LAYERED | WS_EX_TRANSPARENT`) **[S: S1, DirectComposition risk]** | **our FFI** (`setIgnoresMouseEvents:`) **[S: S2]** | **our FFI** (XShape input region) until GPUI's next release | GPUI `set_input_region(Some(&[]))` | as X11 |
| No focus steal | `SW_SHOWNOACTIVATE` by GPUI + **our** `WS_EX_NOACTIVATE` | GPUI (`NonactivatingPanel`) | override-redirect takes no focus | `KeyboardInteractivity::None` | as X11 |
| Transparency | GPUI `Transparent` on a DirectComposition swap chain | GPUI `Transparent` | needs a compositing manager; without one → **do not show** the overlay, show notice | yes | yes via XWayland **[S]** |
| Above full-screen slideshow **[S]** | `WS_EX_TOPMOST`; PowerPoint's show window is topmost too, so re-assert (R18); exclusive full-screen cannot be overlaid | level 101 + `FullScreenAuxiliary`; raise to 1000 by FFI if Keynote in its own Space covers it | WM dependent; override-redirect is usually on top | overlay layer is above full-screen surfaces | usually on top; verify |
| Per-display placement | `display_id` + display bounds | same | same | `display_id` selects the `wl_output` **[07]** | **[S: S4]** XWayland placement by bounds; if unreliable: overlay on the primary output only, picker disabled with an explanation |
| Display hot-plug | `observe_displays` | same | same | same | same |
| Fractional scaling | per-monitor DPI (GPUI) | backing scale | X resources DPI | fractional-scale protocol | XWayland: may be blurry at fractional scales (accepted, tier 2) |
| Visible in screen share | yes **[S]** | yes **[S]** | yes | portal-dependent | portal-dependent |
| Tray (`tray-icon`) | `Shell_NotifyIcon` | `NSStatusItem` | StatusNotifierItem via `ksni`, if a host runs | SNI (KDE, waybar) | needs the AppIndicator extension |
| Tray-anchored window | icon rect **[S]** | icon rect **[S]** | centre on primary | compositor places the window | centre on primary |
| No-tray fallback | n/a | n/a | When no StatusNotifier host is registered on the session bus (checked through `ksni`/D-Bus at start): closing the window quits after confirmation, and Toggle/Update/Quit move into the Settings screen | same | same |
| Single instance | named pipe | Unix socket | Unix socket in `$XDG_RUNTIME_DIR` | same | same |
| Secrets | Credential Manager | Keychain | Secret Service if present, else memory-only | same | same |
| Global shortcuts | not used | not used | not used | not used | not used |
| Packaging | Velopack `Setup.exe` (per-user) + portable zip | notarized `.dmg` (first install) + Velopack feed (updates); universal binary if `lipo` passes S6a, else per architecture | AppImage (Velopack), `.deb` (`cargo-deb`), `.tar.gz` | same | same |
| Auto-update | Velopack | Velopack | AppImage via Velopack; `.deb` users notified only | same | same |

**Choosing Wayland or X11 on Linux** (`platform_env::choose`, before the app starts): read `GraphicalEnvironment::detect()` (`platform.rs:320-328` **[V]**). If `wayland_display` is set and `current_desktop` contains `GNOME` (case-insensitive; also `Unity`, `Pantheon`, i.e. Mutter-based), clear `wayland_display` and start with `Application::with_windowing(WindowingRequest::Windowed(env))`, so GPUI connects to X11 only. On other Wayland desktops start on Wayland; if opening the `LayerShell` window returns `LayerShellNotSupportedError`, set `overlay_status = Unavailable("this desktop has no overlay support; start plodo with PLODO_FORCE_X11=1")`. `PLODO_FORCE_X11=1` and `PLODO_FORCE_WAYLAND=1` override the choice. GPUI itself never falls back from Wayland to X11 **[07]**. All of this is **[S: S4]**.

**Overlay degradation rule, all platforms.** GPUI has no capability report, so the rule is ours: after opening the overlay window, `overlay_platform::apply` must return `click_through && no_activate && topmost` (read back from the OS where the table in §4.5 says it can be), the X11 compositing check must pass, and on Wayland the layer-shell window must have opened. If any step fails: close the overlay window at once, set `overlay_status = Unavailable(reason)`, and show the reason next to the "Show celebration" switch. An opaque or click-blocking full-screen window over a live presentation is the worst possible failure and must be impossible. S1 additionally decides whether the Windows build needs a one-off pixel probe (capture one pixel of the overlay area after the first frame) to catch the black-window case, since ex-style read-back cannot see it.

### 8.1 Machines without a usable GPU

Presenters do run plodo inside VMs, over RDP/VDI, and on laptops whose GPU driver is blocked; the release process itself tests on VMs (M7). **GPUI has no CPU painter**; it always renders through a GPU API, so "no GPU" means a software implementation of that API.

| OS | Software path | Status |
|---|---|---|
| Windows | Direct3D 11 on WARP. GPUI has code paths for software adapters (`DXGI_ADAPTER_FLAG_SOFTWARE`) **[07]** | **[S: S3]** |
| Linux | wgpu on lavapipe (Vulkan) or llvmpipe (GL); `wgpu::Backends::all()` **[07]** | **[S: S3]**; slow at 4K is expected |
| macOS | Metal is always present, also in VMs (paravirtual GPU) | no action |

| Case | Decided behaviour (thresholds fixed in S3) |
|---|---|
| App cannot create a renderer at all | Must not crash silently: catch the window-open error, show a native message box "plodo needs Direct3D 11 / Vulkan or OpenGL", exit. **[S: how GPUI reports this]** |
| Main window on a software adapter | Expected fine (382×674, mostly idle); no change |
| Overlay on a software adapter, ≤1080p | Particle cap lowered to 100 |
| Overlay on a software adapter, 1440p–4K | Measured in S3. If a frame costs more than 12 ms with 50 particles: overlay disabled with the notice "Celebration needs graphics acceleration on this display", switch shown but inert |
| GPU device lost mid-session (driver reset, RDP attach) | GPUI's recovery behaviour is **[S]**. Decided: on any render error or a display event, close the overlay and reopen it only if the degradation rule (§8) still passes |

Detection: a timing probe over the first 30 painted overlay frames (our own measurement in the canvas paint closure). If GPUI exposes the adapter name, use that too **[S]**.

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

**Disagreements with 06, to be settled by measurement in spike S8:**

1. *Root font size.* 06 §3.2 converts `rem` with a 16 px root. Bulma applies `$body-size` to `html`, and `plodo.scss:73` sets it to `11pt`, so 1rem = **14.667 px**. The screenshot supports 14.667: the "Start session" button (`is-large`: font 1.5rem, height 2.25em) measures ≈49 px high in `start-session.png` (1.5 × 14.667 × 2.25 = 49.5; with a 16 px root it would be 54). This plan uses 14.667; all px values in 06's tables that derive from `rem` must be scaled by 0.917.
2. *Switch shape.* 06 §6.3 reads the SCSS as a 4 px-radius track and square thumb. `playing-session.png` shows a fully rounded track and a round thumb (Buefy's `rounded` prop defaults to true). The port follows the screenshot.
3. *Card radius.* 06 §6.5 says 4 px; the screenshot shows near-square corners. Measure in S8; default 0–2 px.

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
| `font.family` | Quicksand 400 and 700 only (Google Fonts import, `plodo.scss:5`). Session id and session tag: CSS `monospace` with no face named, which Chromium on Windows resolves to a Courier-style slab serif — that is what `playing-session.png` shows. For fidelity the port bundles **Courier Prime Bold/Regular** (OFL) and uses it on every OS, so the id looks the same everywhere and close to the reference. (IBM Plex Mono was an earlier choice and is rejected: visibly different letterforms.) Compare against Cousine in S8 and keep whichever is closer | |
| `font.size` | body 14.67, line-height 1.5; `.title` / `.title.is-3` 2rem = 29.3 (weight 600 → rendered with the 700 face, line-height 1.125, `#363636` unless coloured); `.subtitle` 1.25rem = 18.3 (`#4A4A4A`); `.title.is-5` 1.25rem; `.heading` (RATE/TOTAL) ≈11 px uppercase, letter-spacing 1 px (06 could not verify the exact rule — measure); tag and footnote 0.75rem = 11; session tag and `/m` unit 0.7rem = 10.3; large button 1.5rem = 22 (06 says 1.25rem for "Start session" — measure) | Bulma + `SmileyCounter.vue` style |
| `space` | section padding 1rem = 14.67; card content padding 1rem; card gap 0.8rem = 11.7; footer padding 0.5rem 1rem; tabs top padding 1rem | `plodo.scss:65-68`, component styles |
| `radius` | controls, tags, dropdown menu 4; cards: measure (disagreement 3); pill buttons and switch fully rounded | Bulma 0.7.5 `$radius` |
| `control` | height 2.25em, border 1 px, padding `calc(0.375em − 1px) calc(0.625em − 1px)`; hover border `#B5B5B5`; disabled opacity 0.5 | 06 §5, §6.1 |
| `shadow.menu` | `0 2px 3px rgba(10,10,10,.1), 0 0 0 1px rgba(10,10,10,.1)` | Bulma dropdown |
| `shadow.card` | `0 0.5em 1em -0.125em rgba(27,20,100,0.10), 0 0 0 1px rgba(27,20,100,0.02)` | `plodo.scss:70` |
| `border.tab` | 1 px `#DBDBDB` bottom line; tab padding 0.5em 1em, text `#4A4A4A`; active tab 1 px `#2E3192` underline + `#2E3192` text | Bulma tabs |
| `motion` | Bulma `$speed` 86 ms ease-out on controls; switch thumb slide (Buefy `$speed-slow`, value unverified in 06 — use ≈150 ms ease-out and compare with `demo-recording.gif`); no other UI animation exists | 06 §6.3, §9.3 |

### 9.2 GPUI theme mapping

- A local `plodo_ui::theme::Theme` const struct holds the tokens above; views read it directly (`div().bg(T.primary).text_color(T.on_primary)`). No GPUI default palette and no gpui-kit theme is involved.
- Units: call `window.set_rem_size(px(14.667))` (`window.rs:3845` **[V]**) on the main window so GPUI's `rems()` equal Bulma's rem; `em`-based control sizes are computed from the control's font size in the component code.
- Fonts: embed `Quicksand-Regular.ttf`, `Quicksand-Bold.ttf`, `CourierPrime-Regular.ttf`, `CourierPrime-Bold.ttf` (all OFL) with `cx.text_system().add_fonts(..)` at startup. No web font fetch. Weight 600 in the CSS is drawn with the 700 face, as Chromium did (Quicksand was loaded with 400 and 700 only).
- Shadows: `BoxShadow { color, offset, blur_radius, spread_radius }` (`style.rs:349` **[V]**) covers `shadow.card` (negative spread) and `shadow.menu`; inset shadows are not needed.
- Colour scheme: light only; the app ignores the OS dark setting (the Electron app had no dark mode).
- Text rendering differs from Chromium and **between OSes**: GPUI uses CoreText on macOS, DirectWrite on Windows and cosmic-text on Linux **[07]**. Sub-pixel differences from the reference screenshots are accepted (§10.3 thresholds), and goldens are per renderer (Linux golden in CI).

### 9.3 Component inventory

| Component | Seen in | Spec | GPUI build (all hand-rolled, §4.2) |
|---|---|---|---|
| Tab bar | both screens | centred; "Session" (bullhorn icon) and "Settings" (cog); active = primary text + underline; optional session-id tag (mono, 0.7rem, grey bg) beside "Session"; whole bar is a window-drag region (`TabMenu.vue`: `-webkit-app-region: drag`) | `div().flex()` row of two tab buttons; macOS: the bar is the drag region via `.window_control_area(WindowControlArea::Drag)` (`elements/div.rs:1303` **[V name; S on macOS]**); Windows/Linux have an OS caption |
| Pill button, success, large | "Start session" | rounded, `#22D56D` fill, white text + play icon, disabled at 50 % opacity when no option chosen | `div().rounded_full().bg(T.success)` + icon + label; hover/active/disabled styles by hand |
| Pill button, secondary | "End session" | rounded, `#2E3192` fill (`is-secondary`), white text + sign-out icon, normal size | same component, different tokens |
| Outlined button, secondary | "Open issue" (Settings) | white, 1 px `#2E3192` border and text, external-link icon | same component, outlined variant |
| Plain square button, large | option slots, reset | white, 1 px `#DBDBDB` border, radius 4, ≈70×49. The template's `is-outline` class is a typo for `is-outlined` and does nothing (06 §6.1) — reproduce the plain look. Content = emoji (30 px), `?` icon (`#D1CEF5`) or undo icon (secondary) | `div().border_1().border_color(T.border).rounded(px(4.))` |
| Dropdown (option picker) | empty option slot | min-width 12rem, white, radius 4, `shadow.menu`, padding 0.5rem 0, 4 px below trigger; one remaining emoji per row; hover row `#F5F5F5` (visible in `client-app/src/assets/artwork/screenshot-setup.png`) | hand-built: `deferred(anchored().child(menu))` under the trigger (`elements/anchored.rs`, `deferred.rs` **[V]**); click-outside and Escape close it; arrow keys move |
| Select (display picker) | Session, Settings | native-looking select, 1 px border, radius 4, chevron in secondary colour, label `Primary (2560x1440)` | the same dropdown component with a text trigger and chevron (there is no native select in GPUI) |
| Switch | "Show celebration" | Buefy switch `is-small`: track 2.75em × 1.575em, padding 0.2em, fully rounded (disagreement 2), `#1B1464` on / `#B5B5B5` off, thumb `#F5F5F5` 1.175em; focus glow `0 0 0.5em rgba(27,20,100,.8)` | hand-built: track `div` + thumb `div`; thumb slide with `.with_animation(id, Animation::new(150 ms), ..)` **[07]**; snaps when `cx.reduce_motion()` |
| Button group | session id row | three joined buttons sharing borders: id (mono, bold, `#2E3192`), copy icon (secondary), external-link icon (grey `#7A7A7A`) | `div().flex()` with shared borders |
| Stat card | Session | white, shadow, padding 1rem; left: emoji 3×; then two centred columns "RATE" (value + `/m` unit, optional ▲ success / ▼ danger arrow) and "TOTAL"; right: 150 px sparkline | `div().flex()` + §9.4 |
| Sparkline | stat card | 150 px wide, 2 px stroke, horizontal gradient `#2E3192` → `#FFFFFF` left-to-right per `SmileyCounter.vue:40-48` (visible result in the screenshot: faint at left, solid at right — match the screenshot, not the prop order, in S8), 60 points, smoothing radius 100 gives the stepped look | `canvas` painting a `PathBuilder::stroke(px(2.))` path with `window.paint_path(path, linear_gradient(..))` (`path_builder.rs:126`, `color.rs:865` **[V names]**; gradient on a stroked path **[S: S8]**); fallback: draw the line into an RGBA buffer on the CPU and show it as an image |
| Status pill | footer right | tag 11 px, radius 4, success fill, white text; with add-on: grey-lighter square containing a primary undo icon | `div().flex()` |
| Footer | both | `#F5F5F5` band, padding 0.5rem 1rem, logo 50 px wide at left, pill at right. Logo source of truth: `artwork/logo/SVG/plodo-logo.svg` (viewBox 363.58×119.34; `#1B1464`, `#2E3192`, `#B3B3B3`), not the PNG | `div().flex()` + `img()` of the logo SVG |
| Icons | throughout | Font Awesome 5 solid: bullhorn, cog, play, undo, copy, external-link-alt, sign-out-alt, tv, asterisk, angle-up, angle-down, question; regular: heart (`main.js:12-50`) | embed the 13 SVGs in the `AssetSource`; `svg().path(..).text_color(..)` tints them (FA Free icons are CC-BY 4.0: attribute) |
| Illustration | Setup | `assets/artwork/icons/communication.svg` (viewBox 256×145.5, 8 flat colours, 0.25-unit strokes, opacity layers), drawn at 80 % of content width | `img()` of the SVG (resvg handles opacity layers and thin strokes **[S: S8]**); fallback pre-rasterised PNG at 2× |
| Emoji | everywhere | Twemoji (§7.4) |  |
| Native dialogs | updater | message box with OK / Sure / No | `window.prompt(PromptLevel::Info, ..)` |

### 9.4 Counter semantics (defines what the card shows)

Original (`SmileyCounter.vue:100-128` **[V]**), once per animation frame:

- `currentRate` = `count` of the newest sample minus `count` of the oldest sample among samples of the last 60 s (`:101-107`): votes received in the last minute.
- `trend` = `changeRate` of the newest minus the oldest sample of the last 5 s (`:109-114`): how the rate moved in 5 s. Arrow up if > 0, down if < 0, none if 0.
- push `{count, timestamp, changeRate: currentRate}` (`:116-120`).
- `spData` = every second sample of the last 60 s, mapped to **`changeRate`** (`:122-125`). The sparkline plots the **rate**, not the cumulative count. At 60 Hz that is about 1800 points; the 60 zeros at `:69-71` are only the initial value before the first frame.

Consequences that the port must reproduce: during the first minute of a session the rate equals the total, so the line climbs in steps exactly like the total (this is what `playing-session.png` shows: 6/6, 14/14, 2/2). After the first minute the line **falls** as old votes leave the 60 s window, and decays to zero when voting stops. A cumulative line would never fall; an earlier draft of this plan got this wrong.

Port (`plodo-core::stats`), per option:

- Ring buffer of 120 samples `(t, count, rate)` taken at **2 Hz** by a foreground task looping on `cx.background_executor().timer(500 ms)`, plus one extra sample immediately on each vote so the step edge is sharp. 120 points across 150 px is below one point per pixel-and-a-quarter, enough for the stepped look; S8 compares 120 against 240 points on the reference and keeps the lower count that is indistinguishable.
- `rate(t)` = `count(t) − count(t − 60 s)` (0 before the session's first sample). `trend` = `rate(t) − rate(t − 5 s)`.
- Sparkline = `rate` of every sample in the last 60 s, y-scaled to the window's max (vuetrend auto-scales to the data range), zero-padded on the left until 60 s of history exist.
- Sampling runs while a session is active, whether or not the window is visible (deliberate change B21). With no votes the samples are identical and the view does not re-render (compare before commit), so the idle window still draws zero frames (the model calls `cx.notify()` only when a sample differs from the previous one).

Golden tests (unit, no UI): (1) "first minute": votes at t = 5, 10, 20 s → line equals the running total at every sample; (2) "voting stopped": 10 votes in the first 10 s, none after → line holds 10 until t = 65–70 s, steps down to 0 by t = 70 s, stays 0; (3) trend arrow up during a burst, down while the window drains, none when flat; (4) buffer never exceeds its capacity after 10 minutes of simulated time.

### 9.5 Screen-by-screen layout

Common shell (`views/MainLayout.vue`): column, full height, `color.bg`; tab bar (top padding 1rem); scrollable content section (padding 1rem); footer (padding 0.5rem 1rem) with logo left and pill right.

Title bar: Electron used `frame: true` + `titleBarStyle: "hidden"`, i.e. inset traffic lights on macOS and a normal caption on Windows. Port: macOS `TitlebarOptions { appears_transparent: true, traffic_light_position: Some(..), .. }` (`platform.rs:3059-3062` **[V]**) with the traffic lights inset over the tab bar (drag region = tab bar), content 400×715; Windows and Linux: standard OS-decorated window titled "plodo", `is_resizable: false`, content 382×674 (exact outer size per OS settled in S8). The size is fixed (the Electron window was resizable in principle; nothing in the layout uses it — a deliberate simplification, Q7).

1. **Setup** (`start-session.png`): illustration (80 % width, centred) → title "Welcome to plodo" (`title is-3`: 2rem ≈ 29 px, Quicksand Bold, `#2E3192`, centred, 1rem padding above and below) → subtitle "Set up a new feedback session:" (18 px) → centred row of 3 option slots + reset button (reset only when ≥1 chosen). Slot behaviour (`VotingConfigurator.vue:6-9,12-34,101-110`): an empty slot opens the dropdown of not-yet-chosen emoji; **pressing a chosen slot unselects it** (the slot becomes `?` again); reset clears all three → "Start session" pill (≈200×48) → two muted footer lines with links "supporting" (PayPal) and `https://www.plodo.io`.
2. **Session** (`playing-session.png`): row "✱ Session ID" (`#2E3192`, bold) + button group `[ZIT-JH7][copy][open]` → hairline → row "🖵 Screen" + display select → row "♡ Show celebration" + switch → centred "End session" pill (`#2E3192`) → stat cards, 0.8rem apart, one per option. Tab shows the id tag.
3. **Settings** (`views/SettingsScreen.vue`): three `title is-5` headings (1.25rem, `#363636`) — "Celebration settings" (`:3`), "Support" (`:19`), "About" (`:37`) — and one `title is-6` (1rem) "Get involved" (`:40`). "Celebration settings": tv icon + display select; "Support": text + "Open issue" button; "About" and "Get involved": static copy with GitHub link and inline emoji; plus (new) the Twemoji / Font Awesome / font attributions and, on no-tray Linux, Toggle/Update/Quit actions.
4. **Celebration overlay**: transparent; 72-pt emoji only.

Copy text is taken verbatim from the Vue templates; a test asserts the strings.

### 9.6 Visual regression

See §10.3. Every scene is rendered at both content sizes (382×674 for Windows/Linux, 400×715 for macOS); the reference screenshots only exist for the first. Scenes known to `plodo-snap`: `setup-empty`, `setup-3` (matches `start-session.png`: ❤️ 👎 😀, `Ready`), `setup-dropdown-open`, `session-live` (matches `playing-session.png`: id `ZIT-JH7`, display `Primary (2560x1440)`, celebrate on, counts 6/14/2 with the same rate values and a fixed sparkline series, `Connected`), `session-reconnecting`, `settings`, `overlay-burst` (overlay view, fixed RNG seed, clock at 1.0 s).

---

### 9.7 Tooltips, accessible names and keyboard (requirements)

Electron gave the old app Chromium's keyboard focus handling and screen-reader names for free. In GPUI they are explicit, and because the controls are hand-rolled (§4.2) every one of them is our job: `.role(accesskit::Role::..)` and `.aria_label(..)` (`elements/div.rs:1356,1378`), `.tooltip(..)` (`:1728`), `.track_focus(..)`, `.tab_index(..)`, `.tab_stop(..)` (`:811-832`), `.focus_visible(..)` for the keyboard-only ring (`:1341`) **[V names at v0.3.0]**. GPUI has AccessKit built in (`window/a11y.rs`; example `examples/a11y.rs`). Every interactive control gets a role, an accessible name, and — where the original had a `title` — the same tooltip text.

| Control | Role | Accessible name | Tooltip (`.tooltip`) — original `title` |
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
| Stat card | group | "<emoji name>: rate N per minute, total M" (announced politely if AccessKit live regions are reachable from GPUI **[S: S8]**; otherwise the name is simply current when read) | — |
| Status pill | `status` | "Connected" / "Reconnecting" / "Ready" | — |
| Reconnect | `button` | "Reconnect" | "Reconnect" (`SessionHealth.vue:10`) |
| Open issue, GitHub, PayPal, plodo.io links | `link` | link text | — |

Requirements:

1. **Keyboard**: Tab/Shift+Tab reach every control in visual order; arrow keys move between the two tabs and inside the open dropdown/select; Enter/Space activate; Escape closes the dropdown. No keyboard trap.
2. **Focus ring**: keyboard-only ring `0 0 0 0.125em rgba(46,49,146,.25)` (06 §5) via `.focus_visible(..)` with a box shadow; switch uses its own glow `0 0 0.5em rgba(27,20,100,.8)`.
3. **Overlay**: excluded from the accessibility tree and from focus (window opened with `focus: false`, no focus handles, no roles or labels; the canvas paints images only).
4. **Reduce motion**: when the OS setting is on (`cx.reduce_motion()`, `app.rs:1518` **[V]**), the overlay shows no moving particles; each vote instead fades a static emoji in and out at its spawn point (≤ 600 ms). Because `paint_image` has no alpha (G3), this variant renders `div().opacity(a).child(img(..))` per emoji instead of using the canvas. The switch thumb snaps. A user who wants full motion regardless is not offered an override in 2.0.
5. **Contrast**: unchanged from the original palette (pixel-faithful port); white on `#22D56D` fails WCAG AA for small text and is recorded as a known issue, not fixed in 2.0.
6. **Tests**: the control-table assertions (§10.1) check role, name and tooltip of every row above; `#[gpui::test]` flow tests drive one full session with `simulate_keystrokes` only; the manual matrix (§10.4) includes one pass with Narrator (Windows) and VoiceOver (macOS).


## 10. Testing strategy

There are no existing tests to port (`docs/migration/04` §2.1), so "characterization" means pinning the Electron behaviour from source and from the screenshots before and while writing the Rust code. The intent of every layer is unchanged from the Rune plan; the tooling is different because GPUI has a test harness but no snapshot/tree CLI.

### 10.1 Layers

| Layer | What | Tooling | Runs in |
|---|---|---|---|
| Unit | particle model vs JS-loop oracle (§7.2); backoff sequence 1,2,4,…,64,64 and reset; count formatting goldens; rate/trend/sparkline goldens of §9.4 (line equals total in the first minute; line decays after voting stops); JWT `exp` decode; palette matches server regex; session state machine transitions incl. every row of §6.2 | `cargo test -p plodo-core` (no GPUI) | every push, all 3 OS |
| Contract | REST + SSE against `plodo-mock` (axum): request line, headers (`X-App-Version`, `Authorization`), exact JSON body, emoji bytes incl. U+FE0F; responses 200/400/401/403/404/500 with and without problem+json; SSE framing `event:`/`data:` incl. empty `data:` for `terminate`, comment lines, split chunks mid-codepoint, server close, 401 on connect; `terminate` arriving before the DELETE response (the real server's order) ends the session silently, `terminate` with no End in flight ends it with a notice; query-string auth is never sent; reconnect timing under a paused tokio clock; client read-timeout fires after the configured silence | `cargo test -p plodo-api` with `tokio::time::pause` (no GPUI) | every push |
| Contract drift guard (REST) | The mock's shapes are generated from/compared with the API's `swagger/v1/swagger.json` (built from `api/` in CI with `dotnet`), so a server change breaks the build | small script + snapshot of the swagger file | on changes under `api/` |
| Contract drift guard (SSE) | Swagger does not describe `/session-stream`. Two artefacts pin it: (1) `presenter/crates/plodo-api/tests/fixtures/session-stream.sse` — raw bytes recorded from QA once G0 is passed (connect with header auth, one vote, one terminate, including any keep-alive comments), replayed through the parser in the contract tests and served verbatim by `plodo-mock`; (2) a small test project `presenter/contract/SseContract.Tests` (xUnit + `WebApplicationFactory<Program>`, lives outside `api/`, references it read-only) that boots the real API with an in-memory session repository and asserts: header auth → 200 `text/event-stream`; query-only auth → the status the deployed build gives (documents finding 2); a vote produces `event: vote` + `data: <emoji>`; DELETE produces `event: terminate` before the 200. If stubbing Cassandra through Lamar proves harder than a day, (2) is dropped and (1) alone is the guard | recorded fixture + `dotnet test` | on changes under `api/` or `plodo-api/` |
| UI flows | `#[gpui::test]` with `TestAppContext` / `VisualTestContext`: pick options → press a chosen slot to unselect it → reset → pick again → Start disabled/enabled → create (fake net channel) → Session screen → votes increment counters → toggle celebrate asks for the overlay → change display → end session (ok / fail / 401) → back to Setup; reconnect button visibility; notices; 2 Hz sampling under `advance_clock`; the same session flow driven by `simulate_keystrokes` only (§9.7). The fake net is the `async_channel` of §4.8 fed by the test, so nothing parks | `cargo test -p plodo-app` (feature `test-support`) | every push, all 3 OS |
| Control table (a11y) | Each interactive control is built from one `ControlSpec { key, role, name, tooltip }` table in `plodo-ui`. Test 1 asserts the table equals §9.7. Test 2 walks the rendered window and asserts every spec was used. Reading the real AccessKit tree in a test is **[S: S8]**; if possible, test 2 asserts on that tree instead | `cargo test -p plodo-ui` | every push |
| Snapshot (visual) | §10.3 | `plodo-snap` | every push, Linux runner (software Vulkan, no display server) |
| Overlay motion | (1) pure: `pose()` vs the JS-loop oracle at every frame (unit layer). (2) rendered: `plodo-snap --scene overlay-burst --at 0.0,0.5,1.0,2.0` with a fixed seed; the sprite centres found in each PNG (alpha-weighted centroid per sprite) equal `pose()` within 1 px. (3) a contact sheet of those frames as a review artefact | unit test + `plodo-snap` + small checker | every push |
| Idle = zero frames | A paint counter in the overlay canvas (debug builds): after the last particle dies, the counter stops; with no session, the main window's render count stays flat over 10 s of `advance_clock` | `#[gpui::test]` | every push |
| Platform glue | `overlay_platform`, tray and single instance cannot be tested headlessly. Each has a tiny `--self-test` mode in the spike binaries (open overlay, apply, read back ex-styles / `ignoresMouseEvents`, exit code) that CI runs on the Windows and macOS runners, which have a desktop session **[S: runner capabilities]**; everything else is in the manual matrix | spike binaries kept as `presenter/tools/` | every push where it works; else manual |
| End-to-end, live (needs gate G0) | One scripted run against **QA** (`api-qa.plodo.io`): create session, join as audience over REST, cast 10 votes, see 10 `vote` events, delete, see `terminate`. Uses only public endpoints | `cargo test -p plodo-api --features live -- --ignored` | manual + nightly, never blocking PRs |
| Manual matrix | §10.4 | checklist in `docs/migration/manual-test-matrix.md` (to be created in M2) | before each beta/release |

### 10.2 How headless runs serve as characterization tests

1. **State poses, not screenshots of a running Electron app.** The Electron app cannot be built reproducibly any more (Electron 8, node-sass 4, unpinned Node). The surviving ground truth is the two 1× screenshots plus the source. Each `plodo-snap` scene reproduces the exact state visible in a reference screenshot and must match it within thresholds.
2. **Behavioural characterization** comes from source-derived oracles: the JS physics loop, the backoff loop, the Vue templates' strings and conditions. Each is transcribed once into a test oracle with a `file:line` comment pointing at the JS it mirrors.
3. **Determinism**: GPUI's test scheduler is seeded and its clock is advanced by the test (`advance_clock`); RNG is seeded in scenes; `PLODO_PREFS_DIR` isolates prefs; the overlay reads time through a `Clock` trait, so a scene can be rendered at any instant.
4. If an old Electron build can be resurrected in a container (stretch task in M0, time-boxed to half a day), capture extra reference screenshots (Settings, dropdown open, disconnected) and a 60 fps screen recording of the overlay for a side-by-side motion check. Not a dependency.

### 10.3 Visual regression method

**The snapshot binary.** `presenter/crates/plodo-snap` (dev-only, never shipped), about 150 lines:

```
plodo-snap --scene setup-3 --size 382x674 --scale 1 [--at 1.0] --out out.png
plodo-snap --list
```

It builds a `HeadlessAppContext::with_platform(text_system, Assets, || gpui_platform::current_headless_renderer())`, registers the fonts, puts the model into the named pose, opens the view in a test window of the requested size, runs until parked, and writes `capture_screenshot(window)` as PNG (G6). Needs `gpui`/`gpui_platform` with `test-support`, plus `gpui_renderer_wgpu = "=0.3.0"` on Linux for `CosmicTextSystem`. Runs on Linux (wgpu; CI installs `mesa-vulkan-drivers` for lavapipe **[S: S8]**) and on macOS (Metal). **Not on Windows with 0.3.0**: `current_headless_renderer()` returns `None` there until the next GPUI release, so Windows-specific rendering is covered by the manual matrix and by human review of real screenshots. How scale factor and window size are set on the test window is **[S: S8]**.

- References: `snapshots/reference/setup-3.png` ← `artwork/screenshots/start-session.png`; `session-live.png` ← `artwork/screenshots/playing-session.png` (copied, not moved). Render at 382×674 (and 381×674 for the second), scale 1.
- Comparison is **not** byte equality: the references were rendered by Chromium/DirectWrite; the snapshots by wgpu + cosmic-text. Metric per region with tolerances: (a) layout boxes — every keyed element's bounds, dumped by `plodo-snap --boxes out.json` (the components record their painted bounds by key in debug builds), within ±2 px of boxes measured once from the screenshot and stored in `snapshots/reference/*.boxes.json`; (b) flat colours — sampled pixels inside fills equal the token ±2/255; (c) whole-image perceptual diff (SSIM or `dssim`) above a threshold fixed in S8 after the first honest attempt, with text regions masked more loosely than shapes.
- Once the GPUI rendering is accepted by a human against the references (M3 exit), the Linux `plodo-snap` output becomes the golden (`snapshots/golden/linux/*.png`, compared with a small tolerance because software-Vulkan output may vary by Mesa version **[S]**) and guards against regressions, including the GPUI upgrade. macOS goldens are optional and generated on the macOS runner.
- The 2× site screenshots (`screenshot-setup.png`, `screenshot-session.png`) are used for human side-by-side review at scale 2, not for automated diffing (they include margins and differ in content).
- Real-window check: in M3 and M4 a human compares actual windows on Windows and macOS against the references, because the headless renderer on Linux does not prove DirectWrite or CoreText output.

### 10.4 Manual test matrix (release gate)

Rows: Windows 11 (100 % and 150 % scale, 1 and 2 monitors), Windows 10, macOS 14/15 (Apple Silicon; built-in + external display; one Intel run), Ubuntu 24.04 GNOME Wayland (with and without AppIndicator extension), Fedora KDE Wayland, one X11 session (with compositor).
Columns: tray icon + menu; tray click toggles and positions window; hide on close; quit; create/end session against QA; 50 votes from two phones; overlay transparent; click-through (click a button under the overlay); overlay above PowerPoint slideshow / Keynote / browser full-screen, including after advancing slides by click, key and clicker and after alt-tab (S1/S2 criteria); presenter view on display 1 with slides + overlay on display 2; overlay visible in a Teams or Zoom screen share; display picker moves overlay; unplug the chosen display mid-session; sleep/wake reconnect; network drop 30 s → backoff → recovery; restart with active session resumes; update from N−1 to N; second launch focuses the first; uninstall leaves no tray ghost; one pass with Narrator and one with VoiceOver (§9.7); OS reduce-motion on; one run in a VM without GPU acceleration (§8.1); 10 silent minutes mid-session, then a vote arrives.

---

## 11. Packaging, signing, auto-update and migration of existing users

### 11.1 Identity

Keep `appId` / bundle id `io.plodo.presenter`, product name `plodo`, publisher "Thinkability ApS", Apple team `BDGTWK6TNS` (`presenter-app/vue.config.js:27-57`). First Rust release is **2.0.0**.

### 11.2 Artefacts per release

Velopack pack id: **`PlodoPresenter`**; title `plodo`; macOS bundle id stays `io.plodo.presenter`. All `vpk` option names below are from the Velopack docs (signing page and Windows page read 2026-12-19; the rest **[S: S6a]**).

| OS | Artefact | Built by | Signing |
|---|---|---|---|
| Windows x64 (arm64 later) | `PlodoPresenter-win-Setup.exe` (per-user, no elevation), also uploaded under the stable name `plodo-2.0.0-setup.exe`. Velopack installs to **`%LocalAppData%\PlodoPresenter`** (docs: "installs to `%LocalAppData%\{packId}`"), which is not `%LOCALAPPDATA%\Programs\plodo`, where electron-builder's one-click NSIS put 1.0.2 (§11.6) | `vpk pack --packId PlodoPresenter --packVersion 2.0.0 --packDir <dir with plodo.exe> --mainExe plodo.exe` on a Windows runner | Authenticode on every binary and on Setup.exe through `--signTemplate "AzureSignTool.exe sign -kvu … {{file}}"`. This is the same AzureSignTool + Key Vault flow as `build/sign.js` today. Alternative: Azure Trusted Signing (Velopack supports it **[07]**) |
| Windows | `PlodoPresenter-win-Portable.zip`; update feed `releases.win.json` + `*-full.nupkg` (+ delta) | same `vpk pack` | same |
| Windows Store | **no MSIX in 2.0.** Velopack does not produce one. If the Store listing must be updated (Q3), a `makeappx` step is ≈1–2 extra days | — | — |
| macOS | (1) `plodo.app` built by `vpk pack` from the binary + `Info.plist` values + icon; (2) `plodo-2.0.0.dmg` made by CI from that signed `.app` (`hdiutil`/`create-dmg`), because the website's API looks for a `dmg` URL (§11.4) and a dmg is what 1.0.2 users know; (3) `plodo-2.0.0-mac.zip` (`ditto` zip of the `.app`) for 1.0.2's Squirrel.Mac path; (4) Velopack feed `releases.osx.json` + nupkg. The `.pkg` Velopack also makes is not published unless S6a shows it is the better first-install route | `vpk pack` on a macOS runner. One **universal** binary by `lipo -create` of the arm64 and x64 builds before packing **[S: S6a]**; if that fails: two channels (`osx-arm64`, `osx-x64`) and two dmgs, arm64 listed first in `latest-mac.yml` | `--signAppIdentity "Developer ID Application: …"`, `--notaryProfile <profile>` (a `notarytool` keychain profile created in CI from an App Store Connect API key, replacing the Apple-ID password flow of `build/notarize.js`); the dmg is signed, notarized and stapled in a separate step |
| Linux x64 | `PlodoPresenter.AppImage` (+ `releases.linux.json`), `plodo_2.0.0_amd64.deb`, `.tar.gz` | `vpk pack` on Linux; `.deb` by `cargo-deb`; tarball by `tar` | AppImage GPG signature optional; `.deb` unsigned |
| compat | `latest.yml`, `latest-mac.yml` | generated by a CI script (§11.4) | — |

Entitlements: the Electron ones (`allow-jit`, `allow-unsigned-executable-memory`, `allow-dyld-environment-variables`) exist for V8 and are **dropped**. A non-sandboxed Developer ID build with the hardened runtime needs none for this app **[S: confirm GPUI/Metal needs none]**.

### 11.3 Channels

| Channel | 1.0.2 | 2.0 plan |
|---|---|---|
| GitHub Releases direct download | yes | yes — primary |
| Windows Store (AppX) | yes (`appx` target, `thinkabilityApS.plodo`) | **not in 2.0** (no MSIX from Velopack); the listing stays on 1.0.2 or is withdrawn (Q3) |
| Mac App Store | yes (`mas` target) | **not in 2.0**: needs sandbox + provisioning profile + App Store packaging, and a full-screen click-through panel under sandbox is unproven. Revisit after 2.0 (Q3) |
| Linux | none | new: AppImage + `.deb` on GitHub Releases |
| Pre-release | none | GitHub pre-releases tagged `v2.0.0-beta.N`, packed with `--channel beta`. `releases/latest/download/` never serves pre-releases, so the beta feed URL is the tag's own download URL, baked into beta builds **[S: S6a decides the exact scheme]** |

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
`latest-mac.yml` likewise with `files:` listing `plodo-2.0.0-mac.zip` and `plodo-2.0.0.dmg`, `path: plodo-2.0.0-mac.zip`. These two files are written by our CI script from the final artefacts; Velopack's own feed files (`releases.*.json`) sit beside them and are what 2.0 itself reads.

If the universal build fails S6a and there are separate macOS artefacts, `AppController` picks the **first** `files[].url` ending in `dmg`, and the site has one macOS button. `latest-mac.yml` therefore lists the arm64 dmg first (current Macs), then the x64 dmg; Intel users get the x64 link from the GitHub release page until the site/API learn about architectures (§6.3 item 6). The universal dmg, plan A, has no such wart.

A CI test deserialises the generated files with the same access pattern as `AppController` (keys `version`, `path`, `releaseDate`, `files[].url`).

### 11.5 Updater in the Rust app

```rust
// first line of main():   velopack::VelopackApp::build().run();
let source = velopack::sources::HttpSource::new("https://github.com/larsbaunwall/plodo/releases/latest/download");
let um = velopack::UpdateManager::new(source, None, None)?;          // blocking API: call on cx.background_spawn
if let velopack::UpdateCheck::UpdateAvailable(info) = um.check_for_updates()? {
    um.download_updates(&info, None)?;                                // progress callback -> async_channel -> UI
    um.apply_updates_and_restart(&info)?;
}
```

(Shape from Velopack's Rust getting-started page, read 2026-12-19.)

- Feed: Velopack's `releases.<channel>.json` and nupkg files uploaded as GitHub release assets; `releases/latest/download/` resolves to the newest non-pre-release **[S: S6a, incl. GitHub redirects]**.
- UX: tray "Check for updates" (as today) → prompt "Found updates — Sure / No" → download with progress in the window → "Restart to update". Plus a silent check once per launch after 30 s, notification only, never auto-install during a session (`stream != Idle` defers).
- When the app does not run from a Velopack install (cargo run, `.deb`, portable zip unpacked by hand), `UpdateManager::new` fails; the app then uses the fallback updater below.
- Integrity: HTTPS + feed checksums + OS code signature. There is no separately signed manifest (R5).
- **Fallback updater** (2 days; also the `.deb` path): GET `{api}/v1/app/latest`, compare `version` with `CARGO_PKG_VERSION`, and open the download URL in the browser. That is honest parity with what most 1.0.2 users experience today. S6a is the go/no-go for Velopack; if it fails, packaging falls back to `cargo-packager` or to Inno Setup + `create-dmg` with this updater.

### 11.6 Existing 1.0.2 users

Facts: auto-check is off; users update only by clicking "Check for updates" (electron-updater 4.3.1, `autoDownload=false`) or by downloading from plodo.io. electron-updater reads the same `latest.yml` / `latest-mac.yml`. No updater framework reads electron-builder feeds for us any more (Rune's did), so the bridge works only in this direction: **1.0.2 reads our generated `latest.yml` and is handed the 2.0 installer.** There is no intermediate Electron "bridge release": building Electron 8 again is not reproducible (§10.2), so the bridge is the feed file, not a new 1.x build.

Open fact (gate G0): if the deployed API is the net8 build, 1.0.2's query-string stream auth is very likely rejected (§6.1), so existing installs cannot receive votes at all and the legacy bridge matters less than getting 2.0 out; if a pre-net8 build is deployed, 1.0.2 works and 2.0 must be verified against that build too.

| Path | What happens with the files from §11.4 | Plan |
|---|---|---|
| Windows NSIS install → "Check for updates" → "Sure" | Downloads `path` (`plodo-2.0.0-setup.exe`, the Velopack Setup), checks sha512, checks the Authenticode publisher against the installed app's `publisherName`, then runs it with NSIS-style arguments (`--updated`, possibly `/S`, `--force-run`) **[U: electron-updater 4.3.1 behaviour from memory]**. How Velopack's Setup.exe reacts to unknown arguments is **[S: S6a]**. Nothing uninstalls 1.0.2 | 1.0.2 lives in `%LOCALAPPDATA%\Programs\plodo`; 2.0 installs to `%LocalAppData%\PlodoPresenter`, so the two never share a directory. The old **uninstaller is never run** by 2.0 (it is interactive, and electron-builder registers it under a GUID derived from the appId, not the literal `io.plodo.presenter`). Instead, at first run 2.0 offers "Remove the old plodo 1.0" and, if accepted, deletes exactly the items inventoried from a real 1.0.2 install: the install directory, the `HKCU\…\Uninstall\<guid>` key, the `plodo://` protocol keys under `HKCU\Software\Classes`, Start-menu/desktop shortcuts, and `%APPDATA%\plodo` (electron-store + logs). **That inventory is taken in M0 (S6a) on a VM with 1.0.2 installed**; the names above are expectations until then. Setup.exe is signed with the same certificate subject. If the legacy path cannot be made reliable: publish 2.0.0 with `latest.yml` pointing at the setup exe anyway (site downloads work) and accept that the in-app update of 1.0.2 shows its error box; document on the site |
| macOS dmg/zip install → "Check for updates" | Squirrel.Mac downloads the zip and swaps the bundle if the code-signing designated requirement matches (same bundle id + team) **[U]**. The swapped-in `.app` is the Velopack-built one, so later updates go through Velopack **[S: S6a — does a Velopack `.app` update itself when it was not installed by Velopack's own pkg?]** | Keep bundle id and Developer ID team; test in M7. Same fallback as above |
| Windows Store / MAS installs | Updater item hidden; store updates only | Stay on 1.0.2 until Q3 is decided |
| Persisted state of 1.0.2 (`electron-store` `vuex` JSON with token, session, celebrate, display) | Different location and format | One-time import at first run of 2.0 **only** of `celebrate`; the session is not migrated (token lifetime ≈60 h, and the old `celebrationScreen` object is Electron-specific). Location of the old file per OS to be confirmed **[U]**; if not found, start clean. Low value: can be cut without user impact |
| Site copy | "Download the Presenter's app" buttons for Windows and macOS | Unchanged for 2.0. Adding a Linux button needs a `client-app` + API change (out of scope; §6.3 item 6) |

---

## 12. CI/CD

GitHub Actions under `.github/workflows/` (today the repo has none: `docs/migration/04` §4.1). The API's Azure DevOps pipeline is untouched.

| Workflow | Trigger | Jobs |
|---|---|---|
| `presenter-ci.yml` | PR and push touching `presenter/**` | `fmt` + `clippy -D warnings`; `cargo test --workspace` on `ubuntu-24.04`, `windows-2025`, `macos-15`; `plodo-snap` snapshots, boxes and overlay-motion check on Ubuntu (software Vulkan); platform-glue self-tests on Windows and macOS where the runner allows; upload diff images on failure; `cargo deny` (licences, advisories) |
| `presenter-contract.yml` | PR touching `api/**` or `presenter/crates/plodo-api/**` | `dotnet build` the API, export swagger, run the drift guards (§10.1) |
| `presenter-nightly.yml` | cron | live QA end-to-end (§10.1; enabled once gate G0 is passed); build and test against **GPUI main** (allowed to fail, opens an issue) to measure the cost of the next upgrade |
| `presenter-release.yml` | tag `v2.*` | matrix build (win x64; mac arm64 + x64 → `lipo`; linux x64) → `vpk pack` with signing/notarization → dmg, mac zip, `.deb`, tarball → generate `latest.yml`, `latest-mac.yml` → verify with the AppController-shaped test → create **draft** GitHub Release with all artefacts and Velopack feed files; a human publishes it |

Details:
- Toolchain from `presenter/rust-toolchain.toml`. `Swatinem/rust-cache`; the first cold build of GPUI is the cost driver.
- Build dependencies per runner: §4.2. `vpk` is installed with `dotnet tool install -g vpk` (.NET 8 SDK is on GitHub's runners).
- Linux runners: the package list of §4.2 plus `mesa-vulkan-drivers` for `plodo-snap`. No display server is needed for tests or snapshots.
- Secrets: Developer ID `.p12` + App Store Connect API key (`notarytool` profile), Key Vault credentials for Windows signing (`KV_URL`, `KV_LOGIN`, `KV_PASSWORD`, `KV_KEYNAME` as today). Release job runs only on tags from the default branch with a protected `release` environment requiring manual approval.
- Local development on this machine: worktrees and builds on `/srv/dev` (`dev-worktree NAME`), `CARGO_TARGET_DIR` unset, `TMPDIR=/srv/dev/tmp`, sccache as configured. Put these paths in every sub-agent brief.

---

## 13. Milestones

Estimates are engineer-days for one senior Rust developer with agent assistance, including tests. Each spike is time-boxed; hitting the box without a pass triggers the listed fallback decision, not more time.

### G0 — Backend gate (before M0; calendar time, outside the engineering estimate)

On 2026-12-19 ≈21:00 UTC, and again at revision time, `https://api-qa.plodo.io/health`, `https://prod-plodo-eus2.azurewebsites.net/health` and `https://api.plodo.io/v1/app/latest` returned Azure App Service `503` (probed with `curl`; github.com and www.plodo.io answered 200 from the same machine). The product is currently not usable by anyone, and S7, the M1/M2 exits, the nightly end-to-end run and the M8 check all need a live backend.

| Step | Owner | Estimate | Done when |
|---|---|---|---|
| G0.1 Confirm intent: are prod and QA supposed to be running? Is the Azure subscription/App Service plan still paid and the Cassandra/Cosmos account alive? | Lars (repo and Azure owner) | 1 h, answer to Q5 | Written answer |
| G0.2 Identify what is deployed on each host: App Service deployment centre / container tag / Azure DevOps pipeline run → git revision. The repo cannot answer this: `api/Dockerfile` still targets .NET Core 3.1 images while the csproj is net8 (`e95ba5d`), and the pipeline YAML is not in the repo (`docs/migration/04` §4.1) | Lars, or an agent with Azure read access | 0.5 d | Revision per host recorded in `08-spike-results.md` |
| G0.3 If QA is down: redeploy `api/` at `master` (net8) to QA from `api/plodo.Backend.API/Dockerfile` or the Azure DevOps pipeline; set `Jwt:SigningSecret` (new value, not the committed one) and Cassandra settings; `/health` returns 200 and a manual create → join → vote → SSE → delete round trip works with header auth | Lars for credentials and approval; an agent can prepare the Dockerfile/pipeline change as a PR | 1–2 d of work, plus whatever Azure provisioning takes | Round trip passes; URL and revision recorded |
| G0.4 Decide prod: bring it back now (the public site promises a working product) or with the 2.0 release | Lars | decision | Recorded; M8 depends on it |

Rules: M0 may start on S1–S6a and S8 before G0 completes (they need no backend). **S7, the M1 exit and the M2 exit may not be signed off until G0.3 is done.** If QA cannot be restored, the only alternative is a local run of `api/` in a container against a Cassandra container; that is acceptable for S7's protocol questions but cannot answer the Azure front-end idle-timeout question, which then moves to M7 against whatever is deployed.

### M0 — Spikes (de-risk first). 18 days, go/no-go at the end

All spikes live in `presenter/spikes/*` as throwaway binaries on `gpui = "=0.3.0"` (the overlay, tray and single-instance ones are later trimmed into the self-test tools of §10.1); findings go to `docs/migration/08-spike-results.md`. S1–S7 are the seven spikes of `07` §12, widened with the criteria the Rune plan already had (slideshow behaviour, no-GPU, silent-gap soak, legacy inventory); S8 is new. All need real hardware or VMs per OS.

| Spike | Question | Pass criteria | Box | If it fails |
|---|---|---|---|---|
| S1 Windows overlay | Does a GPUI `PopUp` + `Transparent` window with our ex-style FFI (§4.5) give a per-pixel transparent, click-through, never-activating, topmost surface on the chosen display that **stays** above a running slideshow? | On Windows 11 (and one Windows 10 run), with PowerPoint and a browser in full-screen: (a) overlay stays on top after advancing slides by mouse click, by keyboard and by a presenter clicker, and after alt-tab away and back — PowerPoint's slideshow window is itself topmost and can rise above other topmost windows on activation; (b) presenter view on display 1, slideshow + overlay on display 2 (the normal projector setup); (c) `reassert_topmost` on spawn restores the order when it was lost; (d) click-through proven by clicking a control under the overlay; focus never leaves PowerPoint; (e) visible in a Teams or Zoom share of that screen; (f) transparency is real per-pixel (no black or white window) at 100 % and 150 % scale; (g) 60 fps with 50 sprites, measured | 3 d | The attempt order of §4.5 (drop `LAYERED`; disable DirectComposition). If none passes (a), (d) and (f) → stop and ask (Q1): F-B or Rune |
| S2 macOS overlay | Same, on macOS: `PopUp` on the chosen `NSScreen` + `setIgnoresMouseEvents:` | With Keynote and PowerPoint: criteria (a)–(e) of S1, with cmd-tab, and with the slideshow in its own full-screen Space; decide whether level 101 is enough or `setLevel:` 1000 is needed; `Accessory` policy leaves no Dock icon and the overlay still shows; no focus steal from Keynote | 2 d | Raise the level by FFI; `orderFrontRegardless` on spawn; else Q1 |
| S3 Particles + no-GPU | §7.3 questions (a)–(d) | 400 sprites at 60 Hz on integrated graphics at 4K without dropped frames; zero paints when idle; Twemoji visually identical to the screenshots at 72 pt and acceptable at small scale. **No-GPU (§8.1)**: overlay + main window on a Windows VM without GPU passthrough (WARP) and on Linux with lavapipe/llvmpipe, at 1080p and 4K; record per-frame cost at 10/50/100 sprites; fix the thresholds; record what GPUI does when no adapter exists | 2.5 d | `img()` children per particle; smaller sprite set; no-GPU: overlay disabled with notice; worst case F-B |
| S4 Linux overlay | KDE Wayland and Sway: `LayerShell{Layer::Overlay}` on a chosen output + `set_input_region(Some(&[]))`. GNOME Wayland: forced X11 (§8) + override-redirect `PopUp` + XShape FFI; per-monitor placement under XWayland. Plain X11 session with and without a compositor | Transparent, click-through, on top of a full-screen browser on each; GNOME: single display is acceptable; the no-compositor case is detected and the overlay refuses to open | 2 d | Per the degradation rule: overlay unavailable on that desktop, documented; Linux stays tier 2 |
| S5 Tray + shell | `tray-icon` 0.28 created inside `Application::run` on Windows, macOS, Linux (`ksni`): icon, menu, left click vs right click, events reach GPUI through `async_channel`; icon rect for anchoring; close-to-tray by closing the window and reopening it at the tray; `Accessory` activation; single-instance socket; `cx.write_credentials` round trip; display labels on a 150 % display; GNOME without the extension | Works on Windows and macOS with no event-loop conflict (no missed events, no hang on quit); Linux no-tray fallback rule demonstrated | 2 d | Native tray code per OS (≈150 lines each for `Shell_NotifyIconW` and `NSStatusItem`; `ksni` directly on Linux); read `gpui-tray` 0.3.0 for reference. If no tray route works on a tier-1 OS → Q1 trigger 2 |
| S6a Packaging + update, unsigned (no credentials needed) | `vpk pack` on all three OSes from a GPUI hello-world: Setup.exe, mac `.app` + dmg + zip, AppImage; Velopack N→N+1 from a GitHub release in a **scratch repo** through `HttpSource` on `releases/latest/download`; beta-channel URL scheme; universal mac binary by `lipo`; does a dmg-installed `.app` self-update; behaviour of `VelopackApp::build().run()` when not installed. **Legacy inventory**: install plodo 1.0.2 (NSIS) on a Windows VM and record install dir, uninstall key, `plodo://` registry keys, shortcuts, data dirs; run the 2.0 spike Setup beside it and through 1.0.2's own "Check for updates" (unsigned: expect the publisher check to block; record exactly where) | One full unsigned update cycle per tier-1 OS; inventory written to `08-spike-results.md`; 2.0 and 1.0.2 coexist without touching each other's files | 3 d | `cargo-packager`; or Inno Setup + `create-dmg` with the fallback updater (§11.5) |
| S6b Signing + notarization (**only if Q4 is answered with working credentials; otherwise moves to M6**) | Key Vault Authenticode through `--signTemplate`; Developer ID + `--notaryProfile`; signed dmg; signed N→N+1; 1.0.2 → 2.0 through electron-updater with the real publisher | Signed Setup.exe shows the known publisher; notarization ticket stapled; signed update cycle passes | 1.5 d | Sign as a separate CI step over final artefacts; Azure Trusted Signing |
| S7 SSE + REST (needs G0.3) | Vendored `gpui_tokio` + `reqwest` + `eventsource-stream` against the deployed hosts, events arriving in a GPUI entity. Day 1: header-only vs query-only auth on each host (settles §6.1). Then a soak that includes **silent gaps of 5, 10 and 20 minutes** (a real talk has minutes without a reaction), plus sleep/wake and a network drop: measure exactly when the server or the Azure front end closes an idle stream and whether any keep-alive bytes arrive (the SSE library only sends keep-alives behind IIS/ANCM by default). Also: a `#[gpui::test]` with a fake channel source runs without parking | Header auth works; every vote sent while connected is received; the idle-close time is measured and written down; client read-timeout and proactive-reconnect interval are derived from it (e.g. reconnect at 80 % of the measured idle limit when no bytes arrived); time-to-recover after a gap is < 5 s; votes cast during a reconnect window are counted as lost and the UI marker (B19) shows; dropping the GPUI task cancels the tokio task | 2 d | Hand-rolled SSE line parser (≈80 lines) on `reqwest::Response::chunk()`; own tokio thread + channels instead of `gpui_tokio`. If idle closes are frequent and short: ask for backend recommendation §6.3 item 8 (`KeepaliveMode = Always`) to be deployed to QA and re-measure |
| S8 Look + snapshot binary | Setup screen built with tokens, Quicksand, hand-rolled button/slot/dropdown; `plodo-snap` skeleton renders it headlessly on Linux and macOS; compare with `start-session.png`; sparkline gradient stroke; SVG illustration through `img()`; rem size; macOS inset title bar + drag region; can a test read the AccessKit tree; live regions; SSIM thresholds | Human reviewer cannot tell the layout apart at 1×; thresholds written down; `plodo-snap` runs on a CI Linux runner with lavapipe | 1.5 d (+ M3) | Per item: CPU-drawn sparkline; PNG illustration; snapshots from a real window on macOS only (`VisualTestPlatform`), which would move the snapshot job to the macOS runner |

M0 budget: S1 3 + S2 2 + S3 2.5 + S4 2 + S5 2 + S6a 3 + S7 2 + S8 1.5 = **18 days**. S6b (1.5 d) is counted in M6 unless Q4 is answered before M0. The Rune plan had 14 days here: the overlay spike is now split per OS because each OS needs its own FFI, and packaging and snapshots start from nothing.

Order: S1 and S2 first; they decide whether the plan stands. S3 can share their binaries.

Exit: `08-spike-results.md` reviewed; go/no-go recorded; the decision "stay on 0.3.0 or take the next GPUI release" recorded. S7 may be signed off later than the others if G0.3 is late, but before the M1 exit.

### M1 — Core and contract. 6 days
`plodo-core`, `plodo-api`, `plodo-mock` complete with unit and contract tests (§10.1). Exit: all §6.2 rows have a named test; live QA test passes (requires gate G0.3 and S7 sign-off); SSE fixture recorded and checked in; no GPUI dependency in these crates. This milestone is identical under any UI framework.

### M2 — App shell. 7 days
`plodo-app`: `AppModel`, main window open/close/reopen at the tray, tray bridge, single instance, prefs file + credentials, vendored `gpui_tokio` + net bridge, state machine wiring, logging, panic hook, Linux Wayland/X11 choice. Functional but unstyled screens. Exit (requires G0.3): full session flow works against QA on Windows and macOS from `cargo run`; `#[gpui::test]` flow tests green; manual matrix file created. (+2 days over the Rune plan: tray, single instance and prefs are ours.)

### M3 — Visual port and accessibility. 10 days
Theme, the hand-rolled controls (button variants, option slot, dropdown/select with keyboard handling, switch, tooltip, tabs, stat card, sparkline), three screens, `plodo-snap` scenes, snapshot suite. Exit: `setup-3` and `session-live` accepted against the reference screenshots by a human, on the Linux snapshot **and** on real Windows and macOS windows, and locked as goldens; both content sizes snapshot-tested; §9.7 table fully asserted; keyboard-only flow test green. (+2 days: no control library, and every role, focus stop and tooltip is by hand.)

### M4 — Celebration overlay. 7 days
`overlay_platform` hardened from the S1/S2/S4 spike code, overlay window lifecycle per display, hot-plug, degradation rule with read-back, particles, reduce-motion variant, no-GPU thresholds (§8.1), topmost re-assert. Exit: S1/S2 criteria (a)–(g) re-run with the real app; motion side-by-side with `demo-recording.gif` accepted; idle overlay paints zero frames. (+2 days: the FFI module and the degradation logic are ours.)

### M5 — Linux tier-2 hardening. 4 days
GNOME X11 forcing and its limits surfaced in the UI, layer-shell path on KDE/Sway, `ksni` tray and no-tray fallback, AppImage/deb smoke tests. Exit: Linux columns of the manual matrix pass or are documented as limits in the README.

### M6 — Packaging, signing, updater, CI release. 8.5 days (7 if S6b was done in M0)
S6b if deferred; `vpk` configuration per OS, dmg/zip/deb steps, release workflow, compat YAML generator + test, updater UI, fallback updater. Exit: tagged `v2.0.0-beta.1` pre-release produced entirely by CI; install + update beta.1 → beta.2 on Windows and macOS.

### M7 — Beta and legacy bridge. 5 days elapsed-effort (plus calendar time for feedback)
Public beta via GitHub pre-release; 1.0.2 → 2.0 update and old-install removal verified on VMs using the M0 inventory (§11.6); full manual matrix; fix list. Exit: zero open tier-1 blockers; decision on legacy in-app update path recorded.

### M8 — Cut-over. 2 days
Requires G0.4 (prod running). Publish 2.0.0; verify `https://api.plodo.io/v1/app/latest` returns the new assets and the site buttons work; delete `presenter-app/` in a separate PR; update root `README.md`. Exit: site download → install → session → celebration works on Windows and macOS from a clean machine.

**Total: ≈68 engineer-days (about 14 weeks for one developer), range 55–85**, plus gate G0 as calendar time outside the estimate. That is ≈12 days more than the Rune plan (≈56). Where the difference comes from: M0 +4 (per-OS overlay FFI spikes, packaging and snapshot tooling from nothing), M2 +2, M3 +2, M4 +2, M5 +1, M6 +1. What the extra days buy: the framework underneath is released, production-proven and accepts fixes. The low end assumes S1 and S2 pass on the first attempt and Velopack works as documented; the high end assumes native per-OS tray code, the F-B overlay on one OS, and the fallback packaging route. Agents can parallelise M1 with M0 and much of M3; the spikes and the manual matrix need real machines for each OS and do not compress.

---

## 14. Risk register

| Id | Risk | L | I | Mitigation | Fallback / trigger |
|---|---|---|---|---|---|
| R1 | **GPUI is pre-1.0**: releases may break APIs; 34 breaking changes are already queued on main ten days after 0.3.0; future release cadence is not proven **[07]** | H (churn) | M | Exact pin `=0.3.0`; at most one upgrade during the project, on a branch behind the snapshot suite; nightly canary against main; GPUI use confined to `plodo-ui`, `plodo-app`, `plodo-snap`; Apache-2.0 allows a private fork for a critical fix | Stay on 0.3.0 for 2.0; nothing forces an upgrade |
| R2 | **Platform glue is ours**: `overlay_platform` FFI on three window systems, tray bridge, single instance, prefs, Linux backend choice. Some is `unsafe`; none is tested by GPUI's maintainers; a GPUI upgrade can change the native window underneath it | M | H | One module per concern, each small; read-back checks; self-test binaries on CI runners; manual matrix; the degradation rule makes a failed apply safe | Per item: see R3, R18, R20 |
| R3 | **Windows: transparent + click-through + DirectComposition** gives a black or click-blocking window | M | H | S1 first, with three attempts in a fixed order (§4.5); pixel probe if needed | F-B on Windows only; else Q1 |
| R3b | **macOS: level 101 is below what Electron used**; overlay hidden behind Keynote/PowerPoint in a full-screen Space | M | H | S2; `setLevel:` by FFI | F-B; else Q1 |
| R4 | GNOME Wayland: no layer-shell, so the whole app runs on XWayland there; no tray without an extension; uncertain multi-monitor placement | H | L | Tier 2; documented limits; no-tray fallback; `PLODO_FORCE_*` overrides | Recommend KDE or an X11 session in the README |
| R5 | **Velopack**: new subsystem for us; needs the .NET SDK to pack; no reader for electron-builder feeds; no separately signed manifest (integrity = HTTPS + checksums + code signature); stable line is 1.2.x while 1.3 is pre-release | M | M | S6a go/no-go; never update during a session; compat YAML generated and tested by us | `cargo-packager`, or Inno Setup + `create-dmg` + the fallback updater (§11.5) |
| R6 | Windows signing with the Key Vault certificate | L | M | `--signTemplate` with AzureSignTool is a documented Velopack path and matches today's flow; S6b | Azure Trusted Signing; or sign as a separate CI step |
| R7 | Legacy 1.0.2 in-app update to 2.0 fails or bricks the install | M | M | S6a/S6b on a VM; separate install directories; old install removed only after the new one runs | Leave 1.0.2's updater to fail with its own error box; site download is the supported path |
| R8 | `/v1/app/latest` breaks at release (missing/odd YAML) → site buttons degrade | L | M | CI test mirroring `AppController`'s parsing; draft release verified before publish; post-publish smoke check in M8 | Site already falls back to a GitHub Releases link |
| R9 | Pixel fidelity: text rendering differs from Chromium and between OSes; gradient stroke on the sparkline unproven | M | L | Tolerance-based comparison; human acceptance on real windows; S8 | CPU-drawn sparkline image |
| R10 | Idle SSE connections are dropped: the API sends no keep-alive outside IIS/ANCM and Azure's front end closes idle connections after ≈4 min; a talk routinely has longer gaps between reactions. Each drop is a window in which votes are lost for good (B19) | **H** | M | S7 soak with 5/10/20-minute silent gaps; client read-timeout and proactive reconnect derived from the measurement; gap marker in the UI; backend recommendation §6.3 item 8 | If the reconnect window proves lossy in practice, the keep-alive fix on the server stops being optional — escalate to the owner |
| R11 | Secrets store unavailable (Linux without Secret Service) | M | L | Memory-only token; session not resumable after restart; notice | — |
| R12 | Licence compliance: Twemoji CC-BY, Font Awesome CC-BY, Quicksand and Courier Prime OFL, GPUI Apache-2.0 (incl. the vendored `gpui_tokio` file), Velopack, `tray-icon` | L | M | `THIRD_PARTY_NOTICES.md`, attribution in Settings, `cargo deny` | — |
| R13 | Toolchain and build prerequisites: latest stable Rust, full Xcode, Windows SDK `fxc`, .NET SDK for `vpk` | L | L | `rust-toolchain.toml`; CI images have all four; documented in `presenter/README.md` | `runtime_shaders` feature on macOS |
| R14 | Mac App Store / Windows Store users stranded on 1.0.2 (no MSIX, no MAS build in 2.0) | M | L | Q3 decision | Keep 1.0.2 listed, or withdraw the listings |
| R15 | Performance on low-end presenter laptops with a 4K transparent surface | L | M | S3 on integrated graphics; idle overlay paints nothing; close the overlay window when celebrate is off | Lower particle cap |
| R16 | The mapping docs and 07 contain unverified items that this plan relies on | M | L | Every relied-on item is tagged **[U]**, **[07]** or **[S]** here and owned by a spike or milestone | — |
| R17 | **No usable GPU** (VM, RDP/VDI, blocked driver, device loss): GPUI has no CPU painter; it depends on WARP / lavapipe / llvmpipe | M | M | S3 no-GPU cases; §8.1 table; manual-matrix VM row; explicit error when no renderer can be created | Overlay disabled with a clear notice; counters keep working |
| R18 | Overlay loses topmost to the slideshow (PowerPoint's show window is topmost and re-raises on click/advance/alt-tab); 1.0.2 had the same exposure and never re-asserted | M | H | S1/S2 criteria (a)–(c); `reassert_topmost` on spawn through the raw handle | F-B does not help here (same OS rules); document the limit |
| R19 | **Backend not running** (all hosts 503 on 2026-12-19) and deployed revision unknown; signing credentials may have lapsed | H (observed) | H | Gate G0 before M0 sign-off; Q4/Q5 must be answered before M0; S6 split so M0 needs no credentials | Local containerised API for protocol work; unsigned betas until credentials exist |
| R20 | `tray-icon` inside GPUI's event loop: untested combination on Windows and macOS **[07]**; the crate is maintained by the Tauri project for Tauri's needs | M | M | S5 | Native tray code per OS (≈150 lines each) |
| R21 | Hand-rolled controls miss keyboard or screen-reader behaviour that Chromium gave for free | M | M | §9.7 table as executable spec; keyboard-only flow test; Narrator and VoiceOver passes | Borrow the matching component code from gpui-kit (Apache-2.0) |
| R22 | No headless renderer on Windows in 0.3.0: Windows rendering is only checked by hand | M | L | Human review of real Windows screenshots in M3/M4/M7 | Take the next GPUI release (adds it) |

**Fallback plans** (decided now so a failed spike does not start a debate; choosing between them is Q1):

- **F-B, only the overlay fails in GPUI** (S1 or S2): keep GPUI for the main window; implement the overlay as a `winit` + `wgpu` window (transparent surface, instanced textured quads, per-OS click-through: `WS_EX_TRANSPARENT|WS_EX_LAYERED` on a redirection-surface swap chain, `NSWindow.ignoresMouseEvents`, X11 empty input shape, layer-shell empty input region). GPUI owns the main thread's event loop, so the overlay runs as a **child process** of the same executable (`plodo --overlay`), driven over a pipe with one line per vote. ≈ +7 days. The particle model and sprites are reused unchanged.
- **Rune** (§4.1): only under the three triggers listed there. Cost from the point of switching ≈ the M2–M4 UI work again minus what Rune provides, roughly +12–18 days, with Rune's own risks (R1 of the archived plan) back in force.
- **F-A, Tauri 2 for the whole shell**: last resort if both GPUI and Rune fail the overlay criteria. Keep `plodo-core`, `plodo-api`, `plodo-mock`; tray, single-instance, updater and bundler plugins are mature; main window UI in a small web front-end restyled from the existing SCSS; overlay as a transparent always-on-top window with `set_ignore_cursor_events(true)` and a canvas port of the particle model. ≈ +15 days from the point of switching. It gives up the "no web view" goal.

---

## 15. Effort summary

| Block | Days (GPUI) | Days (archived Rune plan) |
|---|---|---|
| G0 backend gate | calendar time, not counted (≈1.5–2.5 d of work if a redeploy is needed) | same |
| M0 spikes | 18 | 14 |
| M1 core + contract | 6 | 6 |
| M2 app shell | 7 | 5 |
| M3 visual port + accessibility | 10 | 8 |
| M4 overlay | 7 | 5 |
| M5 Linux | 4 | 3 |
| M6 packaging/updater/CI (incl. S6b) | 8.5 | 7.5 |
| M7 beta + legacy bridge | 5 | 5 |
| M8 cut-over | 2 | 2 |
| **Total** | **≈68** (range 55–85) | ≈56 (range 45–70) |

Not included: backend recommendations (§6.3), Mac App Store build, Store submissions (MSIX), launch at login, any `client-app` change, GPUI upgrades after 2.0.

---

## 16. Open questions for the user
**Q4 and Q5 must be answered before M0 starts, and Q1 before a failed S1 or S2 is acted on; none of the three has a default.** Q1 decides what a failed S1 or S2 means, Q4 decides whether S6b runs in M0 or M6 and whether the legacy update path is even possible, Q5 is gate G0. The other questions have workable defaults.


| # | Question | Default if unanswered |
|---|---|---|
| Q1 **(before S1/S2 report)** | The framework question is settled: GPUI, pinned at `=0.3.0`, pre-1.0, upgraded deliberately. What remains: if the overlay spike fails on Windows (S1) or macOS (S2) after the listed FFI attempts, which fallback is allowed — **F-B** (GPUI main window + our own winit/wgpu overlay in a child process, ≈ +7 d), **Rune** (resume the archived plan), **Tauri** (F-A), or stop? | **None — must be answered.** S1 and S2 can start, but their failure branch cannot be taken without this. Recommendation: F-B |
| Q2 | Is Linux wanted as an official platform (new) or should 2.0 stay Windows + macOS like 1.0.2? | Linux as tier 2, AppImage + `.deb`, documented GNOME limits |
| Q3 | Are the Mac App Store and Microsoft Store listings still live and wanted? The plan ships neither a MAS build nor an MSIX in 2.0 (Velopack produces no MSIX; adding one is ≈1–2 days) | Direct download only for 2.0 |
| Q4 **(before M0)** | Do the signing assets still exist and are they valid: Thinkability ApS code-signing certificate in Azure Key Vault, Apple Developer ID and notarization key (team `BDGTWK6TNS`), and who holds `GH_TOKEN`/release rights on `larsbaunwall/plodo`? | **None — must be answered.** "Not yet" is a valid answer: S5b then moves to M6, betas ship unsigned, and renewal lead time is the owner's calendar item |
| Q5 **(before M0; gate G0)** | Every API host returned 503 on 2026-12-19: `api-qa.plodo.io`, `qa-plodo.azurewebsites.net`, `prod-plodo-eus2.azurewebsites.net`, and `api.plodo.io/v1/app/latest`. Are **prod and QA** meant to be running? Which `api/` revision is deployed on each? Who redeploys (and with which pipeline), and is production to be restored now or with 2.0? | **None — must be answered.** Without a running QA, S3 and the M1/M2 exits cannot be signed off |
| Q6 | Bug decisions in §6.2 fix behaviour rather than preserve it (notably: overlay works without restart, time-based animation, unknown votes ignored, end-session stays on failure). Any that must stay bug-compatible? | Fix all as listed |
| Q7 | Fixed-size main window (382×674 content on Windows/Linux, 400×715 on macOS) and light theme only — acceptable? | Yes |
| Q8 | Should 2.0 check for updates automatically at launch (notify only), or stay manual-only as 1.0.2 does since `e691a27`? | Automatic check, notify only, never during a session |
| Q9 | May the backend recommendations in §6.3 be scheduled later, in particular rotating the committed JWT signing secret? | Tracked separately; not blocking |
| Q10 | Is in-place upgrade of existing 1.0.2 installs via their own "Check for updates" a requirement, or is "download 2.0 from plodo.io" enough? | Best effort in M7; website download is the supported path |
| Q11 | Velopack for installers and updates: acceptable that packing needs the .NET SDK in CI, that Windows installs go to `%LocalAppData%\PlodoPresenter`, and that update integrity rests on HTTPS + checksums + code signing with no separately signed manifest? | Yes |
| Q12 | Launch at login was not in 1.0.2. Wanted in 2.0 (≈0.5 day with the `auto-launch` crate, off by default)? | No |

---

## 17. Source index

- Mapping docs: `docs/migration/01-presenter-main-process.md`, `02-presenter-ui-and-animation.md`, `03-api-contract.md`, `04-client-app-tests-ci.md`, `06-visual-style.md`, `07-gpui-research.md` (framework research; corrections G1–G7 in §2). `05-rune-research.md` is superseded by 07 and kept for the fallback only. Spike results will go to `08-spike-results.md`.
- Presenter source re-read for this plan: `presenter-app/src/background.js`, `views/CelebrationScreen.vue`, `windows/CelebrationWindow.js`, `common/ApiService.js`, `store/index.js`, `components/SmileyCounter.vue`, `components/SessionHealth.vue`, `components/VotingConfigurator.vue`, `assets/scss/plodo.scss`, component `<style>` blocks.
- API source re-read: `api/plodo.Backend.API/Program.cs`, `Controllers/SessionController.cs`, `Controllers/AppController.cs`, `Validation/MultiVoteOptionValidator.cs`, `api/plodo.Backend.Services/SecurityTokenService.cs`.
- GPUI, read by this author in `/srv/dev/tmp/gpui-src/gpui` at tag `v0.3.0` (and main `b3503fcd` where stated): `Cargo.toml` (workspace members, `=0.3.0` pins), `README.md` (pre-1.0 statement), `release_notes/breaking/` (34 files) and `release_notes/added/{x11-input-region,window-set-bounds,windows-headless-renderer}.md` on main, `git rev-list --count v0.3.0..HEAD` = 316; `crates/gpui/src/platform.rs` (`WindowOptions`, frame intervals, `set_input_region` default, `GraphicalEnvironment`, `WindowingRequest`, `WindowingModes`, `PlatformDisplay`, `TitlebarOptions`, `PromptLevel`), `app.rs` (quit mode, activation policy, displays, `observe_displays`, credentials, clipboard, `open_url`, `reduce_motion`, windowing), `window.rs` (`paint_image`, element opacity, `request_animation_frame`, `remove_window`, `on_window_should_close`, `render_to_image`, raw-window-handle impls, `set_rem_size`), `elements/div.rs` (opacity, role, aria_label, tooltip, focus, window control area), `elements/img.rs`, `assets.rs`, `path_builder.rs`, `color.rs`, `style.rs`, `platform/layer_shell.rs`, `platform/visual_test.rs`, `app/headless_app_context.rs`, `app/test_app.rs`, `app/test_context.rs`; `crates/gpui_platform/{Cargo.toml,src/gpui_platform.rs}`; `crates/gpui_platform_macos/src/window.rs`; `crates/gpui_platform_windows/src/{window.rs,events.rs,platform.rs}`; `crates/gpui_platform_linux/src/linux/{x11/window.rs,wayland/window.rs}`. Not read by this author (carried from 07 as **[07]**): the Zed repo (`gpui_tokio`, bundle scripts), gpui-kit, Wayland `display_id` → `wl_output` mapping, WARP code paths, the web sources 07 cites.
- Web: crates.io API on 2026-12-19 (`gpui` 0.3.0 and `gpui_platform` 0.3.0, both 2026-12-09; `tray-icon` 0.28.0 with features `ksni` and default `libappindicator`; `velopack` stable 1.2.161; `single-instance` 0.3.3 from 2021; `auto-launch` 0.6.1; `keyring` 4.2.0; `cargo-packager` 0.11.8 from 2025-11-27); Velopack docs through Context7 (Rust getting started, signing, Windows install location). https://www.plodo.io/#/start (product flow, FAQ); crates.io / lib.rs pages for `reqwest-eventsource` (0.6.0, last release 2024-03, reqwest 0.12), `eventsource-stream` (0.2.3, parser only, transport-agnostic), `reqwest-sse` (0.2.0, 2026-05, reqwest 0.13), `eventsource-client` (0.18.2, 2026-11, own hyper transport).
- Not done: no GPUI code was compiled or run; `tray-icon`, `interprocess`, `objc2`, `x11rb` and `windows` crate APIs were not looked up (their calls in §4 are from general knowledge and are spike items); Tavily (not needed); `ScreenSelectionDropdown.vue` was not re-read and is cited through `02`; `ConfigureAuthenticationExtension.cs` was read in revision 1.

### SSE crate decision (for the record)

| Option | Verdict |
|---|---|
| `reqwest` + `eventsource-stream` (parser over `bytes_stream()`), own reconnect loop | **Chosen.** We need our own loop anyway (fixed 1→64 s backoff, `terminate` semantics, state reporting, header/query auth switch). Parser crate is tiny, stable and transport-agnostic, so the reqwest version is ours to pick |
| `reqwest-eventsource` | Not chosen: bundles its own retry policy we would have to disable; last release March 2024, tied to reqwest 0.12 |
| `eventsource-client` (LaunchDarkly) | Not chosen: brings a second HTTP stack (hyper transport) beside reqwest; actively maintained, good second choice if the parser crate misbehaves |
| GPUI's `http_client` crate (`gpui_http_client`) | Not chosen: it is an abstraction that still needs a backend, and keeping `plodo-api` free of GPUI is worth more than sharing a client |
| Hand-rolled parser | Fallback in S3; the server emits only `event:` and `data:` lines |

JWT handling: no verification on the client (it has no key and needs none). `plodo-core::jwt` splits on `.`, base64url-decodes the payload, and reads `exp`, `session_id`, `role` with `serde_json`. No JWT crate.


---

## 18. Revision log (round 1)

Note after the GPUI retarget: this log is history. Spike ids (S1–S6, S5a/S5b), Rune API names and file paths in it refer to the archived Rune plan, not to the sections above. Mapping of spike ids: old S1 → S1 + S2 + S4; old S2 → S3; old S3 → S7; old S4 → S5; old S5a/S5b → S6a/S6b; old S6 → S8.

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

## 19. Revision log (retarget to GPUI)

Trigger: user decision relayed by the coordinator on 2026-12-19, after review round 1 was closed. Input: `07-gpui-research.md`. The Rune plan is archived as `00-migration-plan.rune-v1.md`.

**Verified in GPUI source before relying on 07** (clone at `/srv/dev/tmp/gpui-src/gpui`, tag `v0.3.0`; nothing was built or run):

| Claim in 07 | Result |
|---|---|
| `WindowKind::PopUp` levels and styles per OS | Confirmed: macOS NSPanel, `NonactivatingPanel`, level 101, `CanJoinAllSpaces|FullScreenAuxiliary`; Windows `WS_EX_TOOLWINDOW|WS_EX_TOPMOST` without `NOACTIVATE`; X11 override-redirect. Added: Windows shows with `SW_SHOWNOACTIVATE` when `focus: false`, and answers `WM_MOUSEACTIVATE` with `MA_ACTIVATE` |
| `set_input_region` per OS | Confirmed: Wayland only at 0.3.0; X11 on main; default impl is an empty function, so macOS/Windows silently do nothing |
| `inactive_frame_interval` default | Confirmed 33.3 ms, and it is applied when the window is inactive. Refined: only this one needs `None` (G7) |
| `observe_displays` | Confirmed at 0.3.0, with platform hooks on macOS, Windows, Linux |
| `paint_image` alpha | Settled: no alpha parameter; element opacity applies (G3) |
| DirectComposition + layered click-through | Confirmed the ingredients (`WS_EX_NOREDIRECTIONBITMAP` when DComp is used; `GPUI_DISABLE_DIRECT_COMPOSITION` is read). The outcome is a spike (S1). `HTTRANSPARENT` removed as a fallback (G4) |
| 0.3.0 vs main | Confirmed: 316 commits, 34 breaking fragments; `set_bounds`, X11 input region, Windows headless renderer are main-only. Corrected: windowing-mode APIs are already in 0.3.0 (G2); headless screenshots exist in 0.3.0 for Linux and macOS (G6) |
| crates | `single-instance` is stale (G5); `tray-icon` 0.28.0 has a `ksni` feature (confirmed on crates.io) |

**Sections changed**

| Section | Change |
|---|---|
| Title, status, legend | GPUI; new tag **[07]**; statement that nothing is compiled |
| §1 | Scope row and non-goals name GPUI |
| §2 | C6–C8 (Rune corrections) retired; G1–G7 (corrections to 07) added |
| §3 | Approach column rewritten for GPUI and gap-filling crates; rows for launch at login and no MSIX |
| §4 | Rewritten: 4.1 decision "Why GPUI over Rune" with trade-offs and the Rune-fallback triggers; 4.2 pin policy (`=0.3.0`, no gpui-kit, one upgrade); 4.3 shell, tray (`tray-icon` + `async_channel`), hide = close window, single-instance socket; 4.4 overlay window options per OS; 4.5 `overlay_platform` FFI and the Windows attempt order; 4.6 displays; 4.7 prefs and credentials; 4.8 vendored `gpui_tokio`; 4.9 Velopack; 4.10 test support |
| §5 | Workspace: `overlay_platform`, `gpui_tokio.rs`, `tray.rs`, `single_instance.rs`, `platform_env.rs`, new crate `plodo-snap`; state as entities; vote path through the channel bridge |
| §6 | Unchanged except spike ids, B15 (logical pixels, now "preserve"), B18 API name |
| §7 | 7.1, 7.2 unchanged (pure physics, no GPUI). 7.3 rewritten: one `canvas`, `paint_image`, `request_animation_frame`. 7.4 API column |
| §8 | Matrix rewritten: who provides each capability (GPUI or our FFI); GNOME runs on XWayland; Wayland/X11 choice; degradation rule is ours (no capability API); 8.1 rewritten (no CPU painter in GPUI) |
| §9 | Tokens, screens, counter semantics unchanged. 9.2 GPUI theme mapping; 9.3 build column (all hand-rolled); 9.6 scenes via `plodo-snap`; 9.7 same requirements with GPUI APIs |
| §10 | Same layers and intent; tooling is `#[gpui::test]` + `plodo-snap` (`HeadlessAppContext`); new rows for idle-zero-frames and platform-glue self-tests; Windows has no headless snapshots on 0.3.0 |
| §11 | Velopack artefacts, signing through `--signTemplate`/notary profile, no MSIX, dmg made by CI; §11.4 kept (compat YAML is now also the only bridge for 1.0.2); §11.5 Velopack `UpdateManager` + fallback updater; §11.6 bridge direction explained, install dir `%LocalAppData%\PlodoPresenter` |
| §12 | No Rune pin checks; `vpk`; nightly canary against GPUI main |
| §13 | G0 unchanged. M0: eight spikes (07's seven, widened, plus S8), 18 d. M2 7, M3 10, M4 7, M5 4, M6 8.5. Total ≈68 (55–85) |
| §14 | Register rewritten around GPUI: R1 churn, R2 own glue, R3 Windows DComp, R3b macOS level, R5 Velopack, R17 no CPU painter, new R20–R22. Fallbacks reordered: F-B, Rune, F-A |
| §15 | Side-by-side with the Rune estimate |
| §16 | Q1 rewritten (fallback choice only); Q3 wording; new Q11 (Velopack), Q12 (launch at login) |
| §17 | GPUI files read; what was carried from 07 unread |

**Kept as they were:** gate G0 and Q5; SSE and auth findings (§6.1); bug decisions (§6.2); backend recommendations (§6.3); particle model and its oracle test (§7.1–7.2); sparkline semantics and goldens (§9.4); design tokens, the three disagreements with 06, screens and copy (§9.1, §9.5); accessibility requirements (§9.7); `/v1/app/latest` compat files (§11.4); legacy-install rules (§11.6); the round-1 revision log (§18).

Sibling docs: a "superseded by 07" note was added at the top of `05-rune-research.md`; its body and 07's body were left as written.

