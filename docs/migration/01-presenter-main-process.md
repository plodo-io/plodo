# 01 — presenter-app: Electron main process

Scope: the Electron **main-process** side of `/home/lars/Repos/plodo/presenter-app`. Every citation is `file:line` relative to `presenter-app/`. Read-only analysis; no source was modified.

Pinned versions come from `yarn.lock`, not `package.json` ranges. `node_modules` is absent, so library behaviour is described from the code and the library names only. Anything that depends on a library's internals is marked *(unverified)*.

| Dependency | Pinned | Where used |
|---|---|---|
| electron | 8.2.5 (devDep `^8.2.5`, package.json:59) | runtime |
| electron-updater | 4.3.1 (package.json:39) | Updater.js |
| electron-builder | 22.6.0 (transitive via vue-cli-plugin-electron-builder) | packaging |
| electron-util | 0.14.1 (package.json:40) | `is`, `platform`, `activeWindow`, `api`, `enforceMacOSAppLocation` |
| electron-positioner | 4.1.0 (package.json:36) | MainAppWindow.js |
| electron-log | 4.1.2 (package.json:35) | Logging.js |
| electron-unhandled | 3.0.2 (package.json:38) | ErrorHandling.js (dead code, see §8) |
| electron-promise-ipc | 2.1.0 (package.json:37) | promise-action.js |
| vuex-electron | 1.0.3 (package.json:51) | store/index.js |
| vue-cli-plugin-electron-builder | 2.0.0-beta.6 (package.json:73) | `createProtocol`, `__static`, default background entry |
| dotenv | 8.2.0 (transitive, not in package.json) | build/buildTools.js:1 |

---

## 1. `src/background.js` — main entry (the Electron main process)

Imports (lines 3–14): `app, protocol, screen` from electron; `autoUpdater`; `is, enforceMacOSAppLocation`; `store`; `logging`; `ApiService`; `UIService`; `tray`; `mainWindow`; `celebrationWindow`. `/* global __static */` at line 2.

**Module-level, runs at require time**
- Line 16: logs "Starting background process...".
- Lines 17–18: `autoUpdater.logger = logging.logger` and file transport level `"info"`.
- Line 21: `if (is.macos) app.dock.hide();` — **macOS only**: hides the Dock icon. The app is a tray/menu-bar app.
- Lines 24–26: `protocol.registerSchemesAsPrivileged([{ scheme: "plodo", privileges: { secure: true, standard: true } }])`. Must run before ready.
- Line 96: `process.on("uncaughtException", err => logging.log({ err }))`. A second handler also exists in Logging.js:12–14 (see §8).
- Lines 99–111 (only when `is.development`): on Windows, `process.on("message")` quits on `"graceful-exit"` (lines 100–105); elsewhere `SIGTERM` quits (lines 106–110). This is the parent-process shutdown hook for `vue-cli-service electron:serve`.

**Lifecycle**
- Lines 29–35 `window-all-closed`: quits on every platform except macOS (`!is.macos`). In practice this rarely fires, because the main window's `close` is intercepted (MainAppWindow.js:89–95).
- Lines 37–41 `activate`: handler body is commented out (line 40). No dock-click re-open.
- Lines 46–88 `app.on("ready")`, in this order:
  1. Lines 47–59: `if (is.development && !process.env.IS_TEST)` wraps a `try { /* installVueDevtools commented, line 55 */ }`. Devtools are **not** installed.
  2. Line 62: `enforceMacOSAppLocation()` (electron-util; macOS app-location check).
  3. Line 65: `ApiService.init()`. Installs the axios interceptors and the `ipcMain` listeners (see ApiService below).
  4. Line 67: `logging.init()`.
  5. Line 69: `UIService.init()`.
  6. Line 72: `tray.createTray()`.
  7. Lines 76–78: `setTimeout(() => mainWindow.openAndNavigate(), 500)`. Delay is a workaround for electron issue #2170, per the comment on line 75.
  8. Lines 80–84: if the persisted store has `celebrate` true, after **3000 ms** it calls `celebrationWindow.OpenWindow(screen.getPrimaryDisplay())` (line 82) and then `subscribeToCelebration()` (line 83). The argument passed on line 82 is ignored by `OpenWindow` (see CelebrationWindow.js:14). A celebration that was live at quit therefore reopens on the next launch.
  9. Lines 86–87: `autoUpdater.checkForUpdatesAndNotify()` is **commented out**. Updates are manual only (see §4).
