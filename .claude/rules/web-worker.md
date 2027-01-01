---
paths:
  - "web/src/worker/**"
  - "web/src/collector/**"
  - "web/test/worker/**"
  - "web/test/fixtures/**"
---

# The Worker: security

`.private/docs/web/SECURITY.md` (the owner's machine only): a role is checked after authentication and before anything else is read from the request; reading a
session that does not exist must create nothing; creating, joining, voting, the stream and events are rate limited. The tests
named `web/test/worker/contract-*.test.ts` hold these: add to them when you add a route.

A deploy leaves a running session's object on the old code for hours (`docs/web/ARCHITECTURE.md`, "Deploying while sessions
run"): keep the Worker's calls to it and its stored rows compatible both ways (`test/worker/contract-deploy.test.ts`).
