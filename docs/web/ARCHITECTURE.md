# plodo web: architecture

One npm package, `web/`. The site and the service are one Vite config, one `wrangler.jsonc`, one deploy (the usage collector is a second, small
Worker: see "Usage analytics"). Vite builds the Vue 3 client into static assets and the
Worker (`src/worker`) through `@cloudflare/vite-plugin` (pinned to 1.x). The Worker serves `/v1/*`, `/session-stream` and `/health`;
everything else is a static asset, and the Worker answers an address that is no file with `index.html` (a missing `.txt`, `.json`, `.xml` or `/.well-known/` file is a 404). One Durable Object class, `SessionObject` (SQLite-backed), one
instance per session code.

The pages (`/`, `/privacy`, `/terms`, `/start/*`, `/session/*`) go through the Worker too (`run_worker_first`), which answers them
with the static `index.html`, and records the page load when analytics is on (`src/worker/site-events.ts`). The download buttons' links, `/go/macos` and
`/go/windows`, go through it as well: a `302` to the file of the newest presenter release, or to the releases page on GitHub
when there is none. So does `/media/*` (the explainer video, `web/public/media/`). Static assets answer a
`Range` request with the whole file, and Safari does not play a video without byte ranges, so `src/worker/media.ts` fetches the
asset and returns the bytes asked for as a `206`. Keep the files under `/media/` small. The video's source is `web/design/explainer/`.

Two hostnames per environment, the same Worker on both: `www.plodo.io` and `api.plodo.io` (QA: `www-qa.plodo.io`, `api-qa.plodo.io`).
The client calls the API on its own origin (`/cfg.json`: `/v1`), so there is no CORS for the site; the presenter uses the `api` host.

## Addresses

The site has plain addresses: `/start`, `/start/{code}` (the join link on slides and in the QR code), `/session/{code}`, `/privacy`
and `/terms`. The canonical link names `/privacy` and `/terms` on those pages and `/` everywhere else, so codes are not indexed.

**Old `#/` addresses** (`/#/start/{code}` and so on) are on printed QR codes, slides and bookmarks, and installed versions of the
app make them. The forms without the slash (`/#start/{code}`, `/#privacy`) count as well; other fragments are anchors and are
left alone. The client forwards them to the plain address, at start and when one is typed into an open tab
(`web/src/client/router/forward-hash-link.ts`). This is a transition period: the forwarding stays until the owner removes it, and
it must not go while released apps still make `#/` links.

**Release order:** the site is in production before an app build that needs it is released. An installed app cannot be recalled.
An older site shows its start page for a plain join link instead of joining, and drops a usage event, property or value it does
not list. The release's site check (`docs/presenter/RELEASING.md`) detects only the first.

## API

| Route | Who | What |
| --- | --- | --- |
| `POST /v1/sessions` | anyone | Creates a session from 0 to 64 emoji options. Answers the session code, a host id and a Host token. |
| `POST /v1/sessions/{code}/audience` | anyone with a code | Answers the options and an Audience token. Stores nothing. |
| `POST /v1/sessions/{code}/votes` | Audience token | One vote (one of the options). 429 over the per-member or per-session rate. |
| `DELETE /v1/sessions/{code}` | Host token | Ends the session; open streams get `terminate` first. |
| `GET /session-stream` | Host token (header) | Server-sent events: `vote` frames, `terminate`, keepalive comments. |
| `GET /go/macos`, `GET /go/windows` | anyone | `302` to the newest release's file for that system, else to the releases page. |
| `GET /v1/app/latest` | anyone | Download links of the newest presenter release (`downloads.json` of the GitHub release), cached 60 s. |
| `POST /v1/app/events` | anyone | Usage events of a presenter app whose user said yes: at most 16 KB and 50 events. Unlisted names, properties and values are dropped. `204`, `400` for a malformed envelope, `415` if not JSON, `429` over the limit. |
| `GET /health` | anyone | `Healthy`. |

Errors are RFC 7807 problem documents.

## The session object

- **Identity**: `idFromName(code)`. The code (`XXX-XXX`) is drawn in `ids.ts`.
- **State**: one SQLite row (options, epoch, created, expires, whether the presenter has connected), one row for usage analytics (a random
  id, a secret for participant numbers, when created and started), one row of analytics counts and, in memory, the open streams,
  the held votes and the vote buckets. The audience is not stored: a token is valid for a vote if it is signed, names the session and carries its epoch.
- **Lifetime**: deleted 30 days after creation at the latest (`SESSION_TTL_DAYS`), after 24 hours if the presenter never opens the
  stream (`UNACTIVATED_MINUTES`), or when the host ends it. An alarm does it and removes storage and alarm.
