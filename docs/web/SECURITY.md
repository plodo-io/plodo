# plodo security and capacity review (2026-12-21)

Scope: the Worker and Durable Object in `web/src/worker`, the static site in `web/src/client`, the presenter app in `presenter/`, and the
CI/CD that ships them. Method: a read of every request path and every algorithm, plus `npm audit` and `cargo audit`. **Nothing was load
tested**: the capacity figures below are derived from the code and from Cloudflare's documented limits, and they are marked as such.

## What an attacker can reach

| Actor | Gets | Can do |
| --- | --- | --- |
| Anyone on the internet | `POST /v1/sessions`, `POST .../audience` (needs a valid code), `GET /v1/app/*`, the static site | Create sessions (20 a minute per address), join a session whose code they know |
| Audience member | An Audience token: vote in one session | Send votes (10 a second each) |
| Presenter | A Host token: read the stream and end one session | Open up to 100 streams |

A session code is 6 characters from a 34-letter alphabet (30.5 bits). It is a join code, not a secret: it only ever lets someone vote.

## Algorithms

- **Tokens**: HS256 with Web Crypto. The algorithm is fixed (a token naming another `alg` is rejected, so there is no `none` or RS/HS
  confusion), verification is `crypto.subtle.verify` (constant time), expiry and not-before are checked, tokens over 4 KB are refused
  without parsing. The secret must decode to at least 32 bytes or signing and verifying throw (fails closed). A second secret
  (`JWT_SECRET_PREVIOUS`) allows rotation without logging everyone out.
- **Epoch claim**: every session has a random epoch that is inside each token, so a token cannot be replayed against a later session
  that reuses the same code.
- **Identifiers**: session codes come from `crypto.getRandomValues` with rejection sampling (no modulo bias); user, audience and epoch ids are
  `crypto.randomUUID` (122 random bits). A collision on create is detected (`exists`) and retried.
- **Vote limits**: token buckets, O(1) per vote, in memory in the Durable Object.
- **Presenter**: tokens live in the operating system's credential store and never in the preferences file; every log line passes a mask
  that removes JWTs; TLS verification is on in every build; updates are Ed25519-signed with sequence numbers and the signature mode is
  `Required`. `PUBLIC_KEY_HEX` is still empty, so a build without a key never installs anything: it opens the download page.

## Findings that were fixed

