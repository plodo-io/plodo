# 02 — Presenter app: renderer/UI and animation inventory

Scope: `presenter-app/src/` (Electron 8 + Vue 2.6 + Vuex 3 + Buefy 0.8 + Two.js 0.7). Read-only analysis of source; no code was changed. All paths are relative to `/home/lars/Repos/plodo/`. Line numbers refer to the current working tree (`master`, HEAD `2cdd122`).

Dependency versions are from `presenter-app/yarn.lock` (`two.js` 0.7.0-stable.1, `twemoji-parser` 12.1.3, `vuetrend` 0.3.4, `vue-trend-chart` ^0.15.1, `vuex-electron` 1.0.3, `buefy` ^0.8.17, `electron` ^8.2.5 in `presenter-app/package.json`).

Two processes matter for the UI:

- **Main process** (`background.js`) owns the real Vuex store instance, the SSE connection, the tray and the window lifecycle.
- **Renderer processes** (main window, celebration window) run their own Vuex store that is a mirror. In renderers `store.commit` throws and `store.dispatch` is forwarded to main (`vuex-electron` `shared-mutations.js`, `rendererProcessLogic`). Mutations from main are re-applied locally (`onNotifyRenderers` → `originalCommit`). Renderer components therefore see the same mutations as main, but actions always execute in main.

---

## 1. Enumerated feature list

| # | Feature | Where |
|---|---|---|
| F1 | Create a feedback session with 1–3 emoji voting options | `views/SetupScreen.vue`, `components/VotingConfigurator.vue`, `store/index.js:71-83` |
| F2 | Show session ID, copy it to clipboard, open session in browser | `views/PlayingSession.vue:3-35, 105-115` |
| F3 | Live per-option counters with per-minute rate, total and 60-point sparkline | `components/SmileyCounter.vue` |
| F4 | Live vote ingestion from SSE stream | `common/ApiService.js:78-151`, `store/index.js:97-99, 42-50` |
| F5 | Connection status indicator with manual reconnect (reconnect only shown when connected — see §6) | `components/SessionHealth.vue` |
| F6 | End session (server DELETE + local reset) | `views/PlayingSession.vue:67-72, 101-104`, `store/index.js:84-93` |
| F7 | Celebration overlay: emoji particles floating over the presenter's screen | `views/CelebrationScreen.vue`, `windows/CelebrationWindow.js` |
| F8 | "Show celebration" on/off switch (default off) | `views/PlayingSession.vue:50-66`, `store/index.js:18` |
| F9 | Choose which display the celebration overlay is on (Primary / External N) | `components/ScreenSelectionDropdown.vue`, `common/UIService.js` |
| F10 | Audience-joined counter (state exists; **not displayed**) | `store/index.js:51-55, 100-105`, `common/ApiService.js:130-132` |
| F11 | Tray icon: toggle main window, check for updates, quit | `windows/Tray.js` |
| F12 | Manual update check with dialogs | `common/Updater.js` (auto-check disabled, `background.js:86-87`) |
| F13 | Settings screen: celebration display picker, GitHub issue link, repo/star/PayPal links | `views/SettingsScreen.vue`, `views/SetupScreen.vue:25-31` |
| F14 | Session persistence across app restarts (whole Vuex state written to disk) and automatic stream reconnect on launch | `store/index.js:129`, `common/ApiService.js:49` |
| F15 | Uncaught-error reporting dialog (opens GitHub issue prefilled) and file logging | `common/ErrorHandling.js`, `common/Logging.js` |
| F16 | Environment switch dev/prod endpoints | `static/config.development.json`, `static/config.production.json`, `common/ApiService.js:9-13` |

---

## 2. Settings and options (every value, with default)

