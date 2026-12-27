# Cloudflare products for usage analytics (2026-12-27)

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
| Alerts → Monitors | Email when errors rise; no code | Two monitors, below |
| Alerts → Platform notifications, budget alert | Money | Dashboard |
| Observability: Workers Logs (in use) | Looking into a fault, 7 days | Keep on for `plodo-web`; invocation logs off for `plodo-stats` |
| WAF rate limiting | One rule on session creation | Zone |
| Zone HTTP, Worker, D1 and Access dashboards | Detail beyond the page | Nothing to set up |

## Optional, the owner decides
| Product | What it would give | Cost of saying yes |
|---|---|---|
| Email Service | A weekly summary by email. Sending to a verified address of the account is free | A sending domain or routing on plodo.io, a binding, a small piece of code |
| Turn **off** Network Error Logging | `www.plodo.io` sends `report-to`/`nel` headers (*seen*), so visitors' browsers report network failures to Cloudflare. We use none of it and the privacy policy does not name it | One zone toggle |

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

## Monitors (owner, after release; the dashboard validates the SQL on save)
1. **Worker errors**, over 15 minutes, `> 10`:
   `SELECT COUNT(*) AS value FROM events.workersInvocations WHERE accountTag = '<id>' AND scriptName = 'plodo-web' AND status NOT IN ('success', 'clientDisconnected', 'responseStreamDisconnected')`
2. **Server errors**, over 15 minutes, `> 10`:
   `SELECT COUNT(*) AS value FROM events.httpRequests WHERE accountTag = '<id>' AND clientRequestHttpHost IN ('www.plodo.io', 'api.plodo.io') AND edgeResponseStatus >= 500`

They fire on failing requests. Neither notices a site that nobody is reaching.

Sources: [datasets](https://developers.cloudflare.com/analytics/sql-api/datasets/), [monitors](https://developers.cloudflare.com/notifications/monitors/),
[notifications](https://developers.cloudflare.com/notifications/notification-available/), [email pricing](https://developers.cloudflare.com/email-service/platform/pricing/),
[health checks](https://developers.cloudflare.com/health-checks/), [NEL](https://developers.cloudflare.com/network-error-logging/),
[Workers Logs](https://developers.cloudflare.com/workers/observability/logs/workers-logs/), [observability pricing](https://developers.cloudflare.com/observability/pricing/).
