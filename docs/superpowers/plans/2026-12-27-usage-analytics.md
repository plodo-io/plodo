# Usage Analytics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Daily, anonymous usage totals for plodo, charted in the Cloudflare dashboard and kept in D1, with nothing new sent by the app or the site.

**Architecture:** The Worker and the session Durable Object add facts they already handle to daily totals in D1. A daily cron adds GitHub download figures and copies the finished day from D1 into Workers Analytics Engine for the dashboard.

**Tech Stack:** Cloudflare Workers, Durable Objects (SQLite), D1, Workers Analytics Engine, Cron Triggers, Vitest with `@cloudflare/vitest-plugin`.

**Spec:** `docs/superpowers/specs/2026-12-27-usage-analytics-design.md`

**Where:** worktree `.claude/worktrees/usage-analytics`, branch `usage-analytics`. Rebase on `master` after PR #109 merges and before Task 4.

## Global Constraints
- No change under `presenter/`. No new request, header, cookie or storage in `web/src/client`. `X-App-Version` is not read.
- Never write a session code, IP address, user agent, audience id, session id or free-text option to D1, Analytics Engine or a log.
- `STATS_COUNTRY` is unset (off) in every environment.
- Counting never fails, delays or changes a response: writes run in `waitUntil`, never throw, and a missing binding is a no-op.
- The vote path stays synchronous and O(1): no storage write per vote or per join.
- `DELETE` still has `terminate` on every open stream before it answers, and never waits for D1.
- The eight known reactions: 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎. Anything else is `other`.
- Days are UTC `YYYY-MM-DD`.
- Local checks only, per `CLAUDE.md`: `npm run typecheck` and the test files touched, from `web/`.

## Review Focus
1. The host ends a session twice, `DELETE` races the alarm, or the object is evicted after an idle end: one `session_ended` (Task 2).
2. D1 is down, slow or unbound: sessions, votes and `DELETE` behave as before (Tasks 1, 2).
3. The presenter's Wi-Fi drops and it reconnects: one `session_started`, a `reconnect`, no `session_ended` (Task 2).
4. Someone rotates audience ids or offers a name as a custom option: the tally is bounded and stores `other` (Tasks 1, 2).
5. GitHub refuses or returns junk, or the cron runs twice: no counts lost or doubled (Task 3).

---

### Task 0: Can the dashboard show it?

Nothing is built until this passes. Each step marked **(owner)** changes the Cloudflare or GitHub account: ask first.

**Files:** a throwaway Worker in the scratchpad (never committed).

- [ ] **Step 1 (owner):** Deploy a Worker `plodo-stats-probe` with `"workers_dev": true` and an Analytics Engine binding to dataset `plodo_probe`; its fetch handler writes points `{ indexes:["session_started"], blobs:["session_started","",day], doubles:[n] }` for each of the last 90 days. Call it once. If the deploy fails with error 10089, enable Analytics Engine in the dashboard.
  Probe result (2026-12-27): 90 points sharing one index came back as 10 days with a wrong total; one index per point gave all 90 and the exact total. `ORDER BY` on a column renamed with `AS` fails; leave grouped and sorted columns unrenamed.
- [ ] **Step 2 (owner):** Workers & Pages → `plodo-stats-probe` → Metrics → Edit → Add panel → Build panel:
```sql
SELECT blob3, SUM(double1) AS sessions FROM events.analyticsEngine.plodo_probe
WHERE blob1 = 'unique_index' AND timestamp >= NOW() - INTERVAL '7' DAY GROUP BY blob3 ORDER BY blob3
```
  (add `accountTag` if asked). Pass if: a panel charts 90 distinct `day` values, can be saved in a view, and the view opens on `plodo-web`. The points are all written today, so this works inside any time-range limit; also save a second panel with `INTERVAL '90' DAY` and record whether the dashboard accepts it or cuts it to the range picker, and whether the picker goes past 32 days.
- [ ] **Step 3 (owner):** Delete the probe Worker.
- [ ] **Step 4:** Tell the owner the result, including this limit: charts can show at most the last three months, and only as far back as the panel's time range allows (a day's point is stamped when it is copied). **If it fails or that is not enough, stop: approach C needs its own plan.**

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
`Env` gains `DB?: D1Database`, `STATS?: AnalyticsEngineDataset`, `STATS_COUNTRY?: string`, `IDLE_MINUTES?: string`, `GITHUB_TOKEN?: string`.

