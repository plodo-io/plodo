# Usage Analytics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** plodo's server sends one PostHog event per thing that happens, with nothing new sent or stored by the app or the site.

**Architecture:** `plodo-web` builds events from the requests it already serves; the session object batches its own in memory. A
small cron-only Worker adds GitHub download totals and Cloudflare's daily figures.

**Tech Stack:** Cloudflare Workers, Durable Objects, Cron Triggers, Analytics SQL binding, PostHog capture v1, Vitest with
`@cloudflare/vitest-plugin`.

**Spec:** `docs/superpowers/specs/2026-12-27-usage-analytics-design.md`

**Where:** worktree `.claude/worktrees/usage-analytics`, branch `usage-analytics`. First `npm ci` in `web/`, then `npm run typecheck`
and `npm test` as the baseline. Steps marked **(owner)** change an account or a store: ask first.

## Global Constraints
- No change under `presenter/`. No new request, header, cookie or storage from the app or `web/src/client`.
- Never in an event or a log: IP address, user-agent string, full referrer or URL, session code, audience id, free-text option.
- Analytics never delays, fails or changes a response: sending runs after it (`ctx.waitUntil` or a timer) and never throws.
- No `POSTHOG_TOKEN`: nothing is sent and no timer is started.
- The vote path stays synchronous and O(1): no storage write and no fetch per vote.
- `DELETE` still has `terminate` on every open stream before it answers and never waits for PostHog.
- Reactions: 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎; anything else is `other`.
- Local checks only, per `CLAUDE.md`: `npm run typecheck` and the test files touched.

## Review Focus
1. PostHog is down, slow, or answers junk: sessions, votes, `DELETE` and pages behave as before (Tasks 1-3).
2. A session code reaches an event through a path, referrer or query string (Tasks 1, 3).
3. A hostile header (`Accept-Language`, `utm_*`, `Referer`, `X-App-Version`, a custom option with a name in it) reaches an event as text (Task 1).
4. The host ends twice, or `DELETE` races the alarm: one `session_ended` (Task 2).
5. A nightly run is repeated, or one source fails: no double counts, and the failure is visible (Task 4).

---

### Task 1: Events and what a request says

**Files:** Create `web/src/worker/analytics.ts`, `web/src/worker/request-context.ts`, `web/test/worker/analytics.test.ts`; modify `web/src/worker/env.ts` (`POSTHOG_TOKEN?: string`, `POSTHOG_HOST?: string`).

**Produces:**
```ts
export interface AnalyticsEvent { event: string; uuid: string; distinct_id: string; timestamp: string; properties: Record<string, unknown> }
export function makeEvent(name: string, distinctId: string, properties: Record<string, unknown>, at: number, uuid?: string): AnalyticsEvent;
export function enabled(env: { POSTHOG_TOKEN?: string }): boolean;
/** Never throws. Returns the events worth sending again. */
export function send(env: { POSTHOG_TOKEN?: string; POSTHOG_HOST?: string }, events: AnalyticsEvent[]): Promise<AnalyticsEvent[]>;
export function emojiDim(option: string): string;   // compare without U+FE0F; return the listed form, else "other"
// request-context.ts
export interface RequestContext { country?: string; device?: "desktop"|"mobile"|"tablet"|"bot"; os?: "windows"|"macos"|"ios"|"android"|"linux"|"other";
  browser?: "chrome"|"safari"|"firefox"|"edge"|"other"; language?: string; referrer_host?: string; utm_source?: string; utm_medium?: string; utm_campaign?: string }
export function requestContext(request: Request): RequestContext;
export function appVersion(request: Request): string | undefined; // ^\d+\.\d+\.\d+(-[0-9A-Za-z.]{1,20})?$
```

