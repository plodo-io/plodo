# Usage Analytics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** plodo's server sends one PostHog event per thing that happens, with nothing new stored by the app or the site, and only the download buttons' redirect added.

**Architecture:** `plodo-web` builds events from the requests it already serves and hands them to `posthog-node`, which batches
and retries. A
small cron-only Worker adds GitHub download totals and Cloudflare's daily figures.

**Tech Stack:** Cloudflare Workers, Durable Objects, Cron Triggers, Analytics SQL binding, `posthog-node` (pinned 6.13.5), Vitest with
`@cloudflare/vitest-plugin`.

**Spec:** `docs/superpowers/specs/2026-12-27-usage-analytics-design.md`; events: `docs/superpowers/specs/2026-12-28-usage-events.md`

**Where:** worktree `.claude/worktrees/usage-analytics`, branch `usage-analytics`. First `npm ci` in `web/`, then `npm run typecheck`
and `npm test` as the baseline. **Never do, and never stop to ask for, a step marked (owner):** skip it, carry on, and list it in the final report. No push, no deploy, no account change, no remote binding, nothing sent to PostHog.

## Global Constraints
- Changes under `presenter/` are only the addresses in Task 3a. No new header, cookie or storage from the app or `web/src/client`. The one new request path is `/go/*`
  (download buttons).
- Never in an event or a log: full referrer or URL, session code, audience id, free-text option. IP address and user-agent string
  only as `$ip` and `$raw_user_agent` on cookieless events (`$pageview` for home, privacy, terms; `download_click`;
  `video_played`), never in a log or on any other event.
- Analytics never delays, fails or changes a response: sending runs after it (`ctx.waitUntil` or a timer) and never throws.
- No `POSTHOG_TOKEN`: nothing is sent and no timer is started.
- The vote path stays synchronous and O(1): no storage write and no fetch per vote.
- `DELETE` still has `terminate` on every open stream before it answers and never waits for PostHog.
- Reactions: 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎; anything else is `other`.
- Local checks only, per `CLAUDE.md`: `npm run typecheck` and the test files touched.

## Review Focus
1. PostHog is down, slow, or answers junk: sessions, votes, `DELETE` and pages behave as before (Tasks 1-3).
2. A session code reaches an event through a path, referrer or query string (Tasks 1, 3).
2a. An IP address or user-agent string reaches a join, reaction, session or app event (Tasks 1-3).
3. A hostile header (`Accept-Language`, `utm_*`, `Referer`, `X-App-Version`, a custom option with a name in it) reaches an event as text (Task 1).
4. The host ends twice, or `DELETE` races the alarm: one `session_ended` (Task 2).
5. A nightly run is repeated, or one source fails: no double counts, and the failure is visible (Task 4).

---

### Task 1: Events and what a request says

**Files:** Create `web/src/worker/analytics.ts`, `web/src/worker/request-context.ts`, `web/test/worker/analytics.test.ts`; modify `web/src/worker/env.ts` (`POSTHOG_TOKEN?: string`, `POSTHOG_HOST?: string`), `web/package.json` (`"posthog-node": "6.13.5"`, exact; then `npm run notices`).

**Produces:**
```ts
/** undefined without a token. host = POSTHOG_HOST ?? "https://eu.i.posthog.com". */
export function createClient(env: { POSTHOG_TOKEN?: string; POSTHOG_HOST?: string }, options?: Partial<PostHogOptions>): PostHog | undefined;
/** One event from a Worker request, sent after the response. Never throws, never rejects. */
export function sendNow(env: Env, ctx: ExecutionContext, event: { distinctId: string; event: string; properties: Record<string, unknown>; uuid?: string; timestamp?: Date }): void;
export function emojiDim(option: string): string;   // compare without U+FE0F; return the listed form, else "other"
// request-context.ts
export interface RequestContext { country?: string; device?: "desktop"|"mobile"|"tablet"|"bot"; os?: "windows"|"macos"|"ios"|"android"|"linux"|"other";
  browser?: "chrome"|"safari"|"firefox"|"edge"|"other"; language?: string; referrer_host?: string; utm_source?: string; utm_medium?: string; utm_campaign?: string }
export function requestContext(request: Request): RequestContext;
export function appVersion(request: Request): string | undefined; // ^\d+\.\d+\.\d+(-[0-9A-Za-z.]{1,20})?$
```

