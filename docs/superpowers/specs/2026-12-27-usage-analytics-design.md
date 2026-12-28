# Usage analytics: design

Approved direction (owner, 2026-12-27; simplified 2026-12-28 to let PostHog do more). The owner's decisions; how it works,
what is recorded and its limits: `../../web/ANALYTICS.md`. App events and what needs consent: `2026-12-28-usage-events.md`.

## Intent
The owner follows whether plodo is succeeding in one place: product usage, business events and website traffic. Every event is
kept with its own time; totals are queries over events.

## The line (owner, 2026-12-27)
Legislation is the only limit; plodo's earlier own rules do not bind. **Collect as much as possible without consent now; add more
with consent later** (issue #110, a separate plan).

- This plan adds **no new header, cookie or storage** in the app or the site. It records what already reaches our server, with one
  addition: download buttons pass through our server (`/go/*`) on their way to the file, so that clicks can be counted.
- **Basis:** GDPR legitimate interest (article 6(1)(f)); see `../../web/ANALYTICS.md`.
- **Visitors (owner, 2026-12-28):** for the front, privacy and terms pages, download clicks and video plays, the Worker passes
  the IP address and browser string to PostHog in its cookieless mode. PostHog hashes them with a salt that changes daily into
  an anonymous visitor ID and does not store them. This gives daily visitors, visits and visit → download. Never for join or
  session pages, joins, reactions or app requests. One exception: a join link from an app not yet updated (`/#/start/CODE`)
  reaches the server as the front page, so it is counted as a visit to it (without the code). Front-page visitors include audience.

- **Plain addresses** (owner, 2026-12-27): `/start/CODE` instead of `/#/start/CODE`, so the server sees which page is loaded.
  The old `#/` links and QR codes keep working for a transition period (owner, 2026-12-28).
- The privacy policy, the FAQ, the App Privacy answers and the store description change **before** new collection starts.

## Facts behind the design
- `posthog-node` batches on its own timer only without its `waitUntil` option, which sends one request per event.
- `plodo-collector` exists although PostHog has a GitHub connector: that gives only each file's current total, so history needs
  an event of our own each day.

## Not in this design
Ratings, participation in the app (issue #113), sales.
