# 04 — client-app: behaviour, tests, CI/CD, release, and history

Scope: the whole repo at `HEAD` = `3ea7ea5` (branch `master`). Read-only inventory; no source was changed.
Citations are `path:line` relative to `/home/lars/Repos/plodo`.

## 0. Important correction: client-app is NOT Electron

The Electron desktop app is **`presenter-app/`**, not `client-app/`.

- `client-app/package.json` has no `electron` dependency and no `main` entry; it is a Vue 2 single-page web app built with Vue CLI 4 (`client-app/package.json:1-44`).
- `presenter-app/package.json:26` sets `"main": "background.js"`, and `:59` pins `"electron": "^8.2.5"`. That is the app that draws on screen (celebration window, tray, multi-display).
- `client-app/` is the audience web app served at plodo.io. Audience members open it in a phone browser, enter a session code, and tap emoji reactions.

The migration brief should treat `presenter-app/` as the Electron/animation app to rewrite in Rust. `client-app/` is a browser SPA. Rewriting it in Rust/Rune is a different job (a web-target or a WASM front-end rather than a desktop shell).

---

## 1. client-app: what it does

### 1.1 Stack

| Concern | Implementation | Ref |
|---|---|---|
| Framework | Vue 2.6, Vue CLI 4.2 (`@vue/cli-service`) | `client-app/package.json:18,29` |
| UI kit | Buefy 0.8 + Bulma 0.8 + Font Awesome (via `twemoji`) | `client-app/package.json:13-14`, `client-app/src/main.js:17-19` |
| State | Vuex 3 (single store, in-memory only) | `client-app/src/store/index.js:15-92` |
| Routing | vue-router 3, **hash mode** | `client-app/src/router/index.js:36` |
| HTTP | axios 0.19, singleton instance | `client-app/src/common/ApiService.js:6` |
| Telemetry | `vue-application-insights` (Azure App Insights) and a GA key constant | `client-app/src/main.js:11-15`, `client-app/vue.config.js:18-19` |
| Build-time | `prerender-spa-plugin` pre-renders `/`, `/start`, `/session`, `/privacy` | `client-app/vue.config.js:22-25` |
| Config | Runtime fetch of `/cfg.json` → `baseURL: https://api.plodo.io/v1` | `client-app/public/cfg.json:2`, `client-app/src/common/ApiService.js:8-21` |

### 1.2 Screens and routes

Defined in `client-app/src/router/index.js:10-33`:

| Route | View | Purpose |
|---|---|---|
| `*` | — | redirects to `Start` (`:12-14`) |
| `/start/:id?` | `views/Start.vue` | marketing landing page + "Join" box; `:id` pre-fills the code |
| `/session/:id?` | `views/Session.vue` | the voting pad (requires an active session) |
| `/privacy` | `views/PrivacyPolicy.vue` | static privacy page |

`Start.vue` (219 lines) is one long landing page: hero + `DownloadButtons`, feature tiles, screenshots, FAQ (`Faq.vue`), and the `SessionConnect` join form (`views/Start.vue:19,155`). Supporting components: `TopBar.vue`, `GithubRibbon.vue`, `FeatureTile.vue`, `Twemoji.vue`.

Route guard: any navigation to `Session` without `isAuthenticated` is bounced to `Start` with the id preserved (`client-app/src/router/index.js:41-47`). `isAuthenticated` is `accessToken != undefined && session != undefined` (`client-app/src/store/index.js:86-87`).

### 1.3 Flow: joining a session

1. User types a code. `SessionConnect.vue:4-16` uses a Cleave mask with blocks `[3,3]`, uppercase, delimiter `-` (`:40-45`), so the field shows `ABC-DEF`.
2. "Join" uppercases the value and dispatches `joinSession` (`SessionConnect.vue:48-53`).
3. Store action `joinSession` (`store/index.js:36-54`) fires an App Insights event `JoinSession`, then calls `ApiService.joinSession`.
4. `ApiService.joinSession` does `POST sessions/{id}/audience` (`ApiService.js:32-43`) and returns `votingOptions` plus `accessToken {token,type,expires}`.
5. On success the store commits `setSession` (`store/index.js:23-26`), keeping the token and options **in memory only**.
6. The component then pushes to `/session/{id}` (`SessionConnect.vue:52`).
7. On failure the store shows a Buefy snackbar with the API `title`, or a generic message (`store/index.js:8-13`). Note: the component still navigates to `/session/` even when join failed, and the route guard is what stops it. Worth characterising.

