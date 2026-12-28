---
paths:
  - "presenter/crates/plodo-core/src/app/telemetry.rs"
  - "presenter/crates/plodo-app/src/usage.rs"
  - "presenter/crates/plodo-api/src/telemetry.rs"
  - "web/src/worker/{analytics,app-events,request-context,session-analytics,site-events}.ts"
  - "web/src/collector/**"
---

# Usage events

`docs/web/ANALYTICS.md` says what is recorded and what is never sent. Every value taken from a request is from a fixed set or
a strict pattern, else it is left out: never a session code, an audience id, a full URL or anything typed. Sending runs after
the response and never changes it. To add or change an event, property or value, use the skill `add-usage-event`.
