---
name: add-usage-event
description: Add or change a usage analytics event or one of its properties, in the presenter app or the Worker, so that nothing is dropped silently and the documents stay true. Use when asked to record, track, count or measure something, to add a property or an allowed value to an event, or when a new setting should be reported.
---

# Add or change a usage event

First read `docs/web/ANALYTICS.md` ("Events", "Never sent"). One limit comes before any code:

- What is recorded without consent, and what only after the user's yes, is the owner's line. A new kind of data, a new
  identifier, or anything that changes what the privacy policy says is the owner's decision: ask, do not decide.

## An event the app sends (only after a yes)
The server drops what it does not list, without a word, so both sides change together, and **the site is deployed before an
app that sends something new is released**. `presenter/ci/check-site.sh` does not notice a missing name: say so in the pull
request.

The list is in the site's Worker (`plodo-web`); `plodo-collector` only sends the nightly public figures.

1. The type: `AppEvent` in `presenter/crates/plodo-core/src/app/telemetry.rs`, and `every_event()` in
   `presenter/crates/plodo-core/src/app/tests.rs`, which must list every variant and value. A setting also has a table of
   intents and reported values in that file.
2. Write the shared fixture: `(cd presenter && PLODO_WRITE_FIXTURES=1 cargo test -p plodo-core the_server_is_tested_with_every_event)`.
   It rewrites `web/test/fixtures/app-events.json`.
3. The server's list: `EVENTS` (and `SETTINGS`) in `web/src/worker/app-events.ts`. Name each property and its allowed values.
4. `(cd web && npx vitest run test/worker/app-events.test.ts)` sends the fixture: it fails until the server lists the new event.
5. The catalogue: `docs/superpowers/specs/2026-12-28-usage-events.md`, section "App".

## An event the server records
1. Build it where its kind lives in `web/src/worker/`: `site-events.ts` (pages, downloads, the video), `session-analytics.ts`
   (a session's events), `request-context.ts` (what is read from a request). Sending runs after the response and never changes it.
2. Tests: `web/test/worker/site-events.test.ts`, `session-analytics.test.ts`, `analytics.test.ts`. Tests never reach PostHog.
3. The table in `docs/web/ANALYTICS.md`, "Events": the question it answers, when it is sent, its properties.

## Always
- Check the privacy policy (`web/src/client/views/PrivacyPolicy.vue`), the FAQ, the App Privacy answers and the store
  description (`docs/presenter/STORE-LISTING.md`) against what is now recorded. They change before collection starts, and the
  text is the owner's: if it no longer fits, stop and ask.
- If the reading of a figure has a catch (sent twice, a running total, bots), add it to "Limits of the numbers".
