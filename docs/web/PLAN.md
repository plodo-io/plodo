# plodo web: one Vite app on Cloudflare (API Worker + Durable Objects + Vue 3 client)

Status: implementation plan, 2026-12-20. No code written yet. Everything marked **VERIFIED** was read in this repo or in
current Cloudflare documentation today; everything marked **INFERRED** or **UNVERIFIED** is listed again in section 11.

Approved decisions (owner, not re-opened here): Cloudflare Vite plugin; one project, one deploy; Vue 3 port served as
static assets; API as a Worker; one Durable Object (DO) per session; votes not stored; host stream stays SSE; JWT HS256
via Web Crypto; `/v1/app/*` cached at the edge.

Naming: the user's defect list F1..F4 is used here (F1 query auth broken, F2 terminate before response, F3 no keepalive,
F4 `expires` lies). `docs/migration/PROGRESS.md` uses API-F1..F4 for a *different* list (API-F4 there = F1 here).

---

## 1. Goals, non-goals, compatibility rule

### 1.1 Goals
1. Replace `api/` (.NET 8, Cassandra, Azure App Service, all hosts 503/unreachable today) and `client-app/` (Vue 2.6,
   Vue CLI, static site last modified 2020-05-13 behind Cloudflare) with one deployable: `web/`.
2. Keep every shipped presenter working against `https://api.plodo.io` without a change to its bytes on the wire:
   - **Rust presenter** (`presenter/crates/plodo-api`): `POST /v1/sessions`, `DELETE /v1/sessions/{id}`,
     `GET /session-stream` (header auth only), `GET /v1/app/latest`. Reads: `sessionId`, `accessToken.token`,
     `version`, `windows.path`, `macOS.path`, problem `title`, statuses 2xx/401/403/404, SSE `vote`/`terminate`.
     **VERIFIED** `rest.rs`, `stream.rs`, `latest.rs`, `error.rs`.
   - **Electron presenter 1.0.x** (`presenter-app/src/common/ApiService.js`): same REST calls; stream via Node
     `eventsource@1` with `?access_token=…&appVersion=…` and **no** Authorization header. Reads `sessionId`,
     `accessToken.token`, SSE `vote` (data), `terminate`, `audienceJoined` (never sent). **VERIFIED**.
3. Idle cost zero; a 500-person, one-hour talk costs cents or nothing (section 4).
4. A black-box contract suite that the new backend must pass, plus the existing Rust scripted run against it.

### 1.2 Non-goals
- No new product features on the wire (no `audienceJoined`, no tallies endpoint, no replay). Audience web client does
  not open SSE (as today).
- No change to `/api`, `/client-app`, `/presenter-app` (owner rule). `api/` stays as the historical reference.
- No Swagger UI reproduction (only the `.NET` drift guard used it; see 7.4 for what replaces it).
- No i18n, no PWA/service worker (the old app actively unregisters one; keep the unregister snippet for one release).

### 1.3 Compatibility rule
**Byte-compatible** = for every request a shipped client can send, the status code, the JSON field names/types/values
the clients read, the SSE framing, and the header the clients depend on (`Content-Type`) are identical to `api/`.
Field *order* and whitespace are not promised (no client compares raw JSON). The reference for "identical" is the code
in `api/` (sections 1.4, 3.3), cross-checked against `presenter/crates/plodo-mock` and `docs/migration/03-api-contract.md`.

**Deliberate improvements** (each proven harmless for both desktop clients):

| # | Change | Why it cannot break the Rust or Electron client |
|---|---|---|
| I1 (F1) | `?access_token=` accepted on `/session-stream` (the .NET build tested `Request.PathBase`, so query auth gave 401; `ConfigureAuthenticationExtension.cs:25`, **VERIFIED**; `SseContractTests.Query_string_auth_only_gives_the_observed_status` pins the 401). | Rust sends the header only (`b13_query_auth_never_sent`). Electron sends only the query and is *fixed* by this. |
| I2 (F3) | SSE comment line `: keep-alive\n\n` every 20 s. | Rust: comments ignored (`sse_comments_and_keepalive_ignored`); `read_timeout` is `None` by default. Node `eventsource@1`: comments ignored per spec. |
| I3 (F4) | `accessToken.expires` reports the real lifetime in seconds (`216000`), not `3600`. | Rust reads only `.token` (`rest.rs:73-76`; lifetime comes from the JWT `exp`, `jwt.rs`). Electron destructures `accessToken.token` only (`store/index.js:73-75`). The old web client stored `expires` and never read it. |
| I4 | F2 ordering is *kept* (terminate written and flushed to every open stream before the DELETE 200) because the Rust machine and test `b14_terminate_before_delete_response` rely on it. Not a change; listed so nobody "fixes" it. | — |
| I5 | Session TTL: a DO alarm ends the session at JWT `exp` (60 h after create), sending `terminate`. Old sessions lived forever (Cassandra, no TTL). | After `exp` neither client can call anything (401), the Rust machine drops the session itself on expiry (M3). |
| I6 | Votes whose text is not one of the session's options are rejected with 400 (old: accepted and broadcast, M4). | Neither presenter votes. The web client only offers the session's options. Protects Electron, whose `recordVote` dereferences `options[-1]` on a stray vote (`store/index.js:43-48`). |
| I7 | Input limits, rate limits, id-shape check (section 5). All below what any client sends. | Rust `MAX_OPTIONS = 3`; Electron's configurator also picks from a fixed emoji list. |
| I8 | `/session-stream` for a valid token whose session no longer exists: `200 text/event-stream`, then `event: terminate` and close. Old: 200 and silence forever. | Rust: `Terminate` in `Active` → `NoSession` + notice, the intended end state after expiry. Electron: closes the stream, as on any terminate. |
| I9 | SSE response drops the invalid `Access-Control-Allow-Credentials: true` + `*` pair; keeps `Access-Control-Allow-Origin: *`. | Neither desktop client is a browser; the new web client is same-origin. |
| I10 | Extra JWT claim `epoch` (session creation instant, also stored in the session row) checked by the DO on vote/end/stream, so a token from an earlier session that happened to have the same id cannot act on a later one. | An extra claim is wire-compatible: Rust `jwt::decode` reads only `exp`, `session_id`, `role`; Electron never decodes the token. |

Clock skew on I5/I8: the alarm fires on server time. A presenter whose clock is ahead declares the token expired first
(Rust notice `Session expired`, M3) and never sees the `terminate`; one whose clock is behind receives `terminate` first
and shows the "session ended" notice instead of the expiry one. Both end in `NoSession`; only the notice text differs.

**Not improved** (would change bytes a client reads): 200 (not 201) on create; 401 problem+json for wrong-session,
403 empty for wrong role, 401 empty + `WWW-Authenticate: Bearer` for no/bad token; `type: null` in problem bodies;
`macOS` key; `/session-stream` at the root (no `/v1`); `data:` lowercased; no `id:`/`retry:` fields.

### 1.4 Facts established by reading the code (settles the disputed points)
- **Role claim name on the wire is `role`**, a string (`"Host"` / `"Audience"`). `SecurityTokenService.cs:29` writes
  `ClaimTypes.Role` (the long URI) and `JwtSecurityTokenHandler.WriteToken` applies its default
  `OutboundClaimTypeMap`, which maps that URI to `role`. **INFERRED from library defaults**; no live token was ever
  captured. `plodo-mock/auth.rs` emits `role`; `plodo-core/jwt.rs` accepts `role` *or* the long URI, string *or*
  array. New server emits `"role":"Host"`. Safe either way.
- **401 vs 403** (`SessionController.cs`): `[Authorize(Roles=…)]` wrong role → 403, empty body; no/invalid token → 401,
  empty body, `WWW-Authenticate: Bearer`; valid token, wrong `session_id` → `NotAuthorizedForSessionException` → 401
  `application/problem+json`, title `You do not have permission for this session.`; audience not in session → same 401.
  Evaluation order in ASP.NET: authentication → role policy → model validation (400) → controller checks (401).
  The mock reproduces this order; the new server must too (tests 7.1 REST 5b/5c).
- **Anonymous routes ignore the Authorization header entirely.** `POST /v1/sessions`, `POST /v1/sessions/{id}/audience`,
  `GET /v1/app/*`, `GET /health` have no `[Authorize]`; the JwtBearer handler authenticates silently and a failed
  authentication never challenges an anonymous endpoint, so a valid, expired or garbage bearer gives 200. This matters:
  the Electron interceptor adds `Authorization: Bearer <persisted token>` to **every** call, including the create of
  the next session days later (`presenter-app/src/common/ApiService.js:32-34`, store persisted by `vuex-electron`
  `createPersistedState`, `store/index.js:129`), and the old web client did the same after a failed leave. **VERIFIED**.
- **415**: `[ApiController]` with a JSON body parameter answers 415 (empty body) to a non-JSON `Content-Type` on
  `POST /v1/sessions` and `POST …/votes`. `POST …/audience` has no body parameter, so it never 415s whatever the
  headers (the web client posts it with no body and no `Content-Type`, `client-app/src/common/ApiService.js:33`).
  `application/json; charset=utf-8` and other parameters are accepted. **INFERRED** from framework behaviour; clients
  always send plain `application/json` on the two body routes.