| # | Severity | Finding | Fix |
| --- | --- | --- | --- |
| 1 | High | **Any audience member could lock the presenter out.** The stream accepted any role, a session holds at most 100 streams, and an Audience token is given to anyone with the code, so one visitor could fill all 100 and every presenter connect got 503. | The stream now needs a Host token (403 otherwise). A deliberate change from the .NET API, whose own contract notes that "audience clients receive every vote". |
| 2 | High | **A slow or stalled stream could exhaust the Durable Object's memory.** Writes were queued without a bound, and 5,000 audience members can send far more than a stuck connection drains. | Each stream counts its waiting writes and is aborted at 500. The presenter reconnects and shows "votes may be missing". |
| 3 | Medium | **A guessed session id left stored data behind.** Reading a Durable Object created its tables, so every miss on `join` created a persistent SQLite database that was never deleted. With many source addresses that is unbounded storage and write cost. | Reads never create tables; only `create` does. A test asserts that a miss leaves no table. |
| 4 | Medium | **The whole session had no vote budget.** One object handles about 1,000 requests a second (Cloudflare's soft limit), but 5,000 people at 10 votes a second is 50,000. | A per-session bucket of 800 votes a second (burst 1,600). Above it votes get 429, which the clients ignore. |
| 5 | Medium | **Request bodies were read in full before the size check.** | A declared length over 16 KB is refused unread, and a body without one is abandoned at 16 KB. |
| 6 | Medium | **`/v1/app/{version}` could be used to make the Worker call GitHub as often as an attacker liked**, and accepted `..` in the version. | Unknown versions count against the per-address miss limit (30 a minute), and a version must start with a letter or digit and may not contain `..`. |
| 7 | Low | A malformed `%` in a path made a server error (500). | 404. |
| 8 | Low | The static site had no content security policy, framing protection or HSTS. | `_headers`: CSP (`default-src 'self'`, fonts from Google only, no inline script), `frame-ancestors 'none'`, HSTS, `X-Frame-Options`, a stricter permissions policy. API responses carry `nosniff`. Checked in a browser against the built site: no violations. |
| 9 | Low | A weak signing secret was accepted. | Minimum 32 bytes (see above). |
| 10 | Low | The README told developers to use `local-secret-change-me` as `JWT_SECRET`, which is not valid base64, so every token request failed. | It now generates one with `openssl rand -base64 48`. |
| 11 | Low | A release build would send its bearer token over plain `http` if `PLODO_API` or `PLODO_STREAM` said so. | Release builds accept `http` only for this machine (`localhost`, `127.0.0.1`, `::1`); debug builds are unchanged. |
| 12 | High (availability) | **The production download buttons broke.** GitHub made the `web-v1.0.0` release "latest" even with `--latest=false`, and `/v1/app/latest` reads the repo's latest release. | `v1.0.1` was set as latest again; web releases are now published as pre-releases, which can never be "latest"; both smoke tests check `/v1/app/latest`. |

## Accepted or open

- **Token in the URL of the stream** (`?access_token=`). It exists for the old Electron presenter. A URL can end up in logs, and Workers Logs
  are on with full sampling. The token is a Host token that dies with the session and after an hour. The Rust presenter sends a header.
  Remove the query form when the old presenter is gone, or turn the log sampling down.
- **Joining is anonymous and not limited per address on success** (a conference shares one address among hundreds). Someone who knows a
  code can use up the 5,000 audience places. The presenter ends the session and starts another. There is no cheap fix without
  asking the audience to prove something.
- **Code guessing**: 30.5 bits. At 30 misses a minute per address, finding one of 1,000 live sessions takes about 50,000 address-minutes.
  Fine for what a code allows.
- **Rate limiting counts per Cloudflare location** and is approximate. The Cloudflare dashboard's own WAF rate limiting (per zone)
  would add a second layer in front of the Worker; it needs no code.
- **CORS** sends `Access-Control-Allow-Credentials: true` although no cookies are used. Harmless, and the origin list is an allow-list.
- **`PUBLIC_KEY_HEX` is empty** (owner decision): no update is ever installed by the app.
- **Dev dependencies**: `npm audit` reports 5 moderate advisories in `glob` and `minimatch`, reached only through `@vue/test-utils` (tests).
  Nothing in the shipped bundle: `npm audit --omit=dev` is clean. `cargo audit` is clean (319 crates).
- **The `eventsource_stream` crate** in the presenter buffers one SSE line without a limit; the server it talks to is ours, over TLS.
- **Unauthenticated `/health`** is fine. It reveals nothing.

## Capacity (derived, not measured)

The design has no shared hot spot: a Worker is stateless, a session is its own Durable Object, and static files come from the CDN.

| Part | Behaviour | Bound |
| --- | --- | --- |
| Worker | Per request: one HMAC verify (microseconds), one Durable Object call | Scales out by itself |
| One session (Durable Object) | In-memory vote path, O(1) per vote, broadcast to the open streams (normally one) | About 1,000 requests a second (Cloudflare soft limit); capped at 800 votes a second here |
| Audience of one session | A set and a bucket map per member, about 100 bytes each | 5,000 members, under 2 MB |
| Streams of one session | A writer each, cut when not read | 100, Host only |
| All sessions | Independent objects, no shared key | No account-wide limit besides cost |
| `/v1/app/*` | Edge cache (60 s per version), GitHub only on a miss, misses limited | Bounded |
| Storage | One SQLite database per live session, deleted at the end or by the alarm at expiry | Nothing outlives a session |

What a large talk looks like: 5,000 people tapping once every 5 seconds is 1,000 votes a second, so the session sheds a little at the very
top, and the presenter's screen throttles the emoji long before that. A talk of 500 people is 100 votes a second, well inside the limit.
Latency is the Worker's nearest location plus one hop to the session's Durable Object, which sits near its creator.

Cost grows with the number of open streams (an open stream keeps the object active, billed as duration) and with votes (a Worker request
and an object request each). `docs/web/PLAN.md` has the estimate. Set a billing alert in Cloudflare.

To check these numbers when it matters: a k6 run against QA with one session and 2,000 virtual voters, watching the Durable Object's
request rate and the share of 429s; and a soak with a stalled stream to see it cut (finding 2). Both are listed as open in `STATUS.md`.