- [ ] **Step 1: Migration**
```sql
CREATE TABLE daily (day TEXT NOT NULL, metric TEXT NOT NULL, dim TEXT NOT NULL DEFAULT '', value INTEGER NOT NULL, PRIMARY KEY (day, metric, dim));
CREATE TABLE asset_count (asset_id INTEGER PRIMARY KEY, total INTEGER NOT NULL);
CREATE TABLE state (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```
- [ ] **Step 2: Bindings.** `wrangler.jsonc`, top level: `"d1_databases": [{ "binding": "DB", "database_name": "plodo-stats", "database_id": "00000000-0000-0000-0000-000000000000", "migrations_dir": "migrations" }]`, `"analytics_engine_datasets": [{ "binding": "STATS", "dataset": "plodo_stats" }]`; under `env.staging` the same with `plodo-stats-staging`, id `…0001`, `plodo_stats_staging` (bindings are not inherited). Real ids arrive in Task 5.
- [ ] **Step 3: Test setup.** `vitest.config.ts`: `readD1Migrations(path.join(__dirname, "migrations"))` bound as `TEST_MIGRATIONS`, `setupFiles: ["./test/worker/apply-migrations.ts"]` calling `applyD1Migrations(env.DB, env.TEST_MIGRATIONS)`. Storage is isolated per file only, so every stats test deletes from the three tables in `beforeEach` and waits for rows with `vi.waitFor`.
- [ ] **Step 4: Failing tests** (`stats.test.ts`): two `record()` calls of `["join","",2]` leave one row of 4; `record()` resolves with no `DB` and with a `DB` whose `batch` rejects; `emojiDim("❤") === "❤️"`, `emojiDim("Анна") === "other"`; `cleanCountry("DK")`, `"T1"`, and `"XX"` for `"Denmark"` and `undefined`; bucket edges for every boundary in the spec's table.
- [ ] **Step 5:** `npx vitest run test/worker/stats.test.ts` fails.
- [ ] **Step 6: Implement.** `INSERT INTO daily (day, metric, dim, value) VALUES (?, ?, ?, ?) ON CONFLICT (day, metric, dim) DO UPDATE SET value = value + excluded.value`, sent with `env.DB.batch`; skip `n <= 0`.
- [ ] **Step 7:** Test file and typecheck pass. Commit `Stats: daily totals in D1`.

---

### Task 2: Counting sessions

**Files:**
- Create: `web/src/worker/tally.ts`, `web/test/worker/session-stats.test.ts`
- Modify: `web/src/worker/session-object.ts`, `web/src/worker/index.ts` (`sessionStream`), `web/test/worker/contract-lifecycle.test.ts` (the alarm expectation after a cancelled stream, lines 67-82)

**Interfaces:**
- Consumes: Task 1.
- Produces in `tally.ts`: `class Tally { static load(sql: SqlStorage): Tally | null; static start(sql, at: number, options: number): Tally; join(): void; reaction(memberId: string, dim: string, at: number): void; seen(at: number): void; readonly finished: boolean; readonly lastSeen: number; get dirty(): boolean; takeDeltas(): Count[]; finish(reason: "host"|"idle"|"expired"): Count[]; persist(): void }`. One JSON row in the object's own table `tally`: startedAt, lastSeen, firstReactionAt, finished, people, joins, reactions. Unflushed deltas and member ids are held in memory only; at most 10 000 ids, and above that no new person is counted.
- `sessionStream` forwards `x-plodo-country` (`request.cf?.country`) only when `STATS_COUNTRY === "on"`.

