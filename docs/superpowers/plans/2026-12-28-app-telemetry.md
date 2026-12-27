# App Telemetry (opt-in) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ask presenters once whether the app may share usage data; after a yes, send the app events so that retention and in-app use are visible (issue #110).

**Architecture:** `plodo-core` holds the answer and turns intents into effects; `plodo-app` posts them to our own `plodo-web`, which accepts only listed events and values and forwards them to PostHog. No PostHog SDK in the app; PostHog never sees the presenter's address.

**Tech Stack:** Rust (Rune app), Cloudflare Workers, `posthog-node` from the server plan.

**Spec:** `docs/superpowers/specs/2026-12-28-usage-events.md`, "App". **Build after** `2026-12-27-usage-analytics.md`.

## Global Constraints
- Without a yes: no request to `/v1/app/events`, no install ID created or stored, no `X-Install-Id` header. Only "the question was asked" is stored.
- Yes and No are equal buttons with nothing preselected. The page names PostHog and the purpose and links to the privacy policy.
- Switching off in Settings stops sending at once and deletes the install ID and anything queued.
- Events and properties exactly as in the catalogue; every value from a fixed set or a number. No free text, paths, codes, names or log text.
- Sending never blocks or delays the UI, is never retried across restarts and shows no error.
- Copy, exact. Title: `Help improve plodo?` Body: `plodo can tell its maker which features you use and what goes wrong, with a random ID for this installation. No names, session codes or anything you type. The data is stored in the EU by PostHog, and you can switch this off in Settings.` Buttons: `No, thanks`, `Share usage data`. Link: `Privacy policy`. Settings row: `Share usage data`.
- CVI, layout and local checks per `CLAUDE.md`: this is the one place two buttons carry equal weight (both tinted chips; no primary).

## Review Focus
1. Offline, or the server answers 429 or 500: the app behaves as without telemetry (Task 3).
2. The answer changes while events are queued: nothing is sent after a no (Task 1).
3. The window is closed on the question, or the app starts into a saved session: not asked again or not now, nothing sent (Tasks 1, 2).
4. A forged request puts text, or someone else's install ID, into PostHog (Task 4).
5. A store build and a direct build report the right `channel`, and the store build offers no support link (Tasks 1, 3).

---

### Task 1: The answer and the events in the core

**Files:** Create `presenter/crates/plodo-core/src/app/telemetry.rs`; modify `app/{mod,tour,strings,tests}.rs`.

**Produces:** `enum Share { Unasked, No, Yes }` (in `State` and `Restored`); `Intent::AnswerShare(bool)`, `Intent::SetShare(bool)`; `enum AppEvent` with one variant per catalogue row and typed fields (no `String`); `AppEffect::Telemetry(AppEvent)`, `AppEffect::ForgetInstall`.

**Rules:**
- A question page follows the tour's last page, and `Skip` goes to it instead of leaving. Showing it stores `No` (so closing the window is a no and it is not asked again); `AnswerShare` replaces it.
- With `tour_seen` but `Unasked` (an install from before this), the page is shown once at the next start without a saved session.
- `tour_done` is kept in memory while `Unasked` and emitted after a yes; dropped on a no. Tour drop-off therefore covers those who said yes.
- Events are emitted only while `Yes`, from the places named in the catalogue.

- [ ] **Step 1: Failing tests:** `nothing_is_emitted_without_a_yes` (drive a whole talk: no `Telemetry` effect for `Unasked` and `No`); `skip_still_asks`; `closing_on_the_question_is_a_no`; `an_old_install_is_asked_once_and_not_during_a_session`; `a_yes_emits_the_held_tour_outcome`; `switching_off_forgets`; one test per catalogue row with its exact values.
- [ ] **Step 2:** `cargo test -p plodo-core` fails. **Step 3: Implement.** **Step 4:** Passes; clippy, fmt. **Commit** `App: ask to share usage data`.

---

### Task 2: The screens

