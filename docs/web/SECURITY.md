# plodo security and capacity review (2026-12-21, second pass the same day)

Scope: the Worker and Durable Object in `web/src/worker`, the static site in `web/src/client`, the presenter app in `presenter/`, and the
CI/CD that ships them. Method: a read of every request path and every algorithm, plus `npm audit` and `cargo audit`. The load figures were
measured on QA on 2026-12-28 (see "Capacity"); the other capacity figures are derived from the code and from Cloudflare's documented limits.

## What an attacker can reach

| Actor | Gets | Can do |
| --- | --- | --- |
| Anyone on the internet | `POST /v1/sessions`, `POST .../audience` (needs a valid code), `GET /v1/app/*`, `POST /v1/app/events`, the static site | Create sessions (60 a minute per address), join a session whose code they know, add made-up app usage events (see "Usage analytics") |
| Audience member | An Audience token: vote in one session | Send votes (10 a second each) |
| Presenter | A Host token: read the stream and end one session | Open up to 100 streams |

A session code is 6 characters from a 34-letter alphabet (`XXX-XXX`, 1.5e9 codes, 30.5 bits). The length is a product decision (usability over security: a code is read out and typed in a hall); an 8-character code was tried and reverted. It is a join code, not a secret: it only ever lets someone vote.

## Algorithms

- **Tokens (JWT)**: HS256 with Web Crypto, claims `session_id`, `audience_id`, `role` (`Host` or `Audience`), `epoch`, `iat`, `nbf`, `exp`.
  - Parsing is strict: at most 4 KB; header and payload must be JSON objects (a header of `null` used to make an unauthenticated request a
    500; fixed with tests); the algorithm must be exactly `HS256` (so no `none`, no RS/HS confusion); the signature is checked
    with `crypto.subtle.verify` (constant time) before any claim is trusted; `exp` and `nbf` are enforced; `role` must be one of the two.
  - The secret must decode to at least 32 bytes or signing and verifying throw. A second secret (`JWT_SECRET_PREVIOUS`) allows rotation.
  - **Lifetime**: 60 hours by default (`TOKEN_LIFETIME_MIN=3600` minutes; the first version of this document wrongly said one hour), and a
    token never outlives its session: the lifetime is cut to the time the session has left.
  - **Roles**, checked after authentication and before anything else is read from the request:

    | Route | Needs | Wrong role / wrong session | Also checked |
    | --- | --- | --- | --- |
    | `POST /v1/sessions` | nothing (anonymous) | n/a | 60 a minute per client key |
    | `POST /v1/sessions/{id}/audience` | nothing | n/a | 3,000 attempts a minute per client key (the first 30 misses are recorded) |
    | `POST /v1/sessions/{id}/votes` | `Audience`, `session_id` equal to the path, epoch equal to the session's | 403 / 401 | 10 a second per member (and 200 per 10 s before the object is asked), 800 a second per session |
    | `DELETE /v1/sessions/{id}` | `Host`, `session_id` equal to the path, epoch | 403 / 401 | |
    | `GET /session-stream` | `Host`, epoch | 403 | 600 a minute per client key, 100 streams per session |
    | `POST /v1/app/events` | nothing (anonymous) | n/a | 120 a minute per client key, 16 KB, 50 events |

    The two roles share one key, which is fine for HMAC: the role is inside the signed payload, so an audience token cannot be turned into
    a host token. A host token is also useless against a later session that reuses its code (the epoch differs).
- **Session codes**: there is no nanoid dependency. `generateSessionId` does what nanoid's `customAlphabet` does: bytes from
  `crypto.getRandomValues`, a byte is used only if it is below 238 (the largest multiple of 34 within a byte), so all 34 characters are
  equally likely. Tests check the alphabet, the format, that 20,000 codes contain at most a couple of repeats (the birthday bound), that each character's count is within 5.5
  standard deviations of equal, and that refused bytes are skipped. 6 characters of 34 is 1.5e9 codes (30.5 bits); `CODE_LENGTH` in `ids.ts`, `code.ts` and the regexes is the one place to change it. The `Math.random` family is not
  used anywhere. User, audience and epoch ids are `crypto.randomUUID` (122 random bits).
- **Vote limits**: token buckets, O(1) per vote, in memory in the Durable Object.
- **Presenter**: tokens live in the operating system's credential store and never in the preferences file; every log line passes a mask
  that removes JWTs; TLS verification is on in every build; updates are Ed25519-signed with sequence numbers and the signature mode is
  `Required`. A signed check that fails (network, missing or refused manifest, bad signature, older sequence) is reported as a failure and offers nothing.
  Only an install that cannot update itself (no key, no update backend) asks `/v1/app/latest`, which is not signed. Download pages are opened only
  under this project's GitHub releases.

## Findings that were fixed

