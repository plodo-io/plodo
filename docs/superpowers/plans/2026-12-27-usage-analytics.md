> **Superseded (2026-12-27):** the design now sends events to PostHog. Do not build from this plan; it is rewritten once the design is approved.

# Usage Analytics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Daily, anonymous usage totals for plodo, kept in D1 and shown on an owner-only page at `stats.plodo.io`, with nothing new sent by the app or the site.

**Architecture:** The Worker and the session Durable Object add facts they already handle to daily totals in D1. A second Worker, `plodo-stats`, behind Cloudflare Access, shows them and, by cron, adds GitHub's download figures and a copy of Cloudflare's traffic and Worker metrics.

**Tech Stack:** Cloudflare Workers, Durable Objects (SQLite), D1, Access, Analytics SQL binding, Cron Triggers, Vitest with `@cloudflare/vitest-plugin`.

**Spec:** `docs/superpowers/specs/2026-12-27-usage-analytics-design.md`

**Where:** worktree `.claude/worktrees/usage-analytics`, branch `usage-analytics`. Rebase on `master` before Task 6 (PR #109 is merged). Steps marked **(owner)** change the Cloudflare account or the stores: ask first.

## Global Constraints
- No change under `presenter/`. No new request, header, cookie or storage in `web/src/client`. `X-App-Version` is not read.
- Never write a session code, IP address, user agent, audience id, session id or free-text option to D1 or a log.
- `STATS_COUNTRY` is unset (off) in every environment.
- Counting never fails, delays or changes a response: writes run in `waitUntil`, never throw, and a missing binding is a no-op.
- The vote path stays synchronous and O(1): no storage or D1 write per vote or per join. A session writes running counts to D1 at most once a minute.
- `DELETE` still has `terminate` on every open stream before it answers, and never waits for D1.
- The eight known reactions: 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎. Anything else is `other`.
- Days are UTC `YYYY-MM-DD`.
- `plodo-stats` has no static assets, no JavaScript in its page, `workers_dev` and `preview_urls` false, and answers 403 unless Access ran for it and for the owner.
- CI tokens get no D1 or analytics permission.
- From Cloudflare's analytics only counts by fixed host, status and day: never IP, user agent, referrer, country or a list of paths, and never a `logs.` or `rum` dataset.
- Local checks only, per `CLAUDE.md`: `npm run typecheck` and the test files touched, from `web/`.

## Review Focus
1. The host ends a session twice, `DELETE` races the alarm, or the object is evicted after an idle end: one `session_ended` (Task 2).
2. D1 is down, slow or unbound: sessions, votes and `DELETE` behave as before (Tasks 1, 2).
3. The presenter's Wi-Fi drops and it reconnects: one `session_started`, a `reconnect`, no `session_ended` (Task 2).
4. Someone rotates audience ids or offers a name as a custom option: the tally is bounded and stores `other` (Tasks 1, 2).
5. GitHub refuses or returns junk, or the cron runs twice: no counts lost or doubled (Task 3).
6. Access is missing or set up wrong: the stats Worker shows nothing (Task 5).

---

### Task 1: The counting core

**Files:**
- Create: `web/migrations/0001_stats.sql`, `web/src/worker/stats.ts`, `web/test/worker/apply-migrations.ts`, `web/test/worker/stats.test.ts`
- Modify: `web/src/worker/env.ts`, `web/wrangler.jsonc`, `web/vitest.config.ts`, `web/test/worker/types.d.ts`

**Interfaces (Produces):**
```ts
export type Count = [metric: string, dim: string, n: number];
export function dayOf(ms: number): string;
export function statements(env: Env, day: string, counts: Count[]): D1PreparedStatement[]; // [] without env.DB
export function record(env: Env, counts: Count[], now?: number): Promise<void>;            // D1 only; never throws
export function emojiDim(option: string): string;  // compare with U+FE0F removed; return the listed form, else "other"
export function cleanCountry(value: unknown): string; // /^[A-Z]{2}$/ or "T1", else "XX"
export function sizeBucket(n: number): string;
export function durationBucket(ms: number): string;
export function reactionBucket(n: number): string;
export function optionCountBucket(n: number): string;
```
`Env` gains `DB?: D1Database`, `STATS_COUNTRY?: string`, `IDLE_MINUTES?: string`.

- [ ] **Step 1: Migration**
```sql
CREATE TABLE daily (day TEXT NOT NULL, metric TEXT NOT NULL, dim TEXT NOT NULL DEFAULT '', value INTEGER NOT NULL, PRIMARY KEY (day, metric, dim));
CREATE TABLE asset_count (asset_id INTEGER PRIMARY KEY, total INTEGER NOT NULL);
CREATE TABLE state (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```
- [ ] **Step 2: Bindings.** `wrangler.jsonc`, top level: `"d1_databases": [{ "binding": "DB", "database_name": "plodo-stats", "database_id": "00000000-0000-0000-0000-000000000000", "migrations_dir": "migrations" }]`; under `env.staging` the same with `plodo-stats-staging`, id `…0001` (bindings are not inherited). Real ids arrive in Task 7.
- [ ] **Step 3: Test setup.** `vitest.config.ts`: `readD1Migrations(path.join(__dirname, "migrations"))` bound as `TEST_MIGRATIONS`, `setupFiles: ["./test/worker/apply-migrations.ts"]` calling `applyD1Migrations(env.DB, env.TEST_MIGRATIONS)`. Storage is isolated per file only, so every stats test deletes from the three tables in `beforeEach` and waits for rows with `vi.waitFor`.
- [ ] **Step 4: Failing tests** (`stats.test.ts`): two `record()` calls of `["join","",2]` leave one row of 4; `record()` resolves with no `DB` and with a `DB` whose `batch` rejects; `emojiDim("❤") === "❤️"`, `emojiDim("Анна") === "other"`; `cleanCountry("DK")`, `"T1"`, and `"XX"` for `"Denmark"` and `undefined`; bucket edges for every boundary in the spec's table.
- [ ] **Step 5:** `npx vitest run test/worker/stats.test.ts` fails.
- [ ] **Step 6: Implement.** `INSERT INTO daily (day, metric, dim, value) VALUES (?, ?, ?, ?) ON CONFLICT (day, metric, dim) DO UPDATE SET value = value + excluded.value`, sent with `env.DB.batch`; skip `n <= 0`.
- [ ] **Step 7:** Test file and typecheck pass. Commit `Stats: daily totals in D1`.

---

### Task 2: Counting sessions

**Files:**
- Create: `web/src/worker/tally.ts`, `web/test/worker/session-stats.test.ts`
- Modify: `web/src/worker/session-object.ts`, `web/src/worker/index.ts` (`sessionStream`; `POST` creates a session only when `url.pathname` is exactly `/v1/sessions`), `web/test/worker/contract-lifecycle.test.ts` (the alarm expectation after a cancelled stream, lines 67-82)

**Interfaces:**
- Consumes: Task 1.
- Produces in `tally.ts`: `class Tally { static load(sql: SqlStorage): Tally | null; static start(sql, at: number, options: number): Tally; join(): void; reaction(memberId: string, dim: string, at: number): void; seen(at: number): void; readonly finished: boolean; readonly lastSeen: number; get dirty(): boolean; takeDeltas(): Count[]; finish(reason: "host"|"idle"|"expired"): Count[]; persist(): void }`. One JSON row in the object's own table `tally`: startedAt, lastSeen, firstReactionAt, finished, people, joins, reactions. The row also holds `pending` (deltas not yet in D1) and `lastFlush`, which starts at 0. Member ids are held in memory only; at most 10 000, and above that no new person is counted.
- `sessionStream` forwards `x-plodo-country` (`request.cf?.country`) only when `STATS_COUNTRY === "on"`.

**Rules:**
- **Activation:** `Tally.start()` and `persist()` in the same turn as `activated = 1`; then `session_started`, `start_hour`, `option` (distinct), `option_count` (and `session_country`), sent with `ctx.waitUntil`. A later stream adds `reconnect` to the pending deltas.
- **No tally** (not yet activated, or activated before this deploy): nothing is counted, joins and reactions included.
- **One function sets the alarm** (`scheduleAlarm()`): the earliest of flush due (`lastFlush + 60 s`, only if `pending` is not empty), idle due (only if started and unfinished: `lastSeen + IDLE_MINUTES`, or `now + IDLE_MINUTES` with a stream open; `IDLE_MINUTES` defaults to 30), the unactivated deadline (only if never activated) and the hard limit. It is called at activation (replacing `setAlarm(s.expiresAt)` in `activate`), when the last stream drops, and at the end of `alarm()`.
- **alarm():** first flush what is pending, if due, in every state (before or after an idle finish). Then the existing due check stays: an unactivated session past `UNACTIVATED_MINUTES`, or any session past its hard limit, goes to `terminateAll`. Otherwise, if started and unfinished: streams open → `seen(now)` and `persist()`; no streams and `now - lastSeen >= IDLE_MINUTES` → finish `idle`, and the session is **not** deleted. Then `scheduleAlarm()`. This also covers a deploy or crash, where `dropStream` never runs.
- **Keeping deltas:** a delta arriving with no stream open starts a `setTimeout` of 5 s, only if none is running (a pending timer keeps the object from hibernating, which happens after 10 idle seconds and discards memory). It persists `pending` to the row and calls `scheduleAlarm()`. With a stream open the keepalive tick persists and flushes. **A stream drop always calls `persist()` and then `scheduleAlarm()`**, whether or not a D1 flush is due. `scheduleAlarm()` always sets the computed earliest time; the flush time is fixed at `lastFlush + 60 s`, so later votes cannot push it away.
- **Flush** is allowed only when `now - lastFlush >= 60 s` (keepalive tick, stream drop, `alarm()`): `takeDeltas()`, set `lastFlush`, `persist()`, then `record` via `waitUntil`, in that order, so a reload never sends a delta twice. Activation, `finish()` and `terminateAll` record at once, each only once per session. `lastSeen` is updated at each persist with a stream open and when a stream drops.
- **finish():** sets `finished`; take the deltas and `persist()` before anything is recorded; afterwards yields `[]` for session-level metrics (join deltas continue). Yields `session_ended`, `session_duration` (`lastSeen - startedAt`), `session_size`, `session_joins`, `session_real` (people ≥ 3), `participants`, `first_reaction` (only if there was one) and `session_reactions`; `reaction` deltas are flushed like joins.
- A never-activated session, and `end()` on a session that does not exist, yield nothing: junk that never connects costs no D1 write.
- **terminateAll:** if a stream is open call `seen(now)` first; then take the counts and set flags synchronously, send `terminate`, delete storage as today, **then** `ctx.waitUntil(record(...))`.
- **No work after the end:** before its first `await`, `terminateAll` takes the deltas, clears the 5 s timer and drops the in-memory tally; from then on joins and votes add nothing and start no timer. The timer callback does nothing without a tally. `persist()` never creates the table; only `Tally.start()` does.

- [ ] **Step 1: Failing tests** (`session-stats.test.ts`, over HTTP with the helpers in `contract-sse.test.ts`; `runDurableObjectAlarm`, `evictDurableObject`):
  - `counts_a_session_from_start_to_end`: options `["👍","Анна"]`, stream, three joins that each vote 👍 once, `DELETE` → `session_started` 1, `option/👍` 1, `option/other` 1, `option_count/2` 1, `join` 3, `session_ended/host` 1, `session_size/3-9` 1, `session_joins/3-9` 1, `session_real` 1, `participants` 3, one `first_reaction`, `reaction/👍` 3, `session_reactions/1-9` 1; every stored `dim` is in the allowed set of its metric (options are lowercased, so searching for `Анна` proves nothing), and no column contains the session code.
  - `ending_twice_counts_once`: two concurrent `DELETE`s → `session_ended` 1.
  - `a_reconnect_is_one_session`: open, close, open, run the alarm → `session_started` 1, `reconnect` 1, no `session_ended`.
  - `idle_session_is_summed_once_and_stays_alive`: small `IDLE_MINUTES`, close the stream, run the alarm → `session_ended/idle` 1, a join answers 200; evict the object, then `DELETE` → still one `session_ended`.
  - `the_idle_alarm_is_armed`: `state.storage.getAlarm()` is about `IDLE_MINUTES` ahead after activation and after the last stream drops (running an alarm in a test ignores its time, so assert the time).
  - `votes_without_a_stream_survive_eviction`: close the stream, vote, wait past the 5 s timer (shortened by a test setting), **evict, then** run the alarm: the reaction is in D1; the same again after an idle finish.
  - `a_session_writes_at_most_once_a_minute`: open, close and vote ten times within a minute → one write of running counts. Tests that need a second flush age `lastFlush` in the stored row.
  - `a_drop_keeps_the_last_votes`: flush once, vote with the stream open, close within the minute, evict, age `lastFlush`, run the alarm → the votes are in D1.
  - `a_late_timer_leaves_nothing_behind`: close the stream, vote, `DELETE` at once, wait past the shortened timer → the object has no tables, `getAlarm()` is null, and the reaction is in D1 once.
  - `create_with_a_trailing_slash_is_404`: `POST /v1/sessions/` creates nothing.
  - `never_connected_counts_nothing`: a join, then `DELETE` and the unactivated alarm leave `daily` empty.
  - `the_member_set_is_bounded`: 10 001 distinct member ids into a `Tally` → people 10 000.
  - `a_database_that_never_answers_changes_nothing`: `env.DB.batch` returns a promise that never resolves; create, stream, vote and `DELETE` answer 200 and the stream gets `terminate`.
- [ ] **Step 2:** The file fails.
- [ ] **Step 3: Implement** by the rules above.
- [ ] **Step 4:** All `test/worker` files and typecheck pass. In `contract-lifecycle.test.ts` the changed test asserts the session row survives the idle alarm and the alarm after it is the hard limit.
- [ ] **Step 5: Commit** `Stats: count sessions and joins in totals`.

---

### Task 3: The daily run

**Files:**
- Create: `web/src/stats/daily.ts`, `web/src/stats/env.ts`, `web/test/worker/daily.test.ts`

**Interfaces:**
- Consumes: `dayOf` from `src/worker/stats.ts`.
- Produces: `StatsEnv { DB: D1Database; RELEASE_REPO: string; GITHUB_TOKEN?: string; ACCESS_AUD?: string; OWNER_EMAIL?: string }`; `assetKind(name: string): string | null`; `snapshotDownloads(env: StatsEnv, now: number, fetcher?: typeof fetch): Promise<void>` (**throws** on a refused, unreadable or unrecognised answer and on a failed fetch, leaving the tables unchanged).

**Rules:**
- GitHub: `GET https://api.github.com/repos/${RELEASE_REPO}/releases?per_page=100`, `User-Agent: plodo-web`, `Accept: application/vnd.github+json`, `Authorization: Bearer ${GITHUB_TOKEN}` when set. `.dmg` → `macos_dmg`, `-setup.exe` → `windows_setup`, `.app.zip` → `macos_update`, `windows….zip` → `windows_zip` (metric `download`, and `download_version` with the release tag), `latest.json` → `update_check`, else ignored. An answer with no recognised file (`[]` included) changes nothing, the baseline included, and throws.
- The delta is computed **inside** the one `env.DB.batch`, so two runs cannot both add it. Per asset, in this order: `INSERT INTO daily (...) SELECT ?day, ?metric, ?dim, MAX(?total - COALESCE((SELECT total FROM asset_count WHERE asset_id = ?id), 0), 0) WHERE EXISTS (SELECT 1 FROM state WHERE key = 'downloads_baseline') AND <delta> > 0 ON CONFLICT ... DO UPDATE ...`, then upsert `asset_count`. Last statement: `INSERT OR IGNORE INTO state VALUES ('downloads_baseline', ?day)`. So the first good run stores the baseline and counts nothing; a new asset later counts in full.
- Totals are booked on `dayOf(now - 3_600_000)`.

- [ ] **Step 1: Failing tests** with a fake fetcher and `env.DB`: `assetKind` for the names in `docs/presenter/RELEASING.md`, `downloads.json` → null; first run stores totals and counts nothing; `.dmg` 1 → 4 gives `download/macos_dmg` 3 and `download_version/v2.0.12` 3 on the previous day; two runs with the same figures at once add it once; a new release's asset with 2 counts 2; a 403, a non-array body, `[]` and a thrown fetch reject, leave the tables unchanged and the next good run counts the difference once.
- [ ] **Step 2:** `npx vitest run test/worker/daily.test.ts` fails.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Test file and typecheck pass. **Commit** `Stats: daily download figures`.

---

### Task 4: Cloudflare's own metrics

**Files:** Create `web/src/stats/metrics.ts`, `web/test/worker/metrics.test.ts`; modify `web/src/stats/env.ts`

**Interfaces:** `StatsEnv` gains `ANALYTICS_SQL?: { query<T>(q: { query: string; params?: Record<string, string> }): Promise<{ data: T[]; rows: number }> }`; `collectMetrics(env: StatsEnv, now: number): Promise<void>` (runs every query, then throws if any failed).

**Rules:**
- Metrics and dims as in the spec's "Cloudflare metrics" table. Columns (seen on the account): `timestamp`, `clientRequestHttpHost`, `clientRequestPath`, `edgeResponseStatus`, `requestSource`; `scriptName`, `status`.
- Each query groups by `toStartOfInterval(timestamp, INTERVAL '1' DAY)`, selected `AS day` but repeated in full in `GROUP BY` (grouping by an alias failed on the account; no `ORDER BY`), with `timestamp >= $start AND timestamp < $end`: start = 00:00 UTC 29 days before today, end = 00:00 today. HTTP queries add `requestSource = 'eyeball'` and the fixed host list; Worker and object queries `scriptName = 'plodo-web'`. No account or zone predicate (the binding adds it).
- A dim is built only from a listed host, a numeric status, or a status matching `^[A-Za-z]+$`; other rows are dropped.
- For each query that succeeds with at least one row: in one `batch`, delete that metric's rows for the 29 days and insert the new ones (sampled answers differ between runs, so an upsert would mix them). A failed or empty answer leaves the metric as it was; the others still run.

- [ ] **Step 1: Failing tests** with a fake binding: rows become the metrics and dims of the table; running twice with the same answer gives the same values; a dim missing from the second answer is gone; an empty answer keeps the old rows; a rejected query leaves old rows and stores the rest; an unlisted host or a status like `<x>` is dropped; no query text contains `clientIP`, `userAgent`, `Referer`, `Country`, `logs.` or `rum`, or groups by path.
- [ ] **Step 2:** The file fails. **Step 3: Implement.** **Step 4:** Tests and typecheck pass.
- [ ] **Step 5:** Run `collectMetrics` once by hand with `wrangler dev` on a config copy with `"analytics": { "binding": "ANALYTICS_SQL", "remote": true }` and local D1 (reads the real account, writes locally); every metric has rows.
- [ ] **Step 6: Commit** `Stats: copy Cloudflare's traffic and Worker figures`.

---

### Task 5: The stats Worker and its page

**Files:**
- Create: `web/src/stats/index.ts`, `web/src/stats/page.ts`, `web/stats/wrangler.json`, `web/test/worker/stats-page.test.ts`

**Interfaces:**
- Consumes: `StatsEnv`, `snapshotDownloads`, `collectMetrics`.
- Produces: default export `{ fetch(request, env: StatsEnv, ctx), scheduled(controller, env: StatsEnv, ctx) }`; `render(rows: Row[], range: 7 | 30 | 365, days: string[], lastRuns: { downloads?: string; metrics?: string }, now: number): Promise<Response>` with `Row = { day: string; metric: string; dim: string; value: number }`.

**Config** (`stats/wrangler.json`, no comments so CI can read it with `jq`): name `plodo-stats`, `main` `../src/stats/index.ts`, `compatibility_date` `2026-12-01`, `workers_dev` false, `preview_urls` false, route `stats.plodo.io` (`custom_domain`), D1 `DB` = `plodo-stats` (same id as production), `vars.RELEASE_REPO` `plodo-io/plodo`, `triggers.crons` `["5,25,45 0 * * *"]` (three tries; repeats are harmless), `analytics` `{ "binding": "ANALYTICS_SQL" }`, `observability` `{ "enabled": true, "logs": { "invocation_logs": false }, "issues": { "enabled": true } }`. No `assets`, no `access` block (local tries use an uncommitted copy with `access.dev`).

**Gate, first thing in `fetch`:** `ctx.access` exists; `env.ACCESS_AUD` set and equal to `ctx.access.aud`; `env.OWNER_EMAIL` set and equal, ignoring case, to `(await ctx.access.getIdentity())?.email`. Otherwise 403 with an empty body. Then: not GET → 405; path not `/` → 404. `days` is `7`, `30` (default) or `365`; anything else is 30.

**Page:** server-rendered HTML in the colours of `CLAUDE.md`'s table (light and dark by `prefers-color-scheme`), one `<style>` block, bars as inline SVG (no `style` attributes). Four numbers (sessions, real sessions, participants, downloads), sessions per day, then tables for reactions, offered options, audience size, joins per session, session length, time to first reaction, reactions per session, how sessions ended, reconnects, start hour, downloads by file and version, update checks, and a "Traffic (Cloudflare, estimates)" group: front page loads per day and tables of requests, errors, Worker outcomes and session calls. Two constant SELECTs: `SELECT day, metric, dim, value FROM daily WHERE day >= ?1` and `SELECT key, value FROM state WHERE key IN ('ok_downloads','ok_metrics')`. A job with no row yet (the state right after the hand deploy) shows "not run yet", without a warning.

**Headers:** `content-security-policy: default-src 'none'; style-src 'sha256-<hash of the style block>'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`, `cache-control: private, no-store`, `x-content-type-options: nosniff`, `referrer-policy: no-referrer`, `x-robots-tag: noindex`, `strict-transport-security: max-age=31536000`.

- [ ] **Step 1: Failing tests** (call `fetch` directly with a fake `ctx.access`): `no_access_is_403`, `wrong_aud_is_403`, `wrong_or_missing_email_is_403`, `unset_secrets_are_403` (none of these reads the database: `env.DB` is a proxy that throws); `the_owner_gets_the_page` (200, the headers above, seeded totals shown, an older row left out of 7 days); `stored_markup_is_escaped` (a dim of `<script>` appears only as text); `post_is_405`, `other_path_is_404`, `junk_days_is_30`; `a_failed_job_fails_the_run` (a refused GitHub answer: `ok_downloads` unchanged, metrics still collected, the scheduled promise rejects); `an_old_run_is_flagged`; `the_config_cannot_expose_the_page` (reads `stats/wrangler.json`: `workers_dev` and `preview_urls` false, no `assets`, no `access`, invocation logs off).
- [ ] **Step 2:** The file fails.
- [ ] **Step 3: Implement.** `scheduled` runs `snapshotDownloads` and `collectMetrics` in `ctx.waitUntil`, each on its own so one failing does not stop the other. Each job that succeeds upserts `state` (`ok_downloads`, `ok_metrics`, value = ISO time); a failed or refused job is logged with `console.error` and, after both have finished, rethrown so the run counts as failed. `snapshotDownloads` therefore throws on a refused or junk answer (its tables stay unchanged). The page shows each job's last successful run, and says so when it is over 36 hours old.
- [ ] **Step 4:** Tests and typecheck pass. Try it with `npx wrangler dev --config` on a copy of the config with `access.dev`, seeded local D1, and look at it light and dark at phone and desktop width.
- [ ] **Step 5: Commit** `Stats: the owner's page`.

---

### Task 6: Say what we do

Rebase on `master` with PR #109 first.

**Files:**
- Modify: `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue:42`, `docs/web/ARCHITECTURE.md`, `docs/web/SECURITY.md`, `docs/web/STATUS.md`, `docs/presenter/STORE-LISTING.md`
- Create: `docs/web/ANALYTICS.md`

- [ ] **Step 1: Privacy policy copy (exact).**
  - "In short": `There are no accounts and no advertising, and nothing that follows you around. We count how plodo is used, in daily totals without identifiers. We do not ask for your name or email address, and we do not sell data.`
  - Replace the Reactions item with: `<strong>Reactions.</strong> They are passed on to the presenter's screen. We count how many of each kind are sent; we do not store who sent them or who is in the audience.`
  - New section `Usage counts` after that list: `To see whether plodo is useful, our server keeps daily totals of what passes through it: sessions started and how they ended, roughly how long they lasted, when in the day they started, which reactions were offered and sent, how often the join link or code was used and roughly how many of those reacted, how long it took until the first reaction, and how often the presenter's app reconnected. The totals hold no IP addresses, session codes or identifiers, so they do not show who you are. The app and the site send nothing extra for this. We also read GitHub's download figures for the app. We also keep daily counts of page loads, requests and errors from Cloudflare, which hosts plodo. Our legal basis is our legitimate interest in knowing whether and how the service is used (GDPR article 6(1)(f)). The totals are kept in a database in the EU.`
  - Directly after it, as its own paragraph: `<strong>You may object</strong> to this use by writing to us. The totals already made hold nothing that shows which part came from you.`
- [ ] **Step 2: FAQ copy (exact):** `There are no accounts and no tracking. The service passes each reaction on to the presenter's app. It counts reactions and other use in daily totals, but does not store who sent them or who is in the audience. The <a href='#/privacy'>privacy policy</a> has the details.`
- [ ] **Step 3: `ANALYTICS.md`:** the spec's metric table, "never collected" and "reading the numbers"; the Cloudflare metrics table and what is never read; the legitimate-interest assessment (purpose, necessity, balance, safeguards, residual risk in the spec's words); how to turn on country and what must happen first (the owner's yes, Coarse Location declared, policy wording); where to look (`stats.plodo.io`, and for QA or anything else the D1 console); how to apply a migration by hand.
- [ ] **Step 4:** `ARCHITECTURE.md`: D1, the second Worker, the cron, the cost. `SECURITY.md`: the spec's threat table and accepted risks; replace the zone rule advice with the Free-plan rule on `POST /v1/sessions` only; **remove the Bot Fight Mode advice** from `SECURITY.md` and `STATUS.md`, saying why; the audience is still not stored. `STATUS.md`: what is unverified. `STORE-LISTING.md`: replace #109's "The privacy policy does not mention analytics yet" with a pointer to the policy, and in the description text replace `reactions are not stored` with `reactions are only counted in totals`, marked "to be entered in the stores by the owner before public release".
- [ ] **Step 5:** `npm run test:client` and typecheck pass. **Commit** `Privacy: say what is counted`.

---

### Task 7: Set-up, CI and release

**Files:** Modify `web/wrangler.jsonc`, `web/stats/wrangler.json` (real ids), `.github/workflows/web-deploy.yml`, `docs/web/ANALYTICS.md`

**Order matters: the stats Worker is created and locked by hand before CI ever deploys it** (a token with Workers editing rights may not create a Worker).

- [ ] **Step 1 (owner):** Check on the account: the Workers plan is **Paid** (stop if not: on Free, counting can help stop sessions), and Zero Trust is on (or turn it on, its Free plan).
- [ ] **Step 2 (owner):** `npx wrangler d1 create plodo-stats --jurisdiction eu` and `… plodo-stats-staging --jurisdiction eu`; put the ids in the two configs; `npx wrangler d1 migrations apply DB --remote` and the same with `--env staging`.
- [ ] **Step 3 (owner):** From the branch, with `wrangler login`: `npx wrangler deploy` with an **uncommitted copy** of `stats/wrangler.json` whose `triggers.crons` is empty, so nothing is collected before the policy is live. It answers 403 to everyone. The CI deploy in production turns the cron on.
- [ ] **Step 4 (owner):** Zero Trust → Access → Policies: a reusable policy that allows only the owner's address. Workers & Pages → `plodo-stats` → Access → all traffic, that policy, session 24 h (or through the Cloudflare plugin, with approval). `npx wrangler secret put ACCESS_AUD --config stats/wrangler.json`, `… OWNER_EMAIL …`, and `… GITHUB_TOKEN …` (fine-grained, public read only).
- [ ] **Step 5:** Signed out, `curl -sI https://stats.plodo.io/` gives the Access redirect; signed in, the owner sees the page; another address is refused.
- [ ] **Step 6 (owner):** Per-Worker account API tokens: the `qa` environment's with edit rights on `plodo-web-staging` only, `production`'s on `plodo-web` and `plodo-stats`, both with Workers Routes on the zone. If a deploy is refused, keep the old token and write that down in `SECURITY.md`.
- [ ] **Step 7: Workflow.** In jobs `qa` and `production` extend the `jq -e` check to require exactly one D1 binding `DB` with that environment's `database_name` and `database_id`, and no `STATS_COUNTRY` in `.vars`. In `production`, **after "Smoke test production"**: a `jq -e` check of `stats/wrangler.json` (name, the one route, `workers_dev` and `preview_urls` false, no `assets`), then `./node_modules/.bin/wrangler deploy --config stats/wrangler.json` with the same two secrets, then `curl` that `stats.plodo.io` does not answer 200. Update the header comment.
- [ ] **Step 8:** With `.wrangler/deploy/config.json` present after `npm run build`, `npx wrangler deploy --dry-run --config stats/wrangler.json` names `plodo-stats` and only its bindings; actionlint and shellcheck as in `CLAUDE.md`. **Commit** `CI: deploy the stats Worker`.
- [ ] **Step 9:** Independent review of the whole branch by a fresh agent (a release-process change, per `CLAUDE.md`).
- [ ] **Step 10 (owner):** Open the pull request and merge. Before approving production, run one session against QA and see it with `npx wrangler d1 execute DB --remote --env staging --command "SELECT * FROM daily"`.
- [ ] **Step 11 (owner):** Approve production; the next morning the page shows downloads, traffic and sessions.
- [ ] **Step 12 (owner):** One zone rate limiting rule, path `/v1/sessions` or `/v1/sessions/`, 10 requests per 10 s per IP; a budget alert; two-factor sign-in on the account; the three monitors in `2026-12-27-cloudflare-products.md`. **Leave Bot Fight Mode off** (and check it is off). **Turn Network Error Logging off** for the zone (before public release it is either off or named in the privacy policy).
- [ ] **Step 13 (owner):** Before the app is released to the public: enter the new description sentence in App Store Connect and the Microsoft Store listing.