- Lines 90–94 `before-quit`: `mainWindow.destroy()`, `celebrationWindow.destroy()`, `tray.destroy()`. These bypass the hide-on-close handler.

**Platform-specific code in this file**: `is.macos` (lines 21, 32); `is.windows` (line 100); `is.development` (lines 47, 99).

---

## 2. `src/windows/MainAppWindow.js` — the control window

Module state: `let win; let loadedRoute;` (lines 10–11).

**Public API** (line 119): `{ openAndNavigate, toggleWindow, getWindow, destroy }`.

| Function | Lines | Behaviour |
|---|---|---|
| `openAndNavigate(route)` | 16–20 | Creates the window if absent; `_navigate`; `showWindow()`. Called with no argument from background.js:77, so `route` is `""`. |
| `toggleWindow()` | 22–28 | If visible, `hide()`; else `showWindow()`. Used by tray click, double-click, and menu item (Tray.js:26, 57–58). Throws if `win` is undefined (line 23), i.e. a tray click before the 500 ms timer has run. |
| `getWindow()` | 33 | Returns `win`. Used by the tray's DevTools item (Tray.js:32). |
| `showWindow()` | 35–41 | If not visible: `_positionWindow`, `show()`, `focus()`. |
| `_positionWindow(win)` | 46–62 | See *Positioning* below. |
| `_createWindow(hideOnBlur=false, hideOnClose=true)` | 64–98 | See *Window flags* below. Both defaults are fixed by the only caller, `openAndNavigate`. |
| `_navigate(window, route="")` | 100–113 | Reloads only when `route != loadedRoute`. Dev: `${WEBPACK_DEV_SERVER_URL}${route}` (lines 102–104). Prod: `ensurePlodoProtocol()` then `plodo://./index.html${route}` (lines 106–108). |
| `destroy()` | 115–117 | `win.destroy()` if set. |

**Window flags** (`_createWindow`, lines 69–80):
- `title: "Welcome"` (line 70). Width 400, height 715 (lines 65–66).
- `maximizable: false` (line 73). Only maximize is blocked; resizing is not disabled by any option here.
- `icon: path.join(__static, "icon.png")` (line 74).
- `frame: true` (line 75) and `titleBarStyle: "hidden"` (line 76). **Not frameless**: a standard frame is requested, but with a hidden title bar style. The platform's behaviour for this combination is *(unverified)*.
- `webPreferences: { nodeIntegration: true }` (lines 77–79). The renderer has Node access.
- `win.setMenu(null)` (line 81): no application menu.
- **Not set**: `transparent`, `alwaysOnTop`, `skipTaskbar`, `setIgnoreMouseEvents`, and `setVisibleOnAllWorkspaces`. This is a normal, opaque, taskbar-visible window.

**Hide-on-close and hide-on-blur**
- `blur` (lines 83–87): hides only if `hideOnBlur` (default **false**, line 64) and DevTools are not open. Not active by default.
- `close` (lines 89–95): if `hideOnClose` (default **true**), `preventDefault()` and `hide()`. The X button hides; it does not quit. Quit goes through the tray's Quit role (Tray.js:46–48) or `before-quit` (background.js:90–94).

**Positioning** (`_positionWindow`, lines 46–62)
- Reads the tray icon bounds: `tray.getTray().getBounds()` (line 47). Requires the tray to exist. Called by `showWindow` and on creation (line 97).
- `electron-positioner` (line 48) computes the target:
  - macOS (lines 52–55): `trayCenter` relative to the tray bounds, then `y + 4`.
  - Windows (line 56): `trayBottomCenter`. Note that this value is computed eagerly on every call, unlike the macOS function.
  - Default (line 57): `"center"`, which in practice means Linux and any other platform.
- `win.setPosition(pos.x, pos.y)` (line 61).
- **Multi-monitor**: no explicit display selection. Placement depends on the tray bounds (macOS and Windows) or on electron-positioner's `"center"` for the default case *(unverified: which display electron-positioner centres on)*. Nothing here handles `display-added`/`removed` for this window.

---

