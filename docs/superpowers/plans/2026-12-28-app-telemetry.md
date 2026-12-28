# App Telemetry (opt-in) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ask presenters once whether the app may share usage data; after a yes, send the app events so that retention and in-app use are visible (issue #110).

**Architecture:** `plodo-core` holds the answer and turns intents into effects; `plodo-app` posts them to our own `plodo-web`, which accepts only listed events and values and forwards them to PostHog. No PostHog SDK in the app; PostHog never sees the presenter's address.

**Tech Stack:** Rust (Rune app), Cloudflare Workers, `posthog-node` from the server plan.

**Spec:** `docs/superpowers/specs/2026-12-28-usage-events.md`, "App". **Build after** `2026-12-27-usage-analytics.md`.

## Global Constraints
- **Never do, and never stop to ask for, a step marked (owner):** skip it, carry on, and list it in the final report. No push, no deploy, no account change, no remote binding, nothing sent to PostHog.
- Without a yes: no request to `/v1/app/events`, no install ID created or stored, no `X-Install-Token` header. Only "the question was asked" is stored.
- Yes and No are equal buttons with nothing preselected. The page names PostHog and the purpose and links to the privacy policy.
- Switching off in Settings stops sending at once and deletes the install ID and anything queued.
- Events and properties exactly as in the catalogue; every value from a fixed set or a number. No free text, paths, codes, names or log text.
- Sending never blocks or delays the UI, is never retried across restarts and shows no error.
- Copy, exact. Title: `Help improve plodo?` Body: `plodo can tell its maker which features you use and what goes wrong, with a random ID for this installation, which is also linked to the sessions you start and their statistics. No names, session codes or anything you type. The data is stored in the EU by PostHog, and you can switch this off in Settings.` Buttons: `No, thanks`, `Share usage data`. Link: `Privacy policy`. Settings row: `Share usage data`.
- CVI, layout and local checks per `CLAUDE.md`: this is the one place two buttons carry equal weight (both tinted chips; no primary).

## Review Focus
1. Offline, or the server answers 429 or 500: the app behaves as without telemetry (Task 3).
2. The answer changes while events are queued: nothing is sent after a no (Task 1).
3. The window is closed on the question, or the app starts into a saved session: not asked again or not now, nothing sent (Tasks 1, 2).
4. A forged request puts text, or someone else's install ID, into PostHog (Task 4).
5. A store build and a direct build report the right `channel`, and the store build offers no support link (Tasks 1, 3).

---

### Task 1: The answer and the events in the core

**Files:** Create `presenter/crates/plodo-core/src/app/telemetry.rs`; modify `app/{mod,tour,strings,tests}.rs`, `presenter/crates/plodo-core/src/persist.rs` (`Prefs`), `presenter/crates/plodo-app/src/{persist,app,net,overlay_wire}.rs` (saving the answer, the `Clock` timer, `Restored` built field by field), `presenter/crates/plodo-app/src/{effects,update}.rs` (`group_of` has no wildcard; `UpdateOutcome`), `presenter/crates/plodo-ui/src/screens/{mod,setup,settings,tour,tests}.rs` (`OpenLink`, `Skip` apart from close, `page()` has no wildcard). Task 1 adds a plain, working question page with both answers; Task 2 gives it its final look and copy tests. `Telemetry` and `ForgetInstall` do nothing until Task 3. `tour::pages()` drops `Support` by slicing off the last element, which stops working once a page follows it: store builds lose `Support` and keep the question. The install ID is left to Task 3.

**Produces:** `enum Share { Unasked, No, Yes }` (in `State` and `Restored`); `Intent::AnswerShare(bool)`, `Intent::SetShare(bool)`; `enum AppEvent` with one variant per catalogue row and typed fields (no `String`); `AppEffect::Telemetry(AppEvent)`, `AppEffect::ForgetInstall`.

