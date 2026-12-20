# Rune research (anomalyco/rune), gathered 2026-12-19

> **Status (2026-12-19, final framework decision).** Rune is the primary target again (user decision: Rune primary, GPUI fallback; see `00-migration-plan.md` §4.0). This file is the current Rune research, body unchanged; where it and `00-migration-plan.md` §4 disagree, §4 wins (it was written from the Rune source at the pinned rev). An earlier note here said the target had changed to GPUI; that was true for one revision, archived as `00-migration-plan.gpui-v2.md`.

> **Errata (2026-12-19; superseded by `00-migration-plan.md` §4, which was written from the Rune source at rev `eb4f4795`).**
> - Overlay: use `App::overlay(OverlaySpec, state)` with `OverlayPlacement::FullScreen` / `OverlayInput::None` / `DisplayTarget::Id`, not `run_windows` + `WindowOptions::overlay` (that example's windowed path is "compile-checked, not exercised").
> - Risk 3 ("monitor enumeration is a startup snapshot") holds only for the `run_windows` factory. `App::on_displays`, `OverlaySpec::on_displays` and `rune::displays()` cover hot-plug.
> - Tray on macOS exists (`Tray::new`, `examples/background --accessory --tray`); the "not implemented" sentence belongs to `examples/overlay` only.
> - `rune bundle` formats are `app, app-zip, dmg, win-dir, win-zip, win-setup, msix, linux-dir, tar-gz, deb, appimage`; no universal-macOS support was found.
> - An overlay's `poll` returns "state changed", not "keep animating"; timed frames need `Tx::wake_after`.
> - Risk 2 (XWayland ignores `DisplayTarget::Id`) comes from issue #85 and was not confirmed in source; it is a spike item.

Sources: github.com/anomalyco/rune (README, PLAN.md, ARCHITECTURE.md, ELECTRON.md, examples/overlay, crates/rune/src/overlay.rs), issue #85, dev.to "Should anyone trust Rune?" (2026-12-18), Nathan Putnam review.

## What it is
- GPU-rendered Rust UI framework (own renderer, text, Taffy layout, analytic springs). MIT. macOS/Windows/Linux/iOS/Android/web.
- Created 2026-10-22; ~12k stars; 0 releases/tags. **Pre-release: pin a `dev` git rev** (`rune = { git = ..., rev = ... }`). 30-crate `0.0.0-dev.N` snapshots exist on crates.io as `rune-ui`.
- No PRs accepted; issues only (agent-triaged). Two main committers + bots. Review articles advise against products on it today: bus factor, API churn.
- Tooling: `rune new`, `rune dev` (hot reload), `rune bundle` (signed .app/.dmg, MSIX, .deb, AppImage), `rune-update` self-updater, headless `--snap` PNG, `--tree`, `--script`, virtual clock, `App::headless_runtime` for `cargo test`.

## Fit for presenter-app (Electron: tray, main window, transparent click-through celebration overlay)
- `examples/overlay`: one transparent, borderless, always-on-top, click-through window per display via `run_windows` + `WindowOptions::overlay(display)`; `set_click_through`. Direct match for CelebrationWindow.
- `App::overlay` (non-activating): macOS NSPanel, Windows WS_EX_NOACTIVATE|TRANSPARENT|LAYERED, X11 override-redirect w/ empty input shape, Wayland wlr-layer-shell.
- Tray: `App::tray` (macOS NSStatusItem, Windows Shell_NotifyIcon, Linux StatusNotifierItem; GNOME needs extension). Note the overlay example says macOS status items "not implemented" for the *overlay* shell path; ELECTRON.md says Tray exists. Verify at the pinned rev.
- Single instance, global shortcuts, notifications, login item, prefs, credentials, file dialogs exist. Linux native menus and context menus are partial (in-window fallback).
- Shared state across windows: `App::shared_window` removes IPC.
- Animation: springs, `Live<T>`, `Pixels`, per-frame motion at up to 120 Hz; headless snapshot/trace testing of animations.

## Risks / open questions
1. Maturity and API churn; pin rev, vendor-free but git dependency. Fork is the safety net.
2. **Linux GNOME Wayland**: no layer-shell. Overlays go through XWayland; interactive needs `xwayland_input: true`; XWayland path ignores `DisplayTarget::Id` (cannot place one overlay per monitor); non-interactive click-through overlay works. Presenter overlay needs no input, so likely fine, but multi-monitor on GNOME is a gap.
3. Monitor enumeration is a startup snapshot; hot-plug is app responsibility.
4. Transparency/click-through depends on WM; unsupported transparency falls back to opaque with a diagnostic.
5. Emoji rendering: Twemoji SVG/PNG assets vs colour-emoji fonts in rune-text; must be verified (spike).
6. Accessibility, installers and auto-update feeds for Electron-era releases (electron-builder / GitHub Releases) need a migration path; `rune-update` has `ElectronYamlFeed` and `GitHubReleasesFeed`.
7. Windowed paths in the overlay example are "compile-checked, not exercised on a desktop" per its README.