| Setting / option | Default | Where it is set | Notes |
|---|---|---|---|
| Voting options per session (max) | **3** | `views/SetupScreen.vue:14` (`:max-number-of-options="3"`) | Passed as prop `maxNumberOfOptions`. |
| Selectable emoji palette | 8 emoji: 😀 Smile, 😡 Pouting, ❤️ Love, 👍 Like, 👎 Dislike, ☕️ Coffee, 💩 Poo, 🦅 Eagle | `components/VotingConfigurator.vue:73-82` | Hard-coded; names are not shown in UI. |
| "Add one more" slot | **hidden** | `components/VotingConfigurator.vue:37, 69, 101-103` | Button is `v-if="addingAllowed"`; `addingAllowed` prop is never passed by `SetupScreen`, so it is dead UI. |
| Minimum options to start | 1 | `views/SetupScreen.vue:17` (`:disabled="votingOptions.length === 0"`) | |
| Show celebration | **off** (`celebrate: false`) | `store/index.js:18`, `views/PlayingSession.vue:59-63` | Persisted via `createPersistedState` (`store/index.js:129`). |
| Celebration display | **primary display** (initial value `0` is not a real display, replaced at init) | `store/index.js:23`, `common/UIService.js:7-9`, `components/ScreenSelectionDropdown.vue:6-12` | Options: "Primary (WxH)" and "External N: (WxH)". Dropdown is shown on both Session tab (`PlayingSession.vue:45-47`) and Settings tab (`SettingsScreen.vue:12-14`). |
| API endpoint (dev/QA) | `https://api-qa.plodo.io/v1`, stream `https://qa-plodo.azurewebsites.net/session-stream` | `static/config.development.json` | Selected by `NODE_ENV` at `common/ApiService.js:9-13`. |
| API endpoint (prod) | `https://api.plodo.io/v1`, stream `https://prod-plodo-eus2.azurewebsites.net/session-stream` | `static/config.production.json` | |
| TLS verification | on unless `is.development` | `common/ApiService.js:23` (`rejectUnauthorized: !is.development`) | |
| Router mode | `hash` if `IS_ELECTRON`, else `history` | `router/index.js:13` | |
| Vuex strict mode | on in development only | `store/index.js:130` | |
| Main window size | 400 × 715, not maximizable, frame on, hidden title bar | `windows/MainAppWindow.js:65-80` | Hides on close instead of quitting (`:89-95`). |
| Main window placement | macOS: under tray centre (+4 px); Windows: tray bottom-centre; other: screen centre | `windows/MainAppWindow.js:46-62` | |
| Startup delay of main window | 500 ms | `background.js:76-78` | |
| Startup delay of celebration window (if celebrate was persisted on) | 3000 ms | `background.js:80-84` | |
| Dock icon | hidden on macOS | `background.js:20-21` | |
| Quit behaviour | quit on all windows closed except macOS | `background.js:28-35` | |
| Log level | file transport `silly` in dev, `warn` in prod | `common/Logging.js:6-10` | |
| Auto-update | off (`autoDownload = false`); manual "Check for updates" only | `common/Updater.js:7`, `background.js:86-87`, `windows/Tray.js:36-40` | Tray item hidden in Mac App Store / Windows Store builds. |
| Reconnect backoff (SSE) | starts at 1 s, doubles on each retry, cap 64 s, reset to 1 s on `onopen` | `common/ApiService.js:18, 106-115, 139` | Sequence of waits: 1, 2, 4, 8, 16, 32, 64, 64 … s. |
| Rate window | 60 s (`periodMs`) | `components/SmileyCounter.vue:74, 101-103` | "Rate" = count delta over the last 60 s of samples. |
| Trend window (arrow) | 5 s | `components/SmileyCounter.vue:110-114` | Arrow shows when `trend !== 0`. |
| Sparkline | 60 zero-initialised points; every 2nd sample of last 60 s | `components/SmileyCounter.vue:69-71, 122-125` | Rendered with `vuetrend`: `radius 100`, `width 150`, `stroke-width 2`, gradient `#2E3192 → #FFF`, `smooth` (`:40-48`). |

Theme (`presenter-app/src/assets/scss/plodo.scss`): primary `#1B1464` (:11), secondary `#2E3192` (:14), danger `#F02B5C` (:17), success `#22D56D` (:20), highlight `#97F2F1` (:23); font Quicksand (:5, :~6); base font `11pt` (:73); body and html background forced to `none` so the window stays transparent (:53, :55-57). Bulma and Buefy are imported at :79-80.

---

## 3. Screens, routes and user flows

### 3.1 Route table — `router/index.js`

