# plodo API — wire contract (as implemented)

> **Errata (2026-12-19, after review round 1; body below left as written).**
> 1. §2.1 and §4.6 say `?access_token=` is accepted "when the path starts with `/session-stream`". The code tests `Request.PathBase`, not the path (`ConfigureAuthenticationExtension.cs:25-27`). With `app.MapServerSentEvents(...)` under endpoint routing (`Program.cs:91`) PathBase is very likely empty, so on the net8 build only `Authorization: Bearer` works and the presenter 1.0.2's query-string auth is rejected. To be proven against a deployed host (plan §6.1, spike S3).
> 2. §4.2: the `terminate` event is sent before the DELETE response, so the host always receives it during its own End (plan §5.3).
> 3. §4.6: no keep-alive is configured (`KeepaliveMode` is not set anywhere in `api/`); idle streams are exposed to front-end idle timeouts (plan §6.3 item 8, R10).
> 4. Deployment state: on 2026-12-19 all API hosts (`api-qa.plodo.io`, `qa-plodo.azurewebsites.net`, `prod-plodo-eus2.azurewebsites.net`, `api.plodo.io`) returned 503. Nothing in this document was verified against a running service (plan gate G0).

Scope: `api/plodo.Backend.API` (+ `plodo.Backend.Services`, `plodo.Backend.Repositories`). `api/plodo.Backend.API.old` was only grepped for routes (Startup.cs:159 `RoutePrefix`); it is not the live contract and is not analysed further.
Frontends compared: `presenter-app/src/common/ApiService.js` and `client-app/src/common/ApiService.js`.

Citations are repo-relative to `/home/lars/Repos/plodo`. Items marked **(inferred)** follow from framework behaviour or code reading and were **not** verified by running the service. No build or test run was performed.

---

## 1. Base URLs, versioning, transport

| Item | Value | Source |
|---|---|---|
| REST base (prod) | `https://api.plodo.io/v1` | `client-app/public/cfg.json:2` (`baseURL`) |
| REST base (presenter) | `${apiEndpoint}/${apiVersion}` = `https://api.plodo.io` + `/v1` (prod), `https://api-qa.plodo.io/v1` (dev) | `presenter-app/src/static/config.production.json`, `config.development.json`; `presenter-app/src/common/ApiService.js:22` |
| Version scheme | URL segment `v{version:apiVersion}`, only `1` exists | `api/plodo.Backend.API/Controllers/SessionController.cs:14-16`, `AppController.cs:9-11` |
| SSE stream | `/session-stream` at the **root** (no `/v1`) | `api/plodo.Backend.API/Program.cs:91` |
| Health | `GET /health` (root) | `Program.cs:118`, `Health/ContainerHealthCheck.cs:19` |
| Swagger | UI at `/` (RoutePrefix ""), spec at `/swagger/v1/swagger.json` | `Program.cs:131-144`, `Configurations/ConfigureSwaggerExtension.cs:67-70,113-117` |
| HTTPS | `UseHttpsRedirection`; HSTS outside Development | `Program.cs:84-89,120` |
| Content type | JSON, camelCase property names, `DefaultIgnoreCondition = Never` (nulls are serialised) | `Program.cs:40-48` |
| Enums | serialised as camelCase strings (no enums on the wire today) | `Program.cs:43-44` |
| Dictionary keys | camelCase | `Program.cs:46` |

Client headers: both frontends send `X-App-Version` (presenter `ApiService.js:30`, client `ApiService.js:20`). **The server never reads it.** Presenter SSE also sends `appVersion` as a query param (`presenter-app/src/common/ApiService.js:120`); ignored by the server.

---

## 2. Authentication