**Rules:**
- `send`: no token or no events → `[]`, no fetch. `POST {POSTHOG_HOST ?? "https://eu.i.posthog.com"}/i/v1/analytics/events`, headers `Authorization: Bearer <token>`, `Content-Type: application/json`, `User-Agent: plodo-web`, `PostHog-Sdk-Info: plodo-web/1.0.0`, `PostHog-Request-Id` (random UUID), `PostHog-Attempt: 1`, `PostHog-Request-Timestamp` (now). Body `{ created_at, batch }`; each event gets `options: { process_person_profile: false, disable_skew_correction: true }` and `properties.$geoip_disable: true`. 10 s timeout (`AbortSignal.timeout`).
- Return all events on a thrown fetch or status 404, 408, 429, 500, 502, 503, 504; on 2xx those whose `results[uuid].result` is `retry`; otherwise `[]`. A dropped or refused answer logs the status only.
- Context: every value from a fixed set or a strict pattern, else absent. `country` = `request.cf.country` matching `^([A-Z]{2}|T1)$`. `language` = primary subtag of the first `Accept-Language`, `^[a-z]{2,3}$`. `referrer_host` = hostname of `Referer` if it parses, matches `^[a-z0-9.-]{1,100}$`, and is not `plodo.io` or a subdomain. `utm_*` from the query, `^[A-Za-z0-9_.-]{1,40}$`.

- [ ] **Step 1: Failing tests** (spy on `globalThis.fetch`): `no_token_sends_nothing`; `sends_capture_v1` (URL, headers, body options); `a_failed_fetch_returns_the_events` (throw, 503); `a_400_returns_nothing`; `retry_results_are_returned`; `emojiDim("❤") === "❤️"` and `emojiDim("Anna") === "other"`; context for an iPhone Safari, a Windows Edge and a Googlebot user agent; `hostile_values_are_dropped` (markup in each header and query value, a referrer of `https://www.plodo.io/#/start/ABC-DEF`, `utm_source` with spaces) → absent.
- [ ] **Step 2:** `npx vitest run test/worker/analytics.test.ts` fails. **Step 3: Implement.** **Step 4:** Passes, typecheck passes. **Commit** `Analytics: events and request context`.

---

### Task 2: Session events

**Files:** Create `web/src/worker/session-analytics.ts`, `web/test/worker/session-analytics.test.ts`; modify `web/src/worker/session-object.ts`, `web/src/worker/index.ts` (`createSession`, `joinSession`).

**Produces:** `class SessionAnalytics { constructor(sql: SqlStorage, env: Env, waitUntil: (p: Promise<unknown>) => void); create(p: { options: string[]; appVersion?: string; country?: string }): void; started(): void; disconnected(): void; join(audienceId: string, context: RequestContext): void; reaction(audienceId: string, option: string): void; ended(reason: "host"|"expired"): void; flush(): void }`
**Changed:** `SessionObject.create` args gain `appVersion?`, `country?`; `join(audienceId: string, context: RequestContext)`. The Worker makes `audienceId` before calling `join`.

**Rules:**
- Own table `analytics (id TEXT, salt TEXT, created_at INTEGER, started_at INTEGER)`, one row, created only in `create()`. No row (a session from before this deploy): nothing is recorded. `deleteAll` removes it.
- `participant` = first 16 hex characters of SHA-256(`salt|audienceId`) with `node:crypto` (synchronous).
- `started()` at each stream open: the first sets `started_at` and records `session_started`; later ones `session_reconnected`. `disconnected()` from `dropStream` when the last stream goes, not from `terminateAll`.
- Buffer in memory, at most 1000 events (drop the oldest, log the number). Flush when 200 are waiting, else by one `setTimeout` of 10 s started only when the buffer becomes non-empty. `flush` takes the buffer, `waitUntil(send(...))`, and puts returned events back in front (cap applies) and re-arms the timer.
- `ended()` records `session_ended` only if `started_at` is set, clears the timer and flushes once. Called from `terminateAll` **before its first `await`**: `host` when called from `end()`, `expired` from the alarm at the hard limit; the unactivated deadline records nothing. After it, the object records nothing for that session, and no row is recreated.
- `join` records only when the session exists; `reaction` only for a vote that returned `ok`, after `broadcast`.

