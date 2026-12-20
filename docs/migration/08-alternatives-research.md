# 08 — Alternatives to Rune and GPUI for the presenter rewrite (gathered 2026-12-19)

## Re-score v2: macOS + Windows, churn tolerated (added 2026-12-19, lead architect)

This section supersedes the ranking in §1 and §3 below. The body of the document is unchanged and remains the evidence base.

**Why re-score.** Three user statements arrived after §3 was written:
1. The runtime targets are macOS and Windows. Linux is best-effort and does not block anything.
2. Pre-1.0 versions and breaking changes are not a worry: pin an exact version or rev and upgrade when convenient.
3. GPUI and Rune are seen as the popular, current choices; Slint is unknown to the user.

§3 gave API stability, governance and maturity 15 points and Linux breadth 7, and used "publishes releases and accepts PRs" as a gate that removed Rune. Under the new statements that gate is gone and those 22 points move elsewhere.

**Weights (sum 100, max score 300).** Scores are 0–3, judgement calls from §2 and from the source reading behind `00-migration-plan.rune-v1.md` (Rune), `00-migration-plan.gpui-v2.md` (GPUI) and the Slint check of 2026-12-19. Nothing was run on a desktop for any candidate.

| Criterion (weight) | Rune | GPUI | Slint | Tauri 2 + native ovl | iced | egui |
|---|---|---|---|---|---|---|
| Overlay on macOS + Windows: click-through, no-activate, topmost over full-screen slides (22) | 2.5 | 2 | 2 | 2 | 2 | 1.5 |
| Particle animation path, 60 fps sprites (10) | 2 | 3 | 1.5 | 2.5 | 3 | 3 |
| Tray, incl. click-to-toggle and icon rect (8) | 3 | 1 | 2.5 | 3 | 1 | 1 |
| Settings-UI fidelity, text quality, emoji (10) | 2.5 | 2.5 | 3 | 3 | 2 | 1 |
| Packaging, signing, updater (10) | 2.5 | 1 | 1 | 3 | 1 | 1 |
| Tests / snapshots (7) | 2.5 | 2 | 2.5 | 1.5 | 2.5 | 3 |
| Accessibility (4) | 1.5 | 2.5 | 2.5 | 3 | 0 | 2.5 |
| Effort to 2.0 on two OSes, i.e. how little glue we write (10) | 3 | 2 | 2.5 | 3 | 1.5 | 1 |
| Rust-native UI, the user's objective (9) | 3 | 3 | 2.5 | 1 | 3 | 3 |
| Ecosystem and momentum, incl. the user's perception (6) | 1.5 | 3 | 2 | 3 | 2.5 | 3 |
| API stability (2, near zero by instruction) | 0.5 | 1.5 | 2.5 | 3 | 1.5 | 2 |
| Governance / bus factor (2, kept as a risk, not a gate) | 0.5 | 2.5 | 3 | 3 | 1.5 | 2.5 |
| **Total (/300)** | **240.5** | **214** | **217** | **244.5** | **192.5** | **186** |

**Ranking:** Tauri 2 + native overlay 244.5 · Rune 240.5 · Slint 217 · GPUI 214 · iced 192.5 · egui 186.

**Reading it**

- **Slint no longer leads.** Its lead in §3 came from the stability and governance weight. Without it Slint and GPUI are level (3 points is noise): Slint is ahead on tray, DSL and effort; GPUI on the particle path and momentum.
- **Rune moves from "removed by a gate" to first among the Rust-native candidates.** The reason is plain: it is the only one that ships the overlay (click-through and no-activate on both OSes), tray with icon rect, bundler, and an updater that reads electron-builder feeds. That is the largest "overlay" score and the least glue.
- **Tauri is first on points and last on the user's objective.** It leads only because of packaging, tray and UI reuse. It scores 1 of 3 on "Rust-native UI"; if that wish is firm, Tauri is out, as in §1.
- **Changes against §3, per score:** GPUI tests 2.5 → 2 (no headless renderer on Windows in 0.3.0); Slint native-UI unchanged, Slint API stability 3 → 2.5 (its overlay hooks sit behind `unstable-winit-030`, documented as changeable in minor releases); Slint particles scored separately at 1.5 (no canvas; an `Image` repeater with unproven cost); Rune accessibility 1 → 1.5 (roles, labels, tooltips and focus rings exist in its API index).

> **Corrections after review round 2 (2026-12-19).** Four statements in this section were wrong or stale; the scores and the ranking do not change.
> - **Rune issue #6142 is closed** (2026-12-13), reporting `rune-update` live in OpenCode Desktop (`anomalyco/opencode#70702`, merged the same day). The sentences below that say upstream "still tracks" validation and that no product ships on Rune are out of date: one product does, from the same organisation.
> - **`ElectronYamlFeed` earns Rune no credit.** It emits no signatures, cannot apply an `.exe` payload, and does nothing for the old Electron installs, which any framework bridges with a generated `latest.yml`. The phrase "an updater that reads electron-builder feeds" above and the §2 matrix cell `rune-update` (`ElectronYamlFeed`) should be read as "`rune-update` with signed manifests". Rune's packaging score stays 2.5 for the bundler, the signing hooks and the signed-manifest updater; at 2 the total would be 235.5 and the ranking the same.
> - **GPUI on two OSes is ≈58 days, not ≈62** (68 minus its Linux items). Against the final Rune plan (50) that is +8 days plan against plan, and +11–13.5 after a flip at the end of the proof gate (`00-migration-plan.md` §15).
> - **The installed base is 1.0.1 and 0.4.0–0.7.3**; "1.0.2" anywhere in this file means the unreleased HEAD source.

