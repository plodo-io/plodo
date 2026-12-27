# Usage analytics: design

Approved direction (owner, 2026-12-27). Replaces the D1 and own-page design, which is in git history.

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
- **Never sent:** IP address, user-agent string, full referrer or URL, session code, audience id, free text.
- No identifier outlives a session. A **participant number** (hash of the audience id with a secret per session, which is deleted
  with the session) tells participants apart within one session.
- Events are personal data in a weak sense (single, timestamped): processing agreement with PostHog, PostHog named in the privacy
  policy, limited retention.

## Where it goes
PostHog Cloud **EU**. 1,000,000 events a month free, ingestion stops at the limit; kept 1 year (2 paid). IP discard on, GeoIP off,
person profiles off. Capture v1 (`/i/v1/analytics/events`).

## Events
Every event carries `$geoip_disable` and, for sessions, `session` (a random analytics id, not the code; also the distinct id).

| event | properties | made by |
|---|---|---|
| `session_created` | `option_count`, `emojis`, `app_version`, `country` | session object |
| `session_started` (presenter connects) | `seconds_since_created` | session object |
| `presenter_disconnected`, `session_reconnected` | | session object |
| `join` | `participant`, `country`, `device`, `os`, `browser`, `language` | session object |
| `reaction` | `participant`, `emoji` (listed or `other`) | session object |
| `session_ended` | `reason` (`host`, `expired`), `duration_seconds` since start, `reactions_dropped`; only for started sessions | session object |
| `page_load` | `page`, `country`, `device`, `os`, `browser`, `language`, `referrer_host`, `utm_source`, `utm_medium`, `utm_campaign` | Worker |
| `download_click` | `target` (`macos`, `windows`), `country`, `device`, `os`, `referrer_host` | Worker |
| `video_played` | `country`, `device` | Worker |
| `latest_requested` | `from` (`app`: an install that cannot update itself asked for a version; `site`: the download buttons loaded), `app_version`, `country` | Worker |
| `download_total` | `asset`, `version`, `total` so far | collector, from GitHub |
| `cloudflare_day` | `metric`, `host`, `status`, `count` | collector |

Counts such as audience size, reactions per session or time to first reaction are not sent: they are queries over these.
PostHog's "unique users" means sessions (or single requests), not people.

## Parts
- **`plodo-web`:** builds the events. The session object holds them **in memory** and sends a batch every 10 seconds or 200 events;
  a deploy or crash can lose up to 10 seconds. One send runs at a time; a failed batch is retried after a growing delay and dropped after three attempts;
  the buffer is capped; at most 20,000 reactions are recorded per session; nothing delays or breaks the service. Without the `POSTHOG_TOKEN` secret nothing is sent (QA, tests).
- **Plain addresses** (owner, 2026-12-27): the site's router moves from `/#/start/CODE` to `/start/CODE`, so the server sees which
  page is loaded. Old links and QR codes are forwarded in the browser and count as `home`. The presenter app's QR code and links
  change too; the site ships first. A page load records the page type (`home`, `join`, `session`, `privacy`, `terms`), never the
  path. The code then appears in Cloudflare's request logs for page loads as well, as it already does for other requests. There are
  still no visitors or visits. Routing was checked on Cloudflare with a temporary Worker, since deleted.
- **Download buttons** go through `/go/macos` and `/go/windows`, which redirect to the file. Clicks on GitHub's own pages are not seen.
- **`plodo-collector`** (new): cron only, no route, no `workers.dev`. Holds the Analytics SQL binding (it reads the whole account,
  so `plodo-web` does not get it). Constant queries, fixed hosts, never `logs.` or `rum`. Event ids are made from day and
  dimensions, so sending a day again does not count it twice (seen on capture's older endpoint).

## Also
Cloudflare monitors, Bot Fight Mode off, Network Error Logging off: `2026-12-27-cloudflare-products.md`. The privacy policy, FAQ,
App Privacy answers (now also Coarse Location) and store description change **before** collection starts.

## Limits
A scripted flood can use up the month's events (collection stops, the service does not; the account has no card or a billing limit of 0, else it is charged). Running app installs are best read from the `update_check` download total: a normal build checks GitHub, not us. No comparison beyond retention. Data
leaves Cloudflare. `video_played` is approximate. Bots are included, marked `device: bot` where recognised.

## Not in this plan
Anything the app or site would have to send or store (issue #110), ratings, participation in the app (issue #113), sales.

## Approaches considered
PostHog with server-side events (chosen); Analytics Engine plus Basin (charts for 3 months only); D1 with our own page.

## Tried (2026-12-27, synthetic data)
26,951 events to an EU project, a nine-chart dashboard, no IP or country stored, re-sent events not counted twice, one event through
capture v1. Not tried: sending from a Worker.
