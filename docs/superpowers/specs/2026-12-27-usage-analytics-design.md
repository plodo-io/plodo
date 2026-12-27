# Usage analytics: design

Draft for the owner's approval (2026-12-27). Replaces the D1 and own-page design, which is in git history.

## Intent
The owner follows whether plodo is succeeding in one place: product usage, business events and website page loads.
Every event is kept with its own time; totals are made from events, never stored instead of them.

## The red line (owner, 2026-12-27)
Collect nothing that needs consent. The current privacy policy does not bind this design; it is rewritten before launch.

- The app and the site send nothing new and store nothing new on any device. No analytics code in either.
- Events are made by our server from what it already does to provide the service.
- No persistent identifier. Never sent: IP address, user agent, referrer, country, session code, audience id, app version.
- **Participant number** (owner, 2026-12-27): a random number the server gives each audience link, new in every session, so joins
  and reactions can be told apart per participant. It is not the audience id and cannot be traced to it after the session. Nothing
  is stored on a device. It makes the events more personal, so the privacy policy says so.
- **Residual legal risk (not legal advice):** read strictly, ePrivacy article 5(3) and the Danish guidance (statistics need consent)
  reach server-side statistics too, page loads most plainly. Our basis is GDPR legitimate interest. A judgement, not a certainty.
- Single timestamped events are less clearly anonymous than totals. Hence: a random id per plodo session, no id across sessions,
  a processing agreement with PostHog, PostHog named in the privacy policy, and limited retention.

## Where it goes
PostHog Cloud **EU** (Frankfurt). Free: 1,000,000 events a month, ingestion stops at the limit, events kept 1 year (2 on
pay-as-you-go). Project settings: discard IP addresses on, GeoIP off. Events are sent with person profiles off.

## Events
| event | distinct id | properties | made by |
|---|---|---|---|
| `session_created` | session | `option_count`, `emojis` | session object |
| `session_started` (presenter connects) | session | `seconds_since_created` | session object |
| `presenter_disconnected` | session | | session object |
| `session_reconnected` | session | | session object |
| `join` | session | `participant` | session object |
| `reaction` | session | `participant`, `emoji` (fixed list or `other`) | session object |
| `session_ended` | session | `reason`, `duration_seconds`, `audience`, `joins`, `reactions`, `first_reaction_seconds` | session object |
| `latest_requested` (in the app: it has started) | random per request | `from`: `app` or `site`, told apart by the `Origin` header the server already reads | Worker |
| `page_load` | random per load | `page` (fixed list) | Worker |
| `download_total` | `collector` | `asset`, `version`, `total` so far | nightly job, from GitHub |
| `cloudflare_day` | `collector` | `metric`, `host`, `status`, `count` | nightly job |

"Session" is a random UUID made for analytics, not the session code. PostHog's "unique users" therefore means sessions.

## Parts
- **`plodo-web`** (existing): makes the session and page events. The session object buffers them (bounded, persisted like other
  state) and sends them in batches. A failed or slow send never delays or breaks the service; unsent events beyond the bound are
  dropped and counted in a log line.
- **Page loads:** `/` and the other fixed pages are added to `run_worker_first` in production, so the Worker sees them. Each load
  is then a Worker request. Bots are included; there are no visitors, visits or referrers.
- **`plodo-collector`** (new, small): cron only, no route and no `workers.dev` URL. Holds the Analytics SQL binding, which reads the
  whole account, so `plodo-web` does not get it. Constant queries over fixed hosts and our Worker; never `logs.` or `rum` datasets.
- Each nightly event has a `uuid` made from its day and dimensions, so sending a day again does not count it twice.
- **QA sends nothing:** only production has the project token (a Worker secret).
- **Dashboards** are built in PostHog. Business events added later (ratings, store installs, sales) use the same path.

## Also
- Cloudflare monitors for errors, Bot Fight Mode off, Network Error Logging off, a budget alert: see
  `2026-12-27-cloudflare-products.md`.
- Owner: sign PostHog's processing agreement, two-factor sign-in, delete the test events and the test API key.
- The privacy policy, the FAQ line and the store description ("reactions are not stored") change before collection starts.

## What the app cannot tell us
System, store or direct, overlay and layout use, copying the recap or code, settings: the app would have to send them. That is
consent territory and is not part of this work; issue #110 proposes an opt-in for one of these questions and was written against
the earlier totals design. `X-App-Version` arrives already but is not used by the server, so it stays unrecorded.

## Limits
- A scripted flood can use up the month's free events; collection then stops, the service does not.
- Retention means no comparison beyond 1 year (free) or 2 years (paid). A longer history would need our own copy; not planned.
- Data leaves Cloudflare for an outside processor.

## Approaches considered
- **PostHog, server-side events.** Chosen: events, dashboards and SQL ready made.
- **Analytics Engine and Basin.** Stays on Cloudflare; charts only for 3 months, two stores.
- **D1 and our own page.** Daily totals or our own event store, and a page to maintain.

## Tried (2026-12-27, synthetic data)
26,951 events sent from a script to an EU project; dashboard of nine charts built through PostHog's API, each returning data; no
IP address or country stored. Not tried: the newer capture endpoint (the build should use it), sending from a Worker.