- [ ] **Step 1: Failing tests** over HTTP with `helpers.ts`, `env.POSTHOG_TOKEN = "phc_test"`, a `fetch` spy collecting batches, a test override for the 10 s (`env.ANALYTICS_FLUSH_MS`). If the spy does not see the object's fetch, use Miniflare's `outboundService`. Tests: `a_session_from_start_to_end` (create with `["👍","Anna"]`, stream, two joins, three votes, `DELETE` → one each of created/started/ended, two joins, three reactions, two distinct `participant`s, `emojis` `["👍","other"]`, `reason` `host`); `nothing_identifying_is_sent` (no batch body contains the session code, any audience id, the test IP or `Anna`); `ending_twice_sends_one_ended`; `a_reconnect_is_one_start` (close and reopen); `never_presented_has_no_ended`; `posthog_down_changes_nothing` (fetch never resolves: create, stream, vote, `DELETE` answer 200 and the stream gets `terminate`); `the_buffer_is_capped`; `no_token_starts_no_timer`; `no_row_is_recreated_after_the_end`.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** All of `test/worker` and typecheck pass. **Commit** `Analytics: session events`.

---

### Task 3: Site events

**Files:** Create `web/src/worker/site-events.ts`, `web/test/worker/site-events.test.ts`, extend `web/test/client/download-buttons.test.ts`; modify `web/src/worker/index.ts` (`route`), `web/wrangler.jsonc`, `web/src/client/components/DownloadButtons.vue`, `web/vite.config.ts` only if `/go` is not reached in `npm run dev`.

**Produces:** `track(env: Env, ctx: ExecutionContext, name: string, properties: Record<string, unknown>): void` (distinct id and uuid random per call); `goTo(target: "macos"|"windows", env: Env, ctx: ExecutionContext): Promise<Response>`.

**Rules:**
- `run_worker_first` top level gains `"/"` and `"/go/*"` (staging already runs first).
- `page_load`: `GET` of path `/` whose `Accept` includes `text/html`; properties = `requestContext`. The asset response is returned unchanged.
- `GET /go/macos|windows`: the matching `path` from `appLatest`'s answer, `302` with `cache-control: no-store`; if unavailable, `302` to `https://github.com/${RELEASE_REPO}/releases`. Records `download_click` (`target`, `country`, `device`, `os`, `referrer_host`; here the referrer is our own site and so absent, which is expected). Other `/go/` paths are 404.
- `video_played`: a `GET` under `/media/` ending `.mp4` whose `Range` is exactly `bytes=0-` or `bytes=0-1`.
- `latest_requested`: `from` = `site` if the request has `Origin` or `Sec-Fetch-Mode`, else `app`.
- The download buttons link to `/go/macos` and `/go/windows`; their order and text are unchanged.

- [ ] **Step 1: Failing tests:** `a_page_load_is_recorded_once` (and not for `/favicon.ico` or `Accept: image/*`); `the_query_string_is_not_sent` (only listed `utm_*`); `go_redirects_to_the_release` and `go_falls_back_to_releases`; `video_start_is_recorded_once_per_play` (`bytes=0-` yes, `bytes=100-` no); `latest_from_app_and_site`; `no_token_no_fetch`. Client test: the buttons' `href`s.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** Tests and typecheck pass; `npm run dev`, load `/`, click a button, play the video. **Commit** `Analytics: page loads, download clicks, video, update checks`.

---

### Task 4: The collector

**Files:** Create `web/src/collector/index.ts`, `web/src/collector/downloads.ts`, `web/src/collector/metrics.ts`, `web/collector/wrangler.json`, `web/test/worker/collector.test.ts`.