Refresh behaviour: because nothing is persisted, a page reload on `/session/...` loses the token and sends the user back to `Start` (guard at `router/index.js:41-47`).

### 1.4 Flow: submitting feedback

1. `views/Session.vue:1-31` renders the "Got feedback?" column and embeds `FeedbackSession`.
2. `FeedbackSession.vue:4-15` renders one button per `activeSession.options` entry. Each option is an emoji icon string returned by the server (`JoinSessionResponse` uses `x.Icon`).
3. Click → `castVote` action (`FeedbackSession.vue:43-44`, `store/index.js:68-77`) → `ApiService.submitVote` → `POST sessions/{sessionId}/votes` with body `{ vote }` (`ApiService.js:48-53`). The bearer token is attached by the request interceptor (`ApiService.js:23-25`).
4. The audience gets no response from the server beyond HTTP 200. There is no SSE subscription in `client-app` (grep for `EventSource` returns nothing in `client-app/src`). Feedback is fire-and-forget.
5. "Leave session" → `removeActiveSession` (`store/index.js:55-66`) → `ApiService.leaveSession`, which is a **no-op** (`ApiService.js:45-46`) → clears store → back to `Start`.

Small quirks to characterise: `formatOption` replaces only the first `-` (`FeedbackSession.vue:51-53`); the failure branch of `castVote` shows a snackbar but the UI gives no per-button state.

### 1.5 Flow: latest downloads

`DownloadButtons.vue:3-25` shows Windows and macOS buttons once `latestDownload` is set, otherwise a fallback link to GitHub Releases (`:23-25`). `mounted()` dispatches `fetchLatestAppDownload` (`:35-37`), which calls `GET app/latest` (`ApiService.js:55-59`). The response shape (`version`, `windows.path`, `macOS.path`) comes from `api/plodo.Backend.API/Controllers/AppController.cs:49-62`.

### 1.6 What client-app shares with presenter-app

They share **no code**. They share only the HTTP/SSE contract with `api/`:

| Contract item | client-app (audience) | presenter-app (host) | API |
|---|---|---|---|
| Create session | — | `POST sessions` (`presenter-app/src/common/ApiService.js:58-64`) | `SessionController.cs:32-42` |
| Join session | `POST sessions/{id}/audience` (`client-app/src/common/ApiService.js:33`) | — | `SessionController.cs:70-86` |
| Submit vote | `POST sessions/{id}/votes` (`client-app/src/common/ApiService.js:49-51`) | receives via SSE | `SessionController.cs:94-116` |
| Close session | — | `DELETE sessions/{id}` (`presenter-app/src/common/ApiService.js:71-76`) | `SessionController.cs:48-63` |
| Live stream | none | SSE `GET /session-stream?access_token=…` (`presenter-app/src/common/ApiService.js:120`) | `Program.cs:91-105` |
| SSE events | — | `vote`, `audienceJoined`, `terminate` (`presenter-app/src/common/ApiService.js:126-136`) | `vote` sent at `SessionController.cs:107-108`; `terminate` at `:57-59` |
| Version feed | `GET app/latest` | — | `AppController.cs:26-62` |
| Auth | `Authorization: Bearer` JWT, role `Audience` | role `Host` | `SecurityTokenService.cs:27,44`; `appsettings.json:11` (3600 s) |

Notes for the rewrite:
- `presenter-app/src/static/config.production.json:2-4` points the stream at a **different host** (`prod-plodo-eus2.azurewebsites.net`) than the REST API (`api.plodo.io`). Any Rust client must keep both.
- `audienceJoined` is listened for by the presenter (`presenter-app/src/common/ApiService.js:130-131`) but the API never sends it (grep finds no emitter). Dead path; decide whether to keep it.
- Vote validation is "non-ASCII only" (`api/plodo.Backend.API/Validation/MultiVoteOptionValidator.cs`, `SingleVoteOptionValidator`; applied at `Models/CastVoteRequest.cs:10`). Clients must send emoji, not text.
- SSE CORS is `Access-Control-Allow-Origin: *` with credentials (`api/plodo.Backend.API/Program.cs:97-103`), flagged with a TODO at `:99`.

