# plodo web: status (2026-12-26)

Architecture: `ARCHITECTURE.md`. Security and capacity: `SECURITY.md`. The presenter's releases and updates: `../presenter/RELEASING.md`.

## Live

- **Production** `www.plodo.io` and `api.plodo.io`: the Worker `plodo-web`, deployed through `web-deploy` after QA has passed on the commit and a reviewer approves the run.
- **QA** `www-qa.plodo.io` and `api-qa.plodo.io`: `plodo-web-staging`, deployed from every merge to `master` that changes `web/`.
- CI runs only for `master` and for pull requests into it. GitHub releases are the presenter's only, so `/v1/app/latest`
  always reads a presenter release.

## Verified

- Worker contract tests and client tests run on every pull request.
- The Rust presenter's scripted run against a local build of the Worker (`cargo test -p plodo-api --features live --test live -- --ignored`
  with `PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream`; `vite` must listen on IPv4: `--host 127.0.0.1`).
- The QA smoke test after every deploy: health, creating a session, the page, `/v1/app/latest`.
- 2026-12-26: the latest `web-deploy` run deployed QA and production; production `/health` answers and `/v1/app/latest` serves the
  presenter's 2.0.6.
- The join screen (a join link joins by itself): in Chromium against a local Worker.

## Open

- Zone settings that need the Cloudflare dashboard: a rate-limiting rule on `POST /v1/sessions` and `/audience`, Bot Fight Mode, a
  billing alert, and a real HSTS max-age (the zone answered `max-age=0` on 2026-12-26). See `SECURITY.md`.
- Not done: a 15-minute idle stream check against Cloudflare, load and soak runs, Playwright end-to-end tests, Lighthouse, Safari and
  Firefox, a real phone, a screen reader, the join screen on the built site under its CSP headers, the Privacy
  page, the Terms page and the FAQ (beyond its first item) looked at in a browser.
- **Owner:** the join screen's audience wording is proposed, not agreed. A server error on join shows the "check your internet
  connection" text.
- **Owner:** the join limit of 600 a minute per address was chosen without the owner.
- Consider serving the Quicksand font from the site itself instead of Google Fonts.