**Produces:** `CollectorEnv { POSTHOG_TOKEN?: string; POSTHOG_HOST?: string; RELEASE_REPO: string; DAYS?: string; GITHUB_TOKEN?: string; ANALYTICS_SQL: { query<T>(q: { query: string; params?: Record<string, string> }): Promise<{ data: T[] }> } }`; default export `{ scheduled }`.

**Rules:**
- Config (plain JSON): name `plodo-collector`, `main` `../src/collector/index.ts`, `compatibility_date` `2026-12-01`, `compatibility_flags` `["nodejs_compat"]`, `workers_dev` false, `preview_urls` false, no `routes`, no `assets`; crons `["10 0 * * *","40 0 * * *"]`; `vars.RELEASE_REPO`; `analytics` `{ "binding": "ANALYTICS_SQL" }`; `observability` `{ "enabled": true, "issues": { "enabled": true } }`.
- Event uuid = first 32 hex of SHA-256(`day|event|dim values`) written as a UUID; `timestamp` = `<day>T12:00:00.000Z`; `distinct_id` `collector`.
- Downloads: `GET https://api.github.com/repos/${RELEASE_REPO}/releases?per_page=100` (`User-Agent: plodo-web`, `Accept: application/vnd.github+json`, bearer when set). `.dmg` → `macos_dmg`, `-setup.exe` → `windows_setup`, `.app.zip` → `macos_update`, `windows….zip` → `windows_zip`, `latest.json` → `update_check`, else skipped. One `download_total` per asset per day (yesterday). No recognised asset is a failure.
- Metrics, for each of the last `DAYS` (default 3) completed UTC days: `front` (`events.httpRequests`, path `/`, host `www.plodo.io`, status 200/304), `requests` (hosts `plodo.io`, `www.plodo.io`, `api.plodo.io` by status class), `errors` (same hosts by status ≥ 400), `worker` (`events.workersInvocations`, `scriptName = 'plodo-web'` by status), `object_calls` (`events.durableObjectsInvocations`, same script). HTTP queries add `requestSource = 'eyeball'`. Group by `toStartOfInterval(timestamp, INTERVAL '1' DAY)`, selected `AS day` and repeated in full in `GROUP BY`; no `ORDER BY`; no account predicate. Rows with an unlisted host or a non-matching status are skipped.
- Both jobs always run; after both, any failure (a refused query, a source error, events returned by `send`) is logged with `console.error` and rethrown.

- [ ] **Step 1: Failing tests** with a fake fetcher and binding: asset names in `docs/presenter/RELEASING.md` map as above; the same run twice gives identical uuids and timestamps; a GitHub 403 still sends metrics and rejects; a rejected query still sends the rest and rejects; no query text contains `clientIP`, `userAgent`, `Referer`, `Country`, `logs.` or `rum`, or groups by path; `the_config_exposes_nothing` (no `routes`, `workers_dev` and `preview_urls` false).
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** Tests and typecheck pass.
- [ ] **Step 5:** Once by hand: `wrangler dev` on a copy of the config with `"remote": true` on `analytics` and the token in `.dev.vars` (reads the account, writes to PostHog); trigger `/__scheduled`; every metric appears in PostHog. **Commit** `Analytics: nightly downloads and Cloudflare figures`.

---

### Task 5: Say what we do

**Files:** Modify `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue`, `docs/web/{ARCHITECTURE,SECURITY,STATUS}.md`, `docs/presenter/STORE-LISTING.md`; create `docs/web/ANALYTICS.md`.