### 2.1 Token
- Format: JWT, **HS256**, signed with `Jwt:SigningSecret` (base64-decoded bytes). `SecurityTokenService.cs:26,46`.
- Validation: signature checked; `ValidateIssuer=false`, `ValidateAudience=false`; lifetime = `expires > now` (`ConfigureAuthenticationExtension.cs:39-46`).
- Claims (`SecurityTokenService.cs:29-36`):
  - `session_id` — the session code, e.g. `ABC-DEF`
  - `audience_id` — GUID (host's id for Host tokens; audience GUID for Audience tokens)
  - `role` — `Host` (create) or `Audience` (join). Written via `ClaimTypes.Role`; JWT wire name is `role` **(inferred from `JwtSecurityTokenHandler` outbound claim mapping)**.
  - `iat`, `nbf`, `exp` **(inferred)**. No `iss`, `aud`, `sub`.
- Transport: `Authorization: Bearer <jwt>` on all REST calls. For SSE only, `?access_token=<jwt>` is accepted (`ConfigureAuthenticationExtension.cs:21-31`, applies only when the path starts with `/session-stream`).

### 2.2 Roles and endpoint policy
| Endpoint | Policy | Additional check |
|---|---|---|
| `POST /v1/sessions` | none (anonymous) | — |
| `DELETE /v1/sessions/{sessionId}` | `Roles="Host"` | `session_id` claim must equal `{sessionId}` (`SessionController.cs:54`) |
| `POST /v1/sessions/{sessionId}/audience` | none (anonymous) | — |
| `POST /v1/sessions/{sessionId}/votes` | `Roles="Audience"` | `session_id` claim must equal `{sessionId}` (`:99`); audience must be in `session_audience` (`SessionService.cs:70-73`) |
| `GET /v1/app/{appVersion}` | none | — |
| `GET /session-stream` | `AuthenticationSchemes="Bearer"` (any authenticated role) | group = `session_id` claim (`Program.cs:52-58`) |
| `GET /health` | none | — |

Note the policy `Roles=` for a wrong role yields **403**, not 401 (ASP.NET default).

### 2.3 Keys and secrets
- No API keys. Access is by possession of a session-scoped JWT.
- Session join is by session code only. There is no separate join secret.
- `api/plodo.Backend.API/appsettings.Development.json:9` contains a committed base64 `Jwt:SigningSecret`. **It must be treated as compromised and rotated.** It is not reproduced here.

---

## 3. Session identifiers ("join codes")

- Generated in `SessionService.cs:16,78-82`: 6 characters from the 34-char alphabet `123456789ABCDEFGHIJKLMNPQRSTUVWXYZ` (no `0` or `O`), formatted `XXX-XXX` (7 characters total with hyphen). About 1.5×10⁹ codes.
- Collision handling: `InsertIfNotExists` (`SessionRepository.cs:17-21`). On collision the service throws a plain `Exception` → 500 (`SessionService.cs:35-36`). There is **no retry**.
- The client uppercases user input before join (`client-app/src/components/SessionConnect.vue:49`), which matches the server's case-sensitive lookup.
- The server does not validate the `{sessionId}` format; any string is looked up.
- No expiry on the session row. The Cassandra schema has no TTL (`api/plodo.Backend.Repositories/Scripts/001-initialschema.cql:5-26`). A session lives until the host calls DELETE.

---

## 4. Endpoints

### 4.1 `POST /v1/sessions` — create session
Controller: `SessionController.cs:32-42`. Anonymous. Returns **200** with body (not 201).

Request body:
```json
{ "votingOptions": ["👍", "❤️", "🎉"] }
```
- `votingOptions`: `string[]`, required (null → 400). Each element must match `^[^\u0000-\u007F]+$` (`api/plodo.Backend.API/Validation/MultiVoteOptionValidator.cs:10`), i.e. **every character non-ASCII**. An empty array is accepted (`All` on empty is true).
- Server lowercases each option (`SessionController.cs:36`).

Response 200:
```json
{
  "sessionId": "ABC-DEF",
  "userId": "7b1e2c44-0d1a-4f3e-9a7b-2c5d8e9f0a11",
  "accessToken": {
    "token": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...",
    "type": "Bearer",
    "expires": 3600
  }
}
```
- `userId` is the **host** GUID, freshly generated (`SessionController.cs:37`).
- `accessToken.expires` is `Jwt:ExpiryDuration` (see §8 — the JWT actually lives `ExpiryDuration` **minutes**).
- Model: `CreateSessionResponse.cs:8-18`, `AccessToken.cs:10-31`.

### 4.2 `DELETE /v1/sessions/{sessionId}` — close session
`SessionController.cs:47-63`. Requires Host token whose `session_id` equals `{sessionId}`.

Sequence: send SSE `terminate` to the group (`:57-59`), then delete `sessions`, `session_audience`, `session_votes` rows (`SessionRepository.cs:23-30`), then return **200, empty body**.

- Wrong session or non-host → **401** problem+json (`:54-55`, via `NotAuthorizedForSessionException`).
- Unknown session with a valid host token for that same id → 200 (no existence check).
- Audience token → **403** (role policy).
- No token / bad JWT → **401**, empty body, `WWW-Authenticate: Bearer` (JwtBearer challenge).

### 4.3 `POST /v1/sessions/{sessionId}/audience` — join
`SessionController.cs:70-86`. Anonymous. Returns **200**.

Request: no body. Server generates `audienceId = Guid.NewGuid()` (`:76`) and inserts into `session_audience` (`SessionService.cs:63`). Re-joining creates a **new** audience id each time (no dedupe).

Response 200:
```json
{
  "votingOptions": ["👍", "❤️", "🎉"],
  "userId": "3f9a0c1e-5b2d-4c7a-8e6f-1d2c3b4a5f60",
  "accessToken": {
    "token": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...",
    "type": "Bearer",
    "expires": 3600
  }
}
```
- `votingOptions` is `string[]` of the **icons only** (`SessionController.cs:79`). Option names are not returned (`Session.VoteOption.Name` is always null; `Models/Session.cs:24-33`).
- Unknown session → **404** `SessionNotFoundException` → problem+json (`SessionController.cs:82-85`, `Validation/Exceptions.cs:5-11`).
- Response model: `JoinSessionResponse.cs:5-23`. Note the `[MultiVoteOptionValidator]` attribute sits on a response model; it has no effect on output.

### 4.4 `POST /v1/sessions/{sessionId}/votes` — cast vote
`SessionController.cs:94-116`. Requires Audience token with matching `session_id`.

Request:
```json
{ "vote": "👍" }
```
- `vote`: `string`, required. Must match `^[^\u0000-\u007F]+$` (`Validation/MultiVoteOptionValidator.cs:18`), i.e. **all characters non-ASCII**. Example failure: `"1️⃣"` contains ASCII `1` and is rejected.
- **Not checked** against the session's `votingOptions`. Any non-ASCII string is stored.

Server behaviour:
1. `RecordVote` checks membership in `session_audience` (`SessionService.cs:70-73`). Not a member → **401**.
2. Insert row with `id = Guid.NewGuid()` into `session_votes` (`SessionRepository.cs:54-57`). Raw `vote` is stored (not lowercased). No dedupe per audience; each POST appends.
3. Broadcast SSE `vote` with data = `vote.ToLower()` (`SessionController.cs:106-108`).

Response: **200**, empty body.

Unknown session with valid audience token → `IsInSession` false → **401** (not 404), `SessionController.cs:112-115`.

### 4.5 `GET /v1/app/{appVersion}` — desktop app release info
`AppController.cs:19-22`. Anonymous. `appVersion` defaults to `latest`. Response cached **60 s** (`[ResponseCache(Duration=60)]`, `:21`).

Server fetches from GitHub (`:26-38`):
- `latest`: `https://github.com/larsbaunwall/plodo/releases/latest/download/latest.yml` and `latest-mac.yml`
- otherwise: `.../releases/download/{appVersion}/...`

Response 200:
```json
{
  "version": "1.4.2",
  "windows": {
    "path": "https://github.com/larsbaunwall/plodo/releases/latest/download/plodo-1.4.2-setup.exe",
    "releaseDate": "2026-11-30T10:12:00+00:00"
  },
  "macOS": {
    "path": "https://github.com/larsbaunwall/plodo/releases/latest/download/plodo-1.4.2.dmg",
    "releaseDate": "2026-11-30T10:12:00+00:00"
  }
}
```
Example values are illustrative, inferred from the code's shape. Model: `GetAppVersionResponse.cs:8-24`. Property name `macOS` is from camelCase of `MacOS` **(inferred)**.

Upstream fetch failure (`HttpRequestException`) → **404** `NotFoundException` (`AppController.cs:65-68`). Any other upstream error (for example YAML parse, missing key) → unhandled → 500.

Security note: `appVersion` is interpolated into the GitHub URL unvalidated (`AppController.cs:28`).

### 4.6 `GET /session-stream` — Server-Sent Events
`Program.cs:91-105` (Lib.AspNetCore.ServerSentEvents).

Connect: `GET https://<host>/session-stream?access_token=<jwt>` with `Accept: text/event-stream`. The JWT is also accepted via `Authorization: Bearer` (default JwtBearer). On connect, if the token has `session_id`, the client is added to group `session_id` (`Program.cs:52-58`). Host and audience clients of the same session share one group, so **audience clients receive every vote**.

CORS on the stream is hard-coded: `Access-Control-Allow-Origin: *` and `Access-Control-Allow-Credentials: true` (`Program.cs:97-101`). See mismatches.

Events emitted (SSE framing; `event:` = `Type`, `data:` = `Data` lines) **(inferred from the library’s standard framing)**:

| Event | Emitted by | Data | Source |
|---|---|---|---|
| `vote` | `POST .../votes` | lowercased vote string, e.g. `👍` | `SessionController.cs:107-108` |
| `terminate` | `DELETE /v1/sessions/{id}` | empty string | `SessionController.cs:57-59` |
| `audienceJoined` | **never emitted by server** | — | (listened for in presenter `ApiService.js:130`) |

Wire example (inferred):
```
event: vote
data: 👍

event: terminate
data:

```
No `id:` or `retry:` fields are sent. There is no replay on reconnect.

Clients: presenter opens with `EventSource(..., { withCredentials: true })` and reconnects with doubling backoff capped at 64 s (`presenter-app/src/common/ApiService.js:117-147`). Client-app does **not** open SSE (`client-app/src/common/ApiService.js` has no stream code).

### 4.7 `GET /health`
`Program.cs:62-63,118`. Returns 200 `Healthy` or 503 `Unhealthy`, a plain-text body from ASP.NET health checks **(inferred)**. Checks that the Lamar container config is valid (`ContainerHealthCheck.cs:19`). Does not touch Cassandra.

---

## 5. Error format

All thrown `PlodoExceptionBase` errors are routed through `UseExceptionHandler("/error")` in non-Development environments (`Program.cs:85`) to `ErrorController` (`Controllers/ErrorController.cs:12-28`). It returns `Problem(...)` (RFC 7807 `application/problem+json`):

```json
{
  "type": null,
  "title": "Session could not be found.",
  "status": 404,
  "detail": "The session 'ABC-DEF' does not exist.",
  "instance": "0HNH3K2U9Q1V8:00000007"
}
```
- `title`: fixed per exception class (`Validation/Exceptions.cs`).
- `detail`: the exception message, which includes the session id.
- `instance`: `HttpContext.TraceIdentifier` (`ErrorController.cs:20`).
- `type`: null, and likely serialised as `"type": null` because `DefaultIgnoreCondition=Never` **(inferred)**.

| Exception | Status | Title | Thrown at |
|---|---|---|---|
| `SessionNotFoundException` (Validation) | 404 | `Session could not be found.` | `SessionController.cs:84` |
| `NotAuthorizedForSessionException` | **401** | `You do not have permission for this session.` | `SessionController.cs:55,100,114` |
| `NotFoundException` | 404 | `The requested resource was not found.` | `AppController.cs:67` |
| anything else | 500 | `An error occured on our side. Please try again.` (sic, `ErrorController.cs:24`) | — |

Not via ErrorController:
- Model validation failures (`[ApiController]`): **400** `ValidationProblemDetails` with an `errors` object **(inferred)**, e.g.
  ```json
  { "type": "https://tools.ietf.org/html/rfc9110#section-15.5.1",
    "title": "One or more validation errors occurred.", "status": 400,
    "errors": { "votingOptions": ["The field VotingOptions is invalid."] },
    "traceId": "00-..." }
  ```
- 401 from JwtBearer (no/invalid token): empty body + `WWW-Authenticate: Bearer`.
- 403 from role policy: empty body.
- Unknown route: 404 empty body.
- Development environment uses the developer exception page instead of ErrorController (`Program.cs:79-82`).

Client error handling reads `response.data.status` and `response.data.title` (`client-app/src/store/index.js`, `notifyError(...)` calls in `joinSession`, `removeActiveSession`, `castVote`). That matches the ProblemDetails shape above.

---

## 6. Voting and feedback model

- Options: a session holds an ordered `list<text>` of emoji (`001-initialschema.cql:9`). Icons are stored lowercased (`SessionController.cs:36`).
- Audience: anonymous join creates a row in `session_audience` (partition `sessionId`, clustering `audienceId`).
- Votes: each `POST .../votes` appends a row in `session_votes` (partition `sessionId`, clustering `id` uuid, columns `audienceId`, `vote`). Votes are not validated against `votingOptions`, not deduplicated, and not rate-limited.
- Live tally: presenter tallies from SSE `vote` events only. No endpoint returns totals or history. `SessionRepository.FetchVotes` and `FetchAudience` exist (`SessionRepository.cs:37-47`) but **no endpoint uses them**. A presenter that reconnects loses its in-memory counts.
- Audience count: presenter's store increments on `audienceJoined` (`presenter-app/src/store/index.js:100-104`), which the server never sends. The counter is never incremented.
- Audience leave: no endpoint. Client-app `leaveSession` is a no-op (`client-app/src/common/ApiService.js:45-46`).

---

## 7. Storage (Cassandra / Azure Cosmos DB for Cassandra style)

Schema: `api/plodo.Backend.Repositories/Scripts/001-initialschema.cql`.

| Table | PK | Clustering | Columns | Used by |
|---|---|---|---|---|
| `sessions` | `sessionId text` | — | `hostId uuid`, `votingOptions list<text>` | `SessionRepository.cs:17-35` |
| `session_audience` | `sessionId` | `audienceId uuid` | — | `:49-52`, `:59-65` |
| `session_votes` | `sessionId` | `id uuid` | `audienceId uuid`, `vote text` | `:54-57` |

Mapping: `Repositories/Model/Session.cs:7-18`, `SessionAudience.cs:6-16`, `SessionVote.cs:6-20`.

Delete is three separate partition deletes, not atomic (`SessionRepository.cs:25-29`).

Connection (`api/plodo.Backend.Repositories/RepositoryRegistry.cs`):
- TLS 1.2 required; server certificate must validate, else connection refused (`:28,45-57`).
- Port from `Cassandra:Port`, default 9042 in code (`:24`). `appsettings.json` sets 10350.
- Keyspace from `Cassandra:DefaultKeyspace` (`:41-42`), `plodo-qa` in appsettings.json.

---

## 8. Configuration

| Key | Used by | Default / sample | Notes |
|---|---|---|---|
| `Jwt:SigningSecret` | `ConfigureAuthenticationExtension.cs:10`, `SecurityTokenService.cs:26` | `""` in appsettings.json; committed value in appsettings.Development.json:9 | base64. Must be set. **Rotate the committed value.** |
| `Jwt:ExpiryDuration` | `SecurityTokenService.cs:27,44,53` | `3600` | **Used as minutes** for `exp` (`AddMinutes`, `:44`) but **reported as seconds** in `expires` (`:53`, `AccessToken.cs:18-19`). |
| `Cassandra:Hosts` | `RepositoryRegistry.cs:23` | `""` | required |
| `Cassandra:Port` | `:24` | `10350` / code default `9042` | |
| `Cassandra:Username` / `Password` | `:25-26` | `""` | |
| `Cassandra:DefaultKeyspace` | `:41` | `plodo-qa` | |
| `AllowedHosts` | ASP.NET host filter | `*` | |
| Application Insights | `Program.cs:26,68` | connection string via env **(inferred)** | |
| Serilog file sink | `Program.cs:27-32` | hard-coded `D:\home\LogFiles\Application\serilog.log` | Windows path; hard-coded, not configurable. |

Environment: Development enables developer exception page and Swagger (`Program.cs:79`). Other environments use HSTS and ErrorController.

Container: `api/plodo.Backend.API/Dockerfile` (SDK 8.0, port 8080/8081, entry `plodo.Backend.API.dll`). `api/Dockerfile` is a legacy .NET 3.1 image pointing at a `*.sln` that does not exist; it is not the live build.

---

## 9. CORS

`Configurations/ConfigureCorsExtension.cs:9-22` (default policy, applied by `app.UseCors()` at `Program.cs:125`):
- Origins: `https://www.plodo.io`, `https://plodo.io`, `https://www-qa.plodo.io`, `http://localhost:8080`, `https://localhost:5001`
- Any header, any method, **credentials allowed**
- Exposed response header: `Location`

Not covered: the SSE endpoint sets its own headers (`Program.cs:97-101`), see §10. Electron origins (`file://`, `app://`) and the presenter's dev origin are not in the list. Electron requests from the main process (Node) are not subject to CORS; renderer requests would be.

---

## 10. Rate limits

None in the repo. No `AddRateLimiter` / `UseRateLimiter` and no throttling attributes (grep-verified across `api/`). Any limits would have to be at Azure front door or App Service (not in the repo, unverified).

---

## 11. Example end-to-end flow

```
Presenter                                  API
---------                                  ---
POST /v1/sessions {"votingOptions":["👍","🎉"]}
                                           -> 200 {sessionId:"ABC-DEF", userId:H, accessToken:{token:T_H,...}}
GET  /session-stream?access_token=T_H      (SSE open; group "ABC-DEF")

Audience
--------
POST /v1/sessions/ABC-DEF/audience         -> 200 {votingOptions:["👍","🎉"], userId:A, accessToken:{token:T_A,...}}
POST /v1/sessions/ABC-DEF/votes {"vote":"👍"}  (Bearer T_A)
                                           -> 200 (empty)
                                           -> SSE to group: event: vote / data: 👍

Presenter
---------
DELETE /v1/sessions/ABC-DEF  (Bearer T_H)  -> SSE: event: terminate / data:   then 200 (empty)
```

---

## 12. Cross-check: frontends vs server

### 12.1 Presenter — `presenter-app/src/common/ApiService.js`

| Line | Call | Matches server? |
|---|---|---|
| 22 | base `${apiEndpoint}/${apiVersion}` | ✅ `/v1` via `config.*.json` `apiVersion: "v1"` |
| 30 | `X-App-Version` | ✅ harmless, ignored |
| 33 | `Authorization: Bearer <token>` | ✅ |
| 58-63 | `POST sessions` body `{votingOptions: ids}` | ✅ shape. Requires every id to be non-ASCII-only (⚠ see M5) |
| 72-74 | `DELETE sessions/{id}` with explicit Bearer | ✅ host token required |
| 120 | `EventSource(streamEndpoint?access_token=…&appVersion=…, {withCredentials:true})` | ✅ `access_token` is the accepted param. `streamEndpoint` must be the root path (`presenter-app/src/static/config.*.json:4`) |
| 126 | listener `vote` | ✅ |
| 130 | listener `audienceJoined` | ❌ **never emitted** (M1) |
| 134 | listener `terminate` | ✅ |
| 138-147 | reconnect with backoff | ✅ compatible; no replay, so votes during gaps are lost (M7) |

Presenter response reads: `sessionId` and `accessToken.token` from `POST sessions` (`presenter-app/src/store/index.js:73-76`). ✅ matches `CreateSessionResponse`.

### 12.2 Client (audience) — `client-app/src/common/ApiService.js`

| Line | Call | Matches server? |
|---|---|---|
| 9 | `GET /cfg.json` → `baseURL` | ✅ `client-app/public/cfg.json:2` → `https://api.plodo.io/v1` |
| 20 | `X-App-Version` from store | ✅ harmless |
| 23-25 | Bearer | ✅ |
| 33 | `POST sessions/${sessionId}/audience` | ✅ no body needed |
| 35-41 | reads `votingOptions`, `accessToken.{token,type,expires}` | ✅ present in response. `userId` is read by store (`client-app/src/store/index.js:45-47`) and is present ✅ |
| 46 | `leaveSession` no-op | ⚠ no server endpoint exists for audience leave (M9) |
| 50-52 | `POST sessions/${id}/votes` body `{vote}` | ✅ matches `CastVoteRequest.Vote` |
| 56 | `GET app/latest` | ✅ `/v1/app/latest` exists |
| 58 | returns raw body | ✅ shape: `version`, `windows{path,releaseDate}`, `macOS{path,releaseDate}` |

Client does **not** open SSE, so audiences never see live votes. That is a product gap, not a contract violation.

`SessionConnect.vue:49` uppercases the code before join ✅.

### 12.3 Mismatch list

| # | Severity | Mismatch | Evidence |
|---|---|---|---|
| M1 | High | Presenter listens for SSE `audienceJoined`; server never emits it. Audience count stays 0. Presenter store also has `state.audience =+ 1` / `=- 1` (assignment, not increment), so even if the event fired the count would be wrong. | `presenter-app/src/common/ApiService.js:130-132`; `presenter-app/src/store/index.js:52,55,100-104`; no `audienceJoined` in `api/` |
| M2 | High | JWT lifetime vs reported `expires`. `exp` = now + 3600 **minutes** (≈60 h) but `expires` reports `3600` as if seconds (≈1 h). Clients that trust `expires` will refresh/expire ~60× too early. Neither frontend reads `expires` today. | `SecurityTokenService.cs:44,53`; `AccessToken.cs:18-19`; `appsettings.json:11` |
| M3 | High | Host token expires after `ExpiryDuration` minutes, but the session row never expires. After the host token lapses, the presenter cannot call DELETE (401) and the session and its votes live forever. There is no refresh endpoint. | `SecurityTokenService.cs:44`; `SessionController.cs:54-55`; CQL has no TTL |
| M4 | Medium | Vote value not checked against the session's options. Any non-ASCII string is accepted and broadcast to the presenter. | `SessionController.cs:106`; `SessionService.cs:68-76` |
| M5 | Medium | Options and votes must be non-ASCII-only. Emoji with ASCII (keycap `1️⃣`, `#️⃣`, `*️⃣`) are rejected with 400. Presenter option ids were not verified in this review. | `MultiVoteOptionValidator.cs:10,18` |
| M6 | Medium | SSE CORS headers `Access-Control-Allow-Origin: *` combined with `Allow-Credentials: true` are invalid for browser credentialed requests. Presenter sends `withCredentials: true`. Works in Electron (Node `eventsource`), but a browser client would fail. | `Program.cs:97-101`; `presenter-app/src/common/ApiService.js:121` |
| M7 | Medium | No event IDs / replay on SSE. Presenter's reconnect loses votes sent during the gap, and the presenter has no REST way to recover totals. | `Program.cs:91-105`; no `GetVotes` endpoint |
| M8 | Low | Error for a role-mismatched caller is 403 (empty body); for a wrong-session host it is 401 problem+json. Clients that only parse ProblemDetails will see inconsistent shapes. | `SessionController.cs:49,54-55`; ASP.NET default |
| M9 | Low | No audience-leave endpoint. Client `leaveSession` is a no-op, so `session_audience` rows are never removed. | `client-app/src/common/ApiService.js:45-46`; `SessionController.cs` (no route) |
| M10 | Low | Client gets `votingOptions` as `string[]` (icons only) and stores them raw (`client-app/src/store/index.js:23-26`). Option names are not returned by the server. Confirm the view does not expect `{id,name,count}` (presenter's shape). Not verified in component code. | `SessionController.cs:79`; `Models/Session.cs:24-33` |
| M11 | Low | `POST /v1/sessions` returns 200, not 201. Clients accept either; mention for a strict new client. | `SessionController.cs:32-42` |

No mismatch found for: route paths, HTTP methods, Bearer header, `?access_token` SSE auth, `{vote}` body, `votingOptions` body, `userId`/`accessToken` response fields, problem+json `title`/`status` fields, or `/v1/app/latest`.

---

## 13. Security observations (for the rewrite)

1. Committed signing secret in `appsettings.Development.json:9`. Rotate and move to user secrets / env.
2. `AppController.cs:28` interpolates `appVersion` into an outbound GitHub URL without validation.
3. No rate limiting on any endpoint. Session codes are 34⁶ ≈ 1.5×10⁹, and join requires no secret, so enumeration is possible without throttling.
4. Access token in a query string for SSE (`ConfigureAuthenticationExtension.cs:23-31`) puts the JWT in logs and proxies.
5. `Program.cs:28` logs to a hard-coded Windows path.
6. Vote stream is visible to all audience tokens (shared group). Audience members can read every vote in real time.
7. Session row never expires (M3).

---

## 14. Not verified / open items

- No runtime test was run. All wire formats marked **(inferred)** should be confirmed by calling the service (or by `swagger.json`, which the server generates at `/swagger/v1/swagger.json`).
- SSE framing from `Lib.AspNetCore.ServerSentEvents` was not checked against its source package. The `event:`/`data:` layout above is the standard form.
- `api/plodo.Backend.API.old` was not compared in depth.
- Presenter option ids (for M5) and client component use of `votingOptions` (M10) were not traced.
- `Services/Exceptions/*.cs` contain marker exceptions (`AudienceNotInSessionException`, `SessionNotFoundException`); controller maps them as described in §4.4 and §4.3.
