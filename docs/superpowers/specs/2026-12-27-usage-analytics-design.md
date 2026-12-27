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
| `session_unused` | | a session deleted without the presenter ever connecting |
| `download` | `macos_dmg`, `windows_setup`, `windows_zip`, `macos_update` | daily, from GitHub |
| `download_version` | release tag | daily, installers and updates of that release |
| `update_check` | | daily, downloads of `latest.json` |
| `reaction` | emoji or `other` | an accepted vote |
| `session_reactions` | `0`, `1-9`, `10-49`, `50-199`, `200+` | once per started session, when it ends |

Already in the Cloudflare dashboard with no work: site and API traffic, status codes (failed joins are 404, rate limits 429), Worker
and Durable Object metrics. Store installs stay in the Microsoft and Apple dashboards.

Reading the numbers, to be repeated in `ANALYTICS.md`:
- An "audience link" is one join: a reload makes a new one, so people can be counted twice.
- `update_check` is roughly app launches of the downloads that update themselves (the app checks once after each start); not people.
- `windows_setup` mixes new installs and updates. Downloads include bots: today every release file has at least one download.
- A deploy, or the server resetting a session, can lose up to a minute of counts and count a person who reacts again twice.
- After 30 minutes without a presenter a session is summed up: a talk resumed after a longer break adds joins and reactions, but
  no more duration, size or `participants`. All-day events look shorter and smaller than they were.
- Anyone can create sessions and inflate the totals; they are not authenticated.
- Our own deploy smoke test adds one `session_unused` per deploy.
- At today's volume a day with one session describes that one session, though nothing says whose it was.

## Approaches
- **A. Workers Analytics Engine and a saved view in the Worker's Metrics tab.** Least code; data is kept three months.
- **B. A plus daily totals in D1.** Chosen. History from day one; the Cloudflare dashboard is the one place.
- **C. B plus an own page behind Cloudflare Access.** If the dashboard cannot show what is needed.

## Decisions
- **D1 is written as things happen; Analytics Engine gets yesterday's totals once a day from D1.** So Analytics Engine holds daily
  totals only, with no per-event timestamps that could be matched to request logs. The charts are therefore one day behind; today's
  numbers are in the D1 console.
- Each chart point has its own Analytics Engine index, because points sharing an index are sampled (measured 2026-12-27: 90
  points came back as 10, total 954 instead of 717; with own indexes all 90, total 717).
- One dimension per record: nothing combines size, duration, hour and options.
- D1 is created in the `eu` jurisdiction and kept without a time limit (totals only). We claim no location for Analytics Engine.
- QA and production have their own database and dataset.
- Counting never changes, delays or breaks the service: writes happen after the response and failures are logged and dropped.
- A session counts as ended when the host ends it, after 30 minutes with no presenter connected, or at its 30-day limit.
- **Whether the dashboard can chart this is checked before anything is built.** Cloudflare documents a 32-day time range on the
  Metrics tab, and it is not documented whether custom SQL panels share it. If the check fails, stop and plan approach C.
- The privacy policy, the FAQ line and collection ship in the same web deploy.

## Claims checked (2026-12-27)
| Claim | Source |
|---|---|
| Storing or reading on a device needs consent unless technically necessary; visitor statistics need consent; codes given to a device or app installation are identifiers | [Datatilsynet and Digitaliseringsstyrelsen, May 2025](https://cdn.datatilsynet.dk/datatilsynet/Media/638829899950476628/F%C3%A6llesvejledning%20med%20DIGST%20-%20Cookie%20og%20lignende%20teknologier.pdf) (sections 1.4, 3.1) |
| Scope of article 5(3): app-instructed sending, headers, IP; scope is not the same as needing consent | [EDPB Guidelines 2/2023, v2.0](https://www.edpb.europa.eu/system/files/documents/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf) |
| The EU audience-measurement exemption is not law | [status, 14 December 2026](https://privacyboard.io/blog/digital-omnibus-gdpr-cookie-changes-status) (secondary source) |
| Apple consent rule and its legitimate-interest sentence | [App Review Guidelines 5.1.1](https://developer.apple.com/app-store/review/guidelines/) |
| "Collect" includes retention beyond serving the request; Coarse Location and its definition | [App privacy details](https://developer.apple.com/app-store/app-privacy-details/) |
| Microsoft: keep the privacy policy current; Win32 products need one; no consent rule found for anonymous totals | [Store policies 10.5](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) |
| Analytics Engine keeps three months; 250 points per invocation; one index | [limits](https://developers.cloudflare.com/analytics/analytics-engine/limits/) |
| 10 million points a month included | [pricing](https://developers.cloudflare.com/analytics/analytics-engine/pricing/) |
| Metrics tab panels can run SQL over Analytics Engine; time range "within the last 32 days" | [Workers metrics](https://developers.cloudflare.com/workers/observability/metrics-and-analytics/) (not yet tried on this account) |
| SQL API applies sample weights to `SUM` | [SQL API datasets](https://developers.cloudflare.com/analytics/sql-api/datasets/) |
| Analytics Engine may need enabling in the dashboard (error 10089) | [workers-sdk #9312](https://github.com/cloudflare/workers-sdk/issues/9312) (issue report) |
| D1 `batch()` is one transaction; 50 million rows written a month included; Time Travel 30 days | [D1 database](https://developers.cloudflare.com/d1/worker-api/d1-database/), [pricing](https://developers.cloudflare.com/d1/platform/pricing/), [Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/) |
| D1 `eu` jurisdiction, set at creation only | [data location](https://developers.cloudflare.com/d1/configuration/data-location/) |
| D1 migrations in Vitest; storage is isolated per test file | [configuration](https://developers.cloudflare.com/workers/testing/vitest-integration/configuration/), [isolation](https://developers.cloudflare.com/workers/testing/vitest-integration/isolation-and-concurrency/) |
| GitHub: 60 unauthenticated requests an hour per IP; assets have `download_count` | [rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api), [release assets](https://docs.github.com/en/rest/releases/assets) |
| The app checks for an update once after each start | `docs/presenter/RELEASING.md`, "How the app updates" |
| GitHub environment `qa` deploys only from `master` | `gh api repos/plodo-io/plodo/environments/qa/deployment-branch-policies` |
