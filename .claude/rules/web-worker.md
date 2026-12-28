---
paths:
  - "web/src/worker/**"
  - "web/src/collector/**"
  - "web/test/worker/**"
  - "web/test/fixtures/**"
---

# The Worker: security and usage events

- **Security** (`docs/web/SECURITY.md`): a role is checked after authentication and before anything else is read from the
  request; reading a session that does not exist must create nothing; creating, joining, voting, the stream and events are
  rate limited. The tests named
  `web/test/worker/contract-*.test.ts` hold these: add to them when you add a route.
- **Usage events** (`docs/web/ANALYTICS.md`): every value taken from a request is from a fixed set or a strict pattern, else it
  is left out. Never a session code, an audience id, a full URL or anything typed. Sending runs after the response and never
  changes it. To add or change an event, use the skill `add-usage-event`.
- The repository is public: put no capacity figures, and no limits beyond what the code already shows, into comments, tests
  or documents.