**Rules:**
- Every client: `captureMaxRetries: 2`, `requestTimeout: 10000`, `disableGeoip: true`, no feature flags, no exception capture, no person profiles (`$process_person_profile: false` on every event), an `error` listener that logs how many events were lost and nothing else.
- `sendNow`: `createClient(env, { flushAt: 1, flushInterval: 0 })`, `capture`, `ctx.waitUntil(client.shutdown())`, all inside `try/catch` with the rejection caught. One client per request.
- Context: every value from a fixed set or a strict pattern, else absent. `country` = `request.cf.country` matching `^([A-Z]{2}|T1)$`. `language` = primary subtag of the first `Accept-Language`, `^[a-z]{2,3}$`. `referrer_host` = hostname of `Referer` if it parses, matches `^[a-z0-9.-]{1,100}$`, has a dot and a last label containing a letter (never an IP address), and is not `plodo.io` or a subdomain. `utm_*` from the query, `^[A-Za-z0-9_.-]{1,40}$`. `device` is `bot` for crawlers and for `curl` (the deploy smoke tests).

**The fake PostHog** (one shared test helper for Tasks 1-3; Task 4 sends plain JSON to `/batch/` and uses its own fake fetcher): the library posts gzip to `/i/v1/analytics/events`, so the helper decompresses and parses the body; a leak test that searches raw bytes would pass on a leak. Every `nothing … is sent` test first asserts that a known value is found. It answers `{ "results": { <uuid>: { "result": "ok" } } }`, as anything else counts as not delivered. `$process_person_profile` and `$cookieless_mode` arrive under each event's `options`, not `properties`.