---

## 2. Test inventory

### 2.1 Automated tests: **none**

Searched the whole tree (excluding `node_modules`, `bin`, `obj`) for:
- `*.spec.*`, `*.test.*`, `__tests__/`, `tests/`, `test/`, `*Tests*.csproj`, `jest.config*`, `vitest*`, `karma*`, `cypress/`, `playwright*`, `*.http` smoke files beyond one.
- Test-runner dependencies in every `package.json`: none of `jest`, `mocha`, `vitest`, `@vue/test-utils`, `@vue/cli-plugin-unit-*`, `cypress`, `playwright`, `xunit`, `nunit`, `mstest` appear.
- C# test attributes (`[Fact]`, `[Test]`, `[TestMethod]`): none.

Result: **zero automated tests in `client-app/`, `presenter-app/`, `api/`**.

Test-shaped artefacts that do exist:
- `presenter-app/src/background.js:47` reads `process.env.IS_TEST` to skip dev-tools install. It is the only test hook and nothing sets it.
- `api/Dockerfile:14` has `#RUN dotnet test ./plodo.Backend.sln ...` commented out. That is the old root Dockerfile (see §4.3).
- `api/plodo.Backend.API/plodo.Backend.API.http` — a manual REST request file for the IDE (not run in CI).
- `api/plodo.Backend.API/wwwroot/test-stream.html` — manual SSE test page, but only in the `.old` project (`api/plodo.Backend.API.old/wwwroot/test-stream.html`).
- Commit `4ad491d` (2020-04-07, "Use QA event stream for testing") switched the presenter's production stream to `api-qa.plodo.io`. Manual QA was done by editing a config file; see §5.4.

### 2.2 Static checks (lint / format)

| Package | Config | What runs | Ref |
|---|---|---|---|
| client-app | `client-app/.eslintrc.js:1-19` — `plugin:vue/essential` + `eslint:recommended`; `no-console` and `no-debugger` are errors in production | `yarn lint` = `vue-cli-service lint` (`client-app/package.json:9`) | local only |
| presenter-app | `presenter-app/.eslintrc.js:1-37` — `plugin:vue/recommended`, `prettier` plugin loaded, but **no `prettier/prettier` rule**; indent/quotes/semi are `warn` | `yarn lint` (`presenter-app/package.json:19`) | local only |
| presenter-app | `presenter-app/.prettierrc.js:1-6` (trailingComma es5, tabWidth 2, semi, double quotes) | not invoked by any script | — |
| presenter-app | `presenter-app/.editorconfig` | editor only | — |
| api | none found (no `.editorconfig`, `.globalconfig`, or analyzer settings in the tree) | — | — |

Notes:
- Nothing enforces lint on commit (no husky/lint-staged in either `package.json`) or in CI.
- `presenter-app/.eslintrc.js` includes an `eslint-config-prettier`-free rule set mixed with `prettier` plugin; the two overlap, and the Prettier rules are never enforced.
- Commit history shows lint was fixed by hand at least four times (`271863a` "Fix no-console linting errors", `875d13a` "fix linting errors", `548f812` "change linting rules for tabs", `6aee246` "Upgrade packages to latest so production build works again").

### 2.3 Characterization test candidates

Since there are no tests, a Rust rewrite needs black-box behaviour captured first. Suggested minimum set (highest value first):

**Audience (client-app) — behaviours to pin**
1. Join happy path: code normalised to uppercase, `POST sessions/{id}/audience`, token stored, navigate to `/session/{id}`. (`SessionConnect.vue:48-53`, `store/index.js:36-54`)
2. Join with unknown code: API returns problem+json with `title`; snackbar text equals `title`; generic fallback when none. (`store/index.js:8-13`; API `SessionController.cs:82-85`)
3. Route guard: direct load of `/session/X` without token → `/start/X`. (`router/index.js:41-47`)
4. Vote: each option button posts `{vote}` with bearer token; option label replaces only first hyphen. (`FeedbackSession.vue:43-53`)
5. Leave: clears store and token; no server call. (`store/index.js:55-66`, `ApiService.js:45-46`)
6. Download buttons: fallback text until `app/latest` resolves; links point to `latest.version` assets. (`DownloadButtons.vue:3-25`)
7. Startup: `cfg.json` fetched once, `X-App-Version` header on every request. (`ApiService.js:8-21`)