- **400 body** is ASP.NET `ValidationProblemDetails`: `{"type":"https://tools.ietf.org/html/rfc9110#section-15.5.1",
  "title":"One or more validation errors occurred.","status":400,"errors":{…},"traceId":"00-…"}`. Clients read only
  `status` and `title` (`store/index.js:50`, Rust `ProblemDetails::parse`). The `errors` dictionary keys are camelCased
  by `DictionaryKeyPolicy = JsonNamingPolicy.CamelCase` (`Program.cs:46`), so `votingOptions` / `vote` (**VERIFIED**);
  message `The field VotingOptions is invalid.` is the DataAnnotations default (**INFERRED**).
- **Other problem bodies** (`ErrorController.cs`): `{"type":null,"title":…,"status":…,"detail":…,"instance":<trace>}`.
  Titles: `Session could not be found.` (404 join), `You do not have permission for this session.` (401),
  `The requested resource was not found.` (404 app), `An error occured on our side. Please try again.` (500, sic).
- **Validation** `^[^\u0000-\u007F]+$` on each option and on `vote` (`MultiVoteOptionValidator.cs`): non-empty,
  every UTF-16 code unit > 0x7F. Empty `votingOptions` array is accepted (`All` of empty). Options and vote data are
  `ToLower()`ed (`SessionController.cs:36,108`); stored vote text was raw (irrelevant now).
- **Ids**: 6 chars from `123456789ABCDEFGHIJKLMNPQRSTUVWXYZ` (no 0/O), formatted `XXX-XXX`; collision → plain
  `Exception` → 500 (`SessionService.cs:35`). Lookup case-sensitive, no format check.
- **JWT**: HS256, key = base64-decoded `Jwt:SigningSecret`; claims `session_id`, `audience_id`, `role`, `iat`, `nbf`,
  `exp = now + 3600 minutes`; no `iss`/`aud`/`sub`; validation checks signature and `exp > now` only.
- **CORS** (`ConfigureCorsExtension.cs`): `https://www.plodo.io`, `https://plodo.io`, `https://www-qa.plodo.io`,
  `http://localhost:8080`, `https://localhost:5001`; any header/method; credentials; exposes `Location`.
- **App endpoint** (`AppController.cs`): fetches `latest.yml` + `latest-mac.yml` from
  `https://github.com/larsbaunwall/plodo/releases/latest/download` (or `/releases/download/{v}`), 60 s response cache,
  `HttpRequestException` → 404 problem, anything else → 500. **VERIFIED today**: both files exist (release `v1.0.1`,
  2020-05-12; `larsbaunwall/plodo` 301-redirects to `plodo-io/plodo`), mac dmg = `plodo-1.0.1.dmg`.
- **Hosts** (`dig`, **VERIFIED**): `plodo.io` is already a Cloudflare zone (`lady`/`kanye.ns.cloudflare.com`);
  `www`, `api`, `api-qa`, `www-qa` are all proxied records (188.114.96.3/97.3). `www.plodo.io` serves the 2020 static
  site; `api.plodo.io` does not answer; `prod-plodo-eus2.azurewebsites.net` returns 503.
- **Stream hosts in the clients are Azure hostnames**: Electron prod `streamEndpoint =
  https://prod-plodo-eus2.azurewebsites.net/session-stream`; Rust `PROD_STREAM` = same, `QA_STREAM =
  https://qa-plodo.azurewebsites.net/session-stream` (`plodo-api/src/config.rs`). Those names cannot be pointed at
  Cloudflare. Consequences: the Rust defaults must change to `https://api.plodo.io/session-stream` (and `api-qa`)
  before its first release (`PLODO_STREAM` env override already exists); the Electron 1.0.x stream only works if the
  owner keeps something answering on the Azure hostname. The App Service still exists (503 today), and Node
  `eventsource@1.0.7` (pinned in `presenter-app/yarn.lock`) follows `301`/`307` redirects with the query string
  (`302` handling in 1.0.7 **UNVERIFIED**; use 307). So a minimal Azure app (free F1 tier or a Front Door/App Service
  rule) answering `307 Location: https://api.plodo.io/session-stream?<same query>` restores Electron votes, thanks to
  I1. Cost and ownership of that Azure stub are the owner's (O1). Without it: REST works, votes do not, for Electron.

---

## 2. Architecture and repo layout

### 2.1 Shape
One npm package `web/` (not a workspace: one `package.json`, one Vite config, one `wrangler.jsonc`, one deploy). Vite
builds the Vue 3 client into static assets and the Worker (`src/worker`) through `@cloudflare/vite-plugin`
(**VERIFIED** docs: plugin reads `wrangler.jsonc|json|toml` at the project root; scripts `vite dev`, `vite build`,
`wrangler deploy`). The Worker serves `/v1/*`, `/session-stream`, `/health`; everything else is a static asset with SPA
fallback. One DO class `SessionObject`, SQLite-backed, one instance per session id (`idFromName(sessionId)`).

Same Worker on two hostnames per environment: `www.plodo.io` and `api.plodo.io`, both serving client and API. Static
asset routing is host-agnostic, so the SPA is reachable on the api host too; that is accepted (zero Worker requests
for it) and marked `noindex` + canonical (2.5) rather than redirected, because a redirect would need
`run_worker_first: ["/*", …]` (one Worker request per HTML/public-file load) or a second Worker. The paths `/v1/…` and
`/session-stream` are valid on both hosts, so the web client is same-origin (no CORS, no preflight) and both
presenters keep `https://api.plodo.io`. Staging: `www-qa.plodo.io` + `api-qa.plodo.io` (plus `workers.dev` for P0).

Risk flagged now: `workers-sdk` main contains a v2 of the Vite plugin that loads `cloudflare.config.ts` (`cf/config`)
and rejects Wrangler config files (**VERIFIED** in `vite-plugin-cloudflare/src/plugin-config.ts`); a codemod
`wrangler-to-cf` exists. Pin `@cloudflare/vite-plugin` 1.x in Phase 0; migrate when v2 is the documented default.

### 2.2 File tree
```
web/
  package.json            # vite, vue, vue-router, @cloudflare/vite-plugin, wrangler, vitest, @cloudflare/vitest-plugin, playwright, sass
  wrangler.jsonc          # worker + DO + assets + routes + env.staging
  vite.config.ts          # vue(), cloudflare()
  vitest.config.ts        # cloudflareTest({ wrangler: { configPath: "./wrangler.jsonc" } }) for test/worker; jsdom project for test/client
  tsconfig*.json
  index.html              # Vue entry; static OG/meta (replaces PrerenderSPAPlugin)
  public/                 # favicons, banner.png, robots.txt, _headers, cfg.json (kept: {"baseURL":"/v1"})
  src/
    client/               # Vue 3 app (section 6)
      main.ts  App.vue  router.ts  store/session.ts (Pinia or composable)  api/client.ts
      views/Start.vue Session.vue Privacy.vue
      components/SessionConnect.vue FeedbackSession.vue TopBar.vue GithubRibbon.vue DownloadButtons.vue FeatureTile.vue Faq.vue Toast.vue
      styles/plodo.scss
    worker/
      index.ts            # fetch(): routing, CORS, rate limits, JWT, calls DO, redirects api.plodo.io/ → www
      routes/sessions.ts  routes/app.ts  routes/stream.ts  routes/health.ts
      session-object.ts   # the Durable Object
      jwt.ts  problem.ts  validate.ts  ids.ts  sse.ts  cors.ts
      env.d.ts
  test/
    worker/contract-rest.test.ts  contract-sse.test.ts  app.test.ts  jwt.test.ts  session-object.test.ts
    client/*.spec.ts
    fixtures/session-stream.sse  (copied from presenter/crates/plodo-api/tests/fixtures/, header comment stripped)
  e2e/ (playwright)       join-vote-leave.spec.ts  landing.spec.ts  playwright.config.ts
  load/ k6-talk.js        # 500 audience, 2000 votes
docs/web/PLAN.md          # this file; later: RUNBOOK.md, COST.md (measured numbers)
.github/workflows/web-ci.yml  web-deploy.yml
```