- [ ] **Step 1: Privacy policy copy (exact).**
  - "In short": `There are no accounts and no advertising. We record how plodo is used, without names, and no identifier that follows you beyond one session. We do not sell data.`
  - Reactions item: `<strong>Reactions.</strong> They are passed on to the presenter's screen. We also record that a reaction was sent, which one and when, with a random number that tells participants apart within that session only.`
  - New section `Usage statistics`: `To see whether plodo is useful and how to improve it, our server records events: a session created, started, disconnected and ended; a join and a reaction; a load of the front page, a click on a download button, a play of the video and a check for a new version. Depending on the event it records the time, the country, the kind of device, operating system and browser, the language, the site you came from, campaign tags in the link and the app's version. We do not record your IP address, your browser's full description, session codes or anything you type. The app and the site send nothing extra for this. We also read download figures from GitHub and daily request and error counts from Cloudflare.`
  - `The records are processed for us by PostHog and stored in the EU (Germany) for one year. Our legal basis is our legitimate interest in knowing whether and how the service is used (GDPR article 6(1)(f)). <strong>You may object</strong> by writing to us. Records cannot be traced back to you, so we cannot pick out yours.`
  - Add PostHog wherever the policy lists who processes data.
- [ ] **Step 2: FAQ copy (exact):** `There are no accounts. The service passes each reaction on to the presenter's app and records how plodo is used, without names. The <a href='#/privacy'>privacy policy</a> has the details.`
- [ ] **Step 3: `ANALYTICS.md`:** the event table, never-sent list, the legitimate-interest assessment (purpose, necessity, balance, safeguards, residual risk in the spec's words), limits of the numbers, how to stop collection (`wrangler secret delete POSTHOG_TOKEN` on both Workers).
- [ ] **Step 4:** `ARCHITECTURE.md`: the collector, PostHog, the cost. `SECURITY.md`: threats (token leak allows junk events only; the binding reads the whole account; floods use up the event quota; CI token scope), **remove the Bot Fight Mode advice** there and in `STATUS.md` (it injects a script and may block the app's API calls), and limit the zone rate rule to `POST /v1/sessions` (a venue shares one address). `STORE-LISTING.md`: `reactions are not stored` → `reactions are recorded without names`; App Privacy adds Coarse Location; marked "owner enters before release".
- [ ] **Step 5:** `npm run test:client` and typecheck pass. **Commit** `Privacy: say what is recorded`.

---

### Task 6: Set-up, CI and release

**Files:** Modify `.github/workflows/web-deploy.yml`, `docs/web/ANALYTICS.md`.

- [ ] **Step 1 (owner):** PostHog: delete the test project and create a fresh EU project (or filter `synthetic`), IP discard on, GeoIP transformation off, sign the processing agreement, two-factor sign-in, delete the personal API key used for the test.
- [ ] **Step 2 (owner):** Deploy `plodo-collector` by hand once (a CI token may be refused when creating a Worker), with an uncommitted config copy whose crons are empty. Set its `GITHUB_TOKEN` if wanted.
- [ ] **Step 3: Workflow.** After "Smoke test production": `jq -e` checks of `collector/wrangler.json` (name, no `routes`, `workers_dev` and `preview_urls` false), then `wrangler deploy --config collector/wrangler.json`. Check `npx wrangler deploy --dry-run --config collector/wrangler.json` names `plodo-collector` after `npm run build`; actionlint and shellcheck as in `CLAUDE.md`. **Commit** `CI: deploy the collector`.
- [ ] **Step 4:** Independent review of the branch by a fresh agent (release-process change).
- [ ] **Step 5 (owner):** Pull request, merge, approve production. The policy is now live and nothing is sent yet.
- [ ] **Step 6 (owner):** `npx wrangler secret put POSTHOG_TOKEN` for `plodo-web` and for `--config collector/wrangler.json`. Collection starts. Backfill once: `DAYS=29` on the collector for one night, then remove it.
- [ ] **Step 7:** Run one session in production; its events appear in PostHog within a few minutes, with no `$ip` or `$geoip_*` values. Build the dashboard.
- [ ] **Step 8 (owner):** The three monitors and Bot Fight Mode off (`2026-12-27-cloudflare-products.md`, reading `plodo-collector` for the third), Network Error Logging off, the zone rate rule, a budget alert.
- [ ] **Step 9 (owner):** Before public release: the store description and App Privacy answers.