**What the Rune number rests on, stated plainly**

- Every Rune cell is a feature that exists in source at one rev. None has been seen working by us. Rune's own overlay example README said "compile-checked, not exercised on a desktop", and upstream still tracks downstream validation of its updater (rune issue #6142).
- Rune was created on 2026-10-22, has no releases, accepts no external PRs, and has two main committers. With churn tolerated this is no longer a stability problem (pin a rev; MIT allows a fork). It stays a **bus-factor risk**: if a bug blocks us, the fix is ours to make in a fork.
- On "popular": GPUI's momentum is measurable (Zed, Delta, gpui-kit at 23.5k stars, crates.io releases). For Rune we found no external product shipping on it; its score of 1.5 for momentum reflects visibility, not adoption.
- **Sensitivity.** If the built-ins turn out half-real on real desktops (overlay 2, packaging 1.5, effort 2.5), Rune drops to about 214 and ties with GPUI and Slint. So Rune's lead is worth exactly as much as a proof on a real Mac and a real Windows machine.

**Recommendation**

- **Primary: Rune**, made conditional on the first spikes of its plan, run on real macOS and Windows hardware before anything else is built: overlay above PowerPoint/Keynote with click-through and no focus steal, tray with click-to-toggle, and one unsigned update cycle (about 5 days; `00-migration-plan.rune-v1.md` M0: S1, S4, S5a). That plan already passed review round 1 and has the lowest estimate (≈56 days for three OSes; ≈50 for two).
- **Fallback: GPUI** (`00-migration-plan.gpui-v2.md` with `10-gpui-fallback-delta.md`, ≈58 days on two OSes; an earlier version of this line said ≈62, an arithmetic slip). It is the proven engine with the best particle path. If a Rune spike fails on macOS or Windows, switch; `plodo-core`, `plodo-api`, the slideshow test rig and the Velopack design carry over.
- **Slint: third.** Sound and low-risk, but it no longer wins on anything the user weighs, and the user does not know it.
- **If the user prefers "proven in production" over "most built in"**, swap the two: GPUI primary, Rune fallback. The cost is about 10 more days of our own platform glue (tray, click-through FFI, installer and updater).
- Tauri only if a web-view UI becomes acceptable.

---

Question: which cross-platform Rust approach fits the plodo presenter best? The baselines are Rune (05, 00 §4) and GPUI (07). The user
asked us to propose a better fit if one exists.

App requirements, from 01, 02 and 06:
- **Settings window:** small, fixed size (400×715), Bulma look. It has tabs, a switch, a dropdown, pill buttons, stat cards with sparklines,
  and Twemoji icons.
- **Tray:** menu plus toggle-on-click, with the window anchored to the icon.
- **Overlay:** one per display, transparent, frameless, always on top (above full-screen PowerPoint/Keynote), click-through and
  non-focusable. It draws Twemoji sprites at a steady 60 fps.
- **Other:** display hot-plug, a reqwest SSE client, auto-update, signed installers for Windows, macOS and Linux (X11, Wayland, GNOME),
  headless tests, accessibility, and a small footprint.

**Evidence conventions**
- "src:" means read in source. Clones:
  - winit at `2df38fc` (2026-12-16), plus tag `v0.30.13`: `/srv/dev/tmp/alt-research/winit`.
  - Slint 1.19.1 (`5d235f5`), iced 0.14 and master, and egui 0.38.1: `/srv/dev/tmp/guieval-*/`.
  - tauri v2.13.1, tao v0.38.0 and plugins-workspace: `/srv/dev/tmp/tauri-research/`.
  - areweguiyet `ecosystem.toml@8283a09` and 14 further framework repos: `/srv/dev/tmp/awgy/`.
- Versions and dates come from the crates.io API on 2026-12-19.
- **[UNVERIFIED]** marks anything not confirmed in source or a primary document, or not run.
- Nothing here was run on a desktop. Only one proof was run, compile-only (§6).

---

## 1. Summary

1. **The overlay decides less than it seems.**
   - **No framework gives the full overlay on all OSes, and no mature cross-OS overlay crate exists** (§5).
   - In every candidate (Rune excepted), the overlay is a framework window plus a small per-OS native patch:
     - **macOS:** screen-saver window level, `CanJoinAllSpaces | FullScreenAuxiliary | Stationary`, and non-activating.
     - **Windows:** `WS_EX_NOACTIVATE`. Click-through is `WS_EX_TRANSPARENT|WS_EX_LAYERED`.
     - **Linux:** XWayland on GNOME.
   - Plan this patch as an in-house `overlay_platform` module. It needs only `raw-window-handle`, so it survives a toolkit switch.
   - What separates the candidates is everything around the overlay: tray, settings-UI fidelity, API stability, packaging, tests and a11y.
