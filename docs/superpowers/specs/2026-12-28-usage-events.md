# Business events: what we record, and what needs consent

The catalogue behind `2026-12-27-usage-analytics-design.md` (server, built first) and
`../plans/2026-12-28-app-telemetry.md` (app, built second, issue #110).

## Basis
A reading of the law, not legal advice.

- **Server:** recorded from requests our server answers anyway. Read strictly, the Danish guidance on statistics reaches this
  too; the owner accepts that grey area (legitimate interest, GDPR article 6(1)(f)).
- **Server, visitor:** also passes the IP address and browser string to PostHog, which makes a daily anonymous ID and drops
  both. The greyest part (owner accepted, 2026-12-28).
- **Public:** figures about no one (GitHub totals, Cloudflare counts).
- **Consent:** anything the app would send or store for statistics (ePrivacy article 5(3)). Nothing is sent without a yes.

## Server: recorded without consent

| Event | Answers | Made when | Properties | Basis |
|---|---|---|---|---|
| `session_created` | How much is plodo used? Which emojis? | a session is created | `option_count`, `emojis`, `app_version`, `country` | server |
| `session_create_refused` | Does an app version send something we refuse? | create answers 400 | `app_version`, `country` | server |
| `session_started` | How many sessions are presented? How long after set-up? | the presenter's first stream | `seconds_since_created` | server |
| `presenter_disconnected`, `session_reconnected` | Does the connection hold in real rooms? | last stream drops; a later one opens | | server |
| `join` | Audience size, devices, languages | a participant joins | `participant`, `country`, `device`, `os`, `browser`, `language` | server |
| `join_failed` | Do people mistype or arrive too late? | join answers 404 | `country`, `device`; never the code | server |
| `reaction` | Engagement, timing, which emojis | a vote is accepted | `participant`, `emoji` | server |
| `session_ended` | How long are talks? How do they end? | host or 30-day limit | `reason`, `duration_seconds`, `votes_refused` (too fast), `reactions_dropped` | server |
| `$pageview` (front, privacy, terms) | Visitors, visits, sources, campaigns | the page is served | page type, `$referring_domain`, `utm_*`, country, device, OS, browser, `$ip` and browser string (dropped by PostHog) | server, visitor |
| `page_load` (join, session) | Do QR codes and links get opened? | the page is served | `page`, `country`, `device`, `os`, `browser`, `language` | server |
| `download_click` | Which visitors download? Which source works? | `/go/macos`, `/go/windows` | `target`, as for `$pageview` | server, visitor |
| `video_played` | Is the explainer watched? | the video's first byte range | as for `$pageview` | server, visitor |
| `latest_requested` | Which versions ask us (installs that cannot update)? | `/v1/app/latest` | `from` (`app`, `site`, `other`), `app_version`, `country` | server |
| `download_total` | Downloads; app starts of direct installs (`latest.json`) | nightly, from GitHub | `asset`, `version`, `total` | public |
| `cloudflare_day` | Traffic and errors beside the rest | nightly | `metric`, `host`, `status`, `count` | public |

Read with care: a reload is a new `participant`, so audience size overcounts people; for talk length use only `reason = host`
(a session nobody ends is recorded after 30 days as `expired`).
While old `/#/start` links are in use, a join through one counts as a front-page view, not as a join page load.
A deploy or restart in the middle of a session resets the cap on recorded reactions, lowers `votes_refused` and
`reactions_dropped`, loses up to 10 seconds of queued events, and can give a `session_reconnected` without a
`presenter_disconnected`.

Queries, not events: audience size, reactions per session, time to first reaction, sessions created but never presented,
visit → download. **Not possible without consent:** whether a presenter comes back, how many presenters there are, and
everything that happens only inside the app. Sales and sponsorships happen elsewhere (stores, GitHub Sponsors).

## App: recorded only after a yes

Every event carries `install` (random ID, the distinct id), `app_version`, `os`, `os_version`, `channel` (`direct`, `store`), and the
country our server reads from the request.

| Event | Answers | Made when (code) | Properties |
|---|---|---|---|
| `app_opened` | **Retention and active installs** | start (once the displays are known), and once per UTC day while running; held until the answer | `first_run`, `displays` (count) |
| `tour_done` | Where do people leave the guide? | `end_tour` (held until the answer) | `left` (`finished`, `skipped`), `page` (`welcome`, `what`, `how`, `where`, `support`) |
| `overlay_checked` | Where does the overlay not work? | `OverlayReported` | `click_through`, `on_top`, `placement` |
| `setting_changed` | Which layouts and options are used? | `SetLayout`, `SetGlow`, `SetDensity`, `SetCelebrate`, `SetPinned`, `ChooseDisplay` | `name`, `value` (display: `changed`, no name) |
| `invite_used` | How do presenters invite? | `CopySessionId`, `CopyJoinQr`, `OpenJoinPage` | `how` (`code`, `qr`, `page`) |
| `recap_copied` | Is the recap worth it? | `CopyRecap` | |
| `failed` | What breaks for people? | `CreateFailed`, `StreamEnded`, `EndFailed`, update failures | `what` (`create`, `stream`, `end`, `update_check`, `update_download`, `update_restart`), `status` (create and end only); `stream` once if it never opens, then once per lost connection, not per retry |
| `update_answered` | Do people take updates? | `InstallAnswer`, `RestartAnswer` (direct builds) | `step`, `accept` |
| `link_opened` | Interest in support, issues, source | a link in Settings, the setup footer or the tour | `link` (`support`, `issue`, `source`, `licences`, `site`, `terms`, `privacy`) |

With a yes, the install ID also travels with session creation, so that session's server events can be joined to the install.
It is not written on joins or reactions, but they belong to the same session, so **with a yes they can be linked to the
install**. The question and the policy say so.

`first_run` is true only when the yes comes during the first run. Someone who closes the guide before the question and says yes at
a later start reports `first_run: false`, so count new installs by the first event of an `install`, not by `first_run`.

## Never recorded
Session codes, audience ids, names (including display names), log text, error messages or anything typed, file paths.
Left out as noise: emoji slot clicks before Start, tab switches, stats samples.