## 3. `src/windows/CelebrationWindow.js` — full-screen overlay

Module state: `let win;` (line 8), `let celebrateSubscription = () => {}` (line 9).

**`OpenWindow()`** (lines 14–55)
- Lines 15–16: finds the saved screen by `id` in `store.getters.allScreens`. If not found, dispatches `changeCelebrationScreen` to the primary display (UIService.getPrimaryDisplay).
- Line 18: `display = store.getters.celebrationScreen`. The window is sized to that display's `bounds` and `size`.
- `BrowserWindow` options (lines 20–36):
  - `x`, `y` = display bounds origin (lines 21–22): this places it on the chosen monitor.
  - `width`, `height`, `minWidth`, `minHeight` = display size (lines 23–26). Minimum size is locked to full size.
  - `simpleFullscreen: true` (line 27). This is a macOS-only option in Electron's API.
  - `useContentSize: true` (line 28).
  - `alwaysOnTop: true` (line 29).
  - `transparent: true` (line 30). Transparent background; the overlay draws only the animation.
  - `frame: false` (line 31).
  - `focusable: false` (line 32). The window does not take focus.
  - `webPreferences: { nodeIntegration: true }` (lines 33–35).
- Line 38: `setMenu(null)`.
- Line 39: `setAlwaysOnTop(true, "screen-saver", 1)`. The level and relative-level arguments are macOS-only in Electron's API.
- **Line 41: `setIgnoreMouseEvents(true)`**: the window is **click-through**. No `forward` option is passed.
- Lines 43–50: loads `${WEBPACK_DEV_SERVER_URL}#/celebrate` in dev, or `plodo://./index.html/#/celebrate` in prod (after `ensurePlodoProtocol()`).
- **Line 52: `win.webContents.send("celebration-started")`**. Called immediately after `loadURL` (line 43/49), before the page has loaded. The message is likely lost. Renderer-side listener for this channel is not in the main process *(not verified in renderer code)*.
- Line 54: returns `win`.

**`subscribeToCelebration()`** (lines 57–75)
- Calls the previous unsubscribe (line 58), then subscribes via `store.subscribeAction({ after })` (lines 59–74):
  - `toggleCelebration` (lines 61–67): `state.celebrate` true → `OpenWindow()`; false → `destroy()`.
  - `changeCelebrationScreen` (lines 68–72): `destroy()` then `OpenWindow()`. Comment on line 69: "Destroy and recreate window for now, so TwoJS resizing is not needed". This is how a display change from the UI moves the overlay.