**Rules:**
- A question page follows the tour's last page, only while `Unasked` (once answered, a replay from Settings never asks again).
- `Skip` and closing the window are the same intent today (`EndTour`, `screens/tour.rs` and `on_close_request` in `app.rs`): split them. `Skip` goes to the question. Closing on an ordinary tour page leaves it unanswered and unasked, so it is asked at a later start.
- `State` gets `share_asked: bool` beside `share`. Showing the question sets it and saves; `Saver` (`persist.rs`) writes `No` when the state is `Unasked` and `share_asked` is true, and restore reads that `No` back. So quitting on the question is a no, while held events survive until the person answers or closes.
- Not a new installation and still `Unasked` (including installs from before the tour existed, where `tour_seen` is false): the page is shown once at the next start without a saved session.
- `app_opened` and `tour_done` are held in memory while `Unasked`, emitted after a yes, dropped on a no. Without that, the first day is missing from retention.
- `app_opened`: after both `Restored` and `DisplaysChanged`, and again when `Intent::Clock { now }` (Unix seconds) shows a new UTC day. The core has no clock and its only tick runs during a session, so `plodo-app/src/app.rs` adds an hourly timer that sends `Clock` also with the window closed and no session. At most one `app_opened` is held.
- The Settings switch is an answer too, also while `Unasked`: yes sends what is held, no drops it, and the question is not shown afterwards.
- Every change to `Yes` sends exactly one `app_opened` for that day (the held one, or a new one after an earlier no).
- Events are emitted only while `Yes`. Links are opened by the view today (`tx.open_url`, `.href`): add `Intent::OpenLink(Link)` and use it in `screens/{mod,setup,settings,tour}.rs`. The updater is its own state machine (`plodo-app/src/update.rs`): it reports with `Intent::UpdateOutcome(..)`, so the consent check stays in the core.
- `failed` with `what: stream`: once when a session's stream fails without ever having opened (a blocked network), then once per lost connection; never per retry.

- [ ] **Step 1: Failing tests:** `nothing_is_emitted_without_a_yes` (drive a whole talk: no `Telemetry` effect for `Unasked` and `No`); `skip_still_asks`; `closing_on_the_question_is_a_no`; `closing_the_tour_is_not_an_answer`; `a_replay_keeps_the_answer`; `quitting_on_the_question_is_not_asked_again` (round trip through preferences); `the_switch_answers_while_unasked`; `a_later_yes_sends_one_app_opened`; `a_stream_that_never_opens_fails_once`; `an_old_install_is_asked_once_and_not_during_a_session` (with and without `tour_seen`); `a_yes_emits_the_held_events`; `a_new_day_opens_again` (through `Clock`, without a session); `an_offline_stream_fails_once`; `switching_off_forgets`; one test per catalogue row with its exact values.
- [ ] **Step 2:** `cargo test -p plodo-core -p plodo-app -p plodo-ui` fails. **Step 3: Implement.** **Step 4:** `cargo test -p plodo-core -p plodo-app -p plodo-ui` passes; clippy, fmt. **Commit** `App: ask to share usage data`.

---

### Task 2: The screens

**Files:** Modify `presenter/crates/plodo-ui/src/screens/{mod,setup,tour,settings,tests}.rs`, `presenter/crates/plodo-app/src/{app,scenes}.rs`.

- [ ] **Step 1: Failing tests:** the question page has the exact copy, two buttons of the same style and the privacy link; Settings has the switch, off unless `Yes`.
- [ ] **Step 2:** Fails. **Step 3: Implement** (a grouped card row in Settings). **Step 4:** Passes; render the question and Settings in light and dark (`ci/render-scenes.sh`) and look at them. **Commit** `App: the question and its switch`.

---

### Task 3: Sending

**Files:** Create `presenter/crates/plodo-api/src/telemetry.rs`; modify `plodo-api/src/{lib,rest,driver}.rs`, `plodo-app/src/{effects,net,persist,update,app}.rs`; modify `presenter/crates/plodo-core/src/app/{mod,strings,tests}.rs`, `presenter/crates/plodo-ui/src/screens/{settings,tests}.rs`.