**Presenter (presenter-app) — behaviours to pin**
8. Create session: POST body `votingOptions` = ids; response stores `sessionId`+token; stream connects. (`presenter-app/src/common/ApiService.js:58-64`, `store/index.js:71-76`)
9. SSE: `vote` event → recorded in store; `terminate` closes stream; `onerror` backs off 1→2→…→64 s and resets on open. (`ApiService.js:126-146`)
10. End session: DELETE with token, then stream closed. (`ApiService.js:71-76`)
11. Celebration toggle and screen selection persisted. (`presenter-app/src/store/index.js:58,107-117`; `windows/CelebrationWindow.js:16,57-81`)
12. Updater: manual check from tray only; "up to date" dialog. (`presenter-app/src/common/Updater.js:34-41`, `windows/Tray.js:38`; auto-check disabled at `background.js:87`)

**API (api/) — behaviours to pin**
13. `POST sessions` → session id + host JWT with role `Host`, lifetime `Jwt:ExpiryDuration` (3600 s). (`SessionController.cs:32-42`, `SecurityTokenService.cs:27-53`)
14. `POST {id}/audience` for missing session → 404 problem. (`SessionController.cs:82-85`)
15. `POST {id}/votes` without `session_id` claim → 401/403-class exception; non-emoji vote → validation error. (`SessionController.cs:99-100`, `Models/CastVoteRequest.cs:10`)
16. Vote triggers SSE `vote` to session group (lower-cased). (`SessionController.cs:107-108`, `Program.cs:52-58`)
17. `DELETE {id}` → SSE `terminate` then session destroyed; only the host. (`SessionController.cs:48-63`)
18. `GET app/latest` parses `latest.yml` and `latest-mac.yml` from GitHub Releases and returns Windows/macOS asset URLs. (`AppController.cs:26-62`) — **this is a hard contract with electron-builder's output**.
19. `/health` returns healthy. (`Program.cs:118`, `Health/ContainerHealthCheck.cs`)

---

## 3. Other repo configuration inventory

- `.gitignore` (root), `client-app/.gitignore`, `presenter-app/.gitignore` — `.env.local` and `.env.*.local` ignored (`presenter-app/.gitignore:6-7`). `.env` itself is not in the repo but `presenter-app/build/buildTools.js:1` loads it via dotenv.
- `frontend.code-workspace` (VS Code workspace), `api/.vscode/launch.json`, `api/.vscode/tasks.json` (build/publish/watch via `dotnet`; no test task).
- `api/.dockerignore` — excludes `*/bin`, `*/obj`, `.env`, `.git`, `.vscode`.
- `api/global.json` — SDK 8.0.0, `rollForward: latestMajor`.
- `.github/FUNDING.yml` is the **only** file under `.github/`. No workflows, no issue/PR templates.
- No `Makefile`, no `renovate.json`, no `dependabot.yml`, no `sonar*`, no `.nvmrc` / `.node-version` (Node version is not pinned anywhere; `node-sass` 4.x needs an old Node).

---

## 4. CI/CD

### 4.1 Current state: no CI in the repository

- The README build badge (`README.md:1`) points at Azure DevOps (`dev.azure.com/plodo/plodo.Backend`). The pipeline definition lives in Azure DevOps, **not** in the repo.
- History: `azure-pipelines.yml` was deleted in `8013727` (2020-03-18). A GitHub Actions Docker workflow `dockerimage.yml` (`b7ae139`, 2020-03-18) was removed in `e1e16f7` (2020-04-26, "Remove Github workflow, as Azure pipelines triggers automatically anyway"). Earlier, `2ff335c` (2019-10-27) added an API build action.
- So CI for `api/` is an Azure DevOps pipeline that triggers on push and builds the Docker image; its YAML cannot be reviewed from this repo. **Unverified:** whether it runs tests (there are none to run) or what it publishes.
- `client-app/` and `presenter-app/` have **no CI at all**. Their build, sign, notarize, and publish steps run by hand on a developer machine.