### 2.3 `wrangler.jsonc` (target; syntax **VERIFIED** against current wrangler docs)
```jsonc
{
  "$schema": "node_modules/wrangler/config-schema.json",
  "name": "plodo-web",
  "main": "src/worker/index.ts",
  "compatibility_date": "2026-12-01",
  "compatibility_flags": ["nodejs_compat"],
  "upload_source_maps": true,
  "observability": { "enabled": true, "head_sampling_rate": 1, "redact_query_string": true },
  "assets": {
    // directory: set by the Vite plugin from the client build (verify in P0.1; else "./dist/client")
    "binding": "ASSETS",
    "not_found_handling": "single-page-application",
    "html_handling": "auto-trailing-slash",
    "run_worker_first": ["/v1/*", "/session-stream", "/health"]
  },
  "exports": { "SessionObject": { "type": "durable-object", "storage": "sqlite" } },
  "durable_objects": {
    "bindings": [{ "name": "SESSIONS", "class_name": "SessionObject" }],
    // default is already deferred/300 (VERIFIED); written out so the choice is visible
    "code_update_strategy": { "mode": "deferred", "max_delay": 300 }
  },
  "ratelimits": [
    { "name": "RL_CREATE",    "namespace_id": "1001", "simple": { "limit": 20, "period": 60 } },
    { "name": "RL_JOIN_MISS", "namespace_id": "1002", "simple": { "limit": 30, "period": 60 } },
    { "name": "RL_STREAM",    "namespace_id": "1003", "simple": { "limit": 60, "period": 60 } }
  ],
  "vars": {
    "WEB_ORIGIN": "https://www.plodo.io",
    "CORS_ORIGINS": "https://www.plodo.io,https://plodo.io,https://www-qa.plodo.io",
    "RELEASE_REPO": "larsbaunwall/plodo",
    "TOKEN_LIFETIME_MIN": "3600",
    "KEEPALIVE_SECONDS": "20"
  },
  "workers_dev": false,
  "routes": [
    { "pattern": "www.plodo.io", "custom_domain": true },
    { "pattern": "api.plodo.io", "custom_domain": true }
  ],
  "env": {
    "staging": {
      "name": "plodo-web-staging",
      "workers_dev": true,   // plodo-web-staging.<account>.workers.dev: used by P0.3 before any custom domain exists
      "vars": { "WEB_ORIGIN": "https://www-qa.plodo.io", "CORS_ORIGINS": "https://www-qa.plodo.io,http://localhost:8080,https://localhost:5001,http://localhost:5173", "RELEASE_REPO": "larsbaunwall/plodo", "TOKEN_LIFETIME_MIN": "3600", "KEEPALIVE_SECONDS": "20" },
      "routes": [ { "pattern": "www-qa.plodo.io", "custom_domain": true }, { "pattern": "api-qa.plodo.io", "custom_domain": true } ],
      "durable_objects": { "bindings": [{ "name": "SESSIONS", "class_name": "SessionObject" }], "code_update_strategy": { "mode": "deferred", "max_delay": 300 } },
      "ratelimits": [ /* repeated: bindings are not inherited by environments (VERIFIED) */ ]
    }
  }
}
```
Secrets (never in the file): `JWT_SECRET` (base64, ≥ 32 bytes), optional `JWT_SECRET_PREVIOUS` (rotation).
`exports` is the documented replacement for `migrations`/`new_sqlite_classes` (**VERIFIED**); if the pinned wrangler
rejects `exports`, use `"migrations":[{"tag":"v1","new_sqlite_classes":["SessionObject"]}]` from the first deploy and
stay with it: switching between the two forms later is a class lifecycle change, and **a version that changes DO class
lifecycle cannot be rolled back across** (`wrangler rollback` refuses; **VERIFIED**), nor uploaded with
`wrangler versions upload` (must go through `wrangler deploy`). Decide the form in P0.1, once.
Localhost origins live only in the staging `CORS_ORIGINS`. Custom Domains vs Routes at cutover: section 8.

### 2.4 Vite config
```ts
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { cloudflare } from "@cloudflare/vite-plugin";
export default defineConfig({
  plugins: [vue(), cloudflare()],
  build: { sourcemap: true, assetsInlineLimit: 4096 },
  css: { preprocessorOptions: { scss: { api: "modern-compiler" } } }
});
```

### 2.5 Routing rules
- `run_worker_first` lists the API paths, so the Worker never pays for asset requests and assets never shadow an API
  path (**VERIFIED** semantics: negative patterns win; with a Worker present and no explicit list, only
  `Sec-Fetch-Mode: navigate` requests get the SPA fallback).
- SPA fallback returns `index.html` with **200** (**VERIFIED**). Hash router means every app URL is `/` + fragment, so
  the server sees only `/`; the old prerendered paths `/start`, `/session`, `/privacy` still resolve to `index.html`
  via the fallback. A 10-line bootstrap converts `location.pathname` (`/start/ABC-DEF`) into `#/start/ABC-DEF` for
  old links and QR codes.
- `public/_headers` (**VERIFIED** feature; not applied to Worker-generated responses): `/assets/*` →
  `Cache-Control: public, max-age=31536000, immutable`; `/*` → `X-Content-Type-Options: nosniff`,
  `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy: camera=(), microphone=()`;
  `https://api.plodo.io/*` and `https://api-qa.plodo.io/*` → `X-Robots-Tag: noindex` (host-qualified rules are
  supported, **VERIFIED**). `index.html` carries `<link rel="canonical" href="https://www.plodo.io/">`.
- `api.plodo.io/` therefore serves the SPA (the old host showed Swagger there; nothing automated depends on it). No
  redirect: cheapest correct option (2.1). Revisit only if the duplicate host ever shows up in search results.
- Unknown `/v1/*` → 404 empty (as ASP.NET). Methods other than the five routes → 405? ASP.NET returned 405 for a known
  route with a wrong method; reproduce 405 with `Allow` for the five routes (no client depends on it).

### 2.6 CORS (Worker responses only)
Allow-list from `CORS_ORIGINS`; echo the matching `Origin`, `Vary: Origin`, `Access-Control-Allow-Credentials: true`,
`Access-Control-Allow-Headers: Authorization, Content-Type, X-App-Version`, `Access-Control-Allow-Methods: GET, POST,
DELETE, OPTIONS`, `Access-Control-Expose-Headers: Location`, `Access-Control-Max-Age: 600`; preflight → 204.
`/session-stream`: `Access-Control-Allow-Origin: *` (I9). Electron (`file://`/Node) and Rust are unaffected by CORS.

---

## 3. Durable Object design: `SessionObject`

### 3.1 Identity and lifecycle
- `env.SESSIONS.idFromName(sessionId)` where `sessionId` is the exact `XXX-XXX` string (case-sensitive, as the old
  lookup). Only ids matching `^[1-9A-NP-Z]{3}-[1-9A-NP-Z]{3}$` reach a DO (join with any other id → the old 404
  problem body, no DO touched; vote/delete with any other id → the old 401 problem, because no issued token can carry
  such an id).
- States: `absent` (no row) → `live` → `ended` (row deleted, alarm deleted; equals `absent`). A re-used id after `ended`
  can be created again (collision check is "no live row").
- **Anonymous routes** (create, join, app, health) never read `Authorization`: present, expired, garbage or signed
  with an unknown key, the header is ignored and the route behaves as if it were absent (1.4; the Electron client
  depends on this).
- **Create** (`POST /v1/sessions`): Worker validates body (415 for a non-JSON `Content-Type`, 400 for shape), lowercases
  options, draws an id with rejection sampling (as the mock), calls `stub.create({hostId, options, expiresAt, epoch})`
  with `epoch = Date.now()`. The DO, in one `transactionSync`, inserts the session row **only if no live row exists**
  and sets the alarm to `expiresAt`; returns `created|exists`. On `exists` the Worker draws a new id (max 3 tries,
  then 500 problem with the old title). Token (with `epoch`) issued by the Worker. With 34⁶ ≈ 1.5·10⁹ ids and ≤
  thousands of live sessions, a retry is practically never taken; the loop exists so the old 500-on-collision cannot
  recur.
- **Join** (`POST /v1/sessions/{id}/audience`): no body is read and no `Content-Type` is required (never 415).
  `stub.join(audienceId)` → DO: no live row → `notFound` → Worker answers the old 404 problem and counts a miss
  (`RL_JOIN_MISS`, 5.3); else insert audience row, add to the in-memory `Set`, return `{options, epoch}`. Token
  (role Audience, `epoch`) issued by the Worker. Re-join = new audience id (as before).
- **Vote** (`POST /v1/sessions/{id}/votes`): Worker checks token (401 empty → 403 role → 415/400 validation → 401
  session match, in that order) then `stub.vote(audienceId, epoch, voteLower)` → DO: no live row, `epoch` mismatch or
  audience not member → `notMember` → old 401 problem; vote not in options → 400 validation problem (I6);
  per-audience token bucket exceeded → 429 problem (`title: "Too many votes. Slow down."`); else broadcast
  `event: vote\ndata: <voteLower>\n\n`, return ok → 200 empty. Votes are not stored (approved).
- **End** (`DELETE /v1/sessions/{id}`): Worker checks Host role + session match; `stub.end(epoch)` → DO: if a live
  row exists with a different `epoch` → 401 problem (stale token of a reused id; I10); otherwise write
  `event: terminate\ndata:\n\n` to every open stream, `await` each writer's `write()` and `close()` (bounded by a
  250 ms `Promise.race` per writer so one stuck client cannot delay the 200), then `storage.deleteAll()` (which also
  deletes the alarm under the default compat flag since 2026-02-24, **VERIFIED**), then return → 200 empty. Idempotent:
  ending an absent session still broadcasts to any stray streams and returns 200 (old behaviour: no existence check).
