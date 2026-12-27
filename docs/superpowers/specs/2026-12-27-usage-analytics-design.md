# Usage analytics: design

## Intent
The owner wants to follow whether plodo is succeeding, in one place, on Cloudflare.

## The red line (owner, 2026-12-27)
Collect nothing that needs consent. plodo asks for none. Within that, collect as much of interest as possible.

**How we read it:** the app and the site send **nothing new** and store **nothing new** on any device, and we do not start using a
field that only statistics would use. The server counts what it does while providing the service, and keeps totals.

**Residual legal risk, stated plainly (not legal advice):**
- The EDPB reads ePrivacy article 5(3) widely: information an app is programmed to send, HTTP headers and IP addresses can fall in
  scope (Guidelines 2/2023, paras 33, 43, 55). Being in scope "does not systematically mean that consent needs to be collected"
  (para 56): an exemption may apply. The Danish exemption for technically necessary access requires that the information is not used
  for other purposes (guidance of May 2025, section 3.1), and that guidance says visitor statistics need consent. Read at its
  strictest, this reaches any server-side statistic.
- The clearest example is `cf_front`: it is plainly a visitor statistic, read from Cloudflare's existing record.
- Our position: the access happens anyway to provide the service, nothing extra is read or sent, and what is kept is anonymous
  totals. The GDPR basis for making them is legitimate interest (article 6(1)(f)). This is a judgement, not a certainty.
- **App version is not counted.** The server does not use `X-App-Version` today, so reading it would serve statistics only. Version
  adoption comes from GitHub's per-release download figures instead.
- **Country is off** (`STATS_COUNTRY`, set to `on` to count it). It reuses the IP address for another purpose, and Apple's *Coarse
  Location* is not in the published App Privacy answers. It needs the owner's yes and that declaration first.
- Apple guideline 5.1.1(ii) asks for consent for usage data, anonymous included, and in the same clause allows apps that rely on
  GDPR legitimate interest if they comply with that law. We rely on that. An App Review objection is possible.

