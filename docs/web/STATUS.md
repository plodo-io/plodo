# plodo web: status (2026-12-20)

Plan: `PLAN.md` (reviewed once by an adversarial agent; all findings applied). QA is deployed and verified (see "Needs the
owner"); production is configured but not cut over: `www.plodo.io` and `api.plodo.io` still have their old DNS records.

CI/CD (`.github/workflows/web-deploy.yml`): a push that changes `web/` tests, deploys QA and smoke-tests it, then updates the
rolling pre-release `web-qa`. A tag `web-v*` tests, waits for approval (GitHub environment `production`, required reviewer), deploys
production and publishes a release. These releases are never "latest": `/v1/app/latest` reads the presenter downloads from the repo's
latest release.

## Production state and cutover (2026-12-20)
Set up: Worker `plodo-web` exists on the account with `JWT_SECRET` set (generated, never written down); production routes
(`www.plodo.io`, `api.plodo.io`, custom domains) are in `wrangler.jsonc`; the `production` GitHub environment requires a reviewer and
accepts only `web-v*` tags. NOT done: no production code is deployed, so the Durable Object migration, the rate-limit namespaces
(1001..1003) and the domains do not exist yet; they are created by the first production deploy.
Cutover: (1) delete the old DNS records for exactly `www` and `api` in the `plodo.io` zone (Cloudflare refuses to attach a custom
domain while other records exist; the site is down from then until the deploy ends), (2) push a tag `web-vX.Y.Z`, (3) approve the run
(its smoke test checks the new page title, `/health` and session creation), (4) check a presenter against `api.plodo.io`.
Environment separation: the QA build (`npm run build:staging`: `--mode staging` + `CLOUDFLARE_ENV=staging`) bakes in
`https://www-qa.plodo.io` and `noindex`; the production build bakes in `https://www.plodo.io`. CI fails a build that carries the other
environment's host (greps on `dist/`). The client calls the API on its own origin (`/cfg.json`: `/v1`), so each site talks to its own
API. The presenter's defaults now match: debug build to `api-qa.plodo.io`, release build to `api.plodo.io` (streams on the same
hosts, no longer the old Azure names), and the join link opens the site of the same backend.

## Done
- **Phase 0** scaffold: `web/` (Vite 7, `@cloudflare/vite-plugin` 1.72.3, Vue 3, wrangler 4.17x, vitest 5 +
  `@cloudflare/vitest-plugin`), `wrangler.jsonc` (production + `env.staging`), contract suite with captured
  `latest.yml` / `latest-mac.yml`.
- **Phase 1** API: all routes, HS256 JWT with an `epoch` claim, SQLite Durable Object per session, SSE with keepalive and
  terminate-before-200, release endpoint with the edge cache, rate limits. **59 contract tests pass** (1 todo: epoch
  reuse needs an id-injection hook). The Rust presenter's scripted run (`cargo test -p plodo-api --features live --test
  live -- --ignored`, create / stream / join / 10 votes / end) **passes against `vite dev`** with
  `PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream` (vite must listen on IPv4:
  `vite --host 127.0.0.1`).
- CI: `.github/workflows/web-ci.yml`, `web-deploy.yml` (not run yet).

## Phase 2 client (done, verified)
Vue 3 + Pinia + vue-router 4 (hash) + Bulma 1; native emoji; 18 component tests; JS 47.9 KB / CSS 34.4 KB gzip (budget 90 / 40).
Checked in a browser against `vite dev`: landing page, join by code (`/#/start/<id>`), session page on a 390 px viewport,
two taps arrive as `event: vote` frames on the host stream (heart with its variation selector intact), the download buttons
load through the Worker from the GitHub release files. Not looked at: FAQ open state, Privacy page, Lighthouse, Playwright
e2e (the plan's P2.4), `og-image`/social preview. The old demo GIF (7 MB) is a 175 KB webm / 147 KB mp4.

## Visual refresh (2026-12-20, owner request)
The client was restyled without Bulma: a small hand-written design system (`src/client/styles/plodo.css`, 4.6 KB gzip,
was 34 KB): liquid glass panels over a fixed aurora (backdrop blur + saturation, specular rim), soft colour orbs per
section, indigo to violet to cyan accent, Quicksand headings over the system font, light and dark appearance, fallbacks for
no `backdrop-filter`, Reduce Transparency, Increase Contrast and Reduce Motion. Rewritten copy and structure (hero, three
steps, four feature tiles, audience showcase, join panel, FAQ with new answers). New visuals: real screenshots of the current
desktop app (`assets/app-*.png`, rendered headless), a CSS-only reactions animation that mirrors the desktop motion (pop,
rise, sway, tilt, fade), an SVG logo with a light-toned variant for dark pages (the PNG logo is gone), the audience page
as a glass card with big tiles and a small burst on each tap. The old 7 MB demo GIF, video and the Twemoji/Font Awesome
leftovers are removed. Checked in a browser: light and dark, desktop 1280 and mobile 390, landing, join, session pages.
Not checked: Privacy page, FAQ opened beyond the first item, Safari/Firefox, a real iPhone.

## Findings that change the plan
1. **Session id alphabet:** the plan's regex `[1-9A-HJ-NP-Z]` wrongly excluded `I`. The alphabet is
   `123456789ABCDEFGHIJKLMNPQRSTUVWXYZ` (no 0, no O). Regex is `[1-9A-NP-Z]`; plan corrected.
2. **Environment selection with the Vite plugin happens at build time:** `CLOUDFLARE_ENV=staging vite build` then
   `wrangler deploy` (the `--env` flag of `wrangler deploy` has no effect on the generated config). The workflow does
   this. Plan section 2.3 / 8.6 should say so.
3. **`wrangler.jsonc` `exports` form was not tried;** the `migrations` form is used (works, dry-run clean).
4. **Rate limit state in tests persists across tests** (miniflare): tests give each request its own
   `CF-Connecting-IP`; the `Cache API` persists too (the release tests use distinct versions).

## Needs the owner (nothing here can be done from the dev machine)
- **Staging is deployed (2026-12-20)** to `https://plodo-web-staging.thinkability.workers.dev`, `https://www-qa.plodo.io` and `https://api-qa.plodo.io` (the old Azure QA DNS records for the two QA names were deleted by the owner; `www`/`api` untouched) (account thinkability ApS, which also holds the
  `plodo.io` zone). `JWT_SECRET` is set. Verified live: `/health`, create, join, the Rust client's live test, and an SSE stream held 75 s
  (`: connected` at once, keepalive every 20 s, a vote delivered within the same second). NOT yet done: the 15 min idle stream and GB-s
  reading (P0.3), k6/soak, CI deploy secrets (`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`).
- `wrangler login` (or `CLOUDFLARE_API_TOKEN` + account id), then P0.3 (SSE spike on `workers.dev`: idle stream
  15 min, keepalive, GB-s on the dashboard) and P1.7 (staging deploy).
- O1..O11 of the plan (Electron stream host 307, plan tier, token lifetime, native emoji, analytics, ...).
- `JWT_SECRET` per environment: `openssl rand -base64 32 | wrangler secret put JWT_SECRET [--env staging]`.

## Next
Phase 2 client port is done (see below), then Phase 3 hardening (k6, soak, cost reconciliation) once a staging deploy exists.