- **Alarm** (`alarm()` at `expiresAt`, at-least-once, **VERIFIED**): same as End. One `setAlarm` = one row write.
- **Stream** (`GET /session-stream`): Worker authenticates (header or query, I1), `stub.fetch(request)` → DO
  returns `new Response(readable, {headers})`; if no live row or `epoch` mismatch: write `terminate`, close (I8).
  Streams are returned via `fetch` rather than RPC so the DO keeps the `Response` object semantics; RPC can carry
  `Response`/streams too (**VERIFIED**) and may be used later. The Worker invocation that proxies the stream stays
  in flight for the stream's whole life: that is one Worker request, no Worker duration charge and no wall-clock limit
  for HTTP-triggered Workers while the client stays connected (**VERIFIED**); the DO behind it is the billed party
  (section 4).

### 3.2 Storage (SQLite) and what survives a restart
```sql
CREATE TABLE IF NOT EXISTS session (id TEXT PRIMARY KEY, host_id TEXT NOT NULL, options_json TEXT NOT NULL,
  epoch INTEGER NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS audience (id TEXT PRIMARY KEY, joined_at INTEGER NOT NULL);
```
Survives eviction/restart: session row, audience rows, alarm. Lost (by design): open SSE connections, per-audience
rate buckets, vote tallies (never existed server-side). The audience `Set` is rebuilt lazily from the table on first
use after activation (one query; 500 rows read). Why SQLite and not in-memory only: the DO is evicted ~70-140 s after
the last request and hibernation is impossible while a stream is open (**VERIFIED**), so a presenter whose laptop slept
reconnects to a *recreated* object; options and membership must come back from storage. Why no KV `put()` of a blob:
KV methods are billed as SQLite rows anyway (**VERIFIED**); a table makes membership a point lookup.

### 3.3 SSE inside the DO
- Per connection: `const { readable, writable } = new TransformStream(); const w = writable.getWriter();`
  kept in `Map<connId, {w, pendingBytes}>`. Headers: `Content-Type: text/event-stream`,
  `Cache-Control: no-cache, no-transform`, `Access-Control-Allow-Origin: *`. `Content-Encoding: identity` is not
  documented by Cloudflare as a buffering switch: P0.3 tests with and without it and the plan does not rely on it;
  `no-transform` is the documented signal against intermediary transformation.
- Framing, byte-exact to the mock's `StreamEvent::to_bytes`: `event: vote\n` + `data: <text>\n` per line + `\n`;
  `event: terminate\ndata:\n\n`; comments `: keep-alive\n\n`. No `id:`, no `retry:`. Compare against
  `presenter/crates/plodo-api/tests/fixtures/session-stream.sse` (a hand-written synthetic recording; its leading comment
  lines are fine for parsers but are not something the server emits).
- Host and audience tokens of the same `session_id` join the same object, so they share the fan-out, as the old
  `AddToGroup(session_id)`. Cap: 100 concurrent streams per session (new; abuse only), excess → 503 empty.
- Keepalive: one `setInterval(KEEPALIVE_SECONDS)` while `streams.size > 0`, cleared at 0 (a live interval would also
  block hibernation, but open streams already do; clearing it matters for the eviction path once all streams closed).
- Client disconnect detection: the **keepalive write is the reliable detector**: when the eyeball is gone the next
  `w.write()` (at most `KEEPALIVE_SECONDS` later) rejects and the entry is removed, so a dead stream is billed for at
  most 20 s. Whether an eyeball disconnect propagates as an abort through the Worker to the DO's `request.signal`
  is **UNVERIFIED**; the abort listener is added as a fast path only, and P0.3 measures the actual detection delay.
- Backpressure: votes are ~20-30 bytes; 2000 votes ≈ 50 KB. Track `pendingBytes` (incremented on write, decremented
  when the write promise settles); if a client has > 256 KB pending, close it (it will reconnect). Writes are not
  awaited on the broadcast path, so one slow client never delays others or the 200.
- Ordering: one DO = one event loop; votes are broadcast in arrival order, so the Rust `sse_votes_in_order`
  expectation holds across the real network as far as a single TCP stream can carry it.
- DO eviction/relocation while streams are open does not happen (in-flight request). A **code deploy** follows
  `durable_objects.code_update_strategy`, default `{mode: "deferred", max_delay: 300}` (**VERIFIED**): an active
  object keeps its old code until it hibernates or until 300 s pass, then "resets and adopts the new code" (best
  effort). An object with an open stream never hibernates, so **every deploy cuts open host streams after at most
  5 minutes**; requests that touch storage during the reset fail. Clients reconnect (Rust backoff via the machine;
  Electron doubling backoff to 64 s) and the first reconnect lands on the new code. `max_delay` can be raised up to
  86,400 s to let talks finish, at the price of running two code versions for that long; keep 300 and the rule "no
  production deploys during announced talks". Measure the cut in P3.2.
- Optional idle end (O11, default off): a DO timer ends the session (`terminate`, as End) after `IDLE_END_HOURS`
  with no vote. Merely closing idle streams saves nothing, because both presenters reconnect within seconds; only an
  End stops the duration meter (section 4, forgotten stream).
- What happens to the DELETE race if the host's stream is reconnecting at that moment: `terminate` is lost (same as the
  old server, no replay); the Rust machine then ends on `EndOk` alone (`b14` second half shows `Terminate` alone is also
  handled). Accepted.

### 3.4 Capacity
Per-object soft limit ≈ 1,000 requests/s (**VERIFIED**); a 500-person room tapping at once peaks far below that
(2000 votes/hour ≈ 0.6/s average, maybe 20-50/s bursts). CPU per DO request 30 s default; a vote is < 1 ms.

---

## 4. Cost model (prices **VERIFIED** on developers.cloudflare.com today unless marked)

| Dimension | Workers Free | Workers Paid ($5/month) |
|---|---|---|
| Worker requests | 100,000/day, then errors | 10 M/month included, +$0.30/M |
| Worker CPU | 10 ms/invocation | 30 M CPU-ms/month included, +$0.02/M; 5 min max |
| Worker duration | no charge, no limit for HTTP (streaming allowed while client connected) | same |
| Static asset requests | free, unlimited | free, unlimited |
| DO requests (HTTP, RPC call, alarm) | 100,000/day | 1 M/month included, +$0.15/M |
| DO duration (wall-clock while active or non-hibernatable, billed at 128 MB) | 13,000 GB-s/day | 400,000 GB-s/month included, +$12.50/M GB-s |
| DO SQLite rows read / written | 5 M / 100 k per day | 25 B / 50 M per month included; +$0.001/M reads, +$1.00/M writes |
| DO SQL stored | 5 GB | 5 GB-month, +$0.20/GB-month |
| Custom domains on an existing CF zone, Rate Limiting binding | included (rate-limit pricing not stated in docs: **UNVERIFIED**, assumed free) | same |

