# GPUI research (target candidate replacing Rune), gathered 2026-12-19

Scope: can the presenter app (see 00–02, 06) be written on GPUI? The app needs a small fixed-size settings/session window, a system tray,
a transparent, frameless, always-on-top, click-through, non-focusable full-screen overlay per display that draws emoji particles over
full-screen slideshows, auto-update, and signed installers on Windows/macOS/Linux.

**Evidence conventions.** "src:" means read in source. Sources were cloned on 2026-12-19:
- `zed-industries/gpui` @ `b3503fcd` (main), tag `v0.3.0`. Clone: `/srv/dev/tmp/gpui-src/gpui`.
- `zed-industries/zed` @ `ea378e1a`. Clone: `/srv/dev/tmp/gpui-src/zed`.
- `longbridge/gpui-kit` @ `ac69073c`. Clone: `/srv/dev/tmp/gpui-kit-src/gpui-kit`.

Paths below are relative to those repos. "web:" means a URL. **[UNVERIFIED]** marks a claim that was not confirmed in source or a primary
document, or that has not been run. Nothing in this document has been built or run on a desktop.

## 0. Premise correction

The coordinator's brief assumed GPUI lives in `zed/crates/gpui`. **It no longer does.** On 2026-12-09 GPUI moved into its own repository,
https://github.com/zed-industries/gpui, which is the URL the user gave. Evidence:
- web: Zed blog post "GPUI Has Its Own Repository", Nathan Sobo, 2026-12-09, https://zed.dev/blog/gpui-own-repository.
- web: zed PR #68052, merged 2026-12-09, removed all `gpui*` crates from the Zed workspace.
- src: Zed now depends on GPUI by git rev, not through crates.io. `zed/Cargo.toml:508-515` has
  `gpui = { git = "https://github.com/zed-industries/gpui", rev = "ae352876787d…" }`, and does the same for `gpui_platform`,
  `gpui_macros` and the rest.
- src: `gpui_tokio` stayed in Zed. It is `publish = false` and does not exist on crates.io.

---

## 1. Release and stability story

