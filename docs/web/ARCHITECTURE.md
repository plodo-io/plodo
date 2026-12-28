# plodo web: architecture

One npm package, `web/`. The site and the service are one Vite config, one `wrangler.jsonc`, one deploy (the usage collector is a second, small
Worker: see "Usage analytics"). Vite builds the Vue 3 client into static assets and the
Worker (`src/worker`) through `@cloudflare/vite-plugin` (pinned to 1.x). The Worker serves `/v1/*`, `/session-stream` and `/health`;
everything else is a static asset with single-page-app fallback. One Durable Object class, `SessionObject` (SQLite-backed), one
instance per session code.

The pages (`/`, `/privacy`, `/terms`, `/start/*`, `/session/*`) go through the Worker too (`run_worker_first`), which answers them
with the static `index.html`, and records the page load when analytics is on (`src/worker/site-events.ts`). The download buttons' links, `/go/macos` and
`/go/windows`, go through it as well: a `302` to the file of the newest presenter release, or to the releases page on GitHub
when there is none. So does `/media/*` (the explainer video, `web/public/media/`). Static assets answer a
`Range` request with the whole file, and Safari does not play a video without byte ranges, so `src/worker/media.ts` fetches the
asset and returns the bytes asked for as a `206`. It reads the whole file (a few MB) into memory for each range request, and each
one is a Worker invocation; keep the files under `/media/` small. The video's source is `web/design/explainer/`.

Two hostnames per environment, the same Worker on both: `www.plodo.io` and `api.plodo.io` (QA: `www-qa.plodo.io`, `api-qa.plodo.io`).
The client calls the API on its own origin (`/cfg.json`: `/v1`), so there is no CORS for the site; the presenter uses the `api` host.

## Addresses

The site has plain addresses: `/start`, `/start/{code}` (the join link on slides and in the QR code), `/session/{code}`, `/privacy`
and `/terms`. The canonical link names `/privacy` and `/terms` on those pages and `/` everywhere else, so codes are not indexed.

**Old `#/` addresses.** The site used to be `/#/start/{code}` and so on. Those are on printed QR codes, slides and bookmarks, and every
installed app makes them up to the release that changes its links. The forms without the slash (`/#start/{code}`, `/#privacy`),
which the old client accepted too, count as well; other fragments are anchors and are left alone. The client forwards them to the
plain address, at start and when one is typed into an open tab (`web/src/client/router/forward-hash-link.ts`). This is a transition
period: the forwarding stays until the owner removes it. No date is set, and it must not go while released apps still make `#/` links.

**Release order:** the site is in production before an app build that makes plain links is released. The old site ignores the path and
would show its start page instead of joining.

## API

| Route | Who | What |
| --- | --- | --- |
| `POST /v1/sessions` | anyone | Creates a session from 0 to 64 emoji options. Answers the session code, a host id and a Host token. |
| `POST /v1/sessions/{code}/audience` | anyone with a code | Answers the options and an Audience token. Stores nothing. |
| `POST /v1/sessions/{code}/votes` | Audience token | One vote (one of the options). 429 over the per-member or per-session rate. |
| `DELETE /v1/sessions/{code}` | Host token | Ends the session; open streams get `terminate` first. |
| `DELETE /v1/sessions/{code}/install` | Host token | Removes the presenter's install ID from the running session, when sharing is switched off. `204`, also when there is nothing to remove. |
| `GET /session-stream` | Host token (header) | Server-sent events: `vote` frames, `terminate`, keepalive comments. |
| `GET /go/macos`, `GET /go/windows` | anyone | `302` to the newest release's file for that system, else to the releases page. |
| `GET /v1/app/latest` | anyone | Download links of the newest presenter release (`downloads.json` of the GitHub release), cached 60 s. |
| `POST /v1/app/events` | anyone | Usage events of a presenter app whose user said yes: at most 16 KB and 50 events. Unlisted names, properties and values are dropped. `204`, `400` for a malformed envelope, `429` over the limit. |
| `GET /health` | anyone | `Healthy`. |

Errors are RFC 7807 problem documents. Rules about tokens, roles, limits and what each failure looks like are in `SECURITY.md`.

## The session object