## Public promises
plodo is not yet published or advertised and has no users, so the wording can change before launch (owner, 2026-12-27).
- The privacy policy and the FAQ are rewritten to say what is counted, reactions included.
- The Mac App Store description submitted with 2.0.11 (PR #109) says "reactions are not stored". The owner changes it before the
  app is released to the public; release is manual. If App Store Connect only allows that with a new version, release that version.
- Published App Privacy answers (PR #109): Product Interaction, Other Usage Data, Performance Data, Other Diagnostic Data, linked to
  identity, for App Functionality and Analytics. They cover what is counted here, without country.

## Never collected
Install or device ids; app version from requests; OS or build type; session codes; IP addresses; user agents; audience ids in
storage; free-text reaction options; anything per person; anything the app stores locally about past use.

## Consequences
No returning-presenter, active-install, OS or in-app click numbers. The monetization notes' return gate (October 2027) cannot be
measured without an opt-in, which is not part of this work.

## What is counted (daily totals, UTC days)
| metric | dim | when |
|---|---|---|
| `session_started` | | the presenter's stream opens for the first time |
| `start_hour` | `00`–`23` UTC | same moment |
| `option` | emoji or `other` | same moment, once per distinct offered option |
| `option_count` | `0`, `1`, `2`, `3`, `4+` distinct options | same moment |
| `reconnect` | | every later stream of a started session |
| `join` | | a join link or code is used (one per use, not per person) |
| `session_ended` | `host`, `idle`, `expired` | once per started session |
| `session_duration` | `<1m`, `1-9m`, `10-29m`, `30-59m`, `60-119m`, `120m+` | at the same moment (start to last connected) |
| `session_size` | `0`, `1-2`, `3-9`, `10-29`, `30-99`, `100-299`, `300+` | at the same moment (audience links that reacted) |
| `session_joins` | the same buckets | at the same moment |
| `session_real` | | at the same moment, when 3 or more audience links reacted |
| `participants` | | at the same moment, audience links that reacted |
| `first_reaction` | the duration buckets | at the same moment, start to first accepted vote |
| `download` | `macos_dmg`, `windows_setup`, `windows_zip`, `macos_update` | daily, from GitHub |
| `download_version` | release tag | daily, installers and updates of that release |
| `update_check` | | daily, downloads of `latest.json` |
| `reaction` | emoji or `other` | an accepted vote |
| `session_reactions` | `0`, `1-9`, `10-49`, `50-199`, `200+` | once per started session, when it ends |

Store installs stay in the Microsoft and Apple dashboards. Also on the stats page, copied daily from Cloudflare's own analytics:

## Cloudflare metrics
The product-by-product assessment is in `2026-12-27-cloudflare-products.md`.

| metric | dim | from |
|---|---|---|
| `cf_front` | | `events.httpRequests`: visitor requests for `/` on `www.plodo.io` answered 200 or 304 (page loads, bots included; not people) |
| `cf_requests` | host and status class | the same, for `www`, `api` and `plodo.io` |
| `cf_errors` | host and status code | the same, status 400 and up (429 is a rate limit) |
| `cf_worker` | invocation status | `events.workersInvocations` of `plodo-web` |
| `cf_session_calls` | | `events.durableObjectsInvocations` of `plodo-web` |

- Read through the **Analytics SQL binding**: no API token. Tried on the account 2026-12-27 from a local `wrangler dev`.
- Cloudflare keeps web requests for **32 days** and Worker data for **90**; the daily copy in D1 is the lasting history. Each run
  re-reads the last 29 full days and replaces them, so a missed run heals itself. Figures are sampled estimates.
- Only counts grouped by fixed hosts and status are read. **Never IP, user agent, referrer, country, or a list of paths** (paths
  contain session codes).

Left in the Cloudflare dashboard: D1 usage and billing.

Reading the numbers, to be repeated in `ANALYTICS.md`:
- An "audience link" is one join: a reload makes a new one, so people can be counted twice.
- `update_check` is roughly app launches of the downloads that update themselves (the app checks once after each start); not people.
- `windows_setup` mixes new installs and updates. Downloads include bots: today every release file has at least one download.
- A deploy, or the server resetting a session, can lose up to a minute of counts and count a person who reacts again twice.
- After 30 minutes without a presenter a session is summed up: a talk resumed after a longer break adds joins and reactions, but
  no more duration, size or `participants`. All-day events look shorter and smaller than they were.
- Anyone can create sessions and inflate the totals; they are not authenticated.
- A session the presenter never connects to is not counted (the deploy smoke test makes one).
- At today's volume a day with one session describes that one session, though nothing says whose it was.

## Approaches
- **A. Workers Analytics Engine and a dashboard view.** Data is kept three months.
- **B. A plus daily totals in D1.** First chosen, then dropped: a dashboard time series needs a column of event times, ours are
  daily totals with the day as a label, and the two tries on the account (2026-12-27) gave no chart. Other panel types might
  work, but history would still end after three months and D1 is not among the dashboard's documented data sources.
- **C. Totals in D1 and our own page, in a separate Worker behind Cloudflare Access.** Chosen.
- **D. D1 and saved queries in the D1 console.** No page to maintain, no charts. The fallback if the page is not wanted.

## Products: what we take from Cloudflare and what we write
| Need | Choice | Why not something else |
|---|---|---|
| Keep totals | D1, `eu` | Workers Logs keep 7 days, Analytics Engine 3 months |
| Count | Our code in the Worker and session object | No product knows what a session or reaction is |
| Show | **Our one HTML page** | Custom Dashboards read GraphQL datasets, Workers logs and traces, Log Explorer; not D1. Basin has SQL but no viewer |
| Traffic and Worker figures | Cloudflare's analytics, through the Analytics SQL binding | Nothing to collect ourselves. Web Analytics would run JavaScript in the visitor's browser: outside the red line |
| CI access | Per-Worker API tokens | |
| Sign-in | Access on the Worker (free up to 50 users) | Nothing of our own: no passwords, sessions or token checks to write |
| Daily job | Cron Trigger | |
| Flood protection | One zone rate limiting rule, budget alert | Provisioned, no code. Bot Fight Mode stays off: it injects a script and can block the app |
| Backups | D1 Time Travel; a deleted database can be restored for 7 days | |

Everything runs on Cloudflare. Download figures are read from GitHub's API, where the releases are.

## Decisions
- **Two Workers.** `plodo-web` only writes counts. `plodo-stats` (`stats.plodo.io`, production only) reads them, shows them and runs
  the daily download job. A separate host keeps the page off the public site's origin, and Access on the whole Worker covers every
  hostname it has. No QA copy: the page only reads, and QA's totals can be read in the D1 console.
- One dimension per record: nothing combines size, duration, hour and options.
- D1 is created in the `eu` jurisdiction and kept without a time limit (totals only). QA and production have their own database.
- Counting never changes, delays or breaks the service: writes happen after the response and failures are logged and dropped.
- A session counts as ended when the host ends it, after 30 minutes with no presenter connected, or at its 30-day limit.
- A session writes its running counts to D1 at most once a minute. Unwritten counts are kept in the session object's storage
  within 5 seconds (with a presenter connected: within one keepalive, 20 s, and when the stream drops); audience ids never are, so after a quiet gap with no presenter a person can be counted twice.
- **Migrations are applied by hand** (owner, with `wrangler login`), so no CI token gets D1 access. Deploying a Worker with a D1
  binding needs no D1 permission (Cloudflare's roles documentation); the first deploy confirms it for our token.
- The privacy policy, the FAQ line and collection ship in the same web deploy.

## Security audit (2026-12-27, of the design; the code does not exist yet)
| Threat | Control | How it is checked |
|---|---|---|
| Someone opens the stats page | Access on the Worker, only the owner's address, 24 h session | By hand after set-up: a signed-out request gets the login page |
| Access not set up yet, removed or wrong | The Worker answers 403 unless `ctx.access` exists, has our `aud` and the owner's address; unset secrets mean 403 | Tests; tried locally with `wrangler dev`: no Access, wrong `aud`, wrong address, no identity all 403 |
| Another hostname bypasses Access | `workers_dev` and `preview_urls` false; Access bound to the Worker, not a hostname | Config test; by hand |
| Static assets lose `ctx.access` | The stats Worker has no assets and no Vite plugin | Config test |
| Script injected through a stored value | Every value escaped; no JavaScript; CSP `default-src 'none'` with the style's hash | Tests; tried locally |
| Cached or framed page | `private, no-store`, `frame-ancestors 'none'`, `noindex`, HSTS | Tests |
| SQL injection | Bound parameters only; ranges from a fixed list; the page runs two constant SELECTs | Tests; review |
| Cross-site request | GET only, nothing on the page changes anything | Test (405) |
| Attacker text reaches totals | Reaction and option dims only from the fixed list or `other` | Tests |
| Flood inflates cost | Junk that never connects writes nothing; a session flushes at most once a minute; zone rule | See below |
| Leaked CI token | Today's token can overwrite any Worker in the account, bind D1 to it, or move `stats.plodo.io` to a Worker without Access; the `qa` environment has no reviewer. Replace it with per-Worker tokens (QA: `plodo-web-staging` only; production: `plodo-web`, `plodo-stats`), plus Workers Routes on the zone, which stays zone-wide | Owner set-up; a QA deploy and a production deploy |
| The analytics binding reads the whole account: other sites' figures, and Worker logs with URLs and IP addresses | Only the stats Worker has it; its queries are constants filtered to our hosts and Worker, never `logs.` or `rum` datasets | Tests; review |
| Owner's Cloudflare account taken over | Outside this work: two-factor sign-in on the account | Owner |
| Email address in a public repository | `OWNER_EMAIL` and `ACCESS_AUD` are secrets, not config | Review |
| Address in logs | Stats Worker: invocation logs off; it logs no identity | Config test |

**Accepted:**
- D1 has no read-only binding that we found, so the page's Worker could write; its code does two constant SELECTs and the daily job's writes.
- A compromised `plodo-web` could change the totals. They are anonymous and not money.
- **Cost of a scripted flood (estimate from the plan, not measured):** the flood is bounded by request volume, not per address:
  sessions live up to 30 days and one address can keep many of them active. A fake session writes about 31 D1 rows at most to
  start and end, and counting then adds up to about one D1 row per vote request, plus the session object's own storage writes
  (each $1 per million after 50 million on Workers Paid). A budget alert only informs, and spending limits do not cover D1. The
  off switch is removing the `DB` binding and deploying.
- **Workers Paid is a condition for shipping this.** On the Free plan, passing the daily Durable Object row limit stops session
  objects from starting, so counting could help stop sessions. A Durable Objects spending limit, if set, could likewise.
- A Free zone plan allows **one** rate limiting rule, by path and IP, 10 s window and 10 s block. Use it on `POST /v1/sessions`
  (path rule, with and without a trailing slash; the Worker answers 404 to a create with a trailing slash)
  only: a venue shares one address, so a tight rule on joining would block an audience. This corrects the advice in `SECURITY.md`.

## Claims checked (2026-12-27)
| Claim | Source |
|---|---|
| Storing or reading on a device needs consent unless technically necessary; visitor statistics need consent; codes given to a device or app installation are identifiers | [Datatilsynet and Digitaliseringsstyrelsen, May 2025](https://cdn.datatilsynet.dk/datatilsynet/Media/638829899950476628/F%C3%A6llesvejledning%20med%20DIGST%20-%20Cookie%20og%20lignende%20teknologier.pdf) (sections 1.4, 3.1) |
| Scope of article 5(3): app-instructed sending, headers, IP; scope is not the same as needing consent | [EDPB Guidelines 2/2023, v2.0](https://www.edpb.europa.eu/system/files/documents/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf) |
| The EU audience-measurement exemption is not law | [status, 14 December 2026](https://privacyboard.io/blog/digital-omnibus-gdpr-cookie-changes-status) (secondary source) |
| Apple consent rule and its legitimate-interest sentence | [App Review Guidelines 5.1.1](https://developer.apple.com/app-store/review/guidelines/) |
| "Collect" includes retention beyond serving the request; Coarse Location and its definition | [App privacy details](https://developer.apple.com/app-store/app-privacy-details/) |
| Microsoft: keep the privacy policy current; Win32 products need one | [Store policies 10.5](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) |
| Access on one Worker covers all its domains; `ctx.access`; Workers with static assets do not get it; `access.dev` for local tests | [Workers and Access](https://developers.cloudflare.com/workers/configuration/cloudflare-access/) |
| Access free up to 50 users | [Zero Trust plans](https://www.cloudflare.com/plans/zero-trust-services/) |
| Custom Dashboard data sources | [Custom dashboards](https://developers.cloudflare.com/analytics/custom-dashboards/) |
| Deploying with a binding needs no permission on the bound resource | [Roles and permissions](https://developers.cloudflare.com/workers/authorization/) |
| D1 limits and prices; free-plan daily limits; Time Travel; restore of a deleted database within 7 days | [pricing](https://developers.cloudflare.com/d1/platform/pricing/), [Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/), [undelete](https://developers.cloudflare.com/api/d1/methods/undelete/) |
| Rate limiting rules on a Free zone plan | [availability](https://developers.cloudflare.com/waf/rate-limiting-rules/) |
| D1 `batch()` is one transaction; `eu` jurisdiction set at creation only | [D1 database](https://developers.cloudflare.com/d1/worker-api/d1-database/), [data location](https://developers.cloudflare.com/d1/configuration/data-location/) |
| D1 migrations in Vitest; storage is isolated per test file | [configuration](https://developers.cloudflare.com/workers/testing/vitest-integration/configuration/), [isolation](https://developers.cloudflare.com/workers/testing/vitest-integration/isolation-and-concurrency/) |
| GitHub: 60 unauthenticated requests an hour per IP; assets have `download_count` | [rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api), [release assets](https://docs.github.com/en/rest/releases/assets) |
| The app checks for an update once after each start | `docs/presenter/RELEASING.md`, "How the app updates" |
| GitHub environment `qa` deploys only from `master` | `gh api repos/plodo-io/plodo/environments/qa/deployment-branch-policies` |
| Analytics SQL binding, its scope and limits | [Workers binding](https://developers.cloudflare.com/analytics/sql-api/workers-binding/), [limits](https://developers.cloudflare.com/analytics/sql-api/limits/) |
| Web requests kept 32 days, Worker data 90 | Measured on the account, 2026-12-27 |

**Not verified:** whether Zero Trust is on (turning it on may ask for payment details); the account's Workers plan
(`ARCHITECTURE.md` assumes Paid); that a CI token can deploy the second Worker and its analytics binding; per-Worker tokens;
which rule operators a Free zone offers; how often GitHub refuses requests from Workers.