### 4.2 Hosting (inferred from config)

| Component | Target | Ref |
|---|---|---|
| REST API | `https://api.plodo.io/v1` (also `api-qa.plodo.io` in history) | `client-app/public/cfg.json:2`, `presenter-app/src/static/config.production.json:2` |
| SSE stream | `https://prod-plodo-eus2.azurewebsites.net/session-stream` | `presenter-app/src/static/config.production.json:4` |
| Logging | Serilog file sink to `D:\home\LogFiles\Application\serilog.log`, implies Azure App Service on Windows | `api/plodo.Backend.API/Program.cs:27-32` |
| Telemetry | App Insights key hard-coded in `client-app/vue.config.js:18`; API uses `AddApplicationInsightsTelemetry` (`Program.cs:68`) | — |
| Static site (client-app) | plodo.io; deployment method not in repo | — |
| Desktop downloads | GitHub Releases (`publish: ["github"]`, `presenter-app/vue.config.js:19-21`) | — |

### 4.3 API container build

- **Active**: `api/plodo.Backend.API/Dockerfile:1-27` — multi-stage, `aspnet:8.0` runtime, `sdk:8.0` build, `USER $APP_UID`, ports 8080/8081, entrypoint `plodo.Backend.API.dll`.
- **Stale**: `api/Dockerfile:1,18` still uses `mcr.microsoft.com/dotnet/core/sdk:3.1` and `aspnet:3.1` and copies `./*/*.csproj` with a shell `for` loop. It is not referenced by `docker-compose.yml`. Commit `3d8202d` ("Bump dockerfile to netcore 3.1") shows it predates the net8 upgrade `e95ba5d`.
- `api/docker-compose.yml:1-12` defines two services (`plodo.backend.api` and `plodo.backend.api-1`) built from the same Dockerfile with identical image names pattern. Looks like a local two-replica test, not production orchestration.
- Health check: `/health` (`Program.cs:118`) using `Health/ContainerHealthCheck.cs`.
- No container registry or deploy step is visible in the repo.

---

## 5. Build, packaging, signing, release, and auto-update (presenter-app, the Electron app)

### 5.1 Build scripts

`presenter-app/package.json:16-25`:
- `electron:build` → `vue-cli-service electron:build` (uses `vue-cli-plugin-electron-builder` `^2.0.0-beta.6`, `package.json:73`)
- `electron:serve`, `electron:generate-icons` (`electron-icon-builder` → `build/icons`)
- `postinstall` / `postuninstall`: `electron-builder install-app-deps` (native deps rebuild)
- Electron itself: `^8.2.5` (`:59`). Electron 8 is from the 2020 line and no longer receives security updates; **a Rust rewrite removes this exposure**, but the current app is shipping on it.
- `node-sass ^4.13.1` (`:71`) — native module, needs an old Node. Same in `client-app/package.json`.

`client-app/package.json:6-9` scripts: `serve`, `build` (`vue-cli-service build --modern`), `serve:dist` (`http-server dist`), `lint`. No test script.

### 5.2 electron-builder configuration

All in `presenter-app/vue.config.js` (the `pluginOptions.electronBuilder.builderOptions` block):