**Files:** Modify `presenter/crates/plodo-ui/src/screens/{tour,settings,tests}.rs`, `presenter/crates/plodo-app/src/scenes.rs`.

- [ ] **Step 1: Failing tests:** the question page has the exact copy, two buttons of the same style and the privacy link; Settings has the switch, off unless `Yes`.
- [ ] **Step 2:** Fails. **Step 3: Implement** (a grouped card row in Settings). **Step 4:** Passes; render the question and Settings in light and dark (`ci/render-scenes.sh`) and look at them. **Commit** `App: the question and its switch`.

---

### Task 3: Sending

**Files:** Create `presenter/crates/plodo-api/src/telemetry.rs`; modify `plodo-api/src/{lib,rest}.rs`, `plodo-app/src/{effects,net,persist,update,app}.rs`.

**Produces:** `POST {api}/v1/app/events` with `{ "install": uuid, "app_version", "os": "macos|windows|linux", "os_version": "major.minor", "channel": "direct|store", "events": [{ "name", "props", "at" }] }`, `X-App-Version`; `X-Install-Id` on session creation while sharing.

**Rules:**
- Install ID: a random UUID made at the yes, kept in preferences with the answer (`persist.rs` `KEYS`/`OWNED`), removed on a no.
- `channel` = `store` when built without `self-update`.
- A bounded queue in memory (100), sent at most every 30 s and once at quit with a 2 s limit; a failed send is dropped.

- [ ] **Step 1: Failing tests** with a local test server: body and headers; `no_request_without_a_yes`; `no_install_id_header_without_a_yes`; `a_500_changes_nothing`; `switching_off_drops_the_queue`; the preferences round trip.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** `cargo test -p plodo-api -p plodo-app`, clippy, fmt. **Commit** `App: send usage events`.

---

### Task 4: The endpoint

**Files:** Create `web/src/worker/app-events.ts`, `web/test/worker/app-events.test.ts`; modify `web/src/worker/{index,env,session-object,session-analytics}.ts`, `web/wrangler.jsonc` (rate limit `RL_EVENTS`).

**Rules:**
- `POST /v1/app/events`: JSON, at most 16 KB and 50 events, rate limited per address; unknown names, properties or values are dropped, a malformed envelope is 400, otherwise 204. The install ID must be a UUID. Forwarded with the server plan's client; distinct id = install ID, `$process_person_profile: false`, `$geoip_country_code` from Cloudflare. `at` older than a day or in the future is replaced by now.
- Create with a UUID in `X-Install-Id` adds `install` to `session_created`, `session_started` and `session_ended` only.
- Forged events can only add noise within the listed values; say so in `docs/web/SECURITY.md`.

- [ ] **Step 1: Failing tests:** `only_listed_values_pass` (free text in every field), `limits`, `install_id_only_on_presenter_events`, `posthog_down_answers_204`.
- [ ] **Step 2:** Fails. **Step 3: Implement.** **Step 4:** Passes, typecheck. **Commit** `Analytics: app events`.

---

### Task 5: Say so, then release

**Files:** `web/src/client/views/PrivacyPolicy.vue`, `web/src/client/components/Faq.vue`, `docs/presenter/STORE-LISTING.md`, `docs/web/ANALYTICS.md`.

- [ ] **Step 1:** Policy: a section `Usage data from the app (only if you say yes)` with the catalogue's content in plain words, legal basis consent (GDPR article 6(1)(a)), withdrawal by the Settings switch, one year, PostHog.
- [ ] **Step 2:** A yes-switch cannot remove what was already sent. Verify in PostHog's documentation and on test data **how events of one distinct id are deleted without person profiles**; write the route into the policy (Settings shows the install ID for such a request). Do not release without a route that was tried.
- [ ] **Step 3 (owner):** Have the question and policy wording checked. App Privacy answers and store texts.
- [ ] **Step 4:** Independent review of the branch.
- [ ] **Step 5 (owner):** Production gets the site first; only then approve an app release that asks.