| # | Severity | Finding | Fix |
| --- | --- | --- | --- |
| 1 | High | **Any audience member could lock the presenter out.** The stream accepted any role, a session holds at most 100 streams, and an Audience token is given to anyone with the code, so one visitor could fill all 100 and every presenter connect got 503. | The stream now needs a Host token (403 otherwise). |
| 2 | High | **A slow or stalled stream could exhaust the Durable Object's memory.** Writes were queued without a bound, and 5,000 audience members can send far more than a stuck connection drains. | Each stream counts its waiting writes and is aborted at 500. The presenter reconnects and shows "votes may be missing". |
| 3 | Medium | **A guessed session id left stored data behind.** Reading a Durable Object created its tables, so every miss on `join` created a persistent SQLite database that was never deleted. With many source addresses that is unbounded storage and write cost. | Reads never create tables; only `create` does. A test asserts that a miss leaves no table. |
| 4 | Medium | **The whole session had no vote budget.** One object handles about 1,000 requests a second (Cloudflare's soft limit), but 5,000 people at 10 votes a second is 50,000. | A per-session bucket of 800 votes a second (burst 1,600). Above it votes get 429, which the clients ignore. |
| 5 | Medium | **Request bodies were read in full before the size check.** | A declared length over 16 KB is refused unread, and a body without one is abandoned at 16 KB. |
| 6 | Medium | `/v1/app/*` could be used to make the Worker call GitHub as often as an attacker liked. | Only `GET /v1/app/latest` exists now; its answer (and a missing release, for 30 s) is cached at the edge, so GitHub is called about once a minute per location whatever the traffic. |
| 7 | Low | A malformed `%` in a path made a server error (500). | 404. |
| 8 | Low | The static site had no content security policy, framing protection or HSTS. | `_headers`: CSP (`default-src 'self'`, fonts from this site only, no inline script), `frame-ancestors 'none'`, HSTS, `X-Frame-Options`, a stricter permissions policy. API responses carry `nosniff`. Checked in a browser against the built site: no violations. |
| 9 | Low | A weak signing secret was accepted. | Minimum 32 bytes (see above). |
| 10 | Low | The README told developers to use `local-secret-change-me` as `JWT_SECRET`, which is not valid base64, so every token request failed. | It now generates one with `openssl rand -base64 48`. |
| 11 | Low | A release build would send its bearer token over plain `http` if `PLODO_API` or `PLODO_STREAM` said so. | Release builds accept `http` only for this machine (`localhost`, `127.0.0.1`, `::1`); debug builds are unchanged. |
| 12 | High (availability) | **The production download buttons broke.** GitHub made the `web-v1.0.0` release "latest" even with `--latest=false`, and `/v1/app/latest` reads the repo's latest release. | `v1.0.1` was set as latest again; web deploys no longer create GitHub releases at all; both smoke tests check `/v1/app/latest`. |
| 13 | Medium (accepted) | **Session codes are short enough to find by guessing with enough sources.** An 8-character code (1.8e12) was implemented and then reverted by decision: usability over security. | Kept at 6 characters. The guessing is limited by the per-client-key join limit (3,000 attempts a minute, counted before the code is looked up, per /64 for IPv6; see finding 19), by what a code allows (voting only, at 10 a second per member and 800 a second per session), and by the other measures in this table. If abuse shows up: raise `CODE_LENGTH` to 8 (a one-line change in two places), lower the join limit, or add a presenter-set PIN. |
| 14 | Medium | **The audience could be filled.** Anyone with a code could join 5,000 times and every later person got "not found". | The audience is no longer stored at all: a token is valid if it is signed, names the session and carries its epoch. Joining writes nothing and no number of joins fills anything. The per-member bucket map is bounded (10,000, oldest dropped) and the session vote budget still holds when ids are rotated. |
| 15 | Medium | **Rate limits per IPv6 address limit nobody**: one subscriber holds a /64 (2^64 addresses). | Client keys are the /64 for IPv6 (and the IPv4 address for IPv4 and IPv4-mapped IPv6). |
| 16 | Medium | **Junk sessions stayed until their expiry** (60 hours), so a flood of creates could pile up storage and alarms. | A session whose presenter never opens the stream is deleted after 24 hours (`UNACTIVATED_MINUTES`; 15 minutes until 2026-12-28, lengthened so that a session can be made well before the talk). The presenter app opens the stream within seconds. |
| 17 | Low | A token header of `null` (valid JSON) caused an unauthenticated 500. | Header and payload must be objects. |
| 18 | Info | Sessions were never kept longer than the token lifetime and there was no separate bound. | A hard session lifetime of 30 days (`SESSION_TTL_DAYS`) from creation, enforced by the alarm and by every request, after which the Durable Object's storage and alarm are deleted. |
| 19 | Medium | **The miss limit did not limit guessing** (audit of 2026-12-22): it was consulted only after a miss, so a correct code was still answered once the limit was reached. The figures given here before were wrong. | A second limit of attempts per client key (3,000 a minute since finding 22) is counted before the code is looked up. A test asserts that a valid code gets 429 past it. |
| 20 | Medium | **A failed signed update check fell back to the unsigned download list.** | It now fails closed (see Algorithms). |
| 21 | High | **Build code ran next to deploy secrets and write tokens in CI**, and release builds restored shared Actions caches. | `web-deploy` is split into build and deploy jobs (no install scripts; the build is checked for the Worker and hosts it names) with no write access to the repository; actions are pinned by SHA; release builds use no cache; the `presenter` workflow publishes only what it built and tested on `master`, and only after a reviewer approves; the Apple and Windows signing keys are in jobs that run nothing cargo built (the update key is used by the signer built from a pinned source). |
| 22 | Medium (availability) | **A large hall behind one address could not join**: 600 joins a minute, and the join page waited for the person after a 429. | 3,000 a minute, and the page retries by itself. Guessing from one address is five times faster for it (see "Code guessing"). |
| 23 | Low | **A flood with one audience token reached the session object every time**, which had to be woken to refuse it. | The Worker limits votes per member (200 per 10 s, above the 120 the member's own bucket allows) before asking the object. It does not stop someone using many tokens. |

## Accepted or open

- **The token travels in a header only**: the stream no longer reads `?access_token=` (it existed for the old presenter), so no token ends up in a URL or in the request logs.
- **Clients retry what may pass.** The audience page tries a join up to five more times over 74 to 131 s, and a reaction twice more within a few
  seconds after a lost connection or a 5xx (not after a 429 or a timeout); the app tries to create or end a session twice more (after 2 s and 10 s) and reconnects its stream with backoff. Only an answer
  such as "no such session" is shown at once.
- **Joining is anonymous**, and its limit per address (3,000 a minute; the join page retries a 429 by itself) is high because a townhall or a conference shares one address among thousands. Someone who knows a
  code can join and vote, within the member and session limits (10 a second each, 800 a second for the session). Without making the
  audience prove something there is no better answer; the length of the code is the defence.
- **Code guessing**: 30.5 bits, so this is a real limit and not a wall. At 3,000 attempts a minute per client key and 100 live sessions (about 15
  million guesses on average for one hit): a single address needs about 3.5 days; an attacker holding 100,000 distinct keys (a botnet, or
  IPv6 /64s) hits a live session about every 15 seconds. What they get is the right to vote in that session, within the limits above; the
  presenter's screen shows the votes and the presenter can end the session. That is the price of a code people can type; see finding 13 for
  the levers.
- **The service can still be made expensive.** Nothing in the Worker can stop a large botnet from sending a million requests a minute: each
  one costs a Worker invocation, and creates cost a Durable Object. The code makes the damage small and short-lived (junk sessions live 24
  hours, and a create that meets an occupied code retries up to 6 times) but does not make it free, and a large botnet could now fill the
  code space: at 60 creates a minute (86,400 a day per address), 3,000 addresses kept up for a day would occupy about 17% of the 1.54e9
  codes, and about 18,000 all of them. That is the price of the 24 hours; a shorter life or a lower create limit takes it back. The
  defences for that are at the Cloudflare edge, set on the account and the `plodo.io` zone (2026-12-28), not in this repository:
  - Workers Paid, with spending alerts at $10 and $50 and a block at $500. On the Free plan's 100,000 requests a day, shared by every
    Worker on the account, one script could have stopped them all. The Workers spending limit does not cover Durable Object charges,
    which have their own limit.
  - Cloudflare's HTTP DDoS protection and free managed ruleset (on by default).
  - The zone's one free rate limiting rule: `POST /v1/sessions` (the path), 20 requests per 10 seconds per IP, blocked for 10 seconds.
    Not for joining or voting, as a whole venue shares one address. Requests it blocks do not reach the Worker.
  - HSTS for a year with subdomains, without preload.
  - Not Bot Fight Mode or Under Attack mode: they challenge the presenter app, which is not a browser, and Free zones cannot make
    exceptions.
- **Rate limiting in the Worker counts per Cloudflare location** and is approximate.
- **CORS** sends `Access-Control-Allow-Credentials: true` although no cookies are used. Harmless, and the origin list is an allow-list.
- **Installers are not publisher-signed** (no Apple Developer ID or Windows certificate yet): a browser download is not authenticated.
- **Dependencies**: `npm audit` and `cargo audit` were clean on 2026-12-22 (`glob` and `minimatch`, used by tests only, are overridden in
  `web/package.json`).
- **The `eventsource_stream` crate** in the presenter buffers one SSE line without a limit; the server it talks to is ours, over TLS.
- **Unauthenticated `/health`** is fine. It reveals nothing.

## Usage analytics (`ANALYTICS.md`)

| Threat | What it gives | Defence |
| --- | --- | --- |
| The PostHog project token leaks | Junk events can be sent; it reads nothing | It is a Worker secret. Replace it in PostHog and set the new one |
| The Analytics SQL binding reads the whole account: other sites' figures, and logs with addresses that can hold session codes | A fault or a bad change in the Worker that holds it could copy them out | Only `plodo-collector` has it: no route, no `workers.dev`, constant queries, never `logs.` or `rum` (a test checks) |
| A CI token that may deploy Workers leaks or is misused | A Worker can be deployed with that binding | Keep the token's scope as narrow as Cloudflare allows, only in the protected deploy environments |
| A scripted flood of requests | Uses up the month's event quota: recording stops, the service does not | No payment card, or a billing limit of 0; page events have no limit of their own |
| Forged app events: anyone can post to `/v1/app/events`, under a made-up install ID or someone else's (the app sends no secret) | Noise only, within the listed values: no text gets in, but digits of their choice do, in the version fields (`app_version`, `os_version`), and hex digits in the UUID. It can skew the app figures, and at 6,000 events a minute per client key (per Cloudflare location, approximate) use up the month's quota | Listed names, properties and values only, else dropped; the envelope is checked; a time outside the last day becomes now; 120 requests a minute per client key |
| A session is created with someone else's install ID (`X-Install-Token`) | That session's `session_created` is counted as theirs | Only a UUID is taken; IDs are random. One is held by the app and in PostHog; the session's storage does not have it. Cloudflare's request logs should not hold it: they replace the value of a header whose name contains `token` (by their documentation; not checked in our logs) |
| A client writes text into what is recorded (headers, `utm_*`, a custom reaction) | A name or a session code in an event | Every value is from a fixed set or a strict pattern, else it is left out; a custom reaction is `other` |

## Capacity

The design has no shared hot spot: a Worker is stateless, a session is its own Durable Object, and static files come from the CDN.

| Part | Behaviour | Bound |
| --- | --- | --- |
| Worker | Per request: one HMAC verify (microseconds), one Durable Object call | Scales out by itself |
| One session (Durable Object) | In-memory vote path, O(1) per vote, broadcast to the open streams (normally one) | About 1,000 requests a second (Cloudflare soft limit); capped at 800 votes a second here |
| Audience of one session | Not stored; a bucket per member who voted recently | At most 10,000 buckets, about 1 MB |
| Streams of one session | A writer each, cut when not read | 100, Host only |
| All sessions | Independent objects, no shared key | No account-wide limit besides cost |
| `/v1/app/*` | Edge cache (60 s per version), GitHub only on a miss, misses limited | Bounded |
| Storage | One small SQLite database per live session, one row and one for usage analytics; deleted at the end, after 24 hours if the presenter never connects, or after 30 days at most | Nothing in this storage outlives a session; usage events stay in PostHog for a year |

What a large talk looks like: 5,000 people tapping once every 5 seconds is 1,000 votes a second, so the session sheds a little at the very
top, and the presenter's screen throttles the emoji long before that. A talk of 500 people is 100 votes a second, well inside the limit.
Latency is the Worker's nearest location plus one hop to the session's Durable Object, which sits near its creator.

Cost grows with the number of open streams (an open stream keeps the object active, billed as duration) and with votes (a Worker request
and an object request each). `ARCHITECTURE.md` has the estimate. Set a billing alert in Cloudflare.

### Measured (QA, 2026-12-28)

`web/scripts/load-qa.mjs`, from one Mac, so one address and one Cloudflare location. Run it again when the limits or the stream change.

**Not covered:** QA has no `POSTHOG_TOKEN`, so the session object skipped the per-reaction analytics work that production does (hashing the
participant, batching and sending to PostHog). The vote rates below are not proven for production.

| Run | Result |
| --- | --- |
| 2,000 join in 30 s | All in at once, none refused (99th percentile 0.2 s) |
| Voting by those 2,000: 400 a second, then 700 a second, 30 s each, then everyone at once (in 1.4 s) | All 35,000 votes accepted and all on the presenter's stream; 99th percentile 0.2 s, 0.5 s and 1.1 s |
| 4,000 join in 30 s | All in at once: the limit of 3,000 a minute is approximate and did not bite |
| 12,000 join at 200 a second, retrying as the join page does | All in after 141 s. 4,400 were refused at least once; 37 needed the fifth and last retry, so this is about the ceiling |
| A stream that is never read, beside one that is, 750 votes a second for 4 minutes | The read stream got all 180,000 (38 MB). The unread one was cut after 13,000 to 15,000 (two runs) |
| 2 hours at 5 votes a second, one stream | All 35,700 votes accepted and delivered; the stream never dropped |
