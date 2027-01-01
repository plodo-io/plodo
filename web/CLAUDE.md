# plodo web: instructions for coding agents

One npm package: the Cloudflare Worker (`src/worker`: API, event stream, one Durable Object per session), the Vue site
(`src/client`) and a small second Worker, the usage collector (`src/collector`, `collector/wrangler.json`). The repository's
rules (`../CLAUDE.md`) apply here too. How it fits together: `../docs/web/ARCHITECTURE.md`.

## Commands (from `web/`, Node 22)
```sh
npm ci
echo "JWT_SECRET=$(openssl rand -base64 48)" > .dev.vars    # once; `npm run dev` needs it, the tests bring their own
npm run dev -- --host 127.0.0.1                             # site and API on http://127.0.0.1:5173

# While editing: one file. Before a commit: typecheck and both suites (under half a minute).
npm run typecheck
npx vitest run test/worker/contract-auth.test.ts                      # one Worker test file (runs in workerd)
npx vitest run -c vitest.client.config.ts test/client/router.test.ts  # one client test file (jsdom)
npm test && npm run test:client                                       # both suites; CI runs them (`web-ci.yml`)
scripts/app-compat.sh        # after a change to the API: the app (as it is and as released) against this server; needs Rust
npm run notices     # after a change to the runtime dependencies; CI fails if public/third-party-licenses.txt is stale
```

## Rules and traps
- **Deploying is CI's job** (`web-deploy.yml`): a merge to `master` that touches `web/` goes to QA, and production waits for
  the owner's approval.
- **The site ships before the app that needs it** (`../docs/web/ARCHITECTURE.md`, "Release order"). The old `#/` addresses are
  still forwarded; the forwarding stays until the owner removes it.
- `test/worker/collector.test.ts` reads the release's file names from `../docs/presenter/RELEASING.md`: a change to that
  table, or to the names, shows up here.
- The look and the wording of the site are decided in `../docs/DESIGN.md`; the tokens are in `src/client/styles/plodo.css`.
- The download links change to a store only once that store version is live and seen working (owner).
- A planned star rating (issue #144) is about plodo, never about the talk.
- `design/` holds the sources of the marketing pictures, of the explainer video (`design/explainer/README.md`) and mockups
  (`design/mockup/`, skill `mockup`).