| Path | Name | Component | Lines |
|---|---|---|---|
| `/` | — | redirect to `Start` | 15-20 |
| `/session` | `Start` (child `""`) | `MainLayout` > redirect: if `activeSession.id !== ""` → `PlayingSession`, else `Setup` | 21-33 |
| `/session/new` | `Setup` | `SetupScreen` in `MainLayout` | 34-38 |
| `/session/active` | `PlayingSession` | `PlayingSession` in `MainLayout` | 39-42 |
| `/settings` | `Settings` | `SettingsScreen` in `MainLayout` | 45-53 |
| `/celebrate` | `CelebrationScreen` | `CelebrationScreen` (no layout) | 54-58 |
| `/about` | `about` | **no component** (route has no `component`; placeholder comment only) | 59-66 |

Startup route: `background.js:77` opens main window on `/` → `Start` redirect (see above). The celebration window loads `#/celebrate` (`windows/CelebrationWindow.js:43-50`).

### 3.2 Screens

**Main app window** (`windows/MainAppWindow.js`, `views/MainLayout.vue`)
- Layout: `TabMenu` at top (`components/TabMenu.vue`), `router-view` in a scrollable `section.main-section` (`MainLayout.vue:4-6, 42-46`), footer with logo (`MainLayout.vue:7-20`) and `SessionHealth` at the bottom right (`MainLayout.vue:16`).
- Tabs: "Session" (route `Start`; shows active session id as a tag when a session exists, `TabMenu.vue:8-11`) and "Settings" (`TabMenu.vue:14-19`).

**SetupScreen** (`views/SetupScreen.vue`) — route `/session/new`
- Welcome banner (SVG `assets/artwork/icons/communication.svg`, `:4-8`), title "Welcome to plodo", subtitle "Set up a new feedback session:" (`:12-13`).
- `VotingConfigurator` (max 3). "Start session" button (`:15-22`, disabled until ≥1 option), calls `createSession` via `dispatchPromise` then routes to `PlayingSession` (`:54-59`).
- Footer: PayPal "supporting" link and plodo.io link; opened via `remote.shell.openExternal` (`:27-29, 48-50`).

**PlayingSession** (`views/PlayingSession.vue`) — route `/session/active`
- Session ID row with mono-font ID button and copy icon (both call `clipboard.writeText`, `:16-21, 105-107`) and "Open in browser" → `https://www.plodo.io/#/start/<id>` (`:25-31, 111-115`).
- Screen dropdown row (`:37-49`).
- "Show celebration" switch (`:50-66`).
- "End session" button → `removeActiveSession` then route to `Setup` (`:67-72, 101-104`).
- One `SmileyCounter` per session option (`:73-78`).

**SettingsScreen** (`views/SettingsScreen.vue`) — route `/settings`
- "Celebration settings": screen dropdown (`:3-16`).
- "Support": text + "Open issue" button → `https://github.com/larsbaunwall/plodo/issues/new` (`:18-36, 69-73`).
- "About" and "Get involved": static copy, GitHub link (`:37-49`), twemoji 💪 ⭐ ❤ (`:22, 48`).

**CelebrationScreen overlay** (`views/CelebrationScreen.vue`) — route `/celebrate`, separate BrowserWindow. Details in §4.

**Tray menu** (`windows/Tray.js:22-49`): "Toggle plodo" (click tray icon, double-click, or menu — `:57-58`), "Open DevTools" (dev only, `:30-35`), "Check for updates" (hidden in store builds, `:36-40`), disabled "plodo vX.Y.Z" label (`:41-44`), Quit (`:46-48`).

**Dialogs** (`common/Updater.js`): "Error downloading updates" error box (`:9-12`), "Found Updates" (Sure/No, `:14-32`), "No Updates" (`:34-41`), "Install Updates" then `quitAndInstall` (`:43-54`). Error-report dialog from `electron-unhandled` (`common/ErrorHandling.js:4-12`).

---

## 4. The CelebrationScreen animation (technique, assets, physics)

Implementation file: `presenter-app/src/views/CelebrationScreen.vue`. Rendering library: **Two.js 0.7.0-stable.1** on a full-window `<canvas>`.