2. **Recommendation:**
   - **Primary: Slint 1.19** for the settings window, tray and overlay windows. Add the shared `overlay_platform` patch and Velopack for
     installers and updates.
   - **Fallback: GPUI 0.3** (the 07 plan), with the same overlay module.
   - **How the fallback was chosen.** The weighted score in §3 is not the only filter. Two gates come first:
     - **Gate 1, governance:** the framework must publish releases and accept PRs. This removes Rune.
     - **Gate 2, native Rust UI:** the user's objective is a Rust UI, not a web UI. This removes Tauri. Gate 2 is treated as hard.
     - Among the survivors (Slint 233, egui 187, iced 179, GPUI 207.5), GPUI is the fallback over egui on settings-UI fidelity and
       Linux breadth (§4.5).
   - **If gate 2 is relaxed, the fallback becomes Tauri 2 + native overlay.**
     - It is the best non-native option and is second on points (232.5 vs 233).
     - It is the strongest on packaging and tray.
3. **Is a hybrid better? No, with one exception.**
   - A bare winit/wgpu overlay next to a *different* settings toolkit needs two event loops on the macOS main thread, which cannot work.
   - So the overlay must be windows of the settings toolkit's own loop, patched natively.
   - The only workable hybrid is Tauri 2 (webview settings, tray, updater) plus a webview-less overlay window drawn with wgpu. It is
     ruled out only by gate 2.
4. **Why Slint beats GPUI here:**
   - Stable semver 1.x since 2023, against GPUI 0.3 with 34 breaking changes queued 10 days after release.
   - **A built-in system tray** (`SystemTrayIcon`, since 1.17.0, 2026-06-24).
   - A CSS-like DSL with a live preview, which suits a pixel-matched 400×715 Bulma screen.
   - AccessKit and a testing backend with screenshot tests.
   - A licence that fits: plodo is **AGPL-3.0** (`/home/lars/Repos/plodo/LICENSE`), and Slint's GPLv3 option is compatible with it (§4.1).
   - **GPUI is better at:** display hot-plug events, native Wayland layer-shell, and a direct `canvas` + `paint_image` particle path.
     These are the reasons it is the fallback.
5. **Rune** still has the most complete built-in feature set: overlay API, tray, bundler and updater. It loses on governance, with no
   releases and no PRs accepted. It stays out of the shortlist, as in 07.

---

## 2. Requirement × candidate table

**Legend**
- **S** = supported, **P** = partial (workaround given), **M** = missing (workaround given), **?** = unknown/unverified.
- Rune and GPUI cells are taken from 05/00 §4 and 07; they were not re-researched.
- "Tauri 2" means the webview UI. "+native ovl" means the overlay is a webview-less window (`unstable` feature) drawn with wgpu.

