# plodo web: status (2026-12-21)

Architecture: `ARCHITECTURE.md`. Security and capacity: `SECURITY.md`. The presenter's releases and updates: `../presenter/RELEASING.md`.

## Live

- **Production** `www.plodo.io` and `api.plodo.io`: the Worker `plodo-web`, deployed through `web-deploy` after QA has passed on the commit and a reviewer approves the run (the release `web-vX.Y.Z` and its tag are created by the workflow).
- **QA** `www-qa.plodo.io` and `api-qa.plodo.io`: `plodo-web-staging`, deployed from every merge to `master` that changes `web/`.
- CI runs only for `master` and for pull requests into it. `web-qa-*` and `web-v*` GitHub releases are pre-releases so that `/v1/app/latest`
  keeps reading the presenter's latest release.

## Verified

- 96 Worker contract tests (REST, stream, lifetime, abuse limits) and 17 client tests run on every pull request.
- The Rust presenter's scripted run against a local build of the Worker (`cargo test -p plodo-api --features live --test live -- --ignored`
  with `PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream`; `vite` must listen on IPv4: `--host 127.0.0.1`).
- The QA smoke test after every deploy: health, creating a session, the page, `/v1/app/latest`.

## Open

- **Production has not been redeployed since `web-v1.0.0`**: the security hardening, the session lifetime rules, the
  `downloads.json` based `/v1/app/latest` and the stream expiry are on QA only. Merging to `master` already queued the production deploy: approve the pending run of `web-deploy` to ship them. Until the
  first presenter release exists, `/v1/app/latest` answers 404 on production.
- Zone settings that need the Cloudflare dashboard: a rate-limiting rule on `POST /v1/sessions` and `/audience`, Bot Fight Mode, a
  billing alert, and a real HSTS max-age (the zone currently answers `max-age=0`). See `SECURITY.md`.
- Not done: a 15-minute idle stream check against Cloudflare, load and soak runs, Playwright end-to-end tests, Lighthouse, Safari and
  Firefox and a real phone, the Privacy page and FAQ beyond the first item looked at in a browser.
