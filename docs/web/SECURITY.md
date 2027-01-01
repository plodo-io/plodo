# plodo security: what holds, and why

Scope: the Worker and Durable Object in `web/src/worker`, the static site in `web/src/client`, the presenter app in `presenter/`, and the
CI/CD that ships them.

**This repository is public.** Capacity figures, abuse thresholds beyond what the code itself shows, how protections are set up
at the edge, open weaknesses and spending limits are kept privately, not here.

## What an attacker can reach

| Actor | Gets | Can do |
| --- | --- | --- |
| Anyone on the internet | `POST /v1/sessions`, `POST .../audience` (needs a valid code), `GET /v1/app/*`, `POST /v1/app/events`, the static site | Create sessions, join a session whose code they know, send app usage events |
| Audience member | An Audience token: vote in one session | Send votes, rate limited |
| Presenter | A Host token: read the stream and end one session | Open the stream |

A session code is 6 characters from a 34-letter alphabet (`XXX-XXX`, 1.5e9 codes, 30.5 bits). The length is a product decision (usability over security: a code is read out and typed in a hall). It is a join code, not a secret: it only ever lets someone vote.

## Algorithms

- **Tokens (JWT)**: HS256 with Web Crypto, claims `session_id`, `audience_id`, `role` (`Host` or `Audience`), `epoch`, `iat`, `nbf`, `exp`.
  - Parsing is strict: at most 4 KB; header and payload must be JSON objects (`null` is valid JSON and would otherwise
    make an unauthenticated request a 500); the algorithm must be exactly `HS256` (so no `none`, no RS/HS confusion); the signature is checked
    with `crypto.subtle.verify` (constant time) before any claim is trusted; `exp` and `nbf` are enforced; `role` must be one of the two.
  - The secret must decode to at least 32 bytes or signing and verifying throw. A second secret (`JWT_SECRET_PREVIOUS`) allows rotation.
  - **Lifetime**: 60 hours by default (`TOKEN_LIFETIME_MIN=3600` minutes), and a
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
- **Session codes** (`ids.ts`): bytes from `crypto.getRandomValues`, a byte is used only if it is below the largest multiple of the
  alphabet size that fits in a byte, so every character is equally likely (the method of nanoid's `customAlphabet`, without the
  dependency). `web/test/worker/contract-lifecycle.test.ts` tests it. To change the length, change `CODE_LENGTH` in `ids.ts`
  (without the hyphen) and in `code.ts` (with it), and the regexes. User, audience and epoch ids are `crypto.randomUUID`.
- **Vote limits**: token buckets, O(1) per vote, in memory in the Durable Object.
- **Audience page**: the token is kept in the tab's session storage, so that a reload stays in the session. It goes when the
  person leaves, the session is found to have ended or the tab is closed. It only allows votes in that one session.
- **Presenter**: tokens live in the operating system's credential store and never in the preferences file; every log line passes a mask
  that removes JWTs; TLS verification is on in every build; updates are Ed25519-signed with sequence numbers and the signature mode is
  `Required`. A signed check that fails (network, missing or refused manifest, bad signature, older sequence) is reported as a failure and offers nothing.
  Only an install that cannot update itself (no key, no update backend) asks `/v1/app/latest`, which is not signed. Download pages are opened only
  under this project's GitHub releases.

## Invariants

Keep these; each closes a way to hurt the service or its users. The `web/test/worker/contract-*.test.ts` files test the Worker's.

**The service**
- **The stream needs a Host token.** An Audience token is given to anyone with the code and a session has a limited number of
  streams, so any other rule lets one visitor lock the presenter out.
- **A stream that is not read is cut** once too many writes wait. A large audience sends far more than a stuck connection
  drains, and the Durable Object's memory would fill. The presenter reconnects.
- **Reading a session that does not exist creates nothing.** Creating tables on a read would leave a stored database behind for
  every guessed code.
- **Joining stores nothing.** A token is valid if it is signed, names the session and carries its epoch, so the audience cannot be
  filled up.
- **Votes are limited in the Worker per member, before the session object is woken,** and again in the object per member and for
  the whole session: one object handles only so many requests. A 429 is ignored by the clients.
- **Join attempts are counted before the code is looked up.** A limit consulted only after a miss still answers a correct guess.
  It is high because a whole hall can share one address, and the join page retries by itself after a 429.
- **Rate-limit keys are the /64 for IPv6** (one subscriber holds a whole one) and the address for IPv4 and IPv4-mapped IPv6.
- **Request bodies are bounded:** a declared length over the limit is refused unread, a body without one is abandoned at the limit.
- **Sessions are deleted,** storage and alarm: when the host ends them, when no presenter ever opens the stream
  (`UNACTIVATED_MINUTES`, long enough to make a session well before a talk), and at a hard lifetime (`SESSION_TTL_DAYS`) that the
  alarm, join, vote and token lifetimes hold to.
- **`/v1/app/latest` is cached at the edge,** a missing release too, so requests cannot drive calls to GitHub; it passes on only
  links under this repository's releases.
- **Web deploys create no GitHub releases.** `/v1/app/latest` reads the repository's *latest* release, which a web release could
  become (even one made with `--latest=false`), breaking the download buttons. Both deploy smoke tests check the route.
- **Headers:** `web/public/_headers` sets a content security policy (this site's own sources only, no inline script),
  `frame-ancestors 'none'`, HSTS, `X-Frame-Options` and a permissions policy; API responses carry `nosniff`.

**The presenter app**
- Release builds accept `http` only for this machine (`localhost`, `127.0.0.1`, `::1`), so a bearer token never travels in clear.
- A failed signed update check never falls back to the unsigned download list (see Algorithms).

**CI/CD**
- `web-deploy` is split into build and deploy jobs: the build has no secrets, the deploy runs no install scripts and checks that
  the built config names its Worker and hosts and no build command before deploying, and no job can write to the repository.
- The Apple and Windows signing keys are in jobs that run nothing cargo built; the update key is used by a signer built from a
  pinned source.
- Actions are pinned by commit SHA. Release builds restore no shared Actions cache.
- `presenter` publishes only what it built and tested on `master`, and only after a reviewer approves.

## Accepted

- **The token travels in a header only,** never as a query parameter, so no token ends up in a URL or in the request logs.
- **Session codes are short,** so that they can be read out and typed in a hall; votes are rate limited and the presenter can end
  the session.
- **Clients retry what may pass.** The audience page retries a join (soon at first, then every one to two minutes while it is
  looked at), and a reaction after a lost connection or a 5xx; after a refused reaction it joins again, at most once in 30
  seconds. The app retries creating or ending a session and reconnects its stream with backoff. Only an answer such as "no such
  session" is shown at once.
- **The per-member vote limit in the Worker fails open:** if it cannot be asked, the session object's own limits still hold.
- **Joining is anonymous.** Someone who knows a code can join and vote, within the rate limits.
- **Rate limiting is approximate** and does not replace the protections set up at the edge.
- **CORS** sends `Access-Control-Allow-Credentials: true` although no cookies are used. Harmless, and the origin list is an allow-list.
- **`glob`, `minimatch` and `ws`,** used by the development and test tooling only, are overridden in `web/package.json`.
- **`/health` is unauthenticated.** It reveals nothing.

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
Load test scripts and results are kept privately: run such tests privately, never from this repository.
