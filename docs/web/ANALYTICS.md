# plodo: usage analytics

What the server records, why, and how to stop it. The events go to **PostHog Cloud EU** (Germany), kept one year (change the privacy policy before keeping them longer). Without the
`POSTHOG_TOKEN` secret nothing is sent.

The aim is to follow whether plodo is succeeding in one place: product use, business events and website traffic. Every event is
kept with its own time; totals are queries over events. Legislation is the only hard limit on what is recorded (owner): as much
as possible without consent, more only with it.

## What needs consent
- **Server, without consent:** recorded from requests the server answers anyway (legitimate interest, GDPR article 6(1)(f); see
  below). No header, cookie or storage is added in the app or the site for it.
- **Public figures,** about no one: GitHub's download totals and Cloudflare's counts.
- **Consent:** anything the app sends or stores for statistics (ePrivacy article 5(3)). The app sends nothing without a yes: see
  "App events".

Sales and sponsorships happen elsewhere (stores, GitHub Sponsors) and are not recorded.

## Events

Every event of `plodo-web` also carries what `posthog-node` adds (`$lib`, `$lib_version`, `$is_server`, `$geoip_disable`), and no
person profile is made. A property with no accepted value is left out.

| Event | Answers | Sent when | Properties |
|---|---|---|---|
| `session_created` | How much is plodo used? Which emojis? | a session is created | `option_count`, `emojis`, `app_version`, `country`; `install` with a yes |
| `session_create_refused` | Does an app version send something we refuse? | create answers 400 | `app_version`, `country` |
| `session_started` | How many sessions are presented? How long after set-up? | the presenter's first stream | `seconds_since_created` |
| `presenter_disconnected`, `session_reconnected` | Does the connection hold in real rooms? | the last stream drops; a later one opens | |
| `join` | Audience size, devices, languages | a participant joins (a silent join after a refused reaction counts again) | `participant`, `country`, `device`, `os`, `browser`, `language` |
| `join_failed` | Do people mistype or arrive too late? | join answers 404 (also the page's silent join after a refused reaction, when the session is gone) | `country`, `device`; never the code |
| `reaction` | Engagement, timing, which emojis | a vote is accepted | `participant`, `emoji` |
| `session_ended` | How long are talks? How do they end? | a session that was started is ended by the host or expires | `reason` (`host`, `expired`), `duration_seconds`, `votes_refused` (too fast), `reactions_dropped` |
| `$pageview` | Visitors, visits, sources, campaigns | the front, privacy or terms page is served | visitor properties, below |
| `download_click` | Which visitors download? Which source works? | `GET /go/macos`, `/go/windows` | `target`, visitor properties |
| `video_played` | Is the explainer watched? | the first byte range of the video is asked for | visitor properties |
| `page_load` | Do QR codes and links get opened? | a join or session page is served | `page` (`join`, `session`), `country`, `device`, `os`, `browser`, `language` |
| `latest_requested` | Which versions ask us? | `/v1/app/latest` | `from` (`app`, `site`, `other`), `app_version`, `country` |
| `download_total` | Downloads; app starts of direct installs (`latest.json`); `macos_dmg` includes Homebrew installs | nightly, from GitHub | `asset` (`macos_dmg`, `windows_setup`, `macos_update`, `windows_zip`, `update_check`), `version`, `total` |
| `cloudflare_day` | Traffic and errors beside the rest | nightly, from Cloudflare | `metric` (`front`, `requests`, `errors`, `worker`, `object_calls`), `host`, `status` (both where they apply), `count` |

**Visitor properties:** `$ip` and `$raw_user_agent` (PostHog drops them, see below), `$cookieless_mode`, `$host`, `$current_url` and
`$pathname` (built from the kind of page, never from the request), `$geoip_country_code`, `$browser`, `$os`, `$device_type`,
`$referring_domain` and `$referrer` (the other site's host name only), `utm_source`, `utm_medium`, `utm_campaign`.

**Ids.** A session's events share a random analytics id, not the session code. `participant` is a hash of the audience id with a
secret per session, which is deleted with the session. `session_create_refused`, `join_failed`, `page_load` and `latest_requested`
get a new random id each time, so "unique users" on them means nothing. The nightly events all have the id `collector`.

`emoji` and `emojis` are one of 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎, else `other`.

## App events (only after a yes)
`POST /v1/app/events` passes on the events below; `web/src/worker/app-events.ts` lists what is accepted and drops the rest. The
distinct id is `install`, a random installation ID, no person profile is made, and `app_version`, `os`, `os_version`, `channel`
(`direct`, `store`) and `$geoip_country_code` (from Cloudflare) go with each. The IP address and browser string are not passed on.

| Event | Answers | Made when (code) | Properties |
|---|---|---|---|
| `app_opened` | Retention and active installs | start (once the displays are known), and once per UTC day while running; held until the answer | `first_run`, `displays` (count) |
| `tour_done` | Where do people leave the guide? | `leave_tour` (held until the answer) | `left` (`finished`, `skipped`), `page` (`welcome`, `what`, `how`, `where`, `support`) |
| `overlay_checked` | Where does the overlay not work? | `OverlayReported` | `click_through`, `on_top`, `placement` |
| `setting_changed` | Which layouts and options are used? | `SetLayout`, `SetGlow`, `SetDensity`, `SetCelebrate`, `SetPinned`, `ChooseDisplay` | `name`, `value` (display: `changed`, no name) |
| `invite_used` | How do presenters invite? | `CopySessionId`, `CopyJoinLink`, `CopyJoinQr`, `ToggleJoinWindow` (opening) | `how` (`code`, `link`, `qr`, `screen`; `page` from releases up to 2.0.x that could open the join page) |
| `recap_copied` | Is the recap worth it? | `Copied(RecapPicture)`: the card is on the clipboard | |
| `failed` | What breaks for people? | `CreateFailed`, `StreamEnded`, `EndFailed`, update failures | `what` (`create`, `stream`, `end`, `update_check`, `update_download`, `update_restart`), `status` (create and end only); `stream` once if it never opens, then once per lost connection, not per retry |
| `update_answered` | Do people take updates? | `InstallAnswer` (*Update*, or the line put away), `RestartAnswer` (only a restart offered after a session) (direct builds) | `step`, `accept` |
| `link_opened` | Interest in support, issues, source | a link in Settings, the setup footer or the tour | `link` (`support`, `issue`, `source`, `licences`, `site`, `terms`, `privacy`) |

With a yes, `session_created` carries the same ID as `install`; no other session event does, and the session object does not
store it. The session's later events share its analytics id, so joins and reactions **can be linked to the install**, also when
sharing is switched off during the session; the question in the app and the privacy policy say so. A session started after
switching off carries no ID. Anyone can post to the address, so the figures can hold made-up events (`SECURITY.md`).

### Deleting on request
The privacy policy promises this to anyone who writes with the installation ID from Settings. **The steps follow PostHog's documentation**
([Data deletion](https://posthog.com/docs/privacy/data-deletion)). The events have no person profile, so deleting a
person does not reach them. An organisation admin or owner makes a request with a query for the events:

1. Check that the ID is a UUID, and ask the person to switch sharing off first: a request takes only the events that exist when it
   is processed.
2. In PostHog: *Settings, Project, Danger zone, Deletion requests, New deletion request*. The query returns one column of uuids. It
   must cover both places the ID can be: the distinct id (app events) and the `install` property (`session_created`).
   ```sql
   SELECT uuid FROM events WHERE distinct_id = '<id>' OR properties.install = '<id>'
   ```
3. Run it, compare the number of matches with what you expect, and submit. It cannot be undone.
4. PostHog reviews the request and deletes in a weekly batch, usually at the weekend. Backups keep the events about two weeks more.

The other events of those sessions (joins, reactions, start and end) stay: with that `session_created` gone, nothing ties them to the installation.

## Never sent
A full referrer or URL, a session code, an audience id, or anything typed (a custom reaction is `other`). Never a name (display names included), log text,
an error message or a file path. Left out as noise: emoji slot clicks before Start, tab switches and stats samples. No field asks for a name; the one free text is what a campaign tag in a
link says (`utm_*`: up to 40 letters, digits, `_`, `.` or `-`), so put no names in campaign links. The IP address and
the browser string only on the three visitor events (`$pageview`, `download_click`, `video_played`), never on another. This is about events: Cloudflare's own request logs (7 days) and HTTP analytics (about a
month) can hold the IP address, the browser string and addresses with session codes. The app's install ID should not be in them: it travels in the body of its events, which is not logged, and in the header `X-Install-Token`, whose value
Cloudflare's documentation says is redacted. A campaign tag (`utm_*`) shaped like a session code is dropped, which includes real names such as `may-day`.

## Counting visitors
No cookie, nothing stored in the browser. For the visitor events the Worker passes the IP address and the browser string to PostHog
in its cookieless mode. PostHog hashes them with a salt that changes daily into a visitor id that does not show who the visitor is, and does not keep them. The
project must have **cookieless tracking on** (without it PostHog drops these events), **IP discard on** and GeoIP off. A request
without an IP address or a browser string is not counted. For this, the pages go through the Worker, which records them as it
answers, and the download buttons go through `/go/*`.

## Legitimate-interest assessment
A judgement, not legal advice. It covers what is recorded without consent, not the app events above or the `install` property.

- **Purpose:** to see whether plodo is succeeding and how to improve it: product use, business events and website traffic.
- **Necessity:** the events are recorded from requests the server answers anyway. No new request header or cookie, and nothing stored in the browser. Totals cannot
  answer the questions about timing, audience size and sources, so single events with their time are kept.
- **Balance:** no accounts, and no names but what a campaign link may say; no identifier outlives a session, and the visitor id lasts a day. People would expect a
  service to count its own use; the records are not used for advertising, sold or combined with other data about a person.
- **Safeguards:** fixed sets and strict patterns for every value taken from a request; participant numbers whose secret is deleted with the session (tracing one back would need
  that secret and the audience id, which the server does not store; Cloudflare can restore an object's storage to a point in the last 30 days,
  and does not say whether that covers deleted storage); IP address and browser string not kept in the events; EU storage for one year; a processing agreement with PostHog;
  PostHog named in the privacy policy; a right to object.
- **Basis:** GDPR legitimate interest (article 6(1)(f)). Events are personal data in a weak sense (single, timestamped), and
  anyone may object.

## Limits of the numbers
**Reading them in PostHog**
- `first_run` is true only when the yes comes during the first run. Someone who closes the guide before the question and says
  yes at a later start reports `first_run: false`, so count new installs by the first event of an `install`.
- `cloudflare_day`: the same figure is sent more than once with the same uuid (two runs a night, each covering the last 3 completed
  days), possibly with a newer count. Take the **latest or the maximum per uuid** (day, `metric`, `host`, `status`); do not sum the
  copies. `front` and `errors` are parts of `requests`: do not add metrics together. Where Cloudflare samples, the counts are
  estimates.
- `download_total`: a running total per `asset` and `version`, sent twice a night with the same uuid. Take the latest or maximum per
  day; never sum it across days. Only the newest 100 releases are read.
- Filter `session_created` on `app_version` being set: the deploy smoke tests create a session without one.
- Filter `$pageview`, `download_click` and `video_played` on `$device_type` not being `bot` (`device` on `join`, `join_failed` and
  `page_load`). The smoke tests ask `/go/macos` with `HEAD`, which records no click; production's also causes a `latest_requested`
  with `from: other`.
- For talk length use `reason = host`: a session nobody ends is recorded after 30 days as `expired`.

**What is approximate or missing**
- A reload keeps its `participant` (the tab keeps its token); a new tab, or a tab that was closed, is a new one, so audience
  size still overcounts people.
- A visitor is counted per day; people sharing an address and browser count once. PostHog's bot detection does not run in cookieless
  mode. Front-page visitors include audience. Time on page and bounce rate mean little: moving within the site does not reach us.
- Old `/#/start` links (printed codes, older apps) arrive as the front page and are counted as a view of it, not as a join page load.
- `video_played` is approximate. Clicks on GitHub's own pages are not seen.
- A restart of the session object during a session loses up to a minute of `votes_refused`, `reactions_dropped` and of the
  count the cap on recorded reactions (20,000 per session) goes by (they are saved once a minute while the presenter is connected,
  and when the stream closes; what is counted with no presenter connected is saved at the next of those), loses up to 10 seconds
  of queued events, and can give a `session_reconnected` without a `presenter_disconnected`. A batch that fails three times is dropped, and the number is logged.
- Not possible without consent: whether a presenter comes back, how many presenters there are, and what happens only in the app.
- The collector's run fails, and shows as failed in Cloudflare, when a query is refused, `requests` or `worker` is empty, a day or a
  count is not one, `DAYS` is not a whole number, or PostHog refuses the events or says it is over quota. What was right is still sent.

## Stopping collection
```bash
cd web
npx wrangler secret delete POSTHOG_TOKEN --name plodo-web
npx wrangler secret delete POSTHOG_TOKEN --name plodo-collector
```
Each command deploys the Worker, so **not during an announced talk**. (QA: `--name plodo-web-staging`.) Events already in PostHog
stay until deleted there or until their year is up.