| Setting | Value | Line |
|---|---|---|
| Version | `PACKAGE_VERSION` from `presenter-app/package.json` (`1.0.2`) | `:18`, `build/buildTools.js:3` |
| Publish | `github` in release; none in local dev (`IS_LOCAL` env) | `:19-21`, `build/buildTools.js:2` |
| Protocol handler | `plodo://` | `:22-25` |
| Windows targets | `nsis`, `portable`, `appx` | `:32` |
| Windows signing | `sign: ./build/sign.js`, `signDlls` off in local dev | `:28-31` |
| AppX | publisher = Thinkability ApS certificate subject, applicationId `thinkabilityApS.plodo`, artifact `plodo-${version}-signed.${ext}` | `:34-40` |
| macOS targets | prod: `pkg`, `dmg`, `zip`, `mas`; local dev: `dmg` only | `:48-50` |
| macOS hardened runtime | `true` for dev/non-MAS | `:44` |
| DMG signing | `sign: false` | `:52-54` |
| MAS | `type: distribution`, `hardenedRuntime: false`, `provisioningProfile` from env `PROVISIONING_PROFILE`, `ElectronTeamID: BDGTWK6TNS`, artifact `plodo-${version}-mas.${ext}` | `:55-66` |
| Notarization | `afterSign: ./build/notarize.js` | `:67` |
| Entitlements | `build/entitlements.mac.plist`, `build/entitlements.mas.plist` + inherit variants | `:46-47`, `:63-64`; files in `presenter-app/build/` |

Support scripts:
- `presenter-app/build/buildTools.js:1-3` — loads `.env` via dotenv, exports `IS_LOCAL_DEV` (from `IS_LOCAL=="true"`) and `PACKAGE_VERSION`.
- `presenter-app/build/sign.js:3-6` reads `KV_LOGIN`, `KV_PASSWORD`, `KV_URL`, `KV_KEYNAME`; `:14-16` shells out to `AzureSignTool.exe sign` against Azure Key Vault with a DigiCert timestamp. Skipped in local dev (`:9-12`). Requires Windows + AzureSignTool on PATH; not reproducible on Linux.
- `presenter-app/build/notarize.js:19-24` — `electron-notarize` with `APPLEID` / `APPLEIDPASS` env vars (app-specific password), bundle id `io.plodo.presenter`. Skipped for non-darwin and local dev.

Secrets: none committed in the files above. They all come from env vars (`.env`, CI secrets, or developer shell). The **client-app** does commit its App Insights key and GA key (`client-app/vue.config.js:18-19`); these are client-side identifiers, not secrets, but they are hard-coded.

### 5.3 Release process (as far as the repo shows)

There is **no automated release**. The process inferred from config and history:
1. Bump `version` in `presenter-app/package.json` (`1.0.2`).
2. Run `yarn electron:build` on each OS with signing env vars set (Windows: Key Vault + AzureSignTool; macOS: Apple ID + provisioning profile for MAS).
3. electron-builder publishes to **GitHub Releases** (`publish: github`, `vue.config.js:19-21`) with `latest.yml` (Windows) and `latest-mac.yml` (macOS) for electron-updater.
4. The API's `GET /v1/app/latest` reads those two YAML files from `https://github.com/larsbaunwall/plodo/releases/latest/download/` (`AppController.cs:26-38`) and returns asset URLs, which `client-app` shows as download buttons.
5. Store submission: Microsoft Store (AppX) and Mac App Store (MAS) builds are produced from the same repo; upload is manual (commit `5c78c36` "Increment version to 1.0.0 so it can be submitted to MAS", `880641e` "Bump version for MAS").

`GH_TOKEN` for publishing is not in the repo. Its location is **unknown**.

### 5.4 Auto-update

- `presenter-app/src/common/Updater.js` uses `electron-updater` with `autoDownload = false` (`:7`) and a manual check from the tray menu (`presenter-app/src/windows/Tray.js:38` → `Updater.js:57-61`).
- Automatic check is commented out: `presenter-app/src/background.js:86-87`.
- History: `e691a27` "Turn off automatic updates" and `a029954` "Fix entitlements for prod build, disable automatic updates" (both 2020-05-12). Probable reason: Mac App Store / Windows Store builds cannot self-update, so the check was disabled for all channels. Not explicitly stated in commits; **inferred**.
- Error path writes to the log file and a blocking `dialog.showErrorBox` (`Updater.js:9-12`).

### 5.5 Environment switching

Environments are switched by editing committed JSON, not by env var:
- `presenter-app/src/static/config.development.json` and `config.production.json` (`apiEndpoint`, `streamEndpoint`).
- `client-app/public/cfg.json` (`baseURL`).
- History: `4ad491d` pointed production at `api-qa.plodo.io` for QA, reverted later. Easy to ship the wrong endpoint.

---