| Requirement | Rune (dev rev) | GPUI 0.3.0 | **Slint 1.19.1** | iced 0.14.0 | egui/eframe 0.38.1 | Tauri 2.13.1 | Dioxus 0.7.10 desktop | Freya 0.5.4 |
|---|---|---|---|---|---|---|---|---|
| Latest stable release | none (git rev) | 0.3.0, 2026-12-09 | 1.19.1, 2026-11-24 | 0.14.0, 2025-12-07 (master 0.15-dev) | 0.38.1, 2026-12-15 | 2.13.1, 2026-12-12 (3.0-alpha.7) | 0.7.10, 2026-07-30 | 0.5.4, 2026-11-22 |
| Licence | MIT | Apache-2.0 | GPL-3 / Royalty-free 2.0 / commercial (§4) | MIT | MIT/Apache | MIT/Apache | MIT/Apache | MIT |
| API stability | low: rev pin, no PRs | low–med: pre-1.0, heavy churn | **high**: semver 1.x | med: yearly breaking releases; master on a forked winit | med: monthly breaking 0.x | high: 2.x, but v3 is coming | med | low–med |
| Fixed-size settings window, hide on close | S | S | S | S | S | S | S | S |
| Bulma-like custom styling (06) | S | S (hand-rolled controls) | **S** (DSL, live preview) | S (custom styles) | P (immediate mode; hard to match exactly) | **S** (reuse CSS) | S (CSS) | S |
| Tray icon + menu | S | **M**: `tray-icon` 0.28 + `ksni` | **S**: `SystemTrayIcon` + `Menu`; `clicked` callback. On macOS `clicked` does not fire when a menu is attached (src builtin_elements.rs:4258-4266), so toggling goes through a menu item | M: `tray-icon` | M: `tray-icon` | **S**: `TrayIconBuilder`, `show_menu_on_left_click`; Linux click events need `linux-ksni` | S: `dioxus::desktop::trayicon` | S: `LaunchConfig::with_tray` (wraps tray-icon) |
| Window anchored at tray icon | ? | P: tray-icon `rect` | **M**: no icon rect; place at cursor/display | P: tray-icon `rect` | P: tray-icon `rect` | **S**: `TrayIconEvent::Click{rect}` + positioner plugin | P | P |
| Transparent + frameless | S | S | S: `no-frame`, transparent `background` | S | S | S (no macOS private API since 2.12.1) | S | S |
| Above full-screen PowerPoint/Keynote (macOS) | S (claimed) | P: NSPanel at level 101 + `FullScreenAuxiliary`; FFI `setLevel:` probably needed | P: winit gives floating level only; objc2 FFI via `WinitWindowAccessor` | P: same FFI via `window::run` handle | P: FFI; eframe exposes only the root viewport's winit window | P: built-in level is floating; `tauri-nspanel` 2.1.1 `PanelLevel::ScreenSaver` + collection behaviour | P: tao `with_visible_on_all_workspaces`; level needs FFI | P: FFI |
| Above full-screen slideshow (Windows) | S | S: `WS_EX_TOPMOST` | S: winit `AlwaysOnTop` → `HWND_TOPMOST`. May need re-asserting [UNVERIFIED] | S | S | S | S | S |
| Click-through | S | P: Wayland only (X11 on main); FFI on mac/Win | S: winit `set_cursor_hittest(false)` via accessor | S: `window::enable_mouse_passthrough` | S: `with_mouse_passthrough` | S: `set_ignore_cursor_events`; GTK aborts if called before realize (tao#1409, open) | S (tao) | S (winit hook) |
| Non-focusable | S | P: Windows needs FFI `WS_EX_NOACTIVATE` | P: FFI on Windows (winit applies `WS_EX_NOACTIVATE` only to popups); macOS `with_active(false)` + FFI | P (same) | P (same) | **S**: `focusable(false)` → `WS_EX_NOACTIVATE`, macOS `canBecomeKeyWindow` override, GTK `set_accept_focus` | S (tao) | P |
| Wayland (KDE/wlroots) always on top | S: layer-shell | **S**: `WindowKind::LayerShell` | M: XWayland (winit has no layer-shell) | P: `iced_layershell` 0.19.1, possibly a separate process | M: XWayland | P: `gtk-layer-shell` on `gtk_window()` | P | M |
| GNOME Wayland | P (XWayland; no per-monitor placement) | P (XWayland) | P (XWayland) | P (XWayland) | P (XWayland) | P (XWayland `GDK_BACKEND=x11`) | P | P |
| One overlay per display | S | S: `display_id` | S: position/size from winit monitors | P | P | S | S | P |
| Display hot-plug | S: `on_displays` | **S**: `observe_displays` | M: poll `available_monitors()` (no winit event) | M: poll | M: poll | M: poll / OS hook | M | M |
| 60 fps sprites (hundreds) | S (spike) | S: `canvas` + `paint_image`; disable `inactive_frame_interval` | P: `for` repeater of `Image` driven by a Timer (performance [UNVERIFIED]), or a wgpu underlay via `set_rendering_notifier` | S: `canvas::Frame::draw_image` with opacity/rotation | S: `Painter::image` + textures | P: webview canvas; no throttling control on Win/Linux; WebKitGTK slow paths. "+native ovl" = S | P (webview) | S (Skia) |
| Colour emoji / Twemoji assets | ? | S | S (bundled PNG; colour fonts in testing backend) | S | S | S | S | S |
| SSE client (tokio/reqwest) | S | S (vendored `gpui_tokio`) | S: tokio thread + `slint::invoke_from_event_loop` | S: `Subscription` | S | S: Rust core | S | S |
| Headless / snapshot tests | S: `--snap` | S: `#[gpui::test]`, headless renderer | S: testing backend, mock time, screenshot tests | S: `iced_test` snapshots | **S**: `egui_kittest` snapshots | P: WebDriver (tauri-driver Win/Linux only); unit-test Vue separately | P | S: `freya-testing` |
| Accessibility | P | S (AccessKit) | S: `accesskit_winit` 0.34 | **M**: no AccessKit | S | S (webview) | S (webview) | S |
| Installers + signing | S: `rune bundle` | M → Velopack | M → Velopack / cargo-packager | M → Velopack | M → Velopack | **S**: MSI/NSIS/dmg/app/deb/rpm/AppImage; `signCommand` incl. Azure Trusted Signing; notarisation | S: `dx bundle` | M |
| Auto-update | S: `rune-update` (`ElectronYamlFeed`) | M → Velopack | M → Velopack | M → Velopack | M → Velopack | **S**: `tauri-plugin-updater` 2.14.1, minisign | P: packages update archives, no runtime updater found | M |
| Footprint | small | small–med | **small** (software or GL renderers) | med (wgpu) | small–med | small binary; +20–30 MB RAM per webview | as Tauri | large (Skia) |
| Effort vs GPUI baseline (07) [estimate] | ≈0.8× (most glue built in; churn risk) | 1.0× (≈500–800 LOC glue) | ≈0.9× (tray built in; +1–2 d if particle option B) | ≈1.1× (tray glue, a11y gap) | ≈1.2× (drop eframe for overlays; Bulma look costly) | ≈0.8× (UI reuse, packaging built in; +native overlay work) | ≈1.0× | ≈1.1× |
| Reuse of the Vue 2 UI | none | none | none (06 is the spec) | none | none | **~70–80%** after Vue 3.5 + Buefy 3 port (2–4 days [estimate]) | partial (CSS) | none |

---

## 3. Weighted shortlist

**Scoring**
- Each candidate gets 0–3 per criterion. Weights sum to 100, so the maximum is 300.
- Weights reflect this app:
  - The overlay is the product.
  - API stability matters for a small, rarely touched app.
  - "Native Rust UI" reflects the user's stated objective, a Rust UI instead of a web UI.
- The scores are judgement calls based on §2. One row only:

| Criterion (weight) | Rune | GPUI | **Slint** | iced | egui | Tauri 2 + native ovl |
|---|---|---|---|---|---|---|
| Overlay feasibility, all OSes (20) | 2.5 | 2 | 2 | 2 | 1.5 | 2 |
| Tray incl. anchoring (10) | 3 | 1 | 2.5 | 1 | 1 | 3 |
| Settings-UI fidelity / effort (10) | 2.5 | 2.5 | 3 | 2 | 1 | 3 |
| API stability, governance, maturity (15) | 0.5 | 2 | 3 | 1.5 | 2.5 | 3 |
| Packaging, signing, updater (10) | 2.5 | 1 | 1 | 1 | 1 | 3 |
| Tests / snapshots (8) | 2.5 | 2.5 | 2.5 | 2.5 | 3 | 1.5 |
| Accessibility (5) | 1 | 2.5 | 2.5 | 0 | 2.5 | 3 |
| Linux breadth: X11, KDE/wlroots, GNOME (7) | 2 | 2.5 | 1.5 | 2 | 1.5 | 1.5 |
| Footprint / performance (5) | 2.5 | 2.5 | 3 | 2.5 | 2.5 | 2 |
| Native Rust UI, user objective (10) | 3 | 3 | 2.5 | 3 | 3 | 1 |
| **Total (/300)** | 219 | 207.5 | **233** | 179 | 187 | 232.5 |

**Reading the totals**
- **Slint and Tauri are within noise of each other.** They differ on one value judgement: is a webview UI acceptable?
  - Remove the "native Rust UI" row and Tauri wins, 222.5 vs 208. The reasons are packaging and the tray rect.
  - Keep the row and Slint wins.
- **GPUI** falls behind on tray and packaging, both missing, and on churn. It wins on Linux breadth and hot-plug.
- **Rune's** total is high only because it bundles everything. Its governance score (0.5 × 15) is the deciding weakness, unchanged from 07.

---

## 4. Candidate notes

### 4.1 Slint 1.19.1 (recommended primary)

**Release and licence**
- 1.19.1 released 2026-11-24. Monthly 1.x releases with semver. SixtyFPS GmbH maintains it full-time.
- Licence (src `LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`): Royalty-free 2.0 is free for open- or closed-source desktop apps if you
  either:
  - (a) show the `AboutSlint` widget in an About screen, or
  - (b) show a "Made with Slint" badge on a public page, e.g. plodo.io's download page.
- Not allowed under Royalty-free: embedded use, and re-exposing Slint APIs.
- GPLv3 is also available. **plodo is AGPL-3.0** (`/home/lars/Repos/plodo/LICENSE`).
  - GPLv3 §13 and AGPLv3 §13 explicitly allow combining the two, so Slint under GPLv3 fits with no badge and no `AboutSlint`.
  - This is a reading of the licence texts, not legal advice.
  - One open point: the Electron app also shipped to the Mac App Store and the Windows Store (01 §16). Store terms vs (A)GPL
    is an existing question, not new with Slint. If store builds stay, Royalty-free option (b) avoids adding to it.

**Windows**
- One `component Overlay inherits Window { no-frame: true; background: transparent; always-on-top: true; }` per display.
- Native settings go through the winit backend:
  - `BackendSelector`/`with_window_attributes_hook` (src `internal/backends/winit/lib.rs:346`) to set `with_active(false)`,
    `with_transparent(true)` and position/size.
  - `slint::winit_030::WinitWindowAccessor::with_winit_window` (lib.rs:1175) for `set_cursor_hittest(false)` and the raw handle
    passed to `overlay_platform`.
- winit is 0.30.x, the same as the compile proof in §6.

**Tray**
- `SystemTrayIcon` with a reactive `Menu` (CHANGELOG 1.17.0 "Added new `SystemTrayIcon` element"; fixes through 1.19.1, including
  re-adding after an Explorer restart).
- Caveats:
  - It gives no icon rect.
  - On macOS a click opens the menu instead of firing `clicked`. 01 §4 asks for left-click toggle and right-click menu.
  - Accept "Toggle plodo" as the first menu item on macOS, or use `tray-icon` there.
  - Place the window near the cursor or the display's tray corner.

**Particles**
- Option A: a `for p in particles : Image { x; y; width; height; opacity; source: p.img; }` driven by a 16 ms `slint::Timer` or
  animation tick, with `VecModel` updates. Performance with 300 items at 4K is **[UNVERIFIED]**.
- Option B: render the particles with wgpu underneath, through `Window::set_rendering_notifier` and the WGPU renderer feature
  (lib.rs:467-491).
- Particle physics stays a pure function in `plodo-core` (00 §5).

**Tests:** testing backend `init_no_event_loop` / `init_integration_test_with_mock_time`, and screenshot tests in-repo.

**A11y:** `accesskit_winit` 0.34.

**Gaps:** display hot-plug (poll `available_monitors()` every 2 s, or hook the OS); no Wayland layer-shell; packaging (Velopack, as in 07 §8).

**Effort**
- About the same as GPUI for UI and overlay. Less for the tray: no glue.
- More for particles if Option A is too slow: Option B costs about 1–2 days [estimate].

### 4.2 GPUI 0.3.0 (fallback)

- See 07. It stays the fallback because:
  - its `canvas`/`paint_image` path is the most direct particle renderer;
  - it has display hot-plug and Wayland layer-shell built in;
  - Apache-2.0 avoids Slint's attribution clause.
- Choose it over Slint if any of these happens:
  - Spike A2 (particles) fails on Slint;
  - the user rejects Slint's licence terms;
  - KDE/wlroots layer-shell overlays become a hard requirement.
- The `overlay_platform` module, `plodo-core`, the SSE client and the Velopack pipeline carry over unchanged.

### 4.3 Tauri 2.13.1 (+ native overlay)

**Strengths**
- Best plumbing:
  - tray with `rect`;
  - positioner plugin;
  - updater with minisign;
  - bundler for every format in 01 §16;
  - `signCommand` with Azure Trusted Signing.
- Overlay flags `focusable(false)`, `visible_on_all_workspaces` and `set_ignore_cursor_events` are all built in through tao.
- Highest UI reuse: about 1,100 LOC of Vue views and components port to Vue 3.5 + Buefy 3.1.1 (estimate 2–4 days).

**Weaknesses**
- **Overlay in a webview:**
  - `background_throttling(Disabled)` works only on macOS 14+. Unsupported on Windows and Linux (webview_window.rs:1300-1313).
  - WebKitGTK canvas often falls back to software.
  - NVIDIA + transparent windows crash or ghost on Linux (tauri#14924).
  - So the overlay should be a webview-less `tauri::window::WindowBuilder` (behind the **`unstable`** feature, window/mod.rs:106-125)
    drawn with wgpu. Sharing a GTK-owned surface with wgpu on Linux is [UNVERIFIED].
- **macOS:** reaching above full-screen Spaces needs third-party `tauri-nspanel`.
- **Wayland:** position and always-on-top are no-ops (tauri#14913).
- **Other:**
  - no display hot-plug event;
  - Tauri 3 is in alpha (3.0.0-alpha.7, 2026-12-13);
  - the UI is web, not a Rust UI.
- **Verdict:** the right pick if the user values reuse and packaging over a native UI. Otherwise third.

### 4.4 iced 0.14.0

**Strengths**
- Clean Elm architecture: SSE becomes a `Subscription`.
- `iced::daemon` with multi-window.
- `window::enable_mouse_passthrough`.
- `canvas::Frame::draw_image` with per-image opacity/rotation.
- `window::run(id, …)` gives a raw handle for the FFI patch.
- `iced_test` snapshots.

**Weaknesses**
- **No AccessKit** (none in 0.14 or master).
- About one release a year.
- Master pins a forked winit, so a breaking 0.15 upgrade is coming.
- Tray needs `tray-icon`.

**Verdict:** rejected on accessibility and release cadence.

### 4.5 egui / eframe 0.38.1

**Strengths**
- Best test story: `egui_kittest` with AccessKit queries and snapshots.
- `ViewportBuilder::with_mouse_passthrough`, `with_window_level`, `with_transparent`, `with_active`, `with_taskbar`.
- `Painter::image` makes particles trivial.

**Weaknesses**
- eframe exposes the native winit window of the root viewport only (`Frame::winit_window`, epi.rs:873). The per-overlay FFI
  therefore means dropping eframe for raw egui-winit + egui-wgpu.
- Immediate mode makes a pixel-matched Bulma screen costly.
- Continuous repaint costs battery.

**Verdict:** a good overlay renderer, a weak settings UI. Rejected as primary.

### 4.6 Others

From areweguiyet (§7) and web search:

- **Dioxus 0.7.10 desktop.** tao/wry webview with a tray and `dx bundle`. No runtime updater found. Blitz/dioxus-native is beta on a
  0.8 alpha. It is "Tauri with a Rust DSL"; Tauri covers the webview route better.
- **Freya 0.5.4.** Skia on winit, with a tray wrapper, `freya-testing` and AccessKit. The nicest reactive Rust UI of the young set.
  It has a large Skia footprint, a 0.6 alpha in flight, and the same overlay patch is needed. Watch-list.
- **Vizia 0.5.0** (2026-12-12). Built-in tray, `SetAlwaysOnTop`, AccessKit. Small team. Watch-list.
- **Floem.** No crates.io release since 2024-11 (git only, on winit 0.31 beta). Rejected.
- **Xilem/Masonry 0.5.0.** Explicitly experimental, no tray. Rejected.
- **Makepad.**
  - It has the best native overlay code of any toolkit: an NSPanel at `NSStatusWindowLevel` with `setIgnoresMouseEvents`, and Win32
    overlay styles.
  - But it has no Linux tray outside its own WM, no AccessKit, and 2.0 is unreleased.
  - Rejected, but worth reading as reference code.
- **cxx-qt 0.10 / Qt.**
  - Strongest native overlay and tray (`WindowTransparentForInput`, `QSystemTrayIcon`).
  - Costs: a C++ toolchain, LGPL relinking duties and the biggest installer. Rejected on footprint and toolchain.
- **gtk4-rs + gtk4-layer-shell 0.9.0.**
  - A perfect overlay on KDE, wlroots and COSMIC, but not GNOME and not X11.
  - GTK on Windows and macOS is second class.
  - Only usable as a Linux-only overlay helper, and not worth that cost.
- **winit + wgpu / tiny-skia + softbuffer as a bare toolkit (candidate 1).**
  - This is the overlay layer under Slint, iced, egui, Freya, Vizia and Bevy anyway. Pairing a bare winit overlay with a *different*
    settings toolkit means two event loops on the macOS main thread, which is impossible. Run the overlay on the settings toolkit's
    own winit loop instead.
  - Rendering:
    - **softbuffer/tiny-skia on Windows:** per-pixel alpha through `UpdateLayeredWindow` [UNVERIFIED]. A 4K BGRA buffer at 60 fps is
      ~2 GB/s of copies, so it is not a sound default.
    - **wgpu:** transparent surface support varies by backend; on Windows DX12 this needs DirectComposition [UNVERIFIED]. Spike A1
      covers it.

---

## 5. Per-OS overlay facts that hold for every winit-based candidate

Source: winit `2df38fc` and `v0.30.13`.

| OS | Click-through | Always on top | Non-activating | Caveat |
|---|---|---|---|---|
| Windows (line numbers: winit main; in 0.30.13 user windows never get `WS_EX_NOACTIVATE`, only `SW_SHOWNOACTIVATE` on show, `window_state.rs:330`) | `set_cursor_hittest(false)` → `WS_EX_TRANSPARENT \| WS_EX_LAYERED` (win32 `window_state.rs:368-369`; 0.30.13 `:300-301`) | `WindowLevel::AlwaysOnTop` → topmost | `with_active(false)` only shows without activating. `WS_EX_NOACTIVATE` is set only for `WindowType::Popup` on main (`window_state.rs:322-328`), so set it via the `windows` crate (`SetWindowLongPtrW(GWL_EXSTYLE)`) | Transparent windows use `WS_EX_NOREDIRECTIONBITMAP` (`:350-351`). Layered + no-redirection + a GPU swap chain is the same "black/opaque window" trap as GPUI S1 (07 §11). **Spike A1.** |
| macOS | `setIgnoresMouseEvents(!hittest)` (winit-appkit `window_delegate.rs:1759-1760`) | `AlwaysOnTop` → `kCGFloatingWindowLevel` (`:2139`): below another app's full-screen Space | 0.31 beta adds `with_panel` (NonactivatingPanel, lib.rs:509). 0.30 has `with_active(false)` | Needs objc2-app-kit `setLevel(NSScreenSaverWindowLevel)` + `setCollectionBehavior(CanJoinAllSpaces\|FullScreenAuxiliary\|Stationary\|IgnoresCycle)`. winit has no `CanJoinAllSpaces`. Accessory activation policy / `LSUIElement`. **Spike A3.** |
| X11 | empty input shape (winit-x11 `window.rs:1965`) | `_NET_WM_STATE_ABOVE` | WM-dependent | Compositor needed for transparency. |
| Wayland (KDE, wlroots) | empty input region | **no-op** (no layer-shell in winit) | popups only | Use XWayland, or GPUI/`iced_layershell` for layer-shell. |
| GNOME Wayland | — | — | — | **Mutter has no `zwlr_layer_shell_v1` and has declined it** (mutter#973; wayland.app table). Every candidate must force XWayland (e.g. unset `WAYLAND_DISPLAY` for the process; exact winit 0.30 switch [UNVERIFIED]) for the overlay. Per-monitor placement under XWayland is **[UNVERIFIED]**. |

**Hot-plug:** winit (0.30 and main) has no monitor-change event, so poll or hook the OS. Only GPUI and Rune have it built in.

**Packaging and update** are the same for all non-Tauri options:
- Velopack, as recommended in 07 §8 (`velopack` 1.2.161, 2026-09-29; `vpk` needs .NET 8), or cargo-packager 0.11.8 plus its updater.
- Either way, plan an electron-builder bridge release (07 §8).

---

## 6. Proof run

`/srv/dev/tmp/alt-research/spike-winit` is a winit `=0.30.13` app. Its `resumed` opens one window per monitor with:
- `with_decorations(false)`, `with_transparent(true)`, `with_resizable(false)`, `with_active(false)`,
  `with_window_level(AlwaysOnTop)`, position and size from the monitor, then `set_cursor_hittest(false)`;
- on Windows, `with_skip_taskbar(true)` and `with_no_redirection_bitmap(true)`;
- on macOS, `with_has_shadow(false)`.

**Result:** `cargo check` passes for `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`.

**Limits:**
- This proves only that the API names and types exist on each target. Nothing was rendered or run.
- winit 0.30.13 documents `with_active` as unsupported on X11 and Wayland.

---

## 7. Candidate discovery (areweguiyet.com)

**Source:** areweguiyet.com is backed by `ecosystem.toml` in github.com/areweguiyet/areweguiyet. It has 52 entries; the last repo commit
was 2026-05-25 and the newest news item 2026-03-01, so it is about 7 months stale. Each entry was re-checked against crates.io on
2026-12-19.

**Included in §2–§4:** gpui, slint, egui, iced, tauri, dioxus, freya, vizia, xilem/masonry, floem, makepad, gtk4/relm4 (as a
gtk4-layer-shell helper) and cxx-qt.

**Excluded:**

| Reason | Projects |
|---|---|
| Dead or stale | cushy (last release 2024-08), azul, maycoon ("DEPRECATED"), qmetaobject, cacao (macOS only), rui, gemgui, rosin, pane_ui, ribir (perpetual alpha) |
| Toolkit or OS binding, not a cross-platform overlay story | wxDragon, fltk (no per-pixel transparent overlay story), imgui (stale), tk, gtk3/relm (GTK3 EOL), sdl3, windows, winsafe, core-foundation |
| Web-only | yew, leptos, dominator |
| Other UI language | flutter_rust_bridge, rinf, crux_core |
| Not desktop GUI frameworks or too niche | lvgl (embedded), pax-std (design tool), ply-engine, fui_core, webrender (renderer), undoredo |
| Too young or tiny | kas 0.17, blinc_app 0.6, tessera-ui 4.0 (hundreds of recent downloads) |

**Not on areweguiyet, but checked:**
- `egui_overlay` 0.9.0: GLFW, stale since 2024-11.
- `adabraka-gpui` 0.5.1: a single-maintainer GPUI fork claiming tray + click-through [UNVERIFIED]; last release 2026-02.
- `goome`: GPL, 9 downloads.
- `procmod-overlay`: Windows/D3D11 only.
- **None is a mature cross-OS overlay crate.**
- Rune's `OverlayCapabilities` remains the only integrated abstraction, and per its issue #20 "no overlay has been seen on GNOME Wayland
  yet".

---

## 8. Spikes that would confirm the recommendation

Each spike takes ½–1 day on real hardware. A1–A3 share the `overlay_platform` module, so their output is reused whichever toolkit wins.

- **A1 – Windows overlay on Slint.**
  - Setup: an `Overlay` window, transparent and no-frame, with `set_cursor_hittest(false)` and FFI `WS_EX_NOACTIVATE`. Try the
    FemtoVG/GL and Skia renderers.
  - Pass:
    - per-pixel transparency stays (no black window);
    - clicks reach PowerPoint in slideshow mode;
    - focus is never stolen;
    - topmost survives PowerPoint taking focus.
- **A2 – Particles on Slint.**
  - Setup: 300 Twemoji 72 px sprites with scale and alpha, on a 4K display, on an integrated GPU.
  - Option A (`Image` repeater + Timer): pass at ≤ 25% of one core and no dropped frames at 60 fps.
  - Otherwise Option B (`set_rendering_notifier` + wgpu).
  - **If both fail: switch to GPUI (fallback).**
- **A3 – macOS Spaces.**
  - Setup: objc2 `setLevel(NSScreenSaverWindowLevel)` + collection behaviour on Slint's NSWindow (via `WinitWindowAccessor` raw handle),
    with the Accessory policy.
  - Pass:
    - visible over Keynote and PowerPoint in their own full-screen Space, on two displays;
    - no Dock icon;
    - the settings window still takes focus normally.
- **A4 – Linux.**
  - X11, KDE Wayland via XWayland, and GNOME Wayland via XWayland: overlay per monitor, click-through, on top of LibreOffice Impress full
    screen.
  - Record what degrades.
- **A5 – Tray.**
  - Slint `SystemTrayIcon` on the three OSes, including GNOME with the AppIndicator extension.
  - Decide between the macOS menu-only behaviour and tray-icon on macOS.
  - Check window placement without a rect.
- **A6 – Packaging and update.** Velopack signed builds plus a vN→vN+1 update on CI. Same as 07 S6; independent of toolkit.
- **A7 – Licence confirmation (no code).** plodo is AGPL-3.0, so Slint's GPLv3 option is compatible.
  - The user confirms GPLv3, or the Royalty-free badge if store builds are kept.
  - Only if neither is acceptable, use the GPUI fallback.

---

## 9. "If GPUI has no tray, should we still use it?"

**Yes, if GPUI is chosen for other reasons. The missing tray alone does not disqualify it.**
- The tray is about 100–150 lines with `tray-icon` 0.28 (the `ksni` backend on Linux) created inside `Application::run`, with events
  bridged into GPUI actions through `async_channel`. This is the pattern the gpui-kit maintainer recommends (07 §4).
- It is the same crate Tauri's own tray uses.
- The Windows event-loop interplay is unverified (07 S5).

**But it is not the best fit:**
- The tray is one of several pieces GPUI leaves to the app: tray, click-through and no-activate FFI, packaging, updater,
  single instance and autostart. Add those to GPUI's pre-1.0 churn and Slint comes out ahead.
- Slint has a built-in tray, stable 1.x APIs, accessibility and a testing backend, and needs the same small overlay patch.

Hence the recommendation: **Slint primary, GPUI fallback, tray-icon only where the toolkit lacks a tray.**