- [ ] **Step 1: Failing tests** against it (spy on `globalThis.fetch`; if the library does not use it, `POSTHOG_HOST` pointing at Miniflare's `outboundService`): `no_token_sends_nothing`; `sends_one_event_after_the_response`; `a_503_or_a_hanging_host_never_rejects`; `adds_nothing_but_lib_properties` (the sent properties are ours plus `$lib`, `$lib_version`, `$is_server`, `$geoip_disable`; `options.process_person_profile` is false); `emojiDim("❤") === "❤️"` and `emojiDim("Anna") === "other"`; context for an iPhone Safari, a Windows Edge and a Googlebot user agent; `hostile_values_are_dropped` (markup in each header and query value, a referrer of `https://www.plodo.io/#/start/ABC-DEF`, `utm_source` with spaces, a referrer of `http://192.168.1.5/`, a `Referer` of `https://www.plodo.io/start/ABC-DEF`) → absent.
- [ ] **Step 2:** `npx vitest run test/worker/analytics.test.ts` fails. **Step 3: Implement.** **Step 4:** Passes, typecheck passes, `npm run build && npx wrangler deploy --dry-run` bundles (note the size before and after). **Commit** `Analytics: events and request context`.

---

### Task 2: Session events

**Files:** Create `web/src/worker/session-analytics.ts`, `web/test/worker/session-analytics.test.ts`; modify `web/src/worker/session-object.ts`, `web/src/worker/index.ts` (`createSession`, `joinSession`), `web/src/worker/env.ts` (`ANALYTICS_FLUSH_MS?`).

**Produces:** `class SessionAnalytics { constructor(sql: SqlStorage, env: Env, waitUntil: (p: Promise<unknown>) => void); create(p: { options: string[]; appVersion?: string; country?: string }): void; started(): void; disconnected(): void; join(audienceId: string, context: RequestContext): void; reaction(audienceId: string, option: string): void; refused(): void; ended(reason: "host"|"expired"): void }`
**Changed:** `SessionObject.create` args gain `appVersion?`, `country?`; `join(audienceId: string, context: RequestContext)`. The Worker makes `audienceId` before calling `join`.

**Rules:**
- Own table `analytics (id TEXT, salt TEXT, created_at INTEGER, started_at INTEGER)`, one row, created only in `create()`. A session from before this deploy has **no table**: read inside `try/catch` as `live()` does, never create it on a read, and nothing is recorded. The row is created with or without a token. Every public method catches everything. `deleteAll` removes it.
- `participant` = first 16 hex characters of SHA-256(`salt|audienceId`) with `node:crypto` (synchronous).
- `started()` at each stream open: the first sets `started_at` and records `session_started`; later ones `session_reconnected`. `disconnected()` from `dropStream` when the last stream goes, not from `terminateAll`.
- One client per object, made at the first event: `createClient(env, { flushAt: 200, flushInterval: env.ANALYTICS_FLUSH_MS ?? 10000, maxQueueSize: 1000 })` and **no `waitUntil` option**: with it the library sends 50-500 ms after each event, about one request per vote (measured in the Worker runtime). Listen for `error` and log the number of events only. The library batches, retries, drops the oldest when full and leaves no timer when idle; we write no queue or retry code.
- At most 20 000 reactions are recorded per session; further ones are counted and sent as `reactions_dropped` on `session_ended`.
- `join` records nothing when less than a second of the session is left (the Worker then answers 404).
- `ended()` sets an in-memory `ended` flag synchronously before anything else (two `end()` calls can both reach `terminateAll`); `create()` resets the flag and any cached row. `ended()` records `session_ended` only if `started_at` is set, then `waitUntil(client.flush().catch(() => {}))`, which nothing waits for. Called from `terminateAll` **before its first `await`**: `host` when called from `end()`, `expired` from the alarm at the hard limit; the unactivated deadline records nothing. After it, the object records nothing for that session, and no row is recreated.
- `join` records only when the session exists; `reaction` only for a vote that returned `ok`, after `broadcast`; `refused()` counts a vote that returned `tooFast`, sent as `votes_refused` on `session_ended`.

- [ ] **Step 1: Failing tests** over HTTP with `helpers.ts`, `env.POSTHOG_TOKEN = "phc_test"`, a `fetch` spy collecting batches, a test override for the 10 s (`env.ANALYTICS_FLUSH_MS`). If the spy does not see the object's fetch, use Miniflare's `outboundService`. Tests: `a_session_from_start_to_end` (create with `["👍","Анна"]`; the API refuses ASCII options and lowercases the rest, stream, two joins, three votes, `DELETE` → one each of created/started/ended, two joins, three reactions, two distinct `participant`s, `emojis` `["👍","other"]`, neither `Анна` nor `анна` in any batch, `reason` `host`); `nothing_identifying_is_sent` (no batch body contains the session code, any audience id, the test IP or `анна`); `ending_twice_sends_one_ended` (concurrent `DELETE`s with a stream that is not read); `a_session_from_before_this_deploy` (drop the table, then stream, join, vote and `DELETE` work); `votes_spread_over_a_second_do_not_fetch_before_the_interval` (healthy PostHog); `a_fast_503_does_not_fetch_per_vote`; `reactions_are_capped`; `refused_votes_are_counted`; `ending_during_a_send_still_sends_ended` (hold the first fetch open, `DELETE` answers before it is released, then exactly one `session_ended` arrives); `a_reconnect_is_one_start` (close and reopen); `never_presented_has_no_ended`; `posthog_down_changes_nothing` (fetch never resolves: create, stream, vote, `DELETE` answer 200 and the stream gets `terminate`); `no_token_makes_no_client`; `no_row_is_recreated_after_the_end`.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** All of `test/worker` and typecheck pass. **Commit** `Analytics: session events`.

---

### Task 3a: Plain addresses (before Task 3)

**Files:** Create `web/src/client/router/forward-hash-link.ts`; modify `web/src/client/router/index.ts`, `web/src/client/main.ts`, `web/src/client/{App.vue,components/TopBar.vue,components/Faq.vue,components/FaqItem.vue,views/Terms.vue}`, `web/public/sitemap.xml`, `web/design/explainer/phone-shots.mjs`, `web/wrangler.jsonc`, `web/test/client/{router,direct-link}.test.ts`, `presenter/crates/plodo-core/src/app/{mod,strings,tests}.rs`, `presenter/crates/plodo-app/src/qr.rs` (tests), `presenter/crates/plodo-app/tests/flows.rs`, `docs/legal/EULA.md`, `docs/presenter/{RELEASING,STORE-LISTING}.md`, `docs/web/ARCHITECTURE.md`.

**Rules:**
- `createAppRouter` defaults to `createWebHistory()`. `forwardHashLink()` (exported, called from `main.ts` before the router is created): only when `location.hash` matches `^#/(?!/)`, `history.replaceState(null, "", location.hash.slice(1))`, inside `try/catch` (`/#//x` would otherwise throw and leave a blank page). A query before the `#` is kept when the hash has none of its own.
- **Backward compatible (owner, 2026-12-28): every old `#/` address keeps working during a transition period.** `#/start`, `#/start/CODE`, `#/session/CODE`, `#/privacy`, `#/terms`: from printed QR codes, slides, bookmarks and every installed app up to the release that changes its links. Besides the check at start, a `hashchange` listener does the same through `router.replace` (typing `/#/start/CODE` into a tab on the same path reloads nothing). The forwarding stays until the owner removes it: say so in `docs/web/ARCHITECTURE.md`, with that no date is set and it must not go while released apps still make `#/` links.
- No `href="#/…"` remains. Links that stay in the tab use `RouterLink`; the footer links that open a new tab keep `target="_blank"`. The `scrollTo` links keep `@click.prevent` with `href="/start"`. The FAQ answers are HTML strings (`v-html`), so `FaqItem.vue`'s `onLinkClick` sends plain left clicks on links starting with `/` through `router.push`, leaving modified clicks and `data-scroll` links alone. Comments about `#id` colliding with the hash router are updated.
- `router.afterEach` sets the canonical link to `{origin}/privacy` or `{origin}/terms` on those pages and leaves it `/` elsewhere, so codes are never indexed as pages. `sitemap.xml` lists `/`, `/privacy`, `/terms`.
- `run_worker_first` (top level) gains `"/", "/privacy", "/terms", "/start", "/start/*", "/session", "/session/*"`.
- Presenter: the join link is `{site}/start/{id}`; `SETUP_TERMS_URL` and `SETTINGS_PRIVACY_URL` lose the `#/`. Docs likewise.
- **Order:** the site is in production before an app build with the new address is released (the old site ignores the path).

- [ ] **Step 1: Failing tests:** `an_old_hash_link_is_forwarded` (`/#/start/ABC-DEF`: one join request for `ABC-DEF`, ending on `/session/ABC-DEF`); `every_old_address_is_forwarded` (each of the five, to its plain form, the code unchanged); `an_old_link_typed_into_an_open_tab_is_forwarded` (`hashchange`, from `/start` and from `/privacy`); `a_query_before_the_hash_is_kept`; `a_malformed_hash_is_ignored` (`/#//x`, nothing thrown); `direct-link.test.ts` expects `/start`, `/privacy`, `/terms`; the join URL tests in `plodo-core` and `flows.rs` expect `/start/{id}`.
- [ ] **Step 2:** They fail. **Step 3: Implement.** **Step 4:** `npm run test:client`, typecheck, `cargo test -p plodo-core`, `cargo test -p plodo-app`, `cargo fmt`. `git grep -nE "(io|site\}|\{\}|5173)?/?#/(start|session|privacy|terms)" -- web presenter docs ':!docs/superpowers'` shows only the forwarding code and its tests.
- [ ] **Step 5:** `npm run dev`: join a session by `/start/CODE`, reload `/session/CODE`, follow an old `#/` link, use every footer and top bar link. **Commit** `Site: plain addresses`.

---

### Task 3: Site events

**Files:** Create `web/src/worker/site-events.ts`, `web/test/worker/site-events.test.ts`, extend `web/test/client/download-buttons.test.ts`; modify `web/src/worker/index.ts` (`route`), `web/wrangler.jsonc`, `.github/workflows/web-deploy.yml`, `web/src/client/components/DownloadButtons.vue`, `web/vite.config.ts` only if `/go` is not reached in `npm run dev`.

**Produces:** `track(env, ctx, name, properties): void` (random distinct id per call); `trackVisitor(env, ctx, request, name, page, properties): void` (cookieless); `goTo(target: "macos"|"windows", request, env, ctx): Promise<Response>`.

**Rules:**
- `run_worker_first` top level also gains `"/go/*"` (the page paths are added by Task 3a; staging already runs first).
- Pages: a `GET` whose `Accept` includes `text/html`. `/`, `/start` (`home`), `/privacy`, `/terms` → `$pageview` with `trackVisitor`. `/start/` plus exactly one segment (`join`), `/session` and `/session/` plus one segment (`session`) → `page_load` with `track`, properties `page` and `requestContext` without `referrer_host` and `utm_*`; the segment is never read or logged. The asset response is returned unchanged.
- `trackVisitor`: distinct id `$posthog_cookieless`, `$cookieless_mode: true`, `$ip` = `CF-Connecting-IP`, `$raw_user_agent`, `$host: "www.plodo.io"`, `$current_url` and `$pathname` **built from the page type** (`https://www.plodo.io/`, `/privacy`, `/terms`), `$referring_domain` and `$referrer` (`https://<referrer_host>/`) only for an external referrer, `utm_*`, `$geoip_country_code`, `$browser`, `$os`, `$device_type` from `requestContext`. Without an IP or user agent, nothing is sent.
- `GET /go/macos|windows`: the matching `path` from `appLatest`'s answer, `302` with `cache-control: no-store`; if unavailable, `302` to `https://github.com/${RELEASE_REPO}/releases`. Records `download_click` with `trackVisitor` (page `home`, plus `target`), so that PostHog can join it to that visitor's page view. Other `/go/` paths are 404.
- `video_played` (`trackVisitor`, page `home`): a `GET` under `/media/` ending `.mp4` whose `Range` is exactly `bytes=0-` or `bytes=0-1`.
- `join_failed` (`country`, `device`): when `joinSession` answers 404, inside the miss limit; never for 429. `session_create_refused` (`app_version`, `country`): when create answers 400. Both with `track`.
- `latest_requested`: `from` = `site` if the request has `Origin` or `Sec-Fetch-Mode`, else `app` with a valid `X-App-Version`, else `other` (the deploy's curl).
- The download buttons link to `/go/macos` and `/go/windows`; their order and text are unchanged.
- A config test asserts the page paths and `"/go/*"` are in `run_worker_first` (the Worker tests bypass the asset router, so nothing else would notice), and the QA and production smoke tests in `web-deploy.yml` check that `/go/macos` answers 302.

- [ ] **Step 1: Failing tests:** `a_page_load_is_recorded_once` (and not for `/favicon.ico` or `Accept: image/*`); `each_path_gets_its_page`; `only_the_three_pages_and_downloads_carry_ip_and_agent` (join and session pages, `join_failed`, `latest_requested` and every session event have neither); `join_failed_has_no_code`; and no batch for `/start/ABC-DEF` or `/session/ABC-DEF` contains `ABC-DEF`; `the_query_string_is_not_sent` (only listed `utm_*`); `go_redirects_to_the_release` and `go_falls_back_to_releases`; `video_start_is_recorded_once_per_play` (`bytes=0-` yes, `bytes=100-` no); `latest_from_app_site_and_other`; `no_token_no_fetch`. Client test: the buttons' `href`s.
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
- Sending: one plain `fetch` per job, `POST {POSTHOG_HOST}/batch/` with `{ api_key, batch }` (not the library, which reports a refused send only through an event listener, not to the caller; re-sent events with the same uuid were not counted twice on this endpoint). A non-2xx answer is a failure.
- Both jobs always run; after both, any failure (a refused query, a source error, a refused send) is logged with `console.error` and rethrown.

- [ ] **Step 1: Failing tests** with a fake fetcher and binding: asset names in `docs/presenter/RELEASING.md` map as above; the same run twice gives identical uuids and timestamps; a GitHub 403 still sends metrics and rejects; a rejected query still sends the rest and rejects; no query text contains `clientIP`, `userAgent`, `Referer`, `Country`, `logs.` or `rum`, or groups by path; `the_config_exposes_nothing` (no `routes`, `workers_dev` and `preview_urls` false).
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** Tests and typecheck pass. **Commit** `Analytics: nightly downloads and Cloudflare figures`.
- [ ] **Step 5 (owner):** Once by hand: `wrangler dev --test-scheduled --config <copy>` where the copy has `"remote": true` on `analytics` and `.dev.vars` next to it holds the test project's token (reads the account, writes to PostHog); `curl "http://localhost:8787/__scheduled"`; every metric appears in PostHog.

---

### Task 5: Say what we do

**Files:** Modify `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue`, `docs/web/{ARCHITECTURE,SECURITY,STATUS}.md`, `docs/presenter/STORE-LISTING.md`; create `docs/web/ANALYTICS.md`.

- [ ] **Step 1: Privacy policy copy (exact).**
  - "In short": `There are no accounts and no advertising. We record how plodo is used, without names, and no identifier that follows you beyond one session or one day. We do not sell data.`
  - Reactions item: `<strong>Reactions.</strong> They are passed on to the presenter's screen. We also record that a reaction was sent, which one and when, with a random number that tells participants apart within that session only.`
  - New section `Usage statistics`: `To see whether plodo is useful and how to improve it, our server records events: a session created, started, disconnected, reconnected and ended; a join, or an attempt with a code that does not exist; a session our server refused to create; a reaction, and how many were refused for coming too fast; a page load and which kind of page it was (the front page, a join link, a session, the privacy policy or the terms), a click on a download button, a play of the video, and a request for the latest version. Depending on the event it records the time, the country, the kind of device, operating system and browser, the language, the site you came from, campaign tags in the link, the app's version, the reactions a presenter offered, and how long a session lasted and how it ended. A random number links the events of one session, and another tells its participants apart. These records do not contain your IP address, your browser's full description, session codes or anything you type. A join link from an older version of the app opens the front page first and is counted as a visit to it. To count visitors to the front, privacy and terms pages, their download clicks and video plays, our server also passes your IP address and browser description to PostHog, which turns them, with a key that changes every day, into an anonymous number and does not keep them. We set no cookie, and the number cannot follow you to another day. The one thing added for this is that a download button passes through our server on its way to the file. We also read download figures from GitHub and daily request and error counts from Cloudflare.`
  - `The records are processed for us by PostHog and stored in the EU (Germany) for one year. Our legal basis is our legitimate interest in knowing whether and how the service is used (GDPR article 6(1)(f)). <strong>You may object</strong> by writing to us. The records contain nothing that directly identifies you, so we normally cannot tell which are yours.`
  - Add PostHog wherever the policy lists who processes data, including the section on processing outside the EU.
- [ ] **Step 2: FAQ copy (exact):** `There are no accounts. The service passes each reaction on to the presenter's app and records how plodo is used, without names. The <a href='/privacy'>privacy policy</a> has the details.`
- [ ] **Step 3: `ANALYTICS.md`:** the event table (from the catalogue), never-sent list, the visitor counting, the legitimate-interest assessment (purpose, necessity, balance, safeguards, residual risk in the spec's words), limits of the numbers, how to stop collection (`wrangler secret delete POSTHOG_TOKEN --name plodo-web` and the same for `plodo-collector`; this deploys, so not during an announced talk); filter `session_created` on `app_version` being set and `download_click` on `device` not being `bot`, because the deploy smoke tests create a session and click a download.
- [ ] **Step 4:** `ARCHITECTURE.md`: the collector, PostHog, the cost. `SECURITY.md`: threats (token leak allows junk events only; the binding reads the whole account; floods use up the event quota; CI token scope), **remove the Bot Fight Mode advice** there and in `STATUS.md` (it injects a script and may block the app's API calls), and limit the zone rate rule to `POST /v1/sessions` (a venue shares one address). `STORE-LISTING.md`: `reactions are not stored` → `reactions are recorded without names`; App Privacy adds Coarse Location; marked "owner enters before release".
- [ ] **Step 5:** `npm run test:client` and typecheck pass. **Commit** `Privacy: say what is recorded`.

---

### Task 6: Set-up, CI and release

**Files:** Modify `.github/workflows/{web-ci,web-deploy}.yml`, `docs/web/ANALYTICS.md`.

- [ ] **Step 1 (owner):** PostHog's free plan allows **one project**: do Step 6's test in the existing test project, then delete it and create the production project (new token). PostHog: EU project with IP discard on, GeoIP off and **cookieless tracking on** (Settings → Web analytics); no payment card, or a billing limit of 0; sign the processing agreement; two-factor sign-in.
- [ ] **Step 2 (owner):** Deploy `plodo-collector` by hand once (a CI token may be refused when creating a Worker), with an uncommitted config copy whose crons are empty. Set its `GITHUB_TOKEN` if wanted.
- [ ] **Step 3: Workflow.** In `web-ci.yml` add `wrangler deploy --dry-run --config collector/wrangler.json`, so a broken collector fails on the pull request. In `web-deploy.yml`, after "Smoke test production": `jq -e` checks of `collector/wrangler.json` (name, no `routes`, `workers_dev` and `preview_urls` false), then `wrangler deploy --config collector/wrangler.json`. actionlint and shellcheck as in `CLAUDE.md`. **Commit** `CI: deploy the collector`.
- [ ] **Step 4:** Independent review of the branch by a fresh agent (release-process change).
- [ ] **Step 5 (owner):** Open the pull request and merge. The workflow deploys QA; **leave production waiting for approval**.
- [ ] **Step 6 (owner):** First send from a real Worker: `npx wrangler secret put POSTHOG_TOKEN --name plodo-web-staging` with the **test** project's token, run one session, check the events, `npx wrangler secret delete POSTHOG_TOKEN --name plodo-web-staging`. Approve production only if the events arrived. Then delete the test project and the personal API key, create the production project and repeat Step 1's settings. The policy is now live and nothing is sent yet.
- [ ] **Step 6a (owner):** The merge also offers an app release (`presenter.yml`). **Do not approve `presenter-release` or the store jobs until production serves the new site and a `/start/CODE` link has joined a session there.** Once such an app is out, do not roll the site back to before Task 3a: its join links would break.
- [ ] **Step 7 (owner):** Before collection: App Privacy answers (adds Coarse Location) and the store description.
- [ ] **Step 8 (owner):** Start collection, not during an announced talk (setting a secret deploys): `npx wrangler secret put POSTHOG_TOKEN --name plodo-web` and `--name plodo-collector`. Backfill once: `npx wrangler deploy --config collector/wrangler.json --var DAYS:29`, wait for one nightly run, then deploy again without `--var`.
- [ ] **Step 9 (owner):** Run one session in production; its events appear in PostHog within a few minutes, with no `$ip` or `$raw_user_agent` values, and the front page view appears in PostHog's Web analytics. Build the dashboard. Remove the GitHub source (it imports commits and issues, which nothing uses).
- [ ] **Step 10 (owner):** The monitors and Bot Fight Mode off (`2026-12-27-cloudflare-products.md`), Network Error Logging off, the zone rate rule, a budget alert.