- **No guard on `OpenWindow`.** A second `toggleCelebration: true` creates another window and overwrites `win` (line 8's module variable), so the earlier window is orphaned and never destroyed.

**`destroy()`** (lines 77–79): `win.destroy()` if set.

**Exports** (line 81): `{ OpenWindow, subscribeToCelebration, destroy }`.

---

## 4. `src/windows/Tray.js` — tray icon and menu

Imports (line 3) include `BrowserWindow`, which is unused. `dialog` is also imported and unused.

**`createTray()`** (lines 21–61)
Menu template (lines 22–49), in order:

| # | Label | Lines | Behaviour |
|---|---|---|---|
| 1 | `"Toggle plodo"` | 23–28 | `mainWindow.toggleWindow()` |
| 2 | `"Open DevTools"` | 29–35 | `mainWindow.getWindow().webContents.openDevTools()`. **Visible only when `is.development`** (line 34). |
| 3 | `"Check for updates"` | 36–40 | `click: updater.checkForNewUpdates` (line 38). **Visible only when `!is.macAppStore && !is.windowsStore`** (line 39). |
| 4 | `` `plodo v${app.getVersion()}` `` | 41–44 | `enabled: false`: version label. |
| — | separator | 45 | |
| 5 | role `quit` | 46–48 | System Quit. |

Tray object:
- `new Tray(path.join(__static, "icon.png"))` (line 51). Same icon as the main window (`public/icon.png`).
- `setToolTip("plodo")` (line 52).
- **Menu is shown only by `right-click`** (lines 54–56, `tray.popUpContextMenu(menu)`). The menu is never attached with `setContextMenu`, so on platforms that don't emit `right-click` (Linux, per the Electron tray API) there is no way to reach the menu from the tray. Verify on Linux *(unverified)*.
- `double-click` (line 57) and `click` (line 58) both call `mainWindow.toggleWindow`. The double-click line is redundant with click on macOS and Windows.

`destroy()` (lines 63–65), `getTray()` (lines 14–16), exports `{ createTray, getTray, destroy }` (line 67).

**Platform gating**: `is.macAppStore` and `is.windowsStore` hide the updater item (line 39), so Mac App Store and Windows Store builds have no manual update check.

---

## 5. `src/common/Updater.js` — manual auto-update

Uses `electron-updater`'s `autoUpdater` and `electron`'s `dialog`, plus `electron-util`'s `activeWindow`.

- `autoUpdater.autoDownload = false` (line 7). The user must confirm the download.
- `error` (lines 9–12): logs via `logging.log`, then `dialog.showErrorBox("Error downloading updates", error.stack || error)`.
  - **Bug**: this handler never re-enables the tray item. `checkForNewUpdates` disables it (line 59) and the handler does not restore it (`updater` is not reset), so "Check for updates" stays disabled until restart. Confirm by reading, not by running.
- `update-available` (lines 14–32): message box with buttons `["Sure", "No"]` (line 21). Index 0 → `downloadUpdate()` (line 25). Otherwise `updater.enabled = true; updater = null` (lines 27–28).
- `update-not-available` (lines 34–41): "Current version is up-to-date." box. Then re-enables the menu item and nulls `updater` (lines 39–40).
- `update-downloaded` (lines 43–54): box "Updates downloaded, application will be quit for update..." then `setImmediate(() => autoUpdater.quitAndInstall())` (line 51).
- `checkForNewUpdates(menuItem, focusedWindow, event)` (lines 57–61): stores `menuItem` as `updater`, disables it, calls `autoUpdater.checkForUpdates()`. Called by the tray menu (Tray.js:38) with the MenuItem as its first argument.
- Export: `{ checkForNewUpdates }` (line 63).

**Feed**: no explicit provider in the code. `electron-updater` reads the `publish` config in vue.config.js:19–21 (`["github"]` for non-local builds, `[]` when `IS_LOCAL_DEV`). The GitHub owner/repo is not set in vue.config.js. It is presumably inferred from `package.json` `repository` (package.json:11–13, `larsbaunwall/plodo`) *(inference, not verified)*.

**Startup check**: disabled. background.js:86–87 is commented out. Updates are never checked on launch.

---

## 6. `src/common/Logging.js` — logging

- Line 3: `console.log = electronLog.log`. The global `console.log` is replaced at import time.
- `init()` (lines 5–15):
  - Line 6–7: `is.development` → file transport level `"silly"`.
  - Lines 8–10: otherwise file transport level `"warn"`.
  - Lines 12–14: `process.on("uncaughtException", (err, origin) => electronLog.error(...))`.
- Line 17: `log = electronLog.log`. Line 18: `logger = electronLog`.
- Exports: `{ init, log, logger }` (line 20).
- **Log file location**: electron-log defaults, not overridden here *(unverified)*.

`logging.init()` is called at background.js:67. Lines 16–18 of background.js log before `init()`, using the default transports.

---

## 7. `src/common/ErrorHandling.js` — **dead code**

- Lines 4–12: `electron-unhandled` with `reportButton` that calls `openNewGitHubIssue({ user: "larsbaunwall", repo: "plodo", body: ... })` with the stack and `debugInfo()`.
- **Not imported anywhere** in `src/` (checked with a grep for `ErrorHandling`). Nothing installs this handler, so the "report issue" button never exists.

---

## 8. Error-handling observations

1. Two `uncaughtException` listeners exist: background.js:96 (`logging.log({err})`) and Logging.js:12–14 (`electronLog.error`, installed only after `logging.init()`). Both fire; the first can log before the file transport is configured.
2. background.js:96 logs an object (`{ err }`), while Logging.js:13 logs a template string.
3. `unhandledRejection` is not handled in the main process.

---

## 9. `src/store/promise-action.js` — main-side IPC bridge

- `DISPATCH = "promise-action-dispatch"` (line 3). Channel name for `electron-promise-ipc`.
- **Renderer** (lines 6–12): `store.dispatchPromise(type, payload)` → `promiseIpc.send(DISPATCH, {type, payload})`.
- **Main** (lines 14–18): `promiseIpc.on(DISPATCH, ({type, payload}) => store.dispatch(type, payload))`. The main-process store is the source of truth.
- Chosen by `process.type` (lines 20–22).

---

## 10. `src/common/UIService.js` — displays

- `init()` (lines 4–14):
  - Line 5: `dispatch("enumerateScreens")`.
  - Lines 8–9: if the saved `celebrationScreen.id` is not among the current screens, fall back to the primary display.
  - Line 11: TODO "Change celebration screen if display is removed (implement this in CelebrationWindow module)". **Not implemented.** Only the list is refreshed, not the overlay.
  - Lines 12–14: `screen.on("display-added" | "display-removed" | "display-metrics-changed", …)` → `enumerateScreens`.
- `getAllDisplays()` (lines 21–38): maps `screen.getAllDisplays()` to `{id, size{width,height}, bounds{x,y}, isPrimary}`.
- `getPrimaryDisplay()` (lines 42–57): same shape, `isPrimary: true`.
- Exports (line 59): `{ init, getAllDisplays, getPrimaryDisplay }`.

**Store state** (store/index.js):
- Line 22: `screens: []`. Line 23: `celebrationScreen: 0`, a number, not an object. `CelebrationWindow.js:15` reads `.id` of it. This is harmless only because `UIService.init` replaces it before any overlay opens (background.js:69 precedes :80).
- `enumerateScreens` (lines 113–115 area: `commit("setScreens", UIService.getAllDisplays())`).
- `changeCelebrationScreen` (action) commits `setCelebrationScreen` (renderer dropdown `ScreenSelectionDropdown.vue:32` dispatches it).

---

## 11. `src/common/ApiService.js` — HTTP, SSE, and main-side IPC

- Line 7: imports `ipcMain, ipcRenderer` from electron.
- Lines 9–13: `const { apiEndpoint, apiVersion, streamEndpoint } = require(\`../static/config.${process.env.NODE_ENV}.json\`)`. **Config is chosen by `NODE_ENV`**, so `development` uses QA and `production` uses prod (see §13).
- Line 15: `version = api.app.getVersion()`.
- Lines 17–19: `evtSource = null`, `sseReconnectFrequencySeconds = 1`, `shouldCloseEvtSource = false`.
- Lines 21–24: `axios.create({ baseURL: \`${apiEndpoint}/${apiVersion}\`, httpsAgent: new https.Agent({ rejectUnauthorized: !is.development }) })`.
  - **TLS verification is disabled in development** (line 23).
- `init()` (lines 27–50):
  - Lines 28–37: request interceptor. Sets `X-App-Version` (line 30) and `Authorization: Bearer <accessToken>` when a token exists (lines 32–33).
  - Error interceptor (lines 34–37): logs in dev, does **not** return `Promise.reject` (line 36 calls `Promise.reject(error)` without returning it).
  - Lines 43–47 (`process.type === "main"`): `ipcMain.on("CONNECT_EVENT_STREAM", …)` (line 45) and `ipcMain.on("CLOSE_EVENT_STREAM", …)` (line 46).
  - Line 49: if a session id is persisted, `connectEventStream()` runs at startup.
- `joinSession` (lines ~54–61), `leaveSession` (lines ~66–72): `POST sessions`, `DELETE sessions/{id}`, then `closeEventStream()`.
- `connectEventStream()` (line ~78): renderer → `ipcRenderer.send("CONNECT_EVENT_STREAM")` (line 80); main → `onConnectEventStream()`.
- `closeEventStream()` (line ~87): renderer → `ipcRenderer.send("CLOSE_EVENT_STREAM")` (line 89); main → `onCloseEventStream()`.
- `onCloseEventStream()` (lines 96–101): sets the close flag, closes `evtSource`, dispatches `updateSessionStreamState(null)`.
- `onConnectEventStream()` (lines 103–150):
  - Reconnect backoff doubles from 1 s, capped at 64 s (lines 110–113). Resets to 1 on open (line 139).
  - URL: `${streamEndpoint}?access_token=${token}&appVersion=${version}` (line 120). **The access token is in the query string.** `withCredentials: true` (line 121).
  - Listeners: `vote` → `processVote` (lines 125–127), `audienceJoined` → `audienceJoined` (lines 129–131), `terminate` → `closeEventStream()` (lines 134–136).
  - `onerror` (lines 142–146): close, `updateSessionStreamState(false)`, reconnect via `setTimeout`.

**IPC channels owned by the main process** (this file and promise-action.js):

| Channel | Direction | Defined at | Payload |
|---|---|---|---|
| `CONNECT_EVENT_STREAM` | renderer → main | ApiService.js:45 (handler), :80 (send) | none |
| `CLOSE_EVENT_STREAM` | renderer → main | ApiService.js:46 (handler), :89 (send) | none |
| `promise-action-dispatch` | renderer → main (via electron-promise-ipc) | promise-action.js:3, :8, :15 | `{type, payload}` |
| `celebration-started` | main → overlay renderer | CelebrationWindow.js:52 | none |

vuex-electron's `createSharedMutations` (store/index.js:129) also uses IPC channels internally. They are not named in this code *(unverified)*.

---

## 12. `src/store/index.js` — main-side store (main-relevant parts)

- Line 3: `createPersistedState, createSharedMutations` from `vuex-electron`.
- State (lines 17–26): `celebrate: false`, `audience: 0`, `accessToken: ""`, `session: {id:"", options:[]}`, `screens: []`, `celebrationScreen: 0`, `stream: {connected:false}`.
- **Persistence**: `createPersistedState()` (line 129). What is persisted and where it is stored is set by vuex-electron defaults *(unverified)*. `celebrate`, `session.id`, `accessToken`, and `celebrationScreen` are all read at startup (background.js:80, ApiService.js:49, CelebrationWindow.js:15).
- **Mutation sync**: `createSharedMutations()` (line 129). Mutations committed in one process are mirrored to the others.
- `createPromiseAction()` (line 129, promise-action.js).
- `strict: is.development` (line 130).

Actions used by the main process: `enumerateScreens`, `changeCelebrationScreen`, `toggleCelebration`, `updateSessionStreamState`, `processVote`, `audienceJoined`.

---

## 13. `src/static/config.production.json` and `config.development.json`

| Key | production (line) | development (line) |
|---|---|---|
| `apiEndpoint` | `https://api.plodo.io` (2) | `https://api-qa.plodo.io` (2) |
| `apiVersion` | `v1` (3) | `v1` (3) |
| `streamEndpoint` | `https://prod-plodo-eus2.azurewebsites.net/session-stream` (4) | `https://qa-plodo.azurewebsites.net/session-stream` (4) |

Selected by `NODE_ENV` in ApiService.js:13. Keys are read only in ApiService.js:9–13 (`apiEndpoint`, `apiVersion`, `streamEndpoint`).

---

## 14. `src/windows/windowHelper.js`

- Line 1: `import {createProtocol} from "vue-cli-plugin-electron-builder/lib"`.
- Lines 4–9: `ensurePlodoProtocol()` calls `createProtocol("plodo")` once per process (module-level `protocolCreated` flag). Used before every `plodo://` load (MainAppWindow.js:107, CelebrationWindow.js:48).

---

## 15. `src/main.js` (renderer entry, for reference only)

Not part of the main process. It installs Vue, Buefy, router, store, and icons, then mounts `#app`. Listed here only because it is the renderer counterpart of `background.js`.

---

## 16. `vue.config.js` — build and packaging

- Line 1: `require("./build/buildTools")` → `IS_LOCAL_DEV`, `PACKAGE_VERSION`.
- Lines 4–10: `css.loaderOptions.sass.prependData` is an empty string. No effect.
- `pluginOptions.electronBuilder` (lines 13–70):
  - `nodeIntegration: true` (line 14). Renderer has Node.
  - `customFileProtocol: "plodo://./"` (line 15). Matches `windowHelper`.
  - `copyright` (line 16).
  - `builderOptions` (lines 17–68):
    - `buildVersion: PACKAGE_VERSION` (line 18).
    - `publish`: `[]` if `IS_LOCAL_DEV`, otherwise `["github"]` (lines 19–21).
    - `protocols`: `plodo` scheme (lines 22–25).
    - **win** (lines 26–33): `appId: "io.plodo.presenter"`, `certificateSubjectName` for Thinkability ApS (lines 28–29), `sign: "./build/sign.js"` (line 30), `signDlls: !IS_LOCAL_DEV` (line 31), `target: ["nsis", "portable", "appx"]` (line 32).
    - **appx** (lines 34–40): `backgroundColor "#FFFFFF"`, publisher names, `artifactName: "plodo-${version}-signed.${ext}"` (line 38), `applicationId: "thinkabilityApS.plodo"` (line 39).
    - **mac** (lines 41–51): `appId` (line 42), `category: "public.app-category.productivity"` (line 43), `hardenedRuntime: true` (line 44), `gatekeeperAssess: false` (line 45), `entitlements` (line 46), `entitlementsInherit` (line 47). `target`: `["dmg"]` if local, else `["pkg", "dmg", "zip", "mas"]` (lines 48–50).
    - **dmg** (lines 52–54): `sign: false`.
    - **mas** (lines 55–66): `ElectronTeamID: "BDGTWK6TNS"` (line 57), `artifactName: "plodo-${version}-mas.${ext}"` (line 59), `type: "distribution"` (line 60), `hardenedRuntime: false` (line 61), entitlements (lines 63–64), `provisioningProfile: process.env.PROVISIONING_PROFILE` (line 65).
    - `afterSign: "./build/notarize.js"` (line 67).
- `configureWebpack.devtool: "source-map"` (lines 71–73).

**Gaps**: no Linux target (none is listed). No `linux` block.

---

## 17. `package.json`

- `name` `plodo`, `version` `1.0.2` (lines 2–3). `main: "background.js"` (line 26), which vue-cli-plugin-electron-builder resolves to `src/background.js`.
- `os`: `["win32", "darwin"]` (lines 7–10). **Linux is not declared.**
- `private: true` (line 15).
- Scripts (lines 16–25):
  - `electron:build` → `vue-cli-service electron:build` (line 20).
  - `electron:serve` → `vue-cli-service electron:serve` (line 22).
  - `electron:generate-icons` → `electron-icon-builder --input=./public/icon.png --output=build --flatten` (line 21). Produces `build/icons/*`.
  - `postinstall` and `postuninstall` → `electron-builder install-app-deps` (lines 23–24). Needed for native modules.
- `dependencies` (lines 27–52) relevant to the main process: `electron-log` ^4.1.2, `electron-positioner` ^4.1.0, `electron-promise-ipc` ^2.1.0, `electron-unhandled` ^3.0.2, `electron-updater` ^4.3.1, `electron-util` ^0.14.1, `axios` ^0.19.0, `eventsource` ^1.0.7, `vuex-electron` ^1.0.3.
- `devDependencies` (lines 53–76) relevant to the main process: `electron` ^8.2.5 (line 59), `electron-notarize` ^0.3.0 (line 61), `electron-icon-builder` ^1.0.2 (line 60), `node-sass` ^4.13.1 (line 71), `vue-cli-plugin-electron-builder` ^2.0.0-beta.6 (line 73).
- `electron-builder` itself is **not** a direct dependency. It comes via `vue-cli-plugin-electron-builder` (yarn.lock 22.6.0).
- `browserslist` (lines 82–85) is renderer-only.

---

## 18. `build/` directory

| File | Purpose | Behaviour |
|---|---|---|
| `buildTools.js` | Build flags | Line 1: `require("dotenv").config()`. Line 2: `IS_LOCAL_DEV = process.env.IS_LOCAL === "true"`. Line 3: `PACKAGE_VERSION` from package.json. |
| `sign.js` | Windows signing hook (`win.sign`) | Reads `KV_LOGIN`, `KV_PASSWORD`, `KV_URL`, `KV_KEYNAME` (lines 3–6). Skips when `IS_LOCAL_DEV` (lines 9–12). Otherwise runs `AzureSignTool.exe sign -kvu … -kvc … -tr http://timestamp.digicert.com -v "<path>"` via `execSync` (lines 14–19). |
| `notarize.js` | macOS notarization (`afterSign`) | Skips non-darwin (lines 7–10) and local builds (lines 12–15). Calls `electron-notarize` with `appBundleId: "io.plodo.presenter"` (line 20), `APPLEID` / `APPLEIDPASS` env (lines 22–23). |
| `entitlements.mac.plist` | Non-MAS macOS entitlements | `network.client`, `cs.allow-jit`, `cs.allow-unsigned-executable-memory`, `cs.allow-dyld-environment-variables`, `application-groups` `BDGTWK6TNS.io.plodo.presenter`. **No `app-sandbox`.** |
| `entitlements.mas.plist` | MAS entitlements | Same as above **plus** `com.apple.security.app-sandbox` (line 6). |
| `entitlements.mac.inherit.plist` | Child-process inherit | `com.apple.security.inherit`, `allow-unsigned-executable-memory`. |
| `entitlements.mas.inherit.plist` | MAS child-process inherit | `app-sandbox`, `inherit`. |
| `icons/` | App icons | `icon.icns` (macOS), `icon.ico` (Windows), PNGs 16–1024 px. Generated from `public/icon.png` by `electron:generate-icons`. |

Platform notes: `hardenedRuntime` is on for non-MAS mac and off for MAS (vue.config.js:44, :61). `signDlls` is off for local builds (vue.config.js:31).

---

## 19. `public/`

| File | Use |
|---|---|
| `icon.png` (444 B) | Main-window icon (MainAppWindow.js:74) and tray icon (Tray.js:51), via `__static`. |
| `icon@2x.png` (790 B) | Not referenced in the main process. |
| `favicon.ico` (103.6 KB) | Referenced only by `public/index.html:7` (the renderer HTML). |
| `index.html` | Renderer shell. `<title>plodo</title>` (line 8). `<div id="app">` (line 14). Loaded by `plodo://./index.html` or the dev server. |

---

## 20. Behaviours summary (for migration checklist)

**Windows**
- Main: 400×715, framed with hidden title-bar style, non-maximizable, no menu, not always-on-top, hides on X (never quits), placed at tray bounds (mac `trayCenter` +4 px; Windows `trayBottomCenter`; default electron-positioner `center`).
- Overlay: one window per display, sized to the chosen display's bounds, transparent, frameless, always-on-top (`screen-saver` level, macOS), not focusable, **click-through**, `simpleFullscreen` (macOS). Reopened on `toggleCelebration` and `changeCelebrationScreen`. Display changes refresh the list but do not move the overlay (UIService.js:11 TODO).

**Tray**
- Icon `icon.png`, tooltip `"plodo"`.
- Left click and double-click toggle the main window.
- Right click (Windows and macOS only) shows the menu: Toggle plodo; Open DevTools (dev only); Check for updates (not on MAS or Windows Store); version label (disabled); separator; Quit.

**Auto-update**
- Manual only, via the tray. Startup check is commented out.
- Flow: check → "Found updates" with Sure/No → download → "Install updates" → `quitAndInstall`. "Up to date" and error boxes.
- Known defect: menu item stays disabled after an error (Updater.js:9–12).

**Global shortcuts**: none. No `globalShortcut` use in the source.

**Config keys**: `apiEndpoint`, `apiVersion`, `streamEndpoint`, selected by `NODE_ENV`.

**Platform code**
- macOS: dock hidden (background.js:21); quit-on-close skipped (background.js:32); `enforceMacOSAppLocation` (background.js:62); tray positioning (MainAppWindow.js:52–55); `simpleFullscreen` and window level (CelebrationWindow.js:27, :39); entitlements; notarization.
- Windows: `trayBottomCenter` positioning (MainAppWindow.js:56); dev exit via `message` (background.js:100–105); signing (build/sign.js); `signDlls`; NSIS, portable, appx targets.
- MAS and Windows Store: updater menu item hidden (Tray.js:39).
- Linux: no package target, no `os` entry, and the tray menu has no reachable entry point (Tray.js:54–56).

---

## 21. Items to confirm before migrating

1. Actual behaviour of the overlay on Linux and Windows (`transparent` + `frame:false` + click-through) is platform-dependent. Not verified.
2. electron-positioner's `center` display choice *(unverified)*.
3. Whether `celebration-started` reaches the renderer (CelebrationWindow.js:52 is sent before load).
4. Whether the updater's GitHub feed resolves to `larsbaunwall/plodo` (inferred from package.json:11–13).
5. Whether `createPersistedState` stores `celebrate` across restarts (drives the 3 s relaunch at background.js:80–84).
