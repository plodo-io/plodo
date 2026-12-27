# Cloudflare products for usage analytics (2026-12-27)

> Written for the earlier D1 design. PostHog now holds the events, so D1, Access, the stats page and the data table below no longer apply. The monitors, Bot Fight Mode and Network Error Logging advice still does (the stats Worker's monitor moves to `plodo-collector`).

Companion to the usage analytics design. Catalogue: the `cloudflare` skill's product map; checked against current documentation and,
where marked *seen*, against the account.

## Use
| Product | For | Set-up |
|---|---|---|
| Workers, Durable Objects (in use) | Count sessions, joins, reactions | Code |
| D1 | The consolidated database | `eu`, two databases |
| Cron Triggers | Daily downloads and metric copy | `stats/wrangler.json` |
| Access | Sign-in to the stats page | Reusable one-address policy |
| Analytics SQL binding | Copy web, Worker and object figures (*seen*) | `"analytics"` in the stats Worker only |
| Alerts → Monitors (beta) | Email when errors rise; no code | Three monitors, below |
| Workers secrets | `OWNER_EMAIL`, `ACCESS_AUD`, `GITHUB_TOKEN` | `wrangler secret put`; nothing is shared, so no Secrets Store |
| Per-Worker API tokens | Narrow the deploy tokens | See the design |
| Workers Issues (open beta, free during it) | Groups the stats Worker's exceptions and failed runs | `observability.issues.enabled` on `plodo-collector` |
| Alerts → Platform notifications, budget alert | Money | Dashboard |
| Observability: Workers Logs (in use) | Looking into a fault, 7 days | Keep on for `plodo-web`; invocation logs off for `plodo-collector` |
| WAF rate limiting | One rule on session creation | Zone |
| Turn **off** Network Error Logging | `www.plodo.io` sends `report-to`/`nel` headers (*seen*), so visitors' browsers report network failures to Cloudflare. We use none of it and the privacy policy does not name it | One zone toggle |
| Zone HTTP, Worker, D1 and Access dashboards | Detail beyond the page | Nothing to set up |

## Optional, the owner decides
| Product | What it would give | Cost of saying yes |
|---|---|---|
| Workers Issues on `plodo-web` too | The same for the public service | Occurrences keep request details 7 days, which can include URLs with session codes (the policy's 7 days for request logs). Never add session ids as attributes or connect outside automations |
| Email Service | A weekly summary by email. Sending to a verified address of the account is free | A sending domain or routing on plodo.io, a binding, a small piece of code |

## Not now
| Product | Why |
|---|---|
| Workers Analytics Engine | 3 months; dashboard charts did not work for daily totals; D1 does the job |
| Custom Dashboards | Cannot read D1. Usable for ad hoc traffic and log views |
| Web Analytics, Zaraz | JavaScript in the visitor's browser: outside the red line. Web Analytics is not on plodo.io (*seen*; the CSP would block it) |
| Workers Traces | For latency faults, not for usage. Counts against the observability allowance |
| Logpush, Tail Workers, Log Explorer | Raw per-request data; we want totals |
| Basin (Pipelines, Catalog, SQL), R2 | Event lake with no viewer; far more than daily totals need |
| Queues, Workflows | One small daily job; repeats are harmless |
| KV, Vectorize, Workers AI, Hyperdrive, Containers | No matching need |
| **Bot Fight Mode: keep off** | It turns on JavaScript Detections, which cannot be disabled and inject a script into visitors' pages (outside the red line), and it may challenge the presenter app's API calls with no exception possible. `SECURITY.md` and `STATUS.md` advise turning it on: remove that |
| GraphQL Analytics API | Needs an API token; the SQL binding does not |
| Workers Builds | The GitHub workflow already has the approval gate and smoke tests |
| Health Checks | Not on a Free zone (Pro and up) |
| Turnstile | For abuse of forms; there is no form. Revisit for ratings |
| Flagship | Feature rollout, not measurement |

## Existing telemetry: what goes into the database
| Source (dataset) | Kept by Cloudflare | Into D1 | Seen on the account |
|---|---|---|---|
| `events.httpRequests` | 32 days | yes (`cf_front`, `cf_requests`, `cf_errors`) | yes |
| `events.workersInvocations` | 90 days | yes (`cf_worker`) | yes |
| `events.durableObjectsInvocations` | not measured | yes (`cf_session_calls`) | yes |
| `events.workersSubrequests`, `events.d1Queries`, `states.d1Storage` | not measured | no: operations detail, dashboard is enough | yes |
| `events.accessLoginRequests` | not measured | no: sign-ins are read in Zero Trust | yes |
| `events.rumPageloadEvents` | not measured | **never**: the account's other sites | yes |
| `logs.workersLogs` | 7 days | **never**: URLs with session codes, IP addresses | yes |
| Firewall and rate-limit events | 31 days | no: not available through the binding | no |

**What this means for safety:** the binding reads the whole account, including other sites' figures and these logs. Only the stats
Worker has it, its queries are constants, and a test refuses `logs.` and `rum` in any query.

## Monitors (owner, after release)
For monitors 1 and 2 set **evaluation window and execution interval 15 minutes** (the default interval can be one minute). Check
each preview before saving. Start at `> 2`: traffic is small, and an outage seen by five people must not stay silent.
1. **Worker errors**, `> 2`:
   `SELECT COUNT(*) AS value FROM events.workersInvocations WHERE accountTag = '<id>' AND scriptName = 'plodo-web' AND status NOT IN ('success', 'clientDisconnected', 'responseStreamDisconnected')`
2. **Server errors**, `> 2`:
   `SELECT COUNT(*) AS value FROM events.httpRequests WHERE accountTag = '<id>' AND clientRequestHttpHost IN ('www.plodo.io', 'api.plodo.io') AND edgeResponseStatus >= 500`
3. **Stats job failed**, `> 2`: Manual mode (the query has its own 2-hour range), execution interval 15 minutes, repeat notification
   24 h. The range is longer than the interval, so the three nightly tries always fall in one window.
   `SELECT COUNT(*) AS value FROM events.workersInvocations WHERE accountTag = '<id>' AND scriptName = 'plodo-collector' AND timestamp >= NOW() - INTERVAL '2' HOUR AND status != 'success'`

They fire on failing requests. None notices a site that nobody is reaching, or a job that never starts; the page's "last successful run" shows the latter.

Sources: [Workers Issues](https://developers.cloudflare.com/workers/observability/issues/), [Bot Fight Mode](https://developers.cloudflare.com/bots/get-started/bot-fight-mode/), [datasets](https://developers.cloudflare.com/analytics/sql-api/datasets/), [monitors](https://developers.cloudflare.com/notifications/monitors/),
[notifications](https://developers.cloudflare.com/notifications/notification-available/), [email pricing](https://developers.cloudflare.com/email-service/platform/pricing/),
[health checks](https://developers.cloudflare.com/health-checks/), [NEL](https://developers.cloudflare.com/network-error-logging/),
[Workers Logs](https://developers.cloudflare.com/workers/observability/logs/workers-logs/), [observability pricing](https://developers.cloudflare.com/observability/pricing/).