| Item | Finding | Evidence |
|---|---|---|
| Latest crates.io release | `gpui` **0.3.0**, 2026-12-09, Apache-2.0. Before it: 0.2.2 (2025-10-22), 0.2.1, 0.2.0 (2025-10). `gpui_platform` 0.3.0 is new (2026-12-09). | crates.io API |
| How apps depend on it | Two crates: `gpui` (types) and `gpui_platform` (OS backend, `gpui_platform::application()`). README: "Upgrade both crates together." Zed itself pins a **git rev**. | README.md; docs/src/installation.md; zed/Cargo.toml:508 |
| Stability statement | "GPUI is pre-1.0 … releases can include breaking API changes." No MSRV; tracks latest stable Rust. | README.md "Pre-1.0 Status" |
| Churn since 0.3.0 | 316 commits in 10 days (v0.3.0..main). The pending notes hold **34 breaking**, 28 added, 28 changed and 172 fixed fragments. Breaking examples: `BackgroundExecutor::timer` return type, screenshots now return `BgraImage`, crates renamed (`gpui_wgpu`→`gpui_renderer_wgpu`, …), `App` owns the menu bar, `links = "gpui"` (main only, not in v0.3.0). | `release_notes/{breaking,added,changed,fixed}/`; web: https://gpui.rs/docs/reference/release-notes/ |
| Release cadence | Releases are published from Zed's `publish_gpui.yml` workflow. A maintainer said the intent is recurring releases "following the weekly release cadence you know from Zed" (2026-10-30), and on 2026-12-11 said the release infrastructure now exists. Actual future cadence: **[UNVERIFIED]**. | RELEASING.md; web: zed discussion #55271 |
| Deprecation policy | A deprecated API ships for one release, then is removed in the next breaking release. Migration guide: gpui.rs/docs/reference/migrations. | RELEASING.md §2 |
| License | Apache-2.0 (relicensed for the move; crate 0.1.0 in 2022 was MIT). Bundled fonts have their own licenses. | LICENSE-APACHE; README |
| Maintainers | Zed Industries "maintains GPUI's core and keeps merge rights". Talks with adopting companies about shared stewardship. Commits since 2026-09: Lukas Wirth 261, Anthony Eid 64, Kirill Bulatov 25, others ≤15. Repo: 7,980 stars, 348 open issues (2026-12-19). | blog; `git shortlog`; `gh api` |
| Contribution model | PRs are accepted: bug fixes, docs and examples via an issue first; core features via a Discussion first. Rune, by contrast, accepts no PRs. | README "Contributing"; CONTRIBUTING.md |
| Who ships on it | Zed (editor) and Delta (Zed's successor product, desktop and web). Longbridge Pro, via gpui-kit. GitComet, OpenLogi and Quiet.md are named by Phoronix. Showcase: gpui.rs/community, awesome-gpui. | blog; web: phoronix.com/news/Zed-Splits-Out-GPUI; gpui-kit README |

**Forks and snapshots in the ecosystem.** These matter because types from different sources are different types:
- `gpui-pre` (crates.io 0.3.16, 2026-12-07): snapshot of `zed@344bcda`. gpui-kit ≤0.13 used it.
- `gpui-ce`, the "Community Edition" (github.com/gpui-ce/gpui-ce; crates.io 0.3.0, 2026-10-20; 1.8k stars): a community fork created in 2025-12 after Zed
  stepped back from community PRs. It is less relevant now that upstream is standalone. **[UNVERIFIED]** whether it will be maintained long-term.
- `gpui-fast` (longbridge/gpui-fast, 0.1.23, 2026-12-14): Longbridge's fork with rendering and layout optimisations. It is an optional backend in gpui-kit 1.0.
- **Recommendation:** use upstream `gpui`/`gpui_platform` only.

## 2. Platform support

| Platform | Backend | Status | Evidence |
|---|---|---|---|
| macOS | AppKit + Metal (`gpui_renderer_metal`). Needs full Xcode for `metal`/`metallib`, or the `runtime_shaders` feature. | Production (Zed, Delta). Needs `gpui_platform/font-kit` or text is invisible. | docs/src/platforms/macos.md; troubleshooting.md |
| Windows | Win32 + Direct3D 11 (`gpui_renderer_d3d11`), DirectWrite, DirectComposition swap chain. Release builds use `fxc.exe` (`GPUI_FXC_PATH`). MSVC only. | Production (Zed for Windows). | docs/src/platforms/windows.md; `gpui_renderer_d3d11/src/directx_renderer.rs:1517-1544` |
| Linux X11 | xcb + wgpu (Vulkan or GL), cosmic-text | Production (Zed). | docs/src/platforms/linux.md |
| Linux Wayland | xdg-shell + optional wlr-layer-shell + wgpu | Production (Zed). There is no automatic fallback: GPUI picks Wayland when `WAYLAND_DISPLAY` is set and does not retry X11. | linux.md "Platform notes" |
| FreeBSD, Web (wasm), iOS (experimental) | — | Not needed here | README |

## 3. Window options: exact APIs

Most rows are from `crates/gpui/src/platform.rs` `WindowOptions` (main :3067; v0.3.0 :~2840).

| Need | GPUI API | Per-OS behaviour (src) | In 0.3.0? |
|---|---|---|---|
| Transparent | `WindowOptions.window_background = WindowBackgroundAppearance::Transparent`; `Window::set_background_appearance` | macOS: `setOpaque:` (`gpui_platform_macos/src/window.rs:2069`). Windows: accent policy via `set_window_composition_attribute(…, 2)` (`gpui_platform_windows/src/window.rs:2407`) plus a DComp swap chain. Wayland/X11: transparent surface or ARGB visual. | yes |
| Blur / Mica | `Blurred`, `MicaBackdrop`, `MicaAltBackdrop` ("Not always supported") | — | yes |
| Frameless | `titlebar: None`, `window_decorations: Some(WindowDecorations::Client)`; `PopUp` kind has no frame | Windows PopUp: `WS_EX_TOOLWINDOW` + style 0 + `hide_dwm_border`. macOS PopUp: NSPanel. | yes |
| Always on top | `kind: WindowKind::PopUp` | **macOS**: NSPanel + `NonactivatingPanel`, `setLevel: NSPopUpWindowLevel` (101), `CanJoinAllSpaces \| FullScreenAuxiliary` (`macos/src/window.rs:1087,1363`). Electron used `"screen-saver"` level (1000), which is higher; staying above Keynote/PowerPoint full screen at level 101 is **[UNVERIFIED]**, and an FFI `setLevel:` may be needed. **Windows**: `WS_EX_TOOLWINDOW\|WS_EX_TOPMOST` (`windows/src/window.rs:907`). **X11**: override-redirect + `_NET_WM_WINDOW_TYPE_NOTIFICATION` (`x11/window.rs:555,646`). **Wayland**: PopUp is an ordinary toplevel, so not on top; use `LayerShell`. | yes |
| Overlay layer (Wayland) | `WindowKind::LayerShell(LayerShellOptions { namespace, layer: Layer::Overlay, anchor, exclusive_zone, margin, keyboard_interactivity: KeyboardInteractivity::None })`. Returns `LayerShellNotSupportedError` without `zwlr_layer_shell_v1`. Works on wlroots compositors and KDE. **GNOME/Mutter lacks it.** | `gpui/src/platform/layer_shell.rs`; `linux/wayland/window.rs:166`; example `examples/layer_shell.rs` | yes |
| Click-through | `Window::set_input_region(Option<&[Bounds<Pixels>]>)`; `Some(&[])` makes the whole window pass input through. | **Wayland**: yes (0.3.0). **X11**: SHAPE 1.1 input region, **main only** (`release_notes/added/x11-input-region.md`). **macOS and Windows: no-op** (default trait impl, `platform.rs:1542`). FFI is needed there; see §11. | Wayland only |
| Non-activating / no focus | `focus: false`; PopUp on macOS is `NonactivatingPanel`. | Windows PopUp does **not** set `WS_EX_NOACTIVATE`, so FFI is needed. X11 override-redirect windows take no focus from the WM. | yes |
| Window kinds | `Normal`, `PopUp`, `AnchoredPopup(PopupOptions)`, `Floating`, `LayerShell(..)` (Linux+wayland feature), `Dialog` | `platform.rs:3310` | yes (incl. AnchoredPopup) |
| Place on a display | `WindowOptions.display_id: Option<DisplayId>` plus `window_bounds: Some(WindowBounds::Windowed(display.bounds()))`. On Wayland, layer-shell uses `display_id` to pick the `wl_output` (`wayland/client.rs:1338`). | macOS matches NSScreen by id (`macos/src/window.rs:1096`) | yes |
| Enumerate displays | `App::displays() -> Vec<Rc<dyn PlatformDisplay>>`, `App::primary_display()`; `PlatformDisplay::{id, uuid, bounds}` | `app.rs:1870-1879` | yes |
| Hot-plug | `App::observe_displays(\|DisplayEvent, &mut App\|)` with `DisplayEvent::{Added(id), Removed(id), Changed{id, changes}}`. Implemented on macOS, Windows and Linux; no-op on web. | `app.rs:2032`; `platform.rs:145`; each platform's `on_displays_changed` | yes |
| Size/position after open | `Window::set_bounds(bounds, display_id)` (**main only**, `release_notes/added/window-set-bounds.md`; resize-only on Wayland). In 0.3.0: `window_bounds` at open, `Window::bounds()`, `is_resizable: false`, `is_movable`, `window_min_size`. | `window.rs:3255` | partial |
| Frame throttling | **`inactive_frame_interval` defaults to ~30 fps** (33 ms), and so do `low_power_frame_interval` and `thermal_frame_interval` (~60 fps). An unfocused overlay is always "inactive", so these **must be set to `None`** for 60 fps particles. | `platform.rs:3103-3119`; v0.3.0 default `Duration::from_micros(33_333)` | yes |
| Hide Dock icon (macOS) | `App::set_activation_policy(ActivationPolicy::Accessory)` (macOS-only), or `LSUIElement` in Info.plist | `app.rs:2418` (v0.3.0 :2370) | yes |
| Keep running with no window | `Application::with_quit_mode(QuitMode::Explicit)` / `App::set_quit_mode` | `app.rs:322,557` | yes |
| Native handle for FFI | `gpui::Window` implements `raw_window_handle::HasWindowHandle + HasDisplayHandle` | `window.rs:8558` | yes |

## 4. System tray

- **GPUI has no tray API.** A grep for NSStatusItem, Shell_NotifyIcon or StatusNotifier in `crates/` finds nothing.
- Zed PR #44047 ("gpui: Add Tray support", huacnlee) was **closed unmerged** on 2025-12-12. The maintainer said "without a Zed use case, I can't validate this code" (web: github.com/zed-industries/zed/pull/44047).
- gpui-kit declined to add a tray (issue #3843, 2026-11-27). The maintainer recommends **`tray-icon` (with `ksni` on Linux) alongside GPUI**.

Options:

| Crate | Fit | Notes |
|---|---|---|
| `tray-icon` 0.28.0 (2026-12-03, tauri-apps), `ksni` feature on Linux | **Recommended** | macOS: create the tray on the main thread after the run loop starts, i.e. inside `Application::run(\|cx\| …)`; GPUI drives NSApplication. Windows: it needs a Win32 message loop on the creating thread, and GPUI's main thread pumps one, so creating it inside `run` should work **[UNVERIFIED]**. Linux: the `ksni` backend runs D-Bus on its own thread, so there is no GTK loop and nothing to pump. Events: `TrayIconEvent::set_event_handler` / `MenuEvent::set_event_handler` forward into an `async_channel`, and a `cx.spawn` loop maps them to GPUI actions. That loop is the pattern Ropy uses (gpui-kit #3843). (web: docs.rs/tray-icon) |
| `ksni` 0.3.9 directly | Linux only | StatusNotifierItem. GNOME needs the AppIndicator extension, as with Rune. |
| `gpui-tray` 0.3.0 (domenkozar) | **Not usable today** | Native AppKit, Shell_NotifyIconW and zbus SNI backends, with GPUI `MenuItem`/actions integration. But its published deps are `gpui ^0.2.2` / `gpui-pre ^0.3.4` / `gpui-ce ^0.3` / `gpui-kit ^0.6`, none of which match `gpui 0.3.0` or gpui-kit 1.0 (crates.io deps API). It needs a fork or a version bump. Worth reading as a reference. |

**Tray-anchored main window.** Requirement: 01 §3, lines 85-88. The window is placed at the tray icon's bounds. `tray-icon` reports a `rect` in
`TrayIconEvent::Click` on macOS and Windows **[UNVERIFIED]**; with KSNI on Linux there is none, so fall back to cursor or display placement. Then open the
GPUI window with `window_bounds` at that point; to move it after opening, `set_bounds` needs main.

## 5. Animation, painting, text and emoji, assets

**Declarative animation**
- `Animation::new(Duration)` with `.repeat()`, `.repeat_synced()`, `.with_easing(f)`, `max_fps` and `steps`.
- `AnimationExt::with_animation(id, Animation, |el, t| …)` and `with_animations`. Source: `elements/animation.rs:14,148`.
- Springs: `SpringAnimation`, `SpringConfig` (`spring.rs:472`).
- Built-in easings: `ease_in_out`, `bounce`, …
- `App::reduce_motion` is respected.
- Example: `examples/animation.rs`.

**Per-frame loop** (the requestAnimationFrame equivalent; best for a particle system)
- `Window::request_animation_frame()` (`window.rs:3016`) or `on_next_frame(cb)`.
- In `render`, compute particles from `Instant` elapsed and call `window.request_animation_frame()` while any particle is alive.
- Draw with `canvas(prepaint, paint)` (`elements/canvas.rs:11`).

**Custom painting**, called inside the canvas paint closure
- `Window::paint_quad(PaintQuad)` (:5305)
- `paint_path(Path, Background)` (:5419)
- `paint_image(bounds, image_bounds, corners, Arc<RenderImage>, frame_index, grayscale)` (:5771)
- `paint_svg` (:5676), `paint_glyph` (:5486), `paint_emoji(origin, font_id, glyph_id, size)` (:5617)
- `paint_layer`, `with_absolute_element_offset`
- `Transformation` (rotate/scale) exists for `svg()` elements (`elements/svg.rs:67`).
- Per-sprite opacity: **[UNVERIFIED]** whether `paint_image` takes an alpha. Options are element `.opacity()` on `img()` children, or pre-multiplied sprite variants. Spike S3.

**Images**
- `img(ImageSource)` element.
- Raster decoding through the `image` crate feature (PNG, WebP, GIF frames).
- SVG through `resvg`/`usvg`. `svg()` is a monochrome, tinted icon; `img()` renders full-colour SVG **[UNVERIFIED]**.
- Assets come through the `AssetSource` trait, e.g. embedded with `rust-embed`.

**Emoji**
- The current app draws **Twemoji PNG sprites** (02 §4.2). The direct port is to bundle the Twemoji PNG or SVG assets (CC-BY 4.0) and `paint_image` them. This avoids colour-emoji font differences between OSes.
- Colour emoji text also works: `ShapedGlyph.is_emoji` goes through `paint_emoji` on CoreText, DirectWrite and cosmic-text. On Linux it depends on an installed colour-emoji font, so it is not pixel-identical across OSes.

**Fonts**
- Load custom fonts with `cx.text_system().add_fonts(...)` (`TextSystem::add_fonts`, verified at v0.3.0).
- The theme needs Lato and a monospace font (06).

## 6. Async

- The GPUI executor runs foreground tasks on the UI thread (`cx.spawn`, `cx.spawn_in(window, …)`) and background tasks on its own pool (`cx.background_spawn`, `Send + 'static`). A `Task` cancels when dropped; call `.detach()` to let it outlive the handle (docs/src/concepts/async.md).
- `reqwest` needs a tokio runtime. GPUI does not provide one, and `gpui_tokio` is not published. Two patterns:
  1. Vendor the ~60-line Apache-2.0 `gpui_tokio` (`zed/crates/gpui_tokio/src/gpui_tokio.rs`). It holds a 2-worker runtime in a GPUI `Global`, and `Tokio::spawn(cx, fut) -> Task<Result<R, JoinError>>` cancels the tokio task when the GPUI task drops.
  2. Own a tokio runtime and bridge to GPUI with `async_channel`.
- SSE pattern for the API (`03-api-contract.md`):
  - Run `reqwest` + `eventsource-stream` (or `reqwest-eventsource`) on tokio, with backoff/reconnect there.
  - Send parsed `Vote` events to `async_channel::Sender`.
  - A foreground `cx.spawn(async move |this, cx| while let Ok(ev) = rx.recv().await { this.update(cx, \|s, cx\| { s.on_vote(ev); cx.notify(); })?; })` updates the session entity.
  - Overlay windows observe that entity. Entities are shared across windows in one `App`, so there is no IPC.
- Tests: real network I/O trips "Parking forbidden". Inject a channel-fed fake SSE source and use `cx.executor().allow_parking()` only where needed.

## 7. Testing

- `#[gpui::test]` with the `test-support` feature, `TestAppContext` (no window) and `VisualTestContext::from_window` (windowed element tree, `simulate_click`, `simulate_keystrokes`, `simulate_input`).
- Deterministic scheduler: seeds, `ITERATIONS`/`SEED`, `run_until_parked`, `executor().advance_clock(d)`, executor timers.
- Leak detection, `#[gpui::property_test]` (proptest). Source: docs/src/concepts/testing.md; `examples/testing.rs`.
- Animation tests: drive time with `advance_clock` and assert particle state in the model. Keep the physics a pure function, testable without GPUI.
- **Screenshot/headless rendering**: `current_headless_renderer` renders real pixels with Metal (macOS) and wgpu (Linux), and Direct3D 11 on Windows **on main only** (`release_notes/added/windows-headless-renderer.md`). Screenshots return `BgraImage` on main (breaking vs 0.3.0).
- `gpui_visual_tests` (in-repo, not published **[UNVERIFIED]**) shows a PNG-catalog-plus-compare pipeline the app can copy.
- `VisualTestPlatform` is "macOS-only for now" (`platform/visual_test.rs:1`).
- Headless app mode: `Application::with_windowing(WindowingRequest::Headless)` (main), "Windows lay out and handle input but draw nothing".
- Compared with Rune: Rune ships `--snap` PNG, `--tree` and `--script` CLI tooling. GPUI has the test harness and renderers but no CLI snapshot tool, so the app must build a small `render_scenes`-style binary.

## 8. Packaging, auto-update, signing

**What Zed does** (`zed/script/`)
- macOS: `bundle-mac` uses a **fork of cargo-bundle** (`cargo-bundle v0.6.1-zed`, git), then `codesign --options runtime` with entitlements, `notarytool`, and a DMG.
- Windows: `bundle-windows.ps1` uses **Inno Setup** plus Azure signing (Trusted Signing env vars `AZURE_TENANT_ID/CLIENT_ID/CLIENT_SECRET`).
- Linux: `bundle-linux` builds a `.tar.gz`, with Flatpak as an option.
- Updates: Zed uses its own update server and `auto_update` crate, which are not reusable.
- **GPUI provides nothing here.** This is a gap compared with Rune, which ships `rune bundle` (signed .app/.dmg, MSIX, .deb, AppImage) and `rune-update`, which includes `ElectronYamlFeed` for migrating Electron-era installs.

| Tool | Formats | Update | Status | Fit |
|---|---|---|---|---|
| **Velopack** (crate `velopack`, `vpk` CLI) | Windows Setup.exe/MSI, macOS .pkg/.app, Linux AppImage; delta packages | `UpdateManager` + `HttpSource`/GitHub source; background updates | Active: 1.3.39 prerelease 2026-10-17, 1.2.161 stable 2026-09-29. Built-in signing/notarisation incl. Azure Trusted Signing. **`vpk` needs the .NET 8 SDK.** | **Recommended** for installers + auto-update |
| cargo-packager (+ `cargo-packager-updater`) | .app, .dmg, NSIS, WiX MSI, .deb, AppImage, pacman | Tauri-style signed JSON endpoint | Last release 0.11.8 on **2025-11-27**, so likely stagnant **[UNVERIFIED]** | Fallback |
| cargo-bundle | .app, .deb, .msi (basic) | none | Zed uses a fork | Not recommended alone |
| self_update 1.4.0 | — (replaces binary from GitHub Releases) | yes | active | OK for Linux tarball/AppImage only |

**Electron migration gap.**
- Existing users have electron-builder installs that read `latest.yml`. Neither Velopack nor cargo-packager reads that feed.
- Plan a **bridge release**: a final Electron build whose `latest.yml` points to the new Velopack Setup, or a manual-download notice.
- Velopack's "automatic migrations" cover Squirrel, not electron-builder NSIS **[UNVERIFIED]**.

## 9. UI components: gpui-component / gpui-kit

**Naming**
- longbridge/gpui-component was renamed **longbridge/gpui-kit**: 23.5k stars, 59 open issues, pushed 2026-12-19.
- Crates: `gpui-kit` 1.0.0 (umbrella, 2026-12-14), `gpui-component` 1.0.0, `gpui-base`.
- Version history: weekly 0.x releases through 0.13.0 (2026-12-07), then **1.0.0 a week later**. It went from 0.7 to 1.0 in about 10 weeks.

**Pinning**
- 1.0 pins **`gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"`** (`Cargo.toml:63-64`). Optional backend: `gpui-fast`.
- The repo's `release-notes.md` stops at v0.8.0. For 1.0 rely on the README and `Cargo.toml`.

**Components** (`crates/component/src/`)
- Button, ButtonGroup, Switch, Checkbox, Radio, Select/Combobox (dropdown), Tab/TabBar, Input, Form, Slider, Tooltip, Popover, Dialog, Notification, Menu, Kbd, Label, Icon, Avatar, Badge, Tag, Setting, TitleBar, WindowBorder, and others ("75+").
- Also AccessKit roles and a headless UI-integration test harness.

**Maturity**
- Used in Longbridge Pro, "a publicly shipped commercial desktop application" (README).
- Weekly breaking 0.x releases until 1.0.
- Its maintainer agent bot triages issues (#3843 was answered by "Noop (rust-maintainer) · AI agent").

**Fit for plodo**
- The settings window needs ~6 controls: tabs, switches, dropdown, buttons, copy button, emoji palette (00/02/06).
- The visual style (06: `#1B1464` primary, rounded pill buttons, Lato) is custom anyway. Two choices:
  - **(a)** Hand-roll ~6 components on plain `div()` + `gpui` styling. No version lock, about 1–2 days of work.
  - **(b)** Use gpui-component themed to plodo, and accept that `gpui` stays pinned to whatever gpui-kit pins.
- **Recommendation: (a)**, optionally borrowing gpui-component code (Apache-2.0).
- If (b), you **cannot** also track GPUI main. That would give two `App` types, and on main `links = "gpui"` makes cargo reject the graph.

## 10. Build requirements and GPU-less behaviour

| OS | Build | Runtime |
|---|---|---|
| macOS | Full Xcode (Metal compiler), or `runtime_shaders` | Metal (all supported Macs). Minimum macOS for a GPUI app is not stated (shader target 12.0) **[UNVERIFIED]** |
| Windows | MSVC Build Tools + Windows SDK (`fxc.exe` for release) | D3D11 GPU and driver. WARP (software) adapter code paths exist (`directx_atlas.rs:425`, `DXGI_ADAPTER_FLAG_SOFTWARE`), so VMs without a GPU likely run **[UNVERIFIED]**. `GPUI_DISABLE_DIRECT_COMPOSITION` env toggle exists (`gpui_platform_windows/src/platform.rs:276`); its effect on transparency is **[UNVERIFIED]**. |
| Linux | `build-essential pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1` | A Vulkan or GL adapter through wgpu (`wgpu::Backends::all()`, `wgpu_context.rs:209`). On VMs, llvmpipe/lavapipe should work but slowly **[UNVERIFIED]**. Recommended runtime patches: `calloop` and `khronos-egl` forks (README "Optional Dependency Patches"). |

## 11. Head-to-head vs Rune for this app

### Feature parity table

Status is GPUI's.

| Capability (source doc) | GPUI status | Workaround / note | Rune (05) |
|---|---|---|---|
| Fixed-size settings window, hidden on close (01 §2) | supported | `is_resizable:false`; intercept close with `Window::on_window_should_close` → hide (verified at v0.3.0); `QuitMode::Explicit` | supported |
| Hide from Dock (macOS) | supported | `set_activation_policy(Accessory)` / LSUIElement | supported |
| Tray icon + menu (01 §4) | **missing** in GPUI | `tray-icon` (ksni on Linux), events → `async_channel` → actions | supported (`App::tray`; macOS overlay-shell caveat) |
| Window anchored to tray bounds | partial | tray-icon rect on macOS/Windows **[UNVERIFIED]**; Linux has none | unknown |
| Transparent overlay | supported | `WindowBackgroundAppearance::Transparent` | supported |
| Frameless, no taskbar entry | supported | `PopUp` (Windows `WS_EX_TOOLWINDOW`) | supported |
| Always on top over full-screen slides | partial | macOS NSPopUpWindowLevel + FullScreenAuxiliary (maybe FFI `setLevel:` to screen-saver level); Windows `WS_EX_TOPMOST` (not over exclusive-fullscreen D3D apps; PowerPoint slideshow is normally not exclusive **[UNVERIFIED]**); X11 override-redirect; Wayland LayerShell Overlay | supported (`WindowOptions::overlay`) |
| Click-through | **partial** | Wayland: `set_input_region(Some(&[]))` (0.3.0). X11: same on main, or FFI `xcb shape_rectangles(SO::SET, SK::INPUT, …, &[])` via `RawWindowHandle::Xcb` on 0.3.0. macOS: FFI `[[ns_view window] setIgnoresMouseEvents:YES]` via `RawWindowHandle::AppKit`. Windows: FFI `SetWindowLongPtrW(GWL_EXSTYLE, ex \| WS_EX_LAYERED \| WS_EX_TRANSPARENT \| WS_EX_NOACTIVATE)`. **Risk**: GPUI uses a DirectComposition swap chain + `WS_EX_NOREDIRECTIONBITMAP`, and layered + DComp is the documented black/white-window trap (wails #6088, gpui-kit #4219). Spike S1. | supported (`set_click_through`, all OSes) |
| Non-focusable | partial | macOS NonactivatingPanel ✓; X11 ✓; Wayland LayerShell `KeyboardInteractivity::None` ✓; Windows needs FFI `WS_EX_NOACTIVATE` | supported |
| One overlay per display | supported (except GNOME Wayland) | `display_id` + display bounds; LayerShell picks `wl_output`. **GNOME Wayland has no layer-shell**, so force X11 (XWayland) by clearing `WAYLAND_DISPLAY` or `with_windowing(Windowed(GraphicalEnvironment{wayland_display: None, ..}))` (main) **[UNVERIFIED]**; per-monitor placement under XWayland **[UNVERIFIED]** | partial (same GNOME gap; XWayland ignores DisplayTarget) |
| Display hot-plug | supported | `App::observe_displays` → open/close overlays | missing (app responsibility) |
| 60 fps particle loop | supported | `canvas` + `request_animation_frame`; **set `inactive_frame_interval: None`** (plus low-power and thermal) | supported (springs, 120 Hz) |
| Emoji sprites | supported | bundled Twemoji PNG/SVG + `paint_image`; per-sprite alpha/scale: spike S3 | unknown (spike) |
| Theme (06): rounded, pill, Lato, colours | supported | Tailwind-like styling; `add_fonts` | supported |
| Form controls | supported (hand-roll) or gpui-component 1.0 | see §9 | built-in |
| SSE + REST client | supported | tokio + reqwest via vendored `gpui_tokio` | supported |
| Clipboard copy | supported | `cx.write_to_clipboard(ClipboardItem::new_string(..))` | supported |
| Open URL / external | supported | `cx.open_url` | supported |
| Single instance | missing | `single-instance` crate or a named lock/socket | supported |
| Launch at login | missing | `auto-launch` crate | supported |
| Settings persistence | missing (by design) | `serde` + `directories` file | supported (prefs) |
| Logging | n/a | `tracing` + `tracing-appender` | — |
| Installers + signing | missing | Velopack (`vpk`, signing/notarisation built in) or cargo-packager; Zed scripts as reference | supported (`rune bundle`) |
| Auto-update | missing | Velopack `UpdateManager`; bridge release from electron-builder `latest.yml` | supported (`rune-update`, `ElectronYamlFeed`) |
| Headless tests / snapshots | supported (harness) / partial (CLI) | `#[gpui::test]`, `advance_clock`, headless renderer (Windows D3D on main) | supported (`--snap`, virtual clock) |
| Accessibility | supported | AccessKit built in | partial |

### Better in GPUI
- Years in production behind Zed, and now Delta. Apache-2.0. Real crates.io releases with release notes and migration guides. Accepts PRs. A larger ecosystem: gpui-kit, gpui.rs showcase.
- Display hot-plug events. Native layer-shell. Deterministic test scheduler. AccessKit.

### Worse or missing in GPUI
- No tray.
- No click-through on macOS or Windows.
- Windows PopUp is not `NOACTIVATE`.
- No bundler or updater.
- No CLI snapshot tooling.
- Heavy churn: 34 breaking changes are queued 10 days after 0.3.0.
- Overlay windows throttle to 30 fps unless configured.

### Same in both
- GNOME Wayland has no layer-shell.
- Pre-1.0 API churn.
- The emoji rendering approach needs a spike.

## 12. Recommendation, risks, spikes

**Recommendation.** GPUI is a sound target. It is clearly more mature and better governed than Rune: production use, published releases, a PR-accepting maintainer team.
The cost is roughly **500–800 lines of platform glue** that Rune would have provided: tray, click-through and no-activate FFI, single instance, autostart,
packaging and update.

Dependency choice:
- **Pin `gpui = "=0.3.0"` and `gpui_platform = "=0.3.0"` from crates.io.** Do not use gpui-kit components; hand-roll the few controls.
- Write FFI shims for click-through and no-activate on macOS, Windows and X11, behind one `overlay_platform` module that uses raw-window-handle.
- Move to the next GPUI release when it ships (it adds X11 `set_input_region`, `Window::set_bounds` and the Windows headless renderer) by following the migration guide.
- Alternative: pin a **git rev** of main, as Zed does. Do this only if the X11 input region or `set_bounds` is needed before the next release, and accept weekly breakage.

**Top risks**
1. Windows transparent + click-through + DComp combination (black/opaque overlay).
2. macOS overlay level vs full-screen Keynote/PowerPoint in their own Space.
3. GNOME Wayland multi-monitor (shared with Rune).
4. API churn. Mitigate with an exact pin and quarterly upgrades.
5. Linux tray on GNOME needs the AppIndicator extension.
6. electron-builder → Velopack update migration.
7. VM/GPU-less rendering.

**Spikes before committing the plan.** Each is ½–1 day and runs on real hardware.

- **S1 – Windows overlay.**
  - Setup: GPUI 0.3.0 `PopUp` + `Transparent` + full-display bounds, then FFI `WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_NOACTIVATE`.
  - Check: transparency stays per-pixel, clicks pass to PowerPoint in slideshow mode, focus is never stolen, 60 fps holds.
  - If it fails: try `GPUI_DISABLE_DIRECT_COMPOSITION=1`, and try `WM_NCHITTEST → HTTRANSPARENT` without layered.
- **S2 – macOS overlay.**
  - Setup: `PopUp` + `Transparent` on each `NSScreen`, plus `setIgnoresMouseEvents:YES`.
  - Check: it is visible over Keynote/PowerPoint full screen (separate Space) at `NSPopUpWindowLevel`. If not, `setLevel:` to `NSScreenSaverWindowLevel`. Also verify the `Accessory` policy.
- **S3 – Particle rendering.**
  - Setup: `canvas` + `paint_image` of Twemoji PNGs. Measure 200 sprites with per-sprite scale and alpha at 60 fps with `inactive_frame_interval: None`.
  - Check: CPU/GPU cost on an integrated GPU. Fallback: `img()` children with `.opacity()` and absolute position.
- **S4 – Linux.**
  - KDE/Sway: `LayerShell{Layer::Overlay}` per output + `set_input_region(Some(&[]))`.
  - GNOME Wayland: forced X11/XWayland, override-redirect PopUp + xcb SHAPE FFI. Check per-monitor placement.
  - X11 session: the same.
- **S5 – Tray.**
  - `tray-icon` 0.28 created inside `Application::run` on all three OSes (ksni on Linux). Menu events map to GPUI actions. Get the icon rect for window anchoring.
  - Confirm no event-loop contention on Windows.
- **S6 – Packaging and update.**
  - Velopack `vpk pack` signed builds on CI for all three OSes, with an update from vN to vN+1.
  - Design the electron-builder bridge release.
- **S7 – SSE.**
  - Vendored `gpui_tokio` + `reqwest-eventsource` against the existing API (03), with reconnect, under `#[gpui::test]` using a fake source.