**Rules:**
- **Activation:** `Tally.start()` and `persist()` in the same turn as `activated = 1`; then `session_started`, `start_hour`, `option` (distinct), `option_count` (and `session_country`), sent with `ctx.waitUntil`. A later stream yields `reconnect`.
- **No tally** (not yet activated, or activated before this deploy): nothing is counted, joins and reactions included. The only exception is `session_unused`.
- **One function sets the alarm** (`scheduleAlarm()`): the earliest of flush due (only if dirty), idle due (only if started and unfinished: `lastSeen + IDLE_MINUTES`, or `now + IDLE_MINUTES` with a stream open; `IDLE_MINUTES` defaults to 30), the unactivated deadline (only if never activated) and the hard limit. It is called at activation (replacing `setAlarm(s.expiresAt)` in `activate`), when the last stream drops, and at the end of `alarm()`.
- **alarm():** first flush whatever is dirty, in every state (before or after an idle finish). Then the existing due check stays: an unactivated session past `UNACTIVATED_MINUTES`, or any session past its hard limit, goes to `terminateAll`. Otherwise, if started and unfinished: streams open → `seen(now)` and `persist()`; no streams and `now - lastSeen >= IDLE_MINUTES` → finish `idle`, and the session is **not** deleted. Then `scheduleAlarm()`. This also covers a deploy or crash, where `dropStream` never runs.
- **Flush** is always: `takeDeltas()`, `persist()`, then `record` via `waitUntil`, in that order, so a reload never sends a delta twice. It runs from the keepalive tick at most once every 60 s, when the last stream drops, and from `alarm()`. When a delta arrives with no stream open, arm a flush alarm 30 s ahead **only if none is pending** (an in-memory flag, cleared when the alarm runs and empty after a reload): never a storage write per vote, and steady voting does not push the alarm away. `lastSeen` is updated at each flush with a stream open and when a stream drops.
- **finish():** sets `finished`; take the deltas and `persist()` before anything is recorded; afterwards yields `[]` for session-level metrics (join deltas continue). Yields `session_ended`, `session_duration` (`lastSeen - startedAt`), `session_size`, `session_joins`, `session_real` (people ≥ 3), `participants`, `first_reaction` (only if there was one) and `session_reactions`; `reaction` deltas are flushed like joins.
- A never-activated session deleted by `end()` or the alarm yields `session_unused` only. `end()` on a session that does not exist yields nothing.
- **terminateAll:** if a stream is open call `seen(now)` first; then take the counts and set flags synchronously, send `terminate`, delete storage as today, **then** `ctx.waitUntil(record(...))`.

- [ ] **Step 1: Failing tests** (`session-stats.test.ts`, over HTTP with the helpers in `contract-sse.test.ts`; `runDurableObjectAlarm`, `evictDurableObject`):
  - `counts_a_session_from_start_to_end`: options `["👍","Анна"]`, stream, three joins that each vote 👍 once, `DELETE` → `session_started` 1, `option/👍` 1, `option/other` 1, `option_count/2` 1, `join` 3, `session_ended/host` 1, `session_size/3-9` 1, `session_joins/3-9` 1, `session_real` 1, `participants` 3, one `first_reaction`, `reaction/👍` 3, `session_reactions/1-9` 1; no column contains `Анна` or the session code.
  - `ending_twice_counts_once`: two concurrent `DELETE`s → `session_ended` 1.
  - `a_reconnect_is_one_session`: open, close, open, run the alarm → `session_started` 1, `reconnect` 1, no `session_ended`.
  - `idle_session_is_summed_once_and_stays_alive`: small `IDLE_MINUTES`, close the stream, run the alarm → `session_ended/idle` 1, a join answers 200; evict the object, then `DELETE` → still one `session_ended`.
  - `the_idle_alarm_is_armed`: `state.storage.getAlarm()` is about `IDLE_MINUTES` ahead after activation and after the last stream drops (running an alarm in a test ignores its time, so assert the time).
  - `votes_without_a_stream_survive_eviction`: close the stream, vote, run the alarm, evict, and the reaction is in D1; the same again after an idle finish.
  - `never_connected_is_unused`: `session_unused` 1, no `session_started`.
  - `the_member_set_is_bounded`: 10 001 distinct member ids into a `Tally` → people 10 000.
  - `a_database_that_never_answers_changes_nothing`: `env.DB.batch` returns a promise that never resolves; create, stream, vote and `DELETE` answer 200 and the stream gets `terminate`.
- [ ] **Step 2:** The file fails.
- [ ] **Step 3: Implement** by the rules above.
- [ ] **Step 4:** All `test/worker` files and typecheck pass. In `contract-lifecycle.test.ts` the changed test asserts the session row survives the idle alarm and the alarm after it is the hard limit.
- [ ] **Step 5: Commit** `Stats: count sessions and joins in totals`.

---

### Task 3: The daily run

**Files:**
- Create: `web/src/worker/daily.ts`, `web/test/worker/daily.test.ts`
- Modify: `web/src/worker/index.ts` (add `scheduled` to the default export), `web/wrangler.jsonc` (`"triggers": { "crons": ["5 0 * * *"] }`)

**Interfaces:** `assetKind(name: string): string | null; snapshotDownloads(env, now, fetcher?): Promise<void>; publishDay(env, day: string): Promise<void>; runDaily(env, now): Promise<void>` (snapshot, then publish; a failed snapshot does not stop the publish).

