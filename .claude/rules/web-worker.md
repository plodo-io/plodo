---
paths:
  - "web/src/worker/**"
  - "web/src/collector/**"
  - "web/test/worker/**"
  - "web/test/fixtures/**"
---

# The Worker: security

`docs/web/SECURITY.md`: a role is checked after authentication and before anything else is read from the request; reading a
session that does not exist must create nothing; creating, joining, voting, the stream and events are rate limited. The tests
named `web/test/worker/contract-*.test.ts` hold these: add to them when you add a route.