**Produces:** `POST {api}/v1/app/events` with `{ "install": uuid, "app_version", "os": "macos|windows|linux", "os_version": "major.minor", "channel": "direct|store", "events": [{ "name", "props", "at" }] }`, `X-App-Version`; `X-Install-Token` on session creation while sharing.

**Rules:**
- Install ID: a random UUID made at the yes, kept in preferences with the answer (`persist.rs` `KEYS`/`OWNED`), removed on a no.
- While sharing is `Yes`, Settings shows the install ID under the switch with a button that copies it (row label `Installation ID`, button `Copy`); it disappears on a no. The app layer makes and loads the ID and gives it to the core with `Intent::InstallId(Option<String>)`; `State` holds it for display only.
- `channel` = `store` when built without `self-update`.
- `RestClient` is built once at start: the install ID it sends must be settable and clearable while running.
- A bounded queue in memory (100), at most 50 events per request, sent at most every 30 s and once at quit with a 2 s limit; a failed send is dropped.

- [ ] **Step 1: Failing tests** with a local test server: body and headers; `no_request_without_a_yes`; `no_install_id_header_without_a_yes`; `a_500_changes_nothing`; `switching_off_drops_the_queue`; `settings_shows_the_install_id_only_while_sharing`; the preferences round trip.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** `cargo test -p plodo-core -p plodo-ui -p plodo-api -p plodo-app`, clippy, fmt. **Commit** `App: send usage events`.

---

### Task 4: The endpoint

**Files:** Create `web/src/worker/app-events.ts`, `web/test/worker/app-events.test.ts`; modify `web/src/worker/{index,env,session-object,session-analytics}.ts`, `web/wrangler.jsonc` (rate limit `RL_EVENTS` in both the top-level and the staging `ratelimits`, ids 1005 and 2005).

**Rules:**
- `POST /v1/app/events`: JSON, at most 16 KB and 50 events, rate limited per address; unknown names, properties or values are dropped, a malformed envelope is 400, otherwise 204. The install ID must be a UUID. Forwarded with the server plan's client; distinct id = install ID, `$process_person_profile: false`, `$geoip_country_code` from Cloudflare. `at` older than a day or in the future is replaced by now.
- Create with a UUID in `X-Install-Token` adds `install` to `session_created`, `session_started` and `session_ended` only. The session object's `analytics` table gets an `install` column; rows stored before this deploy have none and must still work.
- Forged events can only add noise within the listed values; say so in `docs/web/SECURITY.md`.

- [ ] **Step 1: Failing tests:** `only_listed_values_pass` (free text in every field), `limits`, `install_id_only_on_presenter_events`, `posthog_down_answers_204`.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** Passes, typecheck. **Commit** `Analytics: app events`.

---

### Task 5: Say so, then release

**Files:** `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue`, `docs/presenter/STORE-LISTING.md`, `docs/web/ANALYTICS.md`.

- [ ] **Step 1:** Policy: a section `Usage data from the app (only if you say yes)` with the catalogue's content in plain words, including the country and that the ID is linked to the sessions started and their statistics, legal basis consent (GDPR article 6(1)(a)), withdrawal by the Settings switch, one year, PostHog.
- [ ] **Step 1a:** Also rewrite what the server plan's copy says about identifiers (`In short`: "no identifier that follows you beyond one session or one day", and the random numbers under `Usage statistics`): both are false for someone who says yes. Re-check the FAQ answer.
- [ ] **Step 2:** A yes-switch cannot remove what was already sent. Read PostHog's documentation on deleting events without person profiles, and write the policy with this default: write to us with the installation ID shown in Settings, and we delete the events sent under it. Note in `docs/web/ANALYTICS.md` how, as documented, and that it is untried. `npm run test:client`, typecheck. **Commit** `Privacy: app usage data`.
- [ ] **Step 2a (owner):** Try that deletion on test data. **Blocks the app release**, not the build.
- [ ] **Step 3 (owner):** Have the question and policy wording checked. App Privacy answers and store texts.
- [ ] **Step 4:** Independent review of the branch.
- [ ] **Step 5 (owner):** Production gets the site first; only then approve an app release that asks.