**Rules:**
- GitHub: `GET https://api.github.com/repos/${RELEASE_REPO}/releases?per_page=100`, `User-Agent: plodo-web`, `Accept: application/vnd.github+json`, `Authorization: Bearer ${GITHUB_TOKEN}` when set. `.dmg` → `macos_dmg`, `-setup.exe` → `windows_setup`, `.app.zip` → `macos_update`, `windows….zip` → `windows_zip` (metric `download`, and `download_version` with the release tag), `latest.json` → `update_check`, else ignored. An answer with no recognised file (`[]` included) changes nothing, the baseline included.
- The delta is computed **inside** the one `env.DB.batch`, so two runs cannot both add it. Per asset, in this order: `INSERT INTO daily (...) SELECT ?day, ?metric, ?dim, MAX(?total - COALESCE((SELECT total FROM asset_count WHERE asset_id = ?id), 0), 0) WHERE EXISTS (SELECT 1 FROM state WHERE key = 'downloads_baseline') AND <delta> > 0 ON CONFLICT ... DO UPDATE ...`, then upsert `asset_count`. Last statement: `INSERT OR IGNORE INTO state VALUES ('downloads_baseline', ?day)`. So the first good run stores the baseline and counts nothing; a new asset later counts in full.
- Totals are booked on `dayOf(now - 3_600_000)`.
- `publishDay(env, day)`: writes `{ indexes: [`${rowDay}|${metric}|${dim}`], blobs: [metric, dim, rowDay], doubles: [value] }` per `daily` row (**one index per row**: rows that share an index are sampled and the charts go wrong), **oldest day first and whole days only**, stopping before a day that would take this run past 250 points. A single day with more than 250 rows writes its 249 largest and one point `blobs: ["truncated","",rowDay]`, and counts as published. Before writing a day it is claimed: `INSERT INTO state VALUES ('published_day', ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value WHERE state.value < excluded.value RETURNING value`; points are written only if a row comes back. With no `published_day` it starts at the oldest day. Days later than `day` are never published. A crash after a claim loses that day from the charts, never doubles it (D1 keeps it). Without `STATS` or `DB` it does nothing.

- [ ] **Step 1: Failing tests** with a fake fetcher and a fake `STATS`: `assetKind` for the names in `docs/presenter/RELEASING.md`, `downloads.json` → null; first run stores totals and counts nothing; `.dmg` 1 → 4 gives `download/macos_dmg` 3 and `download_version/v2.0.12` 3 on the previous day; two runs with the same figures at once add it once; a new release's asset with 2 counts 2; a 403, a non-array body, `[]` and a thrown fetch leave the tables unchanged and the next good run counts the difference once; `publishDay` writes each row once across two calls, with no two points sharing an index, and once across two **concurrent** calls; a backlog over 250 rows is published whole day by whole day over several runs; a single day over 250 rows writes 249 and the marker.
- [ ] **Step 2:** The file fails.
- [ ] **Step 3: Implement.** `scheduled` calls `ctx.waitUntil(runDaily(env, controller.scheduledTime))`.
- [ ] **Step 4:** Tests and typecheck pass. **Commit** `Stats: daily download figures and the chart copy`.

---

### Task 4: Say what we do

Rebase on `master` with PR #109 first.

**Files:**
- Modify: `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue:42`, `docs/web/ARCHITECTURE.md`, `docs/web/SECURITY.md`, `docs/web/STATUS.md`, `docs/presenter/STORE-LISTING.md`
- Create: `docs/web/ANALYTICS.md`

- [ ] **Step 1: Privacy policy copy (exact).**
  - "In short": `There are no accounts and no advertising, and nothing that follows you around. We count how plodo is used, in daily totals without identifiers. We do not ask for your name or email address, and we do not sell data.`
  - Replace the Reactions item with: `<strong>Reactions.</strong> They are passed on to the presenter's screen. We count how many of each kind are sent; we do not store who sent them or who is in the audience.`
  - New section `Usage counts` after that list: `To see whether plodo is useful, our server keeps daily totals of what passes through it: sessions started and how they ended, roughly how long they lasted, when in the day they started, which reactions were offered and sent, how often the join link or code was used and roughly how many of those reacted, how long it took until the first reaction, and how often the presenter's app reconnected. The totals hold no IP addresses, session codes or identifiers, so they do not show who you are. The app and the site send nothing extra for this. We also read GitHub's download figures for the app. Our legal basis is our legitimate interest in knowing whether and how the service is used (GDPR article 6(1)(f)). The totals are kept in a database in the EU; a copy used for charts is kept for three months.`
  - Directly after it, as its own paragraph: `<strong>You may object</strong> to this use by writing to us. The totals already made hold nothing that shows which part came from you.`
