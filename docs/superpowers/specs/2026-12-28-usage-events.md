# Business events: what we record, and what needs consent

The catalogue behind `2026-12-27-usage-analytics-design.md` (server, built first) and
the section "App" below (app, built second, issue #110).

## Basis
- **Server:** recorded from requests our server answers anyway (legitimate interest, GDPR article 6(1)(f)).
- **Server, visitor:** also passes the IP address and browser string to PostHog, which makes a daily anonymous ID and drops
  both.
- **Public:** figures about no one (GitHub totals, Cloudflare counts).
- **Consent:** anything the app would send or store for statistics (ePrivacy article 5(3)). Nothing is sent without a yes.

## Server: recorded without consent
The events, their properties and how to read them: `../../web/ANALYTICS.md`, "Events" and "Limits of the numbers". Sales and
sponsorships happen elsewhere (stores, GitHub Sponsors) and are not recorded.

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