## 6. Git history insights

`git log --oneline | head -60` (full output is 269 commits total, `2019-10-11` → `2024-10-08`):

```
3ea7ea5 minor typing
92f9079 beautify code
e95ba5d upgrade to net8.0
27b1fd6 Remove unnecessary session look up
b513406 Remove Cassandra tracelistener
d22c4a0 Disable hardened runtime for MAS build
4d6ec93 Add artwork for appstores
823c563 Fix default route
8b17a6e Remove service worker registration
b8b399e Remove QA-wording on readme
92c7e41 Update screenshots
5c40cf7 Add privacy policy and store logo artwork
880641e Bump version for MAS
a029954 Fix entitlements for prod build, disable automatic updates
e691a27 Turn off automatic updates
b5d04fe Fix window positioning error
e5613a7 Output updater error to log
229469a Instrument background process
9a947f8 Turn off vuex strict-mode in production
b1670dc Clean up mainwindow
2ce6e9f Change update error wording
a7b0534 Fix local dev env configuration
7940000 Add X-App-Version header to all requests
a16f2d0 Update and error handling
844f2b5 New update dialog & logic
cd924c2 Refactoring and tidying up
156a508 Clean-up code and fix window positions
d1e5df3 Fix layout on welcome screen
ea6a274 Inline window traffic lights and don't reload window if route is not ...
20ea2a4 Fix issues where tray behaved a bit odd on MacOS
3666901 Remove API from VSCode workspace
dfd2bf1 Add Paypal.Me funding link
61994bd Add sponsorship options
7f38492 appx certificate publsiher string for appxmanifest
53a6c37 Try changing appX publisher for signing
6081762 Fix wrong publisher config in appX build config
cc66c28 Add publisher appx info as in signing certificate
b205144 Try removing certificateSubjectName from build config
250769e disable appx windows store specific publisher config
fb2b5bb Add AppX configuration
09faead Add AppX build
0e915b6 Fix electron-builder buildVersion
5716bbf override buildversion in electron-builder config
5c78c36 Increment version to 1.0.0 so it can be submitted to MAS
541305c Move bundleversion to mac section in electron-builder config
8a31ff1 Add provisioning profile comnfig to MAS-build
01affdb set CFBundleVersion explicitly for MAS build
96f3fbf Add sandbox entitlement and change version to two-part semver
c5d2f97 Upgrade vue-cli-plugin-electron-builder to v2 for MAS-compliant build...
cb24afa add child entitlements
```

Observations:

**Activity by year** (commits in whole repo): 2019: 41, 2020: 224, 2024: 4. Almost all work happened in **spring 2020** (release preparation for the stores). The only 2024 work is the API's .NET 8 upgrade (`e95ba5d`, `2cdd122` merge of PR #59) plus two tidy-ups. There is no client-app or presenter-app feature work after 2020-05-13.

**Commits per path** (path filter, no rename following): `presenter-app/` 105, `client-app/` 50, `api/` 48.

**Churn by top-level path** (file touches across all history, including renamed legacy paths): `presenter-app/` 724 (includes 305 from the former `plodo-app/`, renamed in `c0d5ce2`/restructure `6162e14`), `client-app/` 230, `api/` 210, legacy `clap-app/` 191 (mapping to a current folder **not verified**), `artwork/` 42.

**Most-changed files** (touch count):
| Touches | File | Meaning for the rewrite |
|---|---|---|
| 34 | `presenter-app/vue.config.js` | packaging/signing churn; highest risk area |
| 31 | `presenter-app/package.json` | dependency and script churn |
| 25 | `presenter-app/src/background.js` | Electron main process: updater, tray, windows, lifecycle |
| 18 | `client-app/package.json` | dependency churn |
| 17 | `api/plodo.Backend.API/Startup.cs` | legacy; file now lives in `.old` (`R100` rename) |
| 16 | `presenter-app/src/views/PlayingSession.vue` | the main presenter screen |
| 15 | `api/plodo.Backend.API/Controllers/SessionController.cs` | core API contract |
| 12 | `presenter-app/yarn.lock`, `client-app/yarn.lock` | — |
| 11 | `client-app/src/main.js` | client bootstrap |
| 10 | `presenter-app/src/common/ApiService.js` | SSE and session API |
| 9 | `client-app/src/views/Start.vue` | landing-page copy and layout |
| 8 | `client-app/src/store/index.js` | audience state |