### 4.1 Technique
- Template is an empty `<div />` (`:1-3`). Two.js is constructed in `data()` with `type: Two.Types["canvas"]`, `fullscreen: true`, `autostart: true` (`:14-18`) and appended to `document.body` in `mounted` (`:38`). It is a **canvas** renderer, not DOM/CSS.
- Each emoji is a Two.js **sprite** created with `two.makeSprite(url, 72, 72)` (`:75`) and added to the scene (`:85`). The sprite's texture is the Twemoji PNG URL.
- Per-frame motion is driven by a `two.bind("update", …)` callback (`:41-54`), i.e., the Two.js frame loop (driven by the browser's animation frame via `autostart`). The motion is **frame-based, not time-based**: there is no `dt` term, so speed scales with the display refresh rate.
- Transparency: `BrowserWindow` `transparent: true, frame: false, focusable: false, alwaysOnTop` at `level "screen-saver"` and `setIgnoreMouseEvents(true)` (`windows/CelebrationWindow.js:20-41`); page background forced transparent in SCSS (`plodo.scss:53-57`).

### 4.2 Emoji assets
- Canvas sprites: `twemoji-parser` `parse(id, {assetType: "png"})` → `emoji[0].url` (`CelebrationScreen.vue:25-27`). With twemoji-parser 12.1.3 the PNG URL pattern is `https://twemoji.maxcdn.com/v/latest/72x72/<codepoints>.png` (checked in the published tarball, `dist/index.js:20-22`). Remote CDN at runtime; nothing bundled.
- DOM/CSS icons (SetupScreen, SmileyCounter, Settings): `components/Twemoji.vue` uses `parse(emojis)` with the **default `assetType` = svg** (`Twemoji.vue:29`, default confirmed in tarball `dist/index.js:20`) and sets `background-image: url('…')` inline (`Twemoji.vue:30-33`). The `<i>` gets class `cssClass` (default `twa twa-30px`, `:22-25`).
- Sizing classes from `assets/scss/twemoji-amazing.scss` (9,137 lines, "Generated by twemoji-amazing"): `.twa` (1em, `:18`), `.twa-lg`, `.twa-2x` … `.twa-5x`, `.twa-30px` (`:69`). The file also contains ~3,019 per-emoji classes, which the app does not use (images come from inline `background-image`). Settings uses `twa twa-1x` (`SettingsScreen.vue:22, 48`) but no `.twa-1x` class exists, so only base `.twa` applies.
- No emoji image is bundled in `src/`; `assets/artwork/` contains only the app icon, logo and the communication SVG.

### 4.3 Spawn geometry (per vote)
`addEmoji()` (`CelebrationScreen.vue:57-87`):
- Canvas size `W = two.width`, `H = two.height` (fullscreen).
- Margin `m = 0.1 * W` (`:69`); usable width `w = W - 8m = 0.2 * W` (`:70`).
- Spawn **x** = `rand * w + 7m` → uniform in **[0.70 W, 0.90 W)** (`:72`). Spawns are confined to the right-hand 70–90 % band of the screen.
- Spawn **y** = `H` (bottom edge, `:73`).
- Size: 72 × 72 px sprite, not scaled to device pixel ratio (`:75`).

### 4.4 Velocity, gravity, easing, scale decay, lifetime
- Initial velocity (`:76-78`): `vx = 4 * (rand - 0.7)` → **[−2.8, +1.2)** px/frame (biased to drift left); `vy = −rand` → **(−1, 0]** px/frame (upwards in canvas coordinates).
- Scale starts at 1 (`:80`).
- Per frame (`:41-53`): `translation += velocity`; `velocity += gravity` with `gravity = (0, −0.1)` (`:13`); `scale *= 0.99`.
- **Easing:** none. Motion is linear per frame with a constant additive acceleration; shrink is exponential (×0.99/frame).
- **Sign of gravity (inference):** Two.js uses canvas-style y-down coordinates, so a `−0.1` y-gravity accelerates the particle *upwards*. The variable name suggests downward. Verify visually before porting.
- **Lifetime:** culled when `scale < 0.1` or `translation.y < 0` (`:62`). At 60 fps, `scale < 0.1` after ≈ ln(0.1)/ln(0.99) ≈ 229 frames ≈ 3.8 s; a particle rising from the bottom edge exits the top after roughly `H` px of travel, whichever is first.
- **Culling is lazy:** the cull loop runs only inside `addEmoji()` (on the next vote), not per frame (`:59-67`). Off-screen particles remain in the scene until the next vote.
- **Bug:** the cull loop splices `this.emojis[i]` without decrementing `i` (`:60-66`), so the element after each removed one is skipped for that pass.
- **No cap:** the array is unbounded; each vote adds one sprite (`:85-86`). Rapid voting creates many simultaneous sprites with no throttle or batching.
- Nothing is removed on `destroyed`; the window is destroyed instead (`windows/CelebrationWindow.js:77-79`).

### 4.5 Draw order, z and layering
Two.js adds sprites in insertion order (`:85`); no explicit z-index. Background is transparent; the window is `alwaysOnTop` at `screen-saver` level (`CelebrationWindow.js:39`).

---

## 5. Votes → animations and counters (data path)

End-to-end path for one vote:

1. SSE `vote` event: `common/ApiService.js:126-128` → `store.dispatch("processVote", msg)` (main process).
2. `store/index.js:97-99`: `processVote` → `commit("recordVote", { id: vote.data })`. `vote.data` is used verbatim as the option id (the emoji string). The SSE payload format is not defined in the UI code.
3. `store/index.js:42-50` (`recordVote`): finds the option in `state.session.options` by `id`, increments `count`, `Vue.set`s it.
   - **Bug:** `findIndex` returns `-1` for an unknown id; the guard `foundIdx != undefined` is always true, so `options[-1]` is `undefined` and `foundItem.count` throws a TypeError (`:45-47`). A vote for an option not in the session throws and is not counted.
4. The mutation is broadcast by `createSharedMutations` to all renderers (`store/index.js:129`).
5. **Counter path:** `PlayingSession.vue:73-78` renders `SmileyCounter` with `:count="opt.count"`. `SmileyCounter` samples `count` every animation frame (see §7).
6. **Animation path:** `CelebrationScreen.vue:22-29` subscribes to store mutations inside the celebration renderer; on `recordVote` it parses `mutation.payload.id` with twemoji-parser (PNG) and calls `addEmoji(url)` if a match is found (`:25-27`). A vote whose id is not parseable as an emoji increments the counter but spawns no sprite.
7. Animation is only active when the celebration window exists (§8). Votes always count regardless of celebration state.

Other SSE events:
- `audienceJoined` → `audienceJoined` action → `incrementAudience` (`ApiService.js:130-132`, `store/index.js:100-102, 51-53`). **Bug:** `state.audience =+ 1` (`store/index.js:52`) assigns `+1` rather than incrementing, and `decrementAudience` (`:55`) assigns `-1`. Value is never shown in any view.
- `audienceLeft` action exists (`store/index.js:103-105`) but no SSE listener dispatches it.
- `terminate` → `closeEventStream()` (`ApiService.js:134-136`); the session remains in the store (no `destroySession`), only the stream is closed.

---

## 6. Counter component — `components/SmileyCounter.vue`

- Props: `smiley: String` (emoji id), `count: Number` (`:63-66`).
- Renders: emoji via `Twemoji` with `css-class="twa twa-3x"` (`:7-10`); "Rate" = `currentRate` + "/m" with up/down arrow (`:18-23`); "Total" = `countFormatted` (`:33`); sparkline `trend` (`:40-48`).
- `countFormatted` (`:80-86`) — **bug**: branches are in the wrong order: `> 999` → `(count/1000).toFixed(2) + "K"` catches everything above 999, so the `> 9999` (`K`, one decimal) and `> 999999` (`M`, divides by 10000) branches are unreachable, and the `M` branch divides by 10,000 instead of 1,000,000.
- `created` (`:88-92`) starts a `requestAnimationFrame` loop calling `updateData(t, this)`; `destroyed` cancels it (`:94-97`).
- `updateData` (`:100-128`), per frame:
  - `latestPeriod` = samples in the last 60 s; `currentRate = end.count - start.count` of that window (`:101-107`).
  - `trend` = `changeRate` difference between the newest and oldest sample in the last 5 s (`:109-114`); arrow shown when nonzero.
  - pushes `{count, timestamp, changeRate}` into `historical` (`:116-120`).
  - `spData` = every second sample from the last 60 s (`:122-125`).
- **Memory/CPU:** `historical` is never trimmed (`:72, 116`), gains one entry per frame (~60/s) for the life of the view, and each frame filters the whole array twice (`:101, 109, 123`). Long sessions grow without bound.
- The "rate" is therefore the count change over the samples in the window, which only covers the time since the component was created (fewer than 60 s of history at first).

---

## 7. Polling, timers and transport

- **There is no HTTP polling.** Session data is pushed over **Server-Sent Events** using the `eventsource` npm package in the main process (`common/ApiService.js:4, 120-122`), with the access token and app version in the query string (`?access_token=…&appVersion=…`, `:120`).
- SSE events handled: `vote`, `audienceJoined`, `terminate`; `open`, `error` (`ApiService.js:126-147`).
- Reconnect timer: see §2 (1 s → 64 s exponential, reset on open). Implemented with `setTimeout(tryToSetupFunc, waitFunc())` (`:146`).
- `shouldCloseEvtSource` prevents reconnect after explicit close (`:97, 108`).
- Frame-driven timers: `requestAnimationFrame` in `SmileyCounter.vue:89, 127` (per component, per frame) and Two.js `autostart` loop in `CelebrationScreen.vue:17`.
- Timeouts: 500 ms main window open (`background.js:76-78`), 3000 ms celebration window open at launch (`background.js:80-84`).
- Axios has no timeout set (`ApiService.js:21-24`); defaults apply.
- Stream connection is started by: session creation (`store/index.js:78`), app launch with a persisted session (`ApiService.js:49`), footer reconnect button (`SessionHealth.vue:9, 30-32`), and IPC from renderers (`ApiService.js:44-47, 78-82`).

---

## 8. Celebration window lifecycle (main process)

`windows/CelebrationWindow.js`:
- `OpenWindow` (`:14-55`) creates a `BrowserWindow` at the chosen display's bounds (falls back to primary display if the saved display is missing, `:15-16`), `nodeIntegration: true` (`:33-35`), loads `#/celebrate` in dev or `plodo://./index.html/#/celebrate` in production (`:43-50`), then sends `celebration-started` to the renderer (`:52`). **Nothing in `src/` listens for `celebration-started`** (grep confirmed), so it is a no-op.
- `subscribeToCelebration` (`:57-75`) subscribes to actions: on `toggleCelebration` open (if on) or destroy (if off) (`:61-67`); on `changeCelebrationScreen` destroy and recreate (`:68-72`).
  - **Bug:** the `changeCelebrationScreen` branch does not check `state.celebrate`, so changing the display while the switch is off opens an overlay window (if the subscription is active).
  - **Bug:** `subscribeToCelebration` is called only at launch, and only if `store.getters.celebrate` is already true (`background.js:80-84`). If the app launches with "Show celebration" off, toggling it on later does **not** open the overlay (no subscription exists). If it was on at launch, toggling works for the rest of that run.
- `destroy` (`:77-79`) destroys the window; called on quit (`background.js:90-94`).
- Display changes: `display-added` / `display-removed` / `display-metrics-changed` only re-enumerate displays (`common/UIService.js:12-14`); if the chosen overlay display is removed, the window is not moved (TODO at `:11`).

---

## 9. State machine (implicit)

States are not modelled explicitly; they are derived from `state.session.id`, `state.stream.connected`, `state.celebrate` (`store/index.js:17-27`).

**Session lifecycle**
- `S0 Unconfigured` — `session.id === ""` (initial: `emptySession`, `store/index.js:11-14, 21`). Route `Start` → `Setup` (`router/index.js:27-32`).
- `S1 Creating` — `createSession` in flight. **No loading state in UI**; button stays clickable (`SetupScreen.vue:15-22`). On success `setToken` + `setSession` + `connectEventStream()` (`store/index.js:73-78`).
- `S2 Active, streaming` — `stream.connected === true`. Set in `setupEventSource` immediately after creating the `EventSource`, **before** the `open` event (`ApiService.js:124`), so "Connected" can display before the connection is open.
- `S3 Active, stream down` — `connected === false` after `onerror` (`ApiService.js:142-147`). Backoff retry pending.
- `S4 Active, stream closed` — `connected === null` after `onCloseEventStream` (`ApiService.js:96-101`, dispatched with `null`). Reached by `terminate` event or by `leaveSession`.
- `S0 ← S2/S3/S4` via `removeActiveSession` → `leaveSession` (DELETE) → `destroySession` (`store/index.js:84-93`, `:38-41`). **If the DELETE fails, the session stays active in the store**, but the UI still navigates to `Setup` (`PlayingSession.vue:101-104`). Because renderer `dispatch` returns `undefined` (not a promise), the `await` in `quitSession` does not wait for the main-process result, so navigation happens before the request completes.
- Persistence: the whole Vuex state is persisted to `electron-store` (name `vuex`, key `state`) on every mutation in each process and reloaded at startup with deep merge (`node_modules/vuex-electron/src/persisted-state.js`, verified in the published tarball; `store/index.js:129`). Therefore `accessToken`, session id, options, counts, `celebrate` and `celebrationScreen` survive a restart; `ApiService.init()` reconnects the stream if a session id is present (`ApiService.js:49`).

**Stream indicator (SessionHealth)** — `components/SessionHealth.vue`
- `connected` truthy → "Connected" tag + reconnect button (`:3-13`).
- otherwise (`false`, `null`, or initial) → green "Ready" tag, **no reconnect button** (`:15-19`). The "Connecting..." text (`:6`) is inside the truthy branch and is unreachable.
- Consequence: once the stream drops, the user has no visible way to reconnect; recovery relies on the automatic backoff only.

**Celebration**
- `celebrate` off / on; on → overlay window opens; off → destroyed; screen change → recreated (see §8).

**Main window**
- Hidden/shown by tray; close hides instead of quitting (`MainAppWindow.js:89-95`).

---

## 10. Error handling

| Where | Behaviour |
|---|---|
| `ApiService.js:28-42` request interceptor error | Logs in development only; **does not return** `Promise.reject(error)` (`:40`), so the returned promise resolves to `undefined`. |
| `ApiService.joinSession` / `leaveSession` (`:58-76`) | No try/catch; axios errors propagate. |
| `store createSession` (`store/index.js:71-83`) | Catches, rethrows as `new Error(e)`; `finally {}` is empty. |
| `SetupScreen.startSession` (`SetupScreen.vue:54-59`) | No try/catch; failure produces an unhandled rejection and no message to the user. Router push happens only on success. |
| `removeActiveSession` (`store/index.js:84-93`) | Catches, `console.log`s, leaves session active (see §9). UI still navigates to Setup. |
| `recordVote` unknown id (`store/index.js:42-50`) | TypeError (see §5). Not caught in `processVote`. |
| SSE `error` (`ApiService.js:142-147`) | Logs, closes source, sets `connected=false`, retries with backoff (1→64 s). |
| SSE `terminate` (`:134-136`) | Closes stream without retry. |
| Unhandled exceptions, main (`background.js:96`) and `Logging.js:12-14` | Logged to electron-log. |
| Unhandled promise rejections (`common/ErrorHandling.js:4-12`) | `electron-unhandled` dialog with "Report" → `openNewGitHubIssue` for `larsbaunwall/plodo` with stack and `debugInfo()`. |
| Updater errors (`common/Updater.js:9-12`) | Error box with stack. |
| Display enumeration (`common/UIService.js:4-15`) | Falls back to primary display if the stored display is gone. Removal events do not re-target the overlay (TODO). |
| Store errors in renderers | `store.commit` throws in renderers by design (`vuex-electron`); `ScreenSelectionDropdown.vue:30` logs to console. |
| Template crash risk | `ScreenSelectionDropdown.vue:6-7` reads `primaryScreen.size` without guard; if no display has `isPrimary`, rendering throws. |

No user-visible error messages exist anywhere in the renderer UI (no toasts, no inline error text).

---

## 11. Screen-by-screen UI inventory

| Screen / component | Visible elements | Interactive controls | Source |
|---|---|---|---|
| Main window shell (`MainLayout`) | Tab bar, content area, footer logo (50 px), session health | — | `views/MainLayout.vue` |
| Tab bar (`TabMenu`) | "Session" tab (with session-id tag when active), "Settings" tab | Route links | `components/TabMenu.vue` |
| Setup (`SetupScreen`) | Banner SVG, title, subtitle, 3 option slots, Start button, footer links | Option dropdowns (3), reset (appears when ≥1 selected), Start (disabled when none), PayPal and plodo.io links | `views/SetupScreen.vue`, `components/VotingConfigurator.vue` |
| Voting option slot | `?` icon when empty, emoji when chosen | Dropdown of unselected emoji (8 total); click chosen emoji to unselect | `VotingConfigurator.vue:17-35, 10` |
| Reset button | Undo icon | Clears selections, resets slot count to 3 | `VotingConfigurator.vue:45-56, 104-110` |
| Active session (`PlayingSession`) | Session ID + copy + open-in-browser; screen row; celebration switch; End-session button; one counter card per option | As listed | `views/PlayingSession.vue` |
| Counter card (`SmileyCounter`) | Emoji (3×), Rate `/m` with arrow, Total, sparkline (150 px) | none | `components/SmileyCounter.vue` |
| Session health (`SessionHealth`) | "Connected" + reconnect (connected) or "Ready" (otherwise) | Reconnect (only when connected) | `components/SessionHealth.vue` |
| Screen dropdown (`ScreenSelectionDropdown`) | Primary (WxH), External N (WxH) | Select display | `components/ScreenSelectionDropdown.vue` |
| Settings (`SettingsScreen`) | Celebration screen dropdown, Support section + Open issue, About text, Get involved with GitHub link | Dropdown, Open issue, GitHub link | `views/SettingsScreen.vue` |
| Celebration overlay (`CelebrationScreen`) | Transparent full-screen canvas with floating 72 px emoji | none (`ignoreMouseEvents`) | `views/CelebrationScreen.vue`, `windows/CelebrationWindow.js` |
| Tray menu | Toggle, (DevTools dev only), Check for updates, version label, Quit | Click items | `windows/Tray.js` |
| Native dialogs | Updater dialogs, error-report dialog | OK/Sure/No | `common/Updater.js`, `common/ErrorHandling.js` |
| `/about` route | none (no component) | — | `router/index.js:59-66` |

Registered icon set (`main.js:12-50`, Font Awesome via `vue-fontawesome`, Buefy default pack `fas`): play, cog, bullhorn, angle-up/down, question, undo, copy, sign-out-alt, tv, asterisk, info-circle (unused in templates), spinner (unused), external-link-alt, heart (regular set).

---

## 12. Shortcomings to carry into the Rust port (summary)

1. `recordVote` throws on unknown option id (`store/index.js:45-47`).
2. `audience` increments are assignment bugs (`store/index.js:52, 55`); the value is never displayed.
3. `countFormatted` thresholds unreachable (`SmileyCounter.vue:80-86`).
4. `SmileyCounter.historical` unbounded growth and O(n) per-frame filters (`SmileyCounter.vue:72, 101-125`).
5. Cull loop splice-without-decrement and lazy culling (`CelebrationScreen.vue:59-67`).
6. Unbounded sprite count; frame-based (not time-based) motion (`CelebrationScreen.vue:41-53`).
7. Overlay subscription only exists if celebration was already on at launch; screen change ignores the switch (`CelebrationWindow.js:57-72`, `background.js:80-84`).
8. Reconnect button only visible while connected (`SessionHealth.vue:3-13`).
9. `Connected` set before the EventSource opens (`ApiService.js:124`).
10. Failed leave-session still navigates to Setup (`PlayingSession.vue:101-104`, `store/index.js:84-93`).
11. Access token in the SSE URL query string (`ApiService.js:120`).
12. Interceptor error branch does not reject (`ApiService.js:37-41`).
13. Whole Vuex state, including the access token, is persisted to disk (`store/index.js:129`; `vuex-electron/src/persisted-state.js`).
14. `nodeIntegration: true` in both BrowserWindows (`MainAppWindow.js:33-35`, `CelebrationWindow.js:33-35`) with `remote` used in renderers (`SetupScreen.vue:37, 49`, `SettingsScreen.vue:56`, `PlayingSession.vue:86`).
15. `/about` route has no component (`router/index.js:59-66`).
16. Dead code: `VotingConfigurator` add-slot button (`:37-44`), `PlayingSession.toggleCelebration` method (`:108-110`), `SessionHealth` "Connecting..." text (`:6`).
17. `Updater.js` mutates a `MenuItem` reference held in module state (`:58-59`) and re-enables it only on specific paths; "Found updates → No" and error paths can leave the menu item disabled (`:27-28, 39-40`).

---

## 13. Items not verified

- Two.js 0.7 coordinate convention (y-down) and `makeSprite` argument semantics were not checked against the installed library (no `node_modules` in the repo). The gravity-sign note in §4.4 is inference.
- `remote` module availability in Electron 8 was assumed from the code, not tested.
- The shape of the SSE `vote` payload is not defined in this folder; the UI treats `msg.data` as the option id.
- No runtime test was run; all observations are from reading the source.