**Does an open SSE response keep the DO alive and billed?** Yes. Hibernation requires no request still processing and
no open I/O; an in-flight streaming response fails both, so the object is "idle but not hibernatable" and billed
0.125 GB × seconds (**VERIFIED** wording: "incurs duration charges … handling a request … or idle but does not meet the
conditions for hibernation"). WebSocket hibernation would avoid this, but SSE is the contract. Price of that choice:
**450 GB-s per presenter-hour**; the Paid plan's included 400,000 GB-s ≈ **888 presenter-hours/month** before the
first $12.50; Free plan ≈ 28 presenter-hours/day.

**Requests per action**: page load = 0 Worker requests (assets); create = 1 Worker + 1 DO; join = 1 + 1; vote = 1 + 1;
stream connect = 1 + 1 (then nothing until reconnect); end = 1 + 1; `/v1/app/latest` = 1 Worker, 0 DO (edge cache).

**Worst-case example: 500-person talk, 1 hour, 2000 votes, host stream open 60 min, 3 reconnects**
- Worker requests: 1 + 500 + 2000 + 4 + 1 + ~500 `app/latest` from the landing page ≈ 3,006 (3 % of the Free *daily*
  cap; 0.03 % of Paid monthly).
- Worker CPU: ≈ 3,006 × ~1.5 ms (HMAC verify + JSON) ≈ 4.5 CPU-s (0.015 % of Paid monthly).
- DO requests: ≈ 2,506.  DO duration: 3,600 s × 0.125 GB = **450 GB-s** (3.5 % of Free daily; 0.11 % of Paid monthly).
- Rows written: 1 session + 1 alarm + 500 audience + ~502 deletes ≈ 1,004; rows read ≈ 500 (one membership load per
  activation) + ~10 (alarm/session lookups).
- Marginal cost on Paid: **$0.00** (everything inside included allocations). On Free: fits; ~28 such talks/day.
- Ten such talks a day, 22 days/month: 660 k Worker requests, 99 k GB-s, 220 k rows written → still $0 on Paid.

**Idle cost is zero** because: no streams → DO evicts within ~2 minutes and is not billed; the alarm costs one DO
request when it fires (one per session, ≤ 60 h later); assets are free; nothing polls. Storage: a live session is < 1 KB
plus 40 bytes per audience member; 5 GB included.

**The forgotten stream.** A presenter left running keeps its stream open (Rust `read_timeout: None`, both clients
reconnect on any cut) until the 60 h alarm: **10,800 GB-s per day** per forgotten session, 27,000 GB-s over its
life. On the Free plan one forgotten laptop consumes 83 % of the daily 13,000 GB-s and makes every other session fail
for the rest of the day; on Paid, 400,000 included GB-s absorb ~15 forgotten laptop-days a month and each further one
costs about $0.14/day. That, together with the 100 k requests/day hard stop, is why the plan recommends Paid. Levers
if it ever matters: O3 (shorter token lifetime, which also shortens I5) and O11 (idle end).

**Recommendation**: Workers Paid, **$5/month** all-in at the expected load. Owner decision O2.

Flagged: the DO duration per hour (450 GB-s) is arithmetic from the 128 MB billing rule; measure it in P3.3 against
the dashboard before writing it into `docs/web/COST.md`.

---

## 5. Security, validation, abuse protection

### 5.1 JWT (Web Crypto, **VERIFIED** `crypto.subtle.importKey("raw", …, {name:"HMAC", hash:"SHA-256"})`, `sign`, `verify`)
- Header `{"alg":"HS256","typ":"JWT"}`; payload `{"session_id","audience_id","role","epoch","iat","nbf","exp"}`
  (ints, seconds; `epoch` ms, I10); base64url without padding; key = base64-decoded `JWT_SECRET`. Verify with
  `crypto.subtle.verify` (constant time), then `nbf <= now < exp`; `alg` must be exactly `HS256` (reject `none`);
  reject tokens > 4 KB. Accept `JWT_SECRET_PREVIOUS` for verification only (rotation without logging everyone out;
  the committed secret in `api/plodo.Backend.API/appsettings.Development.json` is compromised and must never be reused).
- Verification runs only on the three protected routes (vote, end, stream). Anonymous routes do not parse the header
  at all (1.4, 3.1), so a stale token can never turn a create or join into a 401.
- Lifetime `TOKEN_LIFETIME_MIN = 3600` (60 h) to match the old `exp` exactly; `expires` = `TOKEN_LIFETIME_MIN × 60`
  (I3). Shortening it is a product decision (O3), not a compatibility one.
- Token sources: `Authorization: Bearer` everywhere; on `/session-stream` also `?access_token=` (I1). Logging:
  `observability.redact_query_string: true` so the query token never lands in logs.

### 5.2 Validation (exact reproduction + limits no client reaches)
- Regex **exactly** `/^[^\u0000-\u007F]+$/` without the `u` flag (code-unit semantics identical to .NET's).
- `votingOptions`: must be an array of strings (else 400 `The field VotingOptions is invalid.`); each option passes the
  regex; **new**: ≤ 64 options, each ≤ 64 UTF-16 units, body ≤ 16 KB, duplicates removed after lowercasing (old
  server kept duplicates; the Rust presenter cannot send duplicates, the configurator picks distinct emoji — **INFERRED**
  for Electron's `VotingConfigurator.vue`, not read; if in doubt keep duplicates: it is harmless either way).
- `vote`: string passing the regex, ≤ 64 units, must equal one of the session's lowercased options (I6).
- `{sessionId}` shape check (3.1). `{appVersion}`: `^(latest|[A-Za-z0-9._-]{1,40})$`, else the old 404 problem
  (closes the URL-interpolation hole in `AppController.cs:28`).
- `Content-Type`: on `POST /v1/sessions` and `POST …/votes` a media type other than `application/json` (parameters
  such as `; charset=utf-8` accepted, case-insensitive) → 415 empty, as ASP.NET. `POST …/audience` ignores body and
  `Content-Type` entirely (the web client sends neither). `GET` routes ignore it.

### 5.3 Abuse protection (all new; none observable by a well-behaved client)
- Rate Limiting binding (per colo, approximate, periods 10|60 s; `delta` must be positive and a call that returns
  `success: false` does not count, so there is no check-without-count mode; **VERIFIED**). GA since wrangler ≥ 4.36
  with local emulation in `wrangler dev`/vitest (per review; the docs page itself states neither GA nor price, so
  **price UNVERIFIED**, assumed included). Limits:
  - create: 20/min per IP → 429 problem+json `title: "Too many requests."`;
  - join: **no limit on joins as such** (a 500-person room behind one conference NAT must be able to join within a
    minute). Only **misses** are limited: after a 404 outcome the Worker calls `RL_JOIN_MISS.limit({key: ip})`;
    when that returns `success: false` the response becomes 429 instead of 404. 30 misses/min per IP. A miss still
    costs one DO request (that is what the shape check and the Paid plan absorb: 1 M enumeration attempts = $0.15);
  - stream connects: 60/min per IP (a presenter reconnects at most once per backoff step).
- In-DO: per-audience token bucket 10 votes/s (burst 20); 100 streams/session; 5,000 audience rows/session (then
  `join` → 429 problem `Session is full.`).
- Id enumeration: a random `XXX-XXX` hits a live session with probability (live sessions)/1.5·10⁹; garbage shapes
  never reach a DO; well-formed misses are bounded by the miss limit and, beyond it, by price.
- Headers on Worker responses: `X-Content-Type-Options: nosniff`, `Cache-Control: no-store` on everything except
  `/v1/app/*`. CSP for the SPA via `_headers` in P3 after the asset inventory is final (fonts.googleapis.com,
  fonts.gstatic.com, self).

---

## 6. Vue 3 client port

### 6.1 Stack decision
Vue 3.5 + Vite 6 (the version `@cloudflare/vite-plugin` 1.x supports; v2 needs Vite 7, per review: pin both and check
`peerDependencies` at install) + `vue-router@4` (`createWebHashHistory`, routes identical: `/start/:id?`,
`/session/:id?`, `/privacy`, `*` → Start; guard: `Session` requires a token) + **Pinia** (one `session` store:
`session{id, options, userId}` with `userId` taken from the join response as today, `accessToken`, `latestDownload`;
not persisted, as today) + `fetch` instead of axios (same headers: `X-App-Version` from
`import.meta.env.VITE_APP_VERSION`; `Authorization: Bearer` only on vote). Base URL from `public/cfg.json` kept
(`{"baseURL":"/v1"}`) so the deploy can still point the client at another API host without a rebuild.

**Drop Buefy, keep Bulma 1.x.** Buefy is Vue 2 only (its Vue 3 fork is a different package with a different API);
the app uses exactly two Buefy things: `Snackbar` (errors) and `b-collapse` (FAQ). Bulma 1.x keeps the look with the
same variables via `@use "bulma/sass" with ($primary: #1B1464, $link: #2E3192, $danger: #F02B5C, $success: #22D56D,
$family-primary: '"Quicksand", sans-serif')` and `$custom-colors: ("secondary": (#2E3192), "highlight": (#97F2F1),
"lightblue": (…), "lightblue-darker": (…))` (**VERIFIED** Bulma 1 customization syntax; `lighten($primary, 70%)` must be
precomputed to hex since Bulma 1 uses Dart Sass modules). `has-background-*`/`has-text-*` helper classes used in the
templates keep working.

Emoji rendering: **native emoji** (font stack `"Apple Color Emoji","Segoe UI Emoji","Noto Color Emoji"`), matching the
Rust presenter's D40 decision; drops `twemoji-parser` (its image base is `twemoji.maxcdn.com`, an unmaintained CDN
that still answers today) and the 359 KB `twemoji-amazing.scss`. Visible change on Windows/Android (vendor glyphs
instead of Twitter's). Fallback if the owner objects (O4): `twemoji-parser` + images pinned on jsDelivr
(`jdecked/twemoji`), ~12 KB JS, same `Twemoji.vue` API.

Icons: inline SVG for the five icons used (play, sign-out, windows, apple, burger) instead of the ~1 MB
`use.fontawesome.com/releases/v5.3.1/js/all.js`.

### 6.2 Component by component
| Old | New | Notes |
|---|---|---|
| `App.vue` | keep structure (ribbon, top bar, router-view, footer logo) | drop `$appInsights.trackEvent` |
| `TopBar.vue` | keep markup; replace `href="#home"` anchors (they collide with the hash router) with `scrollIntoView` handlers; burger toggle as reactive class, no `DOMContentLoaded` listener | |
| `GithubRibbon.vue` | keep as is | |
| `Start.vue` | keep sections and copy verbatim; `demo-recording.gif` (7.2 MB) → `<video autoplay muted loop playsinline>` webm/mp4 ≤ 1.5 MB with poster, `loading="lazy"` on screenshots | `og-image.psd` (1.1 MB) is never bundled |
| `FeatureTile.vue` | keep; `v-html` of hard-coded copy stays (not user input) | |
| `Faq.vue` | `b-collapse` → own `<FaqItem>` (button + `aria-expanded` + panel), one open at a time, same classes | |
| `SessionConnect.vue` | `vue-cleave-component` → ~30-line formatter: uppercase, `[1-9A-NP-Z]`, auto `-` after 3, `maxlength=7`, `inputmode="text"`, `autocapitalize="characters"`; Enter submits; disabled until 7 chars | prefill from `:id` route param |
| `FeedbackSession.vue` | keep buttons; `aria-label` from emoji name map (small, for the common set) else the emoji itself; optimistic tap feedback (scale) and a 300 ms debounce per button; show toast on error | leave = clear store, go Start (no API call, as today) |
| `DownloadButtons.vue` | keep; fetch `/v1/app/latest` on mount; handle 404/500 with the old "Fetching…" fallback text replaced by a link to the releases page | |
| `Twemoji.vue` | `<Emoji>` = `<span class="emoji" :style="size">` native glyph | |
| `Session.vue`, `PrivacyPolicy.vue` | keep copy verbatim | |
| store `notifyError` | `useToast()` composable + `<Toast>` (Bulma `notification is-danger`, bottom, 4 s); same messages: problem `title` if present else `An error occured processing your request. Please try again.` | |
| `ApiService.js` | `api/client.ts` typed; errors parsed as problem+json | |

### 6.3 Analytics
GA Universal Analytics (`UA-17409657-2`) stopped processing in 2023: remove. Application Insights browser SDK with a
hard-coded instrumentation key: remove (the Azure resource is going away with the API). Replacement, if any:
Cloudflare Web Analytics beacon (cookieless, one script tag, free) — owner decision O5; default is none. Server-side
counts (sessions created, votes) come free from Workers Logs/metrics with sampling 1.

### 6.4 Prerender / SEO / OG
`PrerenderSPAPlugin` (headless Chrome at build time) is dropped. `index.html` carries the static title, description and
OG/Twitter tags exactly as today (`banner.png` kept at `/banner.png`), `robots.txt` kept, add `sitemap.xml` with `/`
and `/#/privacy`. The landing copy is in Vue templates; search engines render JS. If the owner wants HTML for crawlers,
`vite-ssg` can be added later without architectural change (O6).

### 6.5 Budgets and quality bars
- JS ≤ 90 KB gzip (Vue + router + Pinia ≈ 45 KB), CSS ≤ 40 KB gzip (Bulma modular imports only), fonts via Google
  Fonts as today, images ≤ 400 KB above the fold, video lazy. `vite-bundle-visualizer` in CI as a report, size-limit
  check fails the build above budget.
- Lighthouse (mobile) ≥ 90 performance / ≥ 95 accessibility on `/` and `/#/session`. Keyboard: code input → Join →
  vote buttons → Leave reachable; focus visible; vote buttons have accessible names; colour contrast checked for
  `is-success` buttons (Bulma 1 picks the invert colour automatically).
- Browser support: last 2 versions of evergreen browsers + iOS Safari 15+. No IE.

---

## 7. Test strategy

### 7.1 Black-box contract suite (`web/test/worker`, vitest + `@cloudflare/vitest-plugin`)
`@cloudflare/vitest-plugin` is the current name (renamed from `@cloudflare/vitest-pool-workers` at 1.0.0; needs
Vitest ^4.1 || ^5; config `cloudflareTest({ wrangler: { configPath: "./wrangler.jsonc" } })`; **VERIFIED**). Tests
reach the Worker only over HTTP through `import { env, exports } from "cloudflare:workers"` →
`exports.default.fetch(request)` (the fixture style in `workers-sdk`; `SELF`/`env` from `cloudflare:test` are the
older spelling, per review deprecated); `runInDurableObject`/`listDurableObjectIds` from `cloudflare:test` are used
solely to assert storage (audience rows, alarm, epoch) and to fire the alarm.

Mirror of `contract_rest.rs` (each row is one test with the exact expected bytes):
1. create → 200, JSON `{sessionId:/^[1-9A-NP-Z]{3}-[1-9A-NP-Z]{3}$/, userId: uuid, accessToken:{token,
   type:"Bearer", expires:216000}}`; JWT decodes to `role:"Host"`, `session_id`, `audience_id === userId`, `epoch`,
   `exp - iat === 216000`, `alg HS256`; signature verifies with the test secret.
1b. **anonymous routes ignore bearer**: create, join, `/v1/app/latest`, `/health` each with `Authorization: Bearer`
   = (a) an expired host token, (b) `garbage`, (c) a token signed with another key, (d) a valid audience token →
   all 200 with the normal body (the Electron stale-token case).
2. create with ASCII option → 400 `application/problem+json`, title `One or more validation errors occurred.`,
   `errors.votingOptions[0] === "The field VotingOptions is invalid."`; same for `votingOptions` missing/not array;
   empty array → 200; options are lowercased in the join response; duplicate handling as decided (O10).
2b. 415: create and vote with `Content-Type: text/plain` → 415 empty; with `application/json; charset=utf-8` and
   `APPLICATION/JSON` → normal; join with no body and no `Content-Type`, and join with `Content-Type: text/plain` and
   a body → 200.
3. delete with own host token → 200 empty; again → 200 empty; other session's host token → 401 problem title
   `You do not have permission for this session.`; audience token → 403 empty; `not.a.jwt`/none → 401 empty +
   `WWW-Authenticate: Bearer`; expired token → 401 empty.
3b. epoch (I10): create A, end A, force the same id for a new session (test hook: `ids.ts` accepts an injected RNG)
   → old host token on DELETE → 401 problem; old audience token on vote → 401 problem; old host token on the stream
   → terminate + close; new tokens work.
4. join unknown/garbage id → 404 problem title `Session could not be found.`, detail `The session 'X' does not exist.`;
   join live → 200 `{votingOptions:[…lowercased], userId, accessToken}`; two joins → two different userIds.
5. vote: host token → 403 empty; audience token of another session → 401 problem; ASCII vote → 400 (`errors.vote`,
   `The field Vote is invalid.`); vote not an option → 400 (I6); valid → 200 empty; after End → 401 problem.
5b. evaluation order: host token + ASCII vote → **403** (role before validation); no token + ASCII vote → **401**
   empty; other-session audience token + ASCII vote → **400** (validation before the session check); other-session
   audience token + `text/plain` body → **415**.
5c. rate limits: 31st join miss within a minute from one IP → 429 problem `Too many requests.`; 500 successful joins
   from one IP in a minute → all 200; 21 votes in one second from one audience token → 429 problem
   `Too many votes. Slow down.`, then 200 again after a second.
6. `/health` → 200 `text/plain` `Healthy`.
7. `/v1/app/latest` and `/v1/app/v1.0.1` with `fetchMock` serving the real `latest.yml`/`latest-mac.yml` captured today
   → `{version:"1.0.1", windows:{path:".../plodo-Setup-1.0.1.exe", releaseDate:"2020-05-12T16:28:53.878+00:00"},
   macOS:{path:".../plodo-1.0.1.dmg", releaseDate:"2020-05-12T16:30:23.374+00:00"}}`, `Cache-Control: public,
   max-age=60`; second call served from cache (fetchMock asserts one upstream call); upstream 404 → 404 problem title
   `The requested resource was not found.`; malformed YAML → 500 problem. (`releaseDate` format = System.Text.Json's
   `DateTimeOffset` output, **INFERRED**; no client parses it.)
8. CORS: preflight from an allowed origin → 204 with the headers of 2.6; from another origin → no ACAO.
9. JSON contract: `null` values serialised (`"type":null`), camelCase keys; snapshot of each body with volatile fields
   masked.

Mirror of `contract_sse.rs` (reading the stream with a small line-based SSE parser in the test):
1. header auth → 200 `text/event-stream`; query auth → 200 (I1); none → 401; audience token → 200 (shared group).
2. vote → bytes `event: vote\ndata: 👍\n\n` on host *and* audience streams, U+FE0F preserved byte for byte, 10 votes
   in order; compare the concatenated frames for ❤️ + terminate with the fixture file.
3. DELETE → `event: terminate\ndata:\n\n` observed on the stream before the DELETE response resolves (same harness as
   the mock's `b14`), then the stream ends cleanly.
4. keepalive: with `KEEPALIVE_SECONDS=1` in the test env, a comment line `: keep-alive` arrives within 1.5 s and does
   not disturb a following vote frame.
5. stream for an ended session → 200 + immediate terminate + close (I8); 101st stream → 503.
6. alarm: `runInDurableObject` → `instance.alarm()` → terminate on open streams, storage empty, `getAlarm() === null`.
7. no `id:`/`retry:` lines ever; headers `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-transform`,
   `Access-Control-Allow-Origin: *`, no `Access-Control-Allow-Credentials`.
8. client disconnect: open a stream, abort the request, assert the DO's stream count drops after the next keepalive
   (`runInDurableObject`), and that a subsequent End does not hang on the dead writer.

### 7.2 Rust client against the new backend
- `PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream cargo test -p plodo-api
  --features live -- --ignored --nocapture` runs `live.rs` (`common::scripted_run`: create → stream → join → 10 votes
  4/3/3 → counts → end, terminate seen exactly once) against `vite dev`. Same against staging with the `api-qa` URLs.
  **VERIFIED** `live.rs`/`common/mod.rs` only need the two env vars.
- Add (in `presenter/crates/plodo-api/tests/live_contract.rs`, `#[ignore]`, feature `live`): the status/body-shape
  assertions of `contract_rest.rs` that do not need `/__stub` (401/403/404 shapes, 400 title, 200/201 tolerance), using
  plain reqwest for the audience side. The fault-injection tests stay mock-only. This is a change under `presenter/`,
  which the owner allows; it does not touch the mock.
- `presenter-contract.yml` currently builds the .NET API for `cargo xtask drift --fresh`. After cutover, either (a) the
  Worker serves a static `/openapi.json` with the same five operations so `drift --fresh` keeps a target, or (b) the job
  is retired and `cargo xtask drift` (offline, snapshot) remains. Owner decision O7; default (b).

### 7.3 Load and soak (against staging, `web/load/k6-talk.js`)
- 500 VUs join within 60 s, then 2000 votes over 10 min with bursts of 50/s; one host stream (k6 or a small Node
  `eventsource` reader) must receive exactly 2000 `vote` frames, in per-sender order; p95 vote latency < 300 ms;
  no 5xx; DO dashboard shows requests ≈ 2,506 and duration ≈ 0.125 × wall seconds (fills `COST.md`).
- Soak: one host stream open 2 h with no votes; assert keepalives every 20 s and no disconnect; then `wrangler deploy`
  of a no-op change and record whether the stream is cut (3.3). Repeat the Rust soak harness manually
  (`soak.rs` part B is mock-bound; the live scripted run suffices).
- Rate limits: 500 successful joins from one IP within a minute → zero 429 (conference NAT case); a loop of 100
  joins/min with random non-existent ids from one IP → 429 after 30 misses; votes at 30/s from one token see 429 after
  the burst.

### 7.4 Client tests
- Component (vitest + `@vue/test-utils`, jsdom project): `SessionConnect` formatting/uppercasing/7-char gate and
  router push; `FeedbackSession` dispatches `castVote` with the exact option string; toast shows problem `title`;
  `DownloadButtons` renders both links from a mocked `/v1/app/latest`; router guard redirects `/#/session/X` to
  `/#/start/X` without a token.
- E2E (Playwright, against `vite dev` which runs the Worker and DO in workerd via the plugin): create a session with a
  `fetch` in the test (acting as a presenter), open `/#/start/ABC-DEF`, Join, tap two emoji, assert the test's own SSE
  reader got two frames, Leave; wrong code → toast `Session could not be found.`; landing page renders download
  buttons; old path `/start/ABC-DEF` lands on the hash route. Mobile viewport (iPhone 13) and desktop.

---

## 8. Migration, cutover, rollback

1. **Staging first** (Phase 1-2): deploy `--env staging`; attach `api-qa.plodo.io` and `www-qa.plodo.io`. These
   records exist and are Cloudflare-proxied today (what they point at is **UNVERIFIED**; they answered nothing useful
   when probed). A Custom Domain replaces the DNS record for that name; if `wrangler deploy` reports a conflict, delete
   the old record in the dashboard first. Run 7.1-7.4 against staging; run the Rust live run; run the Rust presenter
   itself with `PLODO_API=https://api-qa.plodo.io PLODO_STREAM=https://api-qa.plodo.io/session-stream`.
2. **Production, API host**: nothing works on `api.plodo.io` today (unreachable), so there is no parallel-run
   constraint for the API: attach `api.plodo.io` as a Custom Domain to the production Worker. Rollback = remove the
   custom domain (seconds); there is no older working origin to fall back to.
3. **Production, web host**: `www.plodo.io` currently serves the 2020 static site through Cloudflare. Use a **Route**
   `www.plodo.io/*` first (keeps the existing DNS record and the Azure origin untouched; removing the route is an
   instant rollback to the old site), then after one week convert to a Custom Domain and delete the Azure storage site.
   Apex `plodo.io` → Cloudflare Redirect Rule to `https://www.plodo.io$1` (exists today? **UNVERIFIED**).
4. **Clients**: Rust presenter: change `PROD_STREAM`/`QA_STREAM` defaults to the `api(.-qa).plodo.io` URLs and update
   test `f16` before its first release (O1). Electron 1.0.x: REST works again; votes work only if the owner keeps a
   `307` redirect alive on `prod-plodo-eus2.azurewebsites.net/session-stream` → `https://api.plodo.io/session-stream`
   with the query preserved (1.4; O1 option). Otherwise tell users to upgrade. The `/v1/app/latest` payload keeps
   pointing at the GitHub releases, so `DownloadButtons` on the site show whatever the latest release is.
5. **Repo**: `api/` untouched (owner rule), README notes it is legacy; `api-bun/` contains only a stray `node_modules`
   (hono, jose, yaml, zod, cassandra-driver; nothing tracked) → delete the directory; `client-app/` kept until the
   Custom Domain switch, then moved to `legacy/client-app/` or deleted (O8). `.github/workflows/presenter-contract.yml`
   per O7.
6. **CI/CD**: `web-ci.yml` on PR touching `web/**`: `npm ci`, `vue-tsc --noEmit`, eslint, `vitest run` (worker +
   client projects), `vite build`, Playwright (chromium), size-limit. `web-deploy.yml`: on push to `rust-presenter`
   (or the branch the owner names) → `wrangler deploy --env staging`; on tag `web-v*` → `wrangler deploy`
   (production), both via `cloudflare/wrangler-action` with `CLOUDFLARE_API_TOKEN` (Workers Scripts:Edit, Workers
   Routes:Edit, DNS:Edit for custom domains) and `CLOUDFLARE_ACCOUNT_ID` repo secrets; `JWT_SECRET` set once per env
   with `wrangler secret put`. Nightly: Rust live run against staging (append a job to `presenter-nightly.yml` or a new
   `web-nightly.yml`).
7. **Rollback matrix**: bad Worker version → `wrangler rollback` (versions retained 30 days, **VERIFIED**), **except
   across a DO class lifecycle change** (`exports`/`migrations` edits: rollback is refused, **VERIFIED**), so the DO
   class is declared once in P0.1 and never renamed/switched without a forward-fix plan; bad web build only → same;
   DNS → remove route/custom domain; secret leak → `wrangler secret put JWT_SECRET` (new) and move the old one to
   `JWT_SECRET_PREVIOUS` for 60 h, then delete it. Every deploy resets open streams within 300 s (3.3): deploy outside
   announced talks.

---

## 9. Phased task list (each phase independently verifiable)

### Phase 0: scaffold and contract suite (red)
| # | Task | Acceptance |
|---|---|---|
| P0.1 | `web/` with Vite 6 + Vue 3 + `@cloudflare/vite-plugin` 1.x pinned + `wrangler.jsonc` of 2.3 (prod routes commented out, staging `workers_dev: true`) + hello Worker + the `SessionObject` class declared once (`exports` or `migrations`, decided here for good, 2.3) | `npm run dev` serves `index.html` and `/health` → `Healthy`; `npm run build` emits client assets and the Worker; `wrangler deploy --env staging` publishes to `plodo-web-staging.<account>.workers.dev`; confirm whether `assets.directory` must be set (2.3 note) |
| P0.2 | vitest with `@cloudflare/vitest-plugin`; `exports.default.fetch("/health")` test green; jsdom project for client tests | `npm test` runs both projects |
| P0.3 | SSE spike inside the DO through `vite dev` and on the staging `workers.dev` URL (no custom domain yet): one stream, keepalive 20 s, 15 min idle, measure whether the edge buffers or cuts; with and without `Content-Encoding: identity`; measure how long after an eyeball disconnect the DO notices (abort vs keepalive write failure); measure DO duration in the dashboard for a 10-minute stream (expected 75 GB-s) | Numbers recorded in `docs/web/COST.md`; decisions on keepalive interval and headers |
| P0.4 | Write the full contract suite of 7.1 (REST + SSE) against the hello Worker: all red except health | Suite compiles, runs, lists ~45 failing tests |
| P0.5 | Copy the SSE fixture; write the SSE test parser; snapshot bodies of the mock (`cargo run -p plodo-mock`) with curl as golden files for the 200/400/401/404 shapes | Golden files committed under `web/test/fixtures/` |

### Phase 1: API (green)
| # | Task | Acceptance |
|---|---|---|
| P1.1 | `jwt.ts` (issue/verify, two-secret verify, `epoch` claim), `problem.ts`, `validate.ts`, `ids.ts` (injectable RNG) | unit tests: Rust `plodo-core::jwt::decode` round-trip expectations reproduced (role string, exp int, unknown claim ignored); regex table incl. keycap `1️⃣` rejected, `❤️` accepted |
| P1.2 | `SessionObject` create/join/vote/end/alarm with SQLite schema incl. `epoch`; in-memory audience Set; token buckets | `session-object.test.ts` via `runInDurableObject` |
| P1.3 | Worker routes `/v1/sessions*`, auth order (auth → role → 415/400 validation → session), anonymous routes ignoring `Authorization`, CORS, 404/405, 415 only on create/vote | REST contract tests green incl. 1b, 2b, 3b, 5b |
| P1.4 | SSE in DO: streams map, framing, keepalive, terminate-before-200, I8, caps | SSE contract tests green |
| P1.5 | `/v1/app/{version}`: GitHub fetch, YAML parse (`yaml` package), `releaseDate` formatting, Cache API `caches.default` with `Cache-Control: public, max-age=60` and `ctx.waitUntil(cache.put)`; 404/500 mapping | app tests green incl. single upstream call |
| P1.6 | Rate limiting bindings (create per IP, join **misses** per IP, stream connects per IP) + in-DO vote bucket + 429 bodies; `redact_query_string` | contract test 5c green locally (binding emulated in `wrangler dev`/vitest) |
| P1.7 | Deploy staging; run `cargo test -p plodo-api --features live -- --ignored` against it; run the Rust presenter against staging | Scripted run passes; presenter shows votes; terminate ends the session silently |
| P1.8 | `live_contract.rs` in `presenter/crates/plodo-api/tests` (7.2) | passes against staging and against `vite dev` |

### Phase 2: client
| # | Task | Acceptance |
|---|---|---|
| P2.1 | Bulma 1 theme file reproducing `plodo.scss` variables; visual diff of the landing against `client-app` screenshots (`snapshots/` style, manual) | owner review of a side-by-side; no Buefy/FontAwesome/twemoji network requests |
| P2.2 | Router (hash), Pinia store, `api/client.ts`, toast | component tests green |
| P2.3 | Start/Session/Privacy views and all components of 6.2; video replaces gif | size-limit green; Lighthouse ≥ 90/95 |
| P2.4 | Playwright e2e of 7.4 against `vite dev` | green on chromium desktop + mobile |
| P2.5 | Old-path → hash bootstrap; `_headers`; `sitemap.xml`; remove GA/AppInsights | `/start/ABC-DEF` lands on `#/start/ABC-DEF`; headers visible on staging |

### Phase 3: hardening and cost
| # | Task | Acceptance |
|---|---|---|
| P3.1 | k6 talk scenario against staging | 2000/2000 frames, p95 < 300 ms, no 5xx |
| P3.2 | 2 h soak + deploy during stream (expect a reset within 300 s under `deferred`) | cut time measured; reconnect confirmed with the Rust presenter; no storage errors surfaced to clients other than the stream end |
| P3.3 | Cost reconciliation: dashboard vs section 4 | `docs/web/COST.md` with measured GB-s/hour and requests/talk |
| P3.4 | CSP and security headers; secret rotation drill (`JWT_SECRET_PREVIOUS`) | tokens issued before rotation still work for 60 h |
| P3.5 | Alarm expiry test on staging with `TOKEN_LIFETIME_MIN=2` | terminate arrives after 2 min; storage empty |
| P3.6 | CI workflows (`web-ci.yml`, `web-deploy.yml`, nightly Rust live run) | green on a PR; staging auto-deploys |

### Phase 4: cutover
| # | Task | Acceptance |
|---|---|---|
| P4.1 | Rust `config.rs` stream defaults → `api(.-qa).plodo.io` (O1), `f16` test updated, `cargo xtask ci` green | PR in `presenter/` |
| P4.2 | `api.plodo.io` Custom Domain → production Worker | `curl https://api.plodo.io/health` → `Healthy`; Rust presenter (release build, no env) runs a full session |
| P4.3 | `www.plodo.io/*` Route → Worker; one week; then Custom Domain; Azure static site deleted | site serves the new client; rollback by removing the route verified once before the switch |
| P4.4 | Repo cleanup per O7/O8; README; `docs/web/RUNBOOK.md` (deploy, secrets, rollback, dashboards) | owner sign-off |

---

## 10. Risks and open questions (with resolution path)

| # | Risk / question | Resolution |
|---|---|---|
| R1 | Edge or runtime buffers/cuts long idle SSE responses; the 20 s keepalive may need tuning; `Content-Encoding: identity` may be stripped. | P0.3 spike with measurements on staging before any API code. |
| R2 | `@cloudflare/vite-plugin` v2 switches to `cloudflare.config.ts` and refuses `wrangler.jsonc`; `exports` vs `migrations` acceptance by the pinned wrangler. | Pin 1.x; run `npx @cloudflare/codemods wrangler-to-cf --dry-run` when upgrading; both config shapes documented in 2.3. |
| R3 | Byte shapes inferred from .NET library behaviour and never captured live: `role` claim name, `errors` key casing, `releaseDate` format, 405/415 bodies. | Clients read none of these except `role` (Rust accepts both). Record them as INFERRED in the test names; if the owner ever revives the .NET API on a dev box (`presenter/contract/prepare-api-copy.sh`), capture real bodies and replace the golden files. |
| R4 | Every production deploy resets active DOs after at most `max_delay` (default 300 s), cutting open host streams; storage access during the reset errors. | **VERIFIED** behaviour; measure in P3.2; deploy policy: tags only, never during announced events; presenters reconnect; `max_delay` can be raised if talks are ever scheduled. |
| R5 | Electron 1.0.x receives votes only if a 307 redirect stays alive on the Azure hostname; Rust defaults still point at Azure. | O1 now (redirect stub vs declare Electron REST-only); Rust `config.rs` change in P4.1. |
| R6 | Rate Limiting binding price not documented; join-miss limiting still costs one DO request per miss. | Assume included; enumeration cost bounded at $0.15 per million misses on Paid; revisit if the bill shows it. |
| R7 | Free plan 100 k requests/day hard stop vs $5/month Paid. | O2; plan defaults to Paid. |
| R8 | DO 1,000 req/s soft limit on a vote storm (e.g. a 5,000-person keynote). | Per-audience token bucket caps the input; a Worker-side per-session 429 at 800 req/s can be added later; not in scope for a 500-person target. |
| R9 | Vote rejection I6 could reject a legitimate vote if the client sends a different Unicode normalisation than it received. | The web client echoes the exact string from the join response; test compares bytes; no normalisation applied server-side. |
| R10 | Native emoji changes the look (O4); dropping Buefy changes FAQ/toast micro-behaviour. | Side-by-side review in P2.1; twemoji fallback kept small. |
| R11 | `www-qa`/`api-qa` records point at unknown targets; Custom Domain creation may conflict. | Check the DNS records in the dashboard before P1.7; delete stale CNAMEs. |
| R12 | Cache API on a Custom Domain vs `workers.dev` behaves differently (cache is per-colo, not global): 60 s cache gives at most one GitHub fetch per colo per minute, which is fine. | None needed; documented. |

**Owner decisions needed**: O1 Rust stream defaults, and for Electron: keep a 307 redirect on the Azure hostname (its
cost is Azure's) or declare the app REST-only; O2 plan tier; O3 token lifetime (keep 60 h); O4 native vs Twemoji;
O5 analytics; O6 prerender/SSG later; O7 drift workflow after cutover; O8 what to do with `client-app/`, `api/`
(unchanged by rule), `api-bun/` deletion; O9 whether `RELEASE_REPO` should become `plodo-io/plodo` (changes the `path`
strings; redirects make either work); O10 duplicate options: dedupe or keep; O11 idle end after N hours without votes
(default off; the only lever against a forgotten presenter besides O3).

---

## 11. Assumptions not verified
1. The JWT wire claim name is `role` (from `JwtSecurityTokenHandler`'s default outbound map); no real token exists to
   confirm. Mitigated by the Rust decoder accepting both names.
2. `ValidationProblemDetails` default messages (`The field VotingOptions is invalid.`); `405`/`415` bodies of the
   old server (key casing is now VERIFIED camelCase via `Program.cs:46`).
3. `releaseDate` serialisation `2020-05-12T16:28:53.878+00:00` (System.Text.Json `DateTimeOffset`).
4. The Cloudflare edge does not alter or buffer a `text/event-stream` response from a Worker; keepalive of 20 s is
   sufficient against any proxy idle timeout; whether `Content-Encoding: identity` changes anything; whether an eyeball
   disconnect reaches the DO as an abort (the keepalive write failure is the fallback detector). Spike P0.3.
5. The Vite plugin derives `assets.directory` from the client build (if not, set it explicitly).
6. Rate Limiting binding price (assumed included); GA-with-local-emulation is taken from the review, not from the docs
   page read today.
7. What exactly a DO reset at `max_delay` does to an in-flight streaming response (the docs say "resets", best effort;
   assumed: stream ends, client reconnects). Measure in P3.2.
8. `www-qa.plodo.io`, `api-qa.plodo.io` current DNS targets and the apex redirect for `plodo.io`.
9. Electron `VotingConfigurator.vue` never produces duplicate options (not read).
10. `twemoji.maxcdn.com` keeps answering (it did today); irrelevant if O4 = native.
11. Storage billing for SQLite DOs is active (docs still say "from January 2026"; it is December 2026) and the numbers in
    section 4 are current list prices; recheck at P3.3.
12. CPU estimate 1.5 ms per API request (HMAC + JSON); measure in P3.3.
13. `eventsource@1.0.7` follows `307` with the query string (believed from its source; `302` handling unverified);
    the Azure App Service can be kept alive cheaply enough to host the redirect (O1).
14. `SELF`/`env` from `cloudflare:test` being deprecated in favour of `cloudflare:workers` is taken from the review;
    the `workers-sdk` fixtures read today already use `import { env, exports } from "cloudflare:workers"`.