- [ ] **Step 2: FAQ copy (exact):** `There are no accounts and no tracking. The service passes each reaction on to the presenter's app. It counts reactions and other use in daily totals, but does not store who sent them or who is in the audience. The <a href='#/privacy'>privacy policy</a> has the details.`
- [ ] **Step 3: `ANALYTICS.md`:** the spec's metric table, "never collected" and "reading the numbers"; the legitimate-interest assessment (purpose, necessity, balance, safeguards, residual risk in the spec's words); how to turn on country and what must happen first (the owner's yes, Coarse Location declared, policy wording); the panel SQL (as in Task 0 but on `plodo_stats` and with `INTERVAL '90' DAY`, or the longest range Task 0 showed to work; grouped by `blob3`, and `blob2` for dims, never renaming those two with `AS`) and:
```sql
-- D1 console: today, and history by month
SELECT * FROM daily WHERE day = date('now') ORDER BY metric, dim;
SELECT substr(day, 1, 7) AS month, metric, dim, SUM(value) AS total FROM daily GROUP BY month, metric, dim ORDER BY month, metric, dim;
```
- [ ] **Step 4:** `ARCHITECTURE.md`: the two stores, the cron, the cost. `SECURITY.md`: what is kept; totals are unauthenticated and can be inflated; the audience is still not stored. `STATUS.md`: what is unverified. `STORE-LISTING.md`: replace #109's "The privacy policy does not mention analytics yet" with a pointer to the policy, and in the description text replace `reactions are not stored` with `reactions are only counted in totals`, marked "to be entered in the stores by the owner before public release".
- [ ] **Step 5:** `npm run test:client` and typecheck pass. **Commit** `Privacy: say what is counted`.

---

### Task 5: Cloudflare set-up, CI and release

**Files:** Modify `web/wrangler.jsonc` (real ids), `.github/workflows/web-deploy.yml`, `docs/web/ANALYTICS.md`

- [ ] **Step 1 (owner):** `npx wrangler d1 create plodo-stats --jurisdiction eu` and `… plodo-stats-staging --jurisdiction eu`; put the ids in `wrangler.jsonc`.
- [ ] **Step 2 (owner):** Add **D1 Edit** to the `CLOUDFLARE_API_TOKEN` of the GitHub environments `qa` and `production`. Optionally `wrangler secret put GITHUB_TOKEN` (fine-grained, public read only) on both Workers; without it GitHub's unauthenticated limit is shared with others on the same egress address and a day's figures can move to the next run.
- [ ] **Step 3: Workflow.** In jobs `qa` and `production`: extend the `jq -e` check to require exactly one D1 binding `DB` with that environment's `database_name` and `database_id`, one dataset `STATS` with that environment's name, `.triggers.crons == ["5 0 * * *"]`, and no `STATS_COUNTRY` in `.vars`. Before "Deploy", add `./node_modules/.bin/wrangler d1 migrations apply DB --remote --config wrangler.jsonc` (with `--env staging` in `qa`), with the two Cloudflare secrets on that step. Update the header comment: the token permissions, and that two steps now receive the token.
- [ ] **Step 4:** `npm run build:staging && jq '.d1_databases, .analytics_engine_datasets, .triggers' dist/plodo_web/wrangler.json` shows the staging values; `shellcheck`/actionlint as in `CLAUDE.md`. **Commit** `CI: apply stats migrations and check the bindings`.
- [ ] **Step 5:** Independent review of the whole branch by a fresh agent (a release-process change, per `CLAUDE.md`).
- [ ] **Step 6 (owner):** Open the pull request and merge. The `qa` environment deploys only from `master`; do not approve production yet.
- [ ] **Step 7:** Run one session with the app pointed at QA, then `npx wrangler d1 execute DB --remote --env staging --command "SELECT * FROM daily"` shows it. The next day, the chart copy appears in `plodo_stats_staging`.
- [ ] **Step 8 (owner):** Approve production. Add the panels on `plodo-web`, save the view, make it the default.
- [ ] **Step 9 (owner):** Before the app is released to the public: enter the new description sentence in App Store Connect and the Microsoft Store listing.
