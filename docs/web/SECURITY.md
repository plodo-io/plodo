# plodo security design and review (2026-12-21)

Scope: the Worker and Durable Object in `web/src/worker`, the static site in `web/src/client`, the presenter app in `presenter/`, and the
CI/CD that ships them. Method: a read of every request path and every algorithm, plus `npm audit` and `cargo audit`. Load tested on 2026-12-28.

**This repository is public.** Capacity figures, abuse thresholds beyond what the code itself shows, how protections are set up
at the edge, open weaknesses and spending limits are kept privately, not here.

## What an attacker can reach

| Actor | Gets | Can do |
| --- | --- | --- |
| Anyone on the internet | `POST /v1/sessions`, `POST .../audience` (needs a valid code), `GET /v1/app/*`, `POST /v1/app/events`, the static site | Create sessions, join a session whose code they know, send app usage events |
| Audience member | An Audience token: vote in one session | Send votes, rate limited |
| Presenter | A Host token: read the stream and end one session | Open the stream |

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

    | Route | Needs | Wrong role / wrong session |
    | --- | --- | --- |
    | `POST /v1/sessions` | nothing (anonymous) | n/a |
    | `POST /v1/sessions/{id}/audience` | nothing | n/a |
    | `POST /v1/sessions/{id}/votes` | `Audience`, `session_id` equal to the path, epoch equal to the session's | 403 / 401 |
    | `DELETE /v1/sessions/{id}` | `Host`, `session_id` equal to the path, epoch | 403 / 401 |
    | `GET /session-stream` | `Host`, epoch | 403 |
    | `POST /v1/app/events` | nothing (anonymous) | n/a |

    Creating, joining, voting, opening the stream and sending events are rate limited; the limits are in the code.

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
| 13 | Medium (accepted) | **Session codes are short**, so that they can be read out and typed in a hall. | Kept at 6 characters (decision: usability over security). A code is a join code, not a secret: it only lets someone vote, within rate limits, and the presenter can end the session. |
| 14 | Medium | **The audience could be filled**, after which later people were turned away. | The audience is no longer stored: a token is valid if it is signed, names the session and carries its epoch. Joining writes nothing. |
| 15 | Medium | **Rate limits per IPv6 address limit nobody**: one subscriber holds a /64 (2^64 addresses). | Client keys are the /64 for IPv6 (and the IPv4 address for IPv4 and IPv4-mapped IPv6). |
| 16 | Medium | **Junk sessions stayed until their expiry.** | A session whose presenter never opens the stream is deleted after 24 hours (`UNACTIVATED_MINUTES`), long enough to make a session well before a talk. |
| 17 | Low | A token header of `null` (valid JSON) caused an unauthenticated 500. | Header and payload must be objects. |
| 18 | Info | Sessions were never kept longer than the token lifetime and there was no separate bound. | A hard session lifetime of 30 days (`SESSION_TTL_DAYS`) from creation, enforced by the alarm and by every request, after which the Durable Object's storage and alarm are deleted. |
| 19 | Medium | **The miss limit did not limit guessing**: it was consulted only after a miss. | A limit of attempts per client key is counted before the code is looked up. A test asserts that a valid code is refused past it. |
| 20 | Medium | **A failed signed update check fell back to the unsigned download list.** | It now fails closed (see Algorithms). |
| 21 | High | **Build code ran next to deploy secrets and write tokens in CI**, and release builds restored shared Actions caches. | `web-deploy` is split into build and deploy jobs (no install scripts; the build is checked for the Worker and hosts it names) with no write access to the repository; actions are pinned by SHA; release builds use no cache; the `presenter` workflow publishes only what it built and tested on `master`, and only after a reviewer approves; the Apple and Windows signing keys are in jobs that run nothing cargo built (the update key is used by the signer built from a pinned source). |
| 22 | Medium (availability) | **A large hall behind one address could not join**: the limit was too low, and the join page waited for the person after a 429. | The limit was raised, and the page retries by itself. |
| 23 | Low | **A flood of votes reached the session object every time**, which had to be woken to refuse it. | The Worker limits votes per member before asking the object. |

## Accepted

- **The token travels in a header only**: the stream no longer reads `?access_token=`, so no token ends up in a URL or in the request logs.
- **Clients retry what may pass.** The audience page retries a join (soon at first, then every one to two minutes while it is
  looked at), and a reaction after a lost connection or a 5xx; after a refused reaction it joins again, at most once in 30
  seconds. The app retries creating or ending a session and reconnects its stream with backoff. Only an answer such as "no such
  session" is shown at once.
- **The per-member vote limit in the Worker fails open**: if it cannot be asked, the session object's own limits still hold.
- **Joining is anonymous.** Someone who knows a code can join and vote, within the rate limits.
- **Rate limiting is approximate** and does not replace the protections set up at the edge.
- **CORS** sends `Access-Control-Allow-Credentials: true` although no cookies are used. Harmless, and the origin list is an allow-list.
- **Dependencies**: `npm audit` and `cargo audit` were clean on 2026-12-22 (`glob` and `minimatch`, used by tests only, are overridden in
  `web/package.json`).
- **Unauthenticated `/health`** is fine. It reveals nothing.

## Usage analytics (`ANALYTICS.md`)

| Threat | Defence |
| --- | --- |
| The PostHog project token leaks | It can send but reads nothing. It is a Worker secret and can be replaced |
| The collector's analytics access is misused | Only `plodo-collector` has it: no route, no `workers.dev`, constant queries, never `logs.` or `rum` (a test checks) |
| A CI token that may deploy Workers leaks | Narrow scope, only in the protected deploy environments |
| Forged or junk app events | Listed names, properties and values only, else dropped; the envelope is checked; rate limited |
| A client writes text into what is recorded (headers, `utm_*`, a custom reaction) | Every value is from a fixed set or a strict pattern, else it is left out; a custom reaction is `other` |

## Capacity

The design has no shared hot spot: a Worker is stateless, a session is its own Durable Object, and static files come from the CDN.
**Load testing was done on 2026-12-28** against QA. The script and the results are kept privately; repeat it privately if the need
comes up.