**Themes**
- Packaging for MAS / AppX / notarisation accounts for roughly 59 commits matching build/electron/mac/appx/sign/entitle/update. Most are between `c5d2f97` and `d22c4a0` (2020-04 → 2020-05). Expect platform-signing rules to be the most fragile knowledge to recreate.
- The **updater** went through at least 6 rewrites (`844f2b5`, `a16f2d0`, `e5613a7`, `2ce6e9f`, `e691a27`, `a029954`), and was finally turned off. The Rust app should decide on a distribution story before porting updater code.
- Repeated "try then revert" in AppX publisher config (`53a6c37`, `6081762`, `cc66c28`, `b205144`, `250769e`, `7f38492`): this is where the store-signing rules are hardest to get right.
- Lint and tooling fixes (`271863a`, `875d13a`, `548f812`, `6aee246`, `e4f04f2`) show the team kept upgrading the toolchain by hand. Nothing is pinned.
- `b513406` removed a Cassandra trace listener and `27b1fd6` removed a session look-up; the API has a Cassandra repository (`api/plodo.Backend.Repositories/Scripts/001-initialschema.cql`), so DB-level behaviour is part of the contract.
- The only test-related commits are about QA (`4ad491d`) and lint. No commit adds a test.

---

## 7. Gaps and unverified items

- **No tests anywhere.** Everything in §2.3 is a characterization target, not an existing suite. Recommend a black-box API contract test (recorded HTTP/SSE) before porting.
- **Secrets in config**: `api/plodo.Backend.API/appsettings.json` contains keys named `Jwt:SigningSecret` and Cassandra `Username` / `Password` (key names only were read; values were not printed). Confirm they are placeholders before any copy into the Rust project.
- **Azure DevOps pipeline YAML** is outside the repo; can't verify test or publish steps.
- **Deploy of client-app** (static host for plodo.io) isn't described anywhere in the repo.
- **GH_TOKEN** and Apple/Azure signing secrets live outside the repo; the storage location is unknown.
- `presenter-app/build/sign.js` and `notarize.js` cannot be exercised on Linux; signing needs Windows (AzureSignTool) and macOS (notarytool/Apple ID).
- `clap-app/` mapping to a current folder was not verified.
- `audienceJoined` SSE event: consumed but never emitted (confirmed by grep across `api/`).

## 8. Files read

- `client-app/`: `package.json`, `vue.config.js`, `.eslintrc.js`, `babel.config.js`, `jsconfig.json`, `public/cfg.json`, `README.md`, `src/main.js`, `src/router/index.js`, `src/store/index.js`, `src/common/ApiService.js`, `src/views/Start.vue`, `src/views/Session.vue`, `src/components/SessionConnect.vue`, `src/components/FeedbackSession.vue`, `src/components/DownloadButtons.vue`.
- `presenter-app/`: `package.json`, `vue.config.js`, `build/buildTools.js`, `build/sign.js`, `build/notarize.js`, `.eslintrc.js`, `.prettierrc.js`, `.editorconfig`, `src/background.js`, `src/common/ApiService.js`, `src/common/Updater.js`, `src/static/config.production.json`.
- `api/`: `Dockerfile` (root, stale), `docker-compose.yml`, `.dockerignore`, `global.json`, `plodo.Backend.API/Dockerfile`, `Program.cs`, `Controllers/SessionController.cs`, `Controllers/AppController.cs`, `Models/CastVoteRequest.cs`, `Validation/MultiVoteOptionValidator.cs`, `appsettings.json` (keys only), `.vscode/tasks.json`, `plodo.Backend.API.csproj`, `Services/SecurityTokenService.cs`, `Services/SessionService.cs`.
- Root: `README.md`, `.github/FUNDING.yml`, `.gitignore`, `frontend.code-workspace`.
- Git: `git log` (full), `git log --name-only`, `git log --follow`-free path histories, `git show` on `4ad491d`, `8013727`, `e1e16f7`.
