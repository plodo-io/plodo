# plodo web: instructions for coding agents

One npm package: the Cloudflare Worker (`src/worker`: API, event stream, one Durable Object per session), the Vue site
(`src/client`) and a small second Worker, the usage collector (`src/collector`, `collector/wrangler.json`). The repository's
rules (`../CLAUDE.md`) apply here too. How it fits together: `../docs/web/ARCHITECTURE.md`.

## Commands (from `web/`, Node 22)
```sh
npm ci
echo "JWT_SECRET=$(openssl rand -base64 48)" > .dev.vars    # once; `npm run dev` needs it, the tests bring their own
npm run dev -- --host 127.0.0.1                             # site and API on http://127.0.0.1:5173

npm run typecheck
npx vitest run test/worker/contract-auth.test.ts                      # one Worker test file (runs in workerd)
npx vitest run -c vitest.client.config.ts test/client/router.test.ts  # one client test file (jsdom)
npm test && npm run test:client                                       # both suites; CI runs them (`web-ci.yml`)
npm run notices     # after a change to the runtime dependencies; CI fails if public/third-party-licenses.txt is stale
```

## Rules and traps
- **Deploying is CI's job** (`web-deploy.yml`): a merge to `master` that touches `web/` goes to QA, and production waits for
  the owner's approval. A deploy, and a `wrangler secret` command, can cut open streams: never during a talk.
- **The site ships before the app that needs it** (`../docs/web/ARCHITECTURE.md`, "Release order"). The old `#/` addresses are
  still forwarded; the forwarding stays until the owner removes it.
- **Security** (`../docs/web/SECURITY.md`): a role is checked after authentication and before anything else is read from the
  request; reading a session that does not exist must create nothing; creating, joining, voting, the stream and events are rate limited. The tests named
  `contract-*.test.ts` hold these: add to them when you add a route.
- **Usage events** (`../docs/web/ANALYTICS.md`): every value taken from a request is from a fixed set or a strict pattern, else
  it is left out. Never a session code, an audience id, a full URL or anything typed. A new event or property goes into that
  file's table; check it against the privacy policy (`src/client/views/PrivacyPolicy.vue`). The app's events are listed in
  `test/fixtures/app-events.json`, which a test in `plodo-core` writes (`PLODO_WRITE_FIXTURES=1 cargo test -p plodo-core`)
  and the Worker's tests read.
- `test/worker/collector.test.ts` reads the release's file names from `../docs/presenter/RELEASING.md`: a change to that
  table, or to the names, shows up here.
- The look of the site (colours, fonts, logos) is decided in `../docs/DESIGN.md`; the tokens are in
  `src/client/styles/plodo.css`. The wording on the site is the owner's: do not reword it without saying so.
- The terms in force are `src/client/views/Terms.vue`. `design/` holds the sources of the marketing pictures and of the
  explainer video (`design/explainer/README.md`).
