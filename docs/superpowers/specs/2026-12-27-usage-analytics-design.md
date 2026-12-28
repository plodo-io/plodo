# Usage analytics: design

Approved direction (owner, 2026-12-27; simplified 2026-12-28 to let PostHog do more). Replaces the D1 and own-page design,
which is in git history. **The events, their purpose and what needs consent: `2026-12-28-usage-events.md`.**

## Intent
The owner follows whether plodo is succeeding in one place: product usage, business events and website traffic. Every event is
kept with its own time; totals are queries over events.

## The line (owner, 2026-12-27)
Legislation is the only limit; plodo's earlier own rules do not bind. **Collect as much as possible without consent now; add more
with consent later** (issue #110, a separate plan).

- This plan adds **no new header, cookie or storage** in the app or the site. It records what already reaches our server, with one
  addition: download buttons pass through our server (`/go/*`) on their way to the file, so that clicks can be counted.
- **Legal position (a judgement, not legal advice):** ePrivacy article 5(3) and the Danish guidance (statistics need consent),
  read strictly, reach server-side statistics too: most for page loads, country, device and referrer, which are read from request
  details for statistics. Basis: GDPR legitimate interest (article 6(1)(f)). The owner accepts this grey area.
- **Never sent:** full referrer or URL, session code, audience id, free text. IP address and browser string only as below.
- **Visitors (owner, 2026-12-28):** for the front, privacy and terms pages, download clicks and video plays, the Worker passes
  the IP address and browser string to PostHog in its cookieless mode. PostHog hashes them with a salt that changes daily into
  an anonymous visitor ID and does not store them. This gives daily visitors, visits and visit → download. Never for join or
  session pages, joins, reactions or app requests. One exception: a join link from an app not yet updated (`/#/start/CODE`)
  reaches the server as the front page, so it is counted as a visit to it (without the code). Front-page visitors include audience.
- No other identifier outlives a session, and the visitor ID lasts a day. A **participant number** (hash of the audience id with a secret per session, which is deleted
  with the session) tells participants apart within one session.
- Events are personal data in a weak sense (single, timestamped): processing agreement with PostHog, PostHog named in the privacy
  policy, limited retention.

## Where it goes
PostHog Cloud **EU**. 1,000,000 events a month free, ingestion stops at the limit; kept 1 year (2 paid). IP discard on, GeoIP off
(we send the country from Cloudflare), person profiles off, **cookieless tracking on** (without it PostHog drops visitor events).
Sent with PostHog's own library, `posthog-node` (pinned), which batches, retries and caps.

## Events
The table in `2026-12-28-usage-events.md`, "Server". Every session event's distinct id is `session`, a random analytics id, not
the code. PostHog derives no device, browser, OS or campaign from server events, so the Worker reads them and sets `$browser`,
`$os`, `$device_type`, `$geoip_country_code` and `utm_*` itself.

## Parts
- **`plodo-web`:** builds the events. The session object keeps one library client, which holds events in memory and sends a
  batch every 10 seconds or 200 events; a deploy or crash can lose up to 10 seconds. A failed batch is tried three times with
  growing delays and then dropped, and the number lost is logged; the queue is capped at 1,000; at most 20,000 reactions are
  recorded per session; nothing delays or breaks the service. Without the `POSTHOG_TOKEN` secret nothing is sent (QA, tests).
- **Plain addresses** (owner, 2026-12-27): the site's router moves from `/#/start/CODE` to `/start/CODE`, so the server sees which
  page is loaded. **Backward compatible:** old `#/` links and QR codes keep working for a transition period (owner, 2026-12-28): they are
  forwarded in the browser and count as `home`. The presenter app's QR code and links
  change too; the site ships first. A page load records the page type (`home`, `join`, `session`, `privacy`, `terms`), never the
  path: the address sent to PostHog is built from the type. The code then appears in Cloudflare's request logs for page loads as well, as it already does for other requests. Routing was checked on Cloudflare with a temporary Worker, since deleted.
- **Download buttons** go through `/go/macos` and `/go/windows`, which redirect to the file. Clicks on GitHub's own pages are not seen.
- **GitHub and Cloudflare figures: `plodo-collector`** (new). PostHog's GitHub connector (tried) has each file's download count,
  but only the current total, so history needs our daily event; the connector is not needed. PostHog's Cloudflare connector
  brings account set-up, not traffic. So a small Worker stays: cron only, no route, no `workers.dev`. Holds the Analytics SQL binding (it reads the whole account,
  so `plodo-web` does not get it). Constant queries, fixed hosts, never `logs.` or `rum`. Event ids are made from day and
  dimensions, so sending a day again does not count it twice (seen on capture's older endpoint).

## Also
Cloudflare monitors, Bot Fight Mode off, Network Error Logging off: `2026-12-27-cloudflare-products.md`. The privacy policy, FAQ,
App Privacy answers (now also Coarse Location) and store description change **before** collection starts.

## Limits
A reload is a new participant. A session never ended is recorded at 30 days. Visitor counts are per day: a returning visitor is new the next day, people sharing an address and browser count once, and
PostHog's bot detection does not run in this mode (we mark bots ourselves). Time on page and bounce rate mean little, since
moving within the site does not reach the server. A scripted flood can use up the month's events (collection stops, the service does not; the account has no card or a billing limit of 0, else it is charged). Running app installs are best read from the `update_check` download total: a normal build checks GitHub, not us. No comparison beyond retention. Data
leaves Cloudflare. `video_played` is approximate. Bots are included, marked `device: bot` where recognised.

## Not in this plan
Anything the app or site would have to send or store (issue #110, `../plans/2026-12-28-app-telemetry.md`), ratings, participation in the app (issue #113), sales.

## Approaches considered
PostHog with server-side events (chosen); Analytics Engine plus Basin (charts for 3 months only); D1 with our own page.

## Tried (2026-12-27 and 28, synthetic data)
26,951 events to an EU project, a nine-chart dashboard, re-sent events not counted twice. `posthog-node` 6.13.5 from a local
Worker and Durable Object: arrives, sends on its own timer (only without the `waitUntil` option, which sends per event), adds only `$lib`, `$lib_version`, `$is_server`, `$geoip_disable`;
against a server answering 503 or hanging it retries, drops, reports it to an `error` listener and goes quiet, and the final send does not delay the answer.
Cookieless mode: one visitor ID per address and browser across pages, IP and browser string not stored, a country set by us
kept. Weekly retention of made-up installs is correct with person profiles off.
Not tried: a deployed Worker (Task 6 does, on QA), and PostHog's web analytics
pages with these events (Task 6 checks).