- **Held votes**: a vote taken while no stream is attached waits in memory (at most 200, at most 10 seconds) for the next stream,
  which covers a short reconnect once the server knows the old stream is gone. After a silent network drop, votes still go
  into the dead stream, and are lost, until the server notices it. Never stored; dropped when the session ends.
- **Streams**: a stream is a streaming response; each one counts its waiting writes and is cut when they pile up, and is cut when the
  token it was opened with expires (60 hours). The presenter reconnects and, with an expired token, ends the session on its side.
- **Order guarantees**: `terminate` is on every open stream before `DELETE` answers; a stream for an ended session gets `terminate`
  and closes instead of staying silent.

## Deploying while sessions run

- **The object is not restarted by a deploy while it is in use.** A code update is deferred (`code_update_strategy` in
  `wrangler.jsonc`): an object with an open stream keeps its code for up to an hour, an idle one starts on the new code at its
  next request. So both ways round must work, for as long as that: the Worker's calls to the object (methods, arguments, answers,
  the `x-plodo-*` headers) and the stored rows. Add; do not rename or retype. A new table or a column with a default is safe, and
  an older version, also after a rollback, must go on reading what a newer one wrote.
  A fix that must reach running sessions at once: deploy with `--durable-objects-code-update-mode immediate`.
- **A restart can still come** (the platform's own updates, the hour, an immediate deploy). Session, activation, alarm and
  tokens are stored. The presenter's app reconnects after about a second and shows that reactions may be missing; the new
  instance holds votes until then. A call that did not reach the object is retried by the platform, a failed vote or join by the
  audience's page.
- **The site's files**: a page that is open keeps working against the new Worker. A file of an older build under `/assets/*`
  is gone and answers 404 with `no-store` (the Worker answers for every file that is not there: `not_found_handling` is `none`).

## When something fails

The audience's screen does not wait. What fixes itself quickly is silent; what lasts is said in a few friendly words, never blaming the person (`src/client/lib/trouble.ts`).

- **Pages**: whatever throws in the Worker, a page address gets the static `index.html`; if the assets fail too, a small page
  that reloads itself. Only the API answers problem documents. This cannot cover the Worker not running at all.
- **Before the script runs**: `index.html` shows the logo, and after 10 seconds a few words and a reload arrow (CSS only, because of the CSP).
- **An error in the page's own code**: one reload per tab, only when the site answers (`src/client/lib/recover.ts`).
- **Joining**: a few quick tries, then one every one to two minutes while the page is looked at, sooner when the phone comes
  online or the page is opened again. Only "no such session" stops it.
- **Reactions**: counted on the screen at once, sent behind it. A few are in flight at most and the rest dropped; only several
  lost in a row are mentioned. A refused token is answered by joining again, and only a 404 from that ends the session.

## Usage analytics

What is recorded and why: `ANALYTICS.md`. Events go to **PostHog Cloud EU**. Without the `POSTHOG_TOKEN` secret
nothing is sent. Sending runs after the response and never changes it.

- **`plodo-web`** builds the events (`src/worker/{analytics,request-context,site-events,session-analytics,app-events}.ts`). Site events are sent
  one by one after the response. A session object keeps one `posthog-node` client, which sends a batch every 10 seconds or 200 events. The app's events (`POST /v1/app/events`)
  are passed on as one batch after the response. The app sends its install ID with `POST /v1/sessions` (`X-Install-Token`), which
  is put on `session_created` and not stored.
  How an event is added, and the fixture that keeps app and server in step: the skill `add-usage-event`.
- **`plodo-collector`** (`collector/wrangler.json`, `src/collector`) has a cron trigger (00:10 and 00:40 UTC) and no route. It sends
  GitHub's download totals and Cloudflare's daily figures. It alone holds the Analytics SQL binding. PostHog's GitHub connector is
  not used: it gives only each file's current total, and history needs an event a day.

## Environments and releases

- **The app against the server** (`web/scripts/app-compat.sh`): the app's own client, as it is and as last released, creates a
  session, collects votes and ends it against a local Worker. On a pull request that changes the server or that client, and on every
  web deploy, where production waits for it (QA does not). Pages and styles do not run it on a pull request.
- **QA**: every push to `master` that changes `web/` (Markdown files and `web/design/` apart) runs the tests, deploys `plodo-web-staging` (`www-qa`, `api-qa`) and smoke-tests it.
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
- The presenter app has its own release workflow: `docs/presenter/RELEASING.md`. Site first ("Release order" above), so do not
  re-run an older `web-deploy` run once a newer commit is deployed.