- **Identity**: `idFromName(code)`. A code is `XXX-XXX` from 34 characters (no 0, no O) by rejection sampling on `crypto.getRandomValues`.
- **State**: one SQLite row (options, epoch, created, expires, whether the presenter has connected), one row for usage analytics (a random
  id, a secret for participant numbers, when created and started, and the presenter's install ID if they share usage data) and, in memory, the open streams and the vote buckets. The audience is not stored: a token is valid for a vote if it is signed, names the session and carries its epoch.
- **Lifetime**: deleted 30 days after creation at the latest (`SESSION_TTL_DAYS`), after 15 minutes if the presenter never opens the
  stream (`UNACTIVATED_MINUTES`), or when the host ends it. An alarm does it and removes storage and alarm.
- **Streams**: a stream is a streaming response; each one counts its waiting writes and is cut when they pile up, and is cut when the
  token it was opened with expires (60 hours). The presenter reconnects and, with an expired token, ends the session on its side.
- **Order guarantees**: `terminate` is on every open stream before `DELETE` answers; a stream for an ended session gets `terminate`
  and closes instead of staying silent.

## Usage analytics

What is recorded, why, and how to stop it: `ANALYTICS.md`. Events go to **PostHog Cloud EU**. Without the `POSTHOG_TOKEN` secret
nothing is sent. Sending runs after the response and never changes it.

- **`plodo-web`** builds the events (`src/worker/{analytics,request-context,site-events,session-analytics,app-events}.ts`). Site events are sent
  one by one after the response. A session object keeps one `posthog-node` client, which sends a batch every 10 seconds or 200 events. The app's events (`POST /v1/app/events`)
  are passed on as one batch after the response. The app sends its install ID with `POST /v1/sessions` (`X-Install-Token`)
  and takes it back with `DELETE /v1/sessions/{code}/install`, which it repeats until it is done, refused, or the session is over.
  `web/test/fixtures/app-events.json` holds every event the app can send: a test in `plodo-core` compares it with the app's types
  (`PLODO_WRITE_FIXTURES=1` writes it) and the Worker's tests send it, so that no new event is dropped unnoticed.
- **`plodo-collector`** (`collector/wrangler.json`, `src/collector`) has a cron trigger (00:10 and 00:40 UTC) and no route. It sends
  GitHub's download totals and Cloudflare's daily figures. It alone holds the Analytics SQL binding, which reads the whole account.

## Cost model

Prices as on developers.cloudflare.com when this was written; the Workers Paid plan ($5 a month) is assumed.

| Dimension | Included on Paid | Beyond |
| --- | --- | --- |
| Worker requests | 10 M a month | $0.30 per million |
| Worker CPU | 30 M ms a month | $0.02 per million ms |
| Static asset requests | unlimited | free |
| Durable Object requests (HTTP, RPC, alarm) | 1 M a month | $0.15 per million |
| Durable Object duration (128 MB, while active) | 400,000 GB-s a month | $12.50 per million GB-s |
| SQLite rows written / read | 50 M / 25 B a month | $1.00 / $0.001 per million |

An open stream keeps its object active, so a presenter costs **450 GB-s per hour** (0.125 GB for 3,600 s): the included allowance is about
888 presenter-hours a month. A page load costs one Worker request (the page; its scripts, styles and images cost none), and opening a join link joins at once; create, join, vote and stream
connect are one Worker request and one object request each; `/v1/app/latest` is one Worker request and no object request (edge cache).

A 500-person talk of one hour with 2,000 votes: about 3,500 Worker requests, 2,500 object requests, 450 GB-s, a handful of row
writes (the audience is not stored): inside the included allowances. Idle cost is zero: with no stream the object is evicted within
minutes and an abandoned session costs one alarm request when it is deleted.

**A forgotten presenter** (the app left running) holds its stream until the token expires, 60 hours: at most 27,000 GB-s, about 7% of a
month's allowance, then the server cuts the stream and the app is refused. The 30-day session lifetime is a storage bound, not a
streaming one.

**PostHog**: 1,000,000 events a month free; past that it stops taking events (with no payment card, or a billing limit of 0), and the
service goes on. The talk above is about 3,000 events (500 page loads, 500 joins, 2,000 reactions; derived, not measured). At most
20,000 reactions are recorded per session. The collector's two runs a day are about 60 invocations a month.

Set a billing alert in Cloudflare. The expected cost at the expected load is the plan's $5 a month.

## Environments and releases

- **QA**: every push to `master` that changes `web/` runs the tests, deploys `plodo-web-staging` (`www-qa`, `api-qa`) and smoke-tests it.
- **Production**: after QA has passed on the same commit and a reviewer approves the run, `plodo-web` is deployed and smoke-tested.
  A web deploy is not a GitHub release and creates no tag; the build reports its commit as its version.
  Then the same job deploys `plodo-collector` (no QA copy; `web/scripts/check-collector-config.sh` checks its config here and on
  pull requests). If that fails, the site stays live.
- The QA build bakes in the QA origin and `noindex`; the production build the production origin. CI fails a build that carries the other
  environment's host. Details of both workflows: `.github/workflows/web-deploy.yml`.
- QA is kept out of search engines: `NOINDEX` (set for `staging` only) makes the Worker, which runs first for every QA request, add
  `X-Robots-Tag: noindex, nofollow` to every response and serve a `robots.txt` that disallows everything. The QA smoke test checks it.
- Each environment is built and deployed by separate jobs: the build has no secrets, the deploy installs without install scripts and alone gets
  the Cloudflare token, and no job can write to the repository.
- The presenter app has its own release workflow: `docs/presenter/RELEASING.md`. Site first: its join links need the site of the same
  commit or a newer one, and it checks that before it publishes. So do not re-run an older `web-deploy` run once a newer commit is deployed.
