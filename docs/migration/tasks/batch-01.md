# Batch 01 — foundations (4 tasks, run in parallel)

Backlog: `../PROGRESS.md`. Queue: `queue.md`. Send each fenced brief below as it is; each one is complete on its own.

| task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|
| T01 | Haiku | WS, R13 | `presenter/` root files, `presenter/xtask/`, `presenter/.cargo/` |
| T02 | Sonnet | CORE-types, B1, B3, B16, B20, M2, M5 | `presenter/crates/plodo-core/` |
| T03 | Sonnet | G0-STUB | `presenter/crates/plodo-mock/` |
| T04 | Sonnet | RUNE-L0, T-RULES (T5 check) | `presenter/spikes/rune-linux-check/`, `/srv/dev/repos/rune-*`, `docs/migration/09-spike-results.md` |

Why these do not collide: each task writes only inside the directory it owns. T01 writes `presenter/Cargo.toml` as its **first**
action; T02 and T03 wait for that file before their first cargo command. T04 is a separate cargo workspace with its own
`target/`, so the long Rune build does not hold the build lock of the others. `Cargo.lock` and `presenter/target` are shared by
T01–T03; cargo serialises access by itself.

After the batch the PM runs, in `/srv/dev/worktrees/plodo/slot-1/presenter`:
`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && crates/plodo-mock/smoke.sh`
then reads `09-spike-results.md` §L0, applies working rule 5 of PROGRESS.md, updates PROGRESS.md and commits on `rust-presenter`.

---

## T01 — workspace skeleton (Haiku)

```text
You are setting up the empty Rust workspace for the plodo presenter rewrite. Small task: about ten files.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Work only in the git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter). The Rust workspace is its folder
  presenter/ (it does not exist yet; you create it). Builds go to presenter/target: leave CARGO_TARGET_DIR unset
  (if it is set in your shell, run `unset CARGO_TARGET_DIR`). Use TMPDIR=/srv/dev/tmp for temporary files, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, and /home/lars/Repos/plodo/docs (the plan lives there).
- Do not commit, push, or create branches. Three other agents work in parallel in presenter/crates/plodo-core,
  presenter/crates/plodo-mock and presenter/spikes/rune-linux-check: never write there.

READ FIRST (only these lines)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 352-390 (workspace layout) and 208-221 (Rune pin policy).

DO, IN THIS ORDER
1. FIRST ACTION, before anything else (two other agents wait for this file): write presenter/Cargo.toml as a virtual
   workspace: resolver "3"; members = ["crates/*", "xtask"]; exclude = ["spikes"]; [workspace.package] with edition "2024",
   rust-version "1.99.1", version "2.0.0-dev.0", publish = false, and the licence SPDX id that matches the repo's LICENSE file
   (read its first lines; if you cannot tell, leave licence out and say so in the report). Add the three Rune git
   dependencies of plan lines 211-216 as a COMMENTED block with the note "enabled after RUNE-L0 (T04)". Do not add other
   [workspace.dependencies] yet: the crates of this batch declare their own versions; a later task consolidates.
2. presenter/xtask/: a binary crate named xtask with NO external dependencies. `cargo xtask --help` lists the subcommands;
   `cargo xtask ci` runs, in presenter/, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`
   and `cargo test --workspace`, stops at the first failure and exits with its code. Unknown subcommand: exit code 2.
3. presenter/.cargo/config.toml with only the alias xtask = "run -p xtask --". Do not set target-dir or a rustc wrapper there.
4. presenter/rust-toolchain.toml (channel 1.99.1, components rustfmt and clippy), presenter/.gitignore (target/, *.profraw,
   /snapshots/**/*.diff.png), presenter/rustfmt.toml only if you need a non-default setting.
5. presenter/deny.toml for cargo-deny (installed at ~/.cargo/bin/cargo-deny): advisories on; licences allow MIT, Apache-2.0,
   BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Zlib, MPL-2.0, CC0-1.0, OFL-1.1; unknown registries and git sources denied
   except https://github.com/anomalyco/rune.
6. presenter/README.md, at most 40 lines: what the workspace is, the crate list of plan lines 357-388 with one line each,
   how to build and test (`cargo xtask ci`), the rule "leave CARGO_TARGET_DIR unset", and a heading "Known limits" left empty.

IF SOMETHING IS IN THE WAY
- If a cargo command fails because a sibling crate under crates/ is half-written by another agent, wait 60 s and retry (up to
  5 times). That is not your bug; do not edit their files.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo metadata --no-deps --format-version 1 >/dev/null
- cargo xtask --help
- cargo fmt -p xtask --check && cargo clippy -p xtask -- -D warnings
- rustc --version      (must print 1.99.1)
- cargo deny check licenses      (report the result; a failure caused by another agent's crate is reported, not fixed)

REPORT BACK in at most 15 lines: what changed (file list, no contents), the result of each acceptance command, blockers.
Never paste code in the report.
```

---

## T02 — `plodo-core` types and pure helpers (Sonnet)

```text
You are writing the first part of plodo-core, the pure-logic crate of the plodo presenter rewrite (Electron -> Rust).
No UI framework, no network, no async runtime in this crate, ever.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Work only in /srv/dev/worktrees/plodo/slot-1/presenter/crates/plodo-core/ (git worktree, branch rust-presenter). The workspace
  root presenter/Cargo.toml is written by another agent as its first action: before your first cargo command, wait until it
  exists (check every 20 s, up to 5 min; if it never appears, report that as a blocker and stop).
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Other agents work in parallel in presenter/ root files, presenter/xtask, presenter/crates/plodo-mock and presenter/spikes.
  Never write there. If cargo fails because one of their crates is half-written, wait 60 s and retry (up to 5 times).

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 352-390 (layout, dependency rule), 413-434 (state machine:
  context only, you do not build it), 461 (emoji strings), 465-496 (bug table: B1, B3, B16, B20, M2, M3, M5), 584-599 (assets).
- Old app source, as the oracle: /home/lars/Repos/plodo/presenter-app/src/components/VotingConfigurator.vue lines 70-84
  (palette, names), src/store/index.js lines 40-56 (recordVote), src/components/SmileyCounter.vue lines 76-90 (count format),
  src/common/ApiService.js lines 100-147 (backoff).

BUILD
1. Create the crate: write Cargo.toml and src/lib.rs back to back, both valid, before any cargo command (a half-made crate
   breaks the workspace for the others). Package name plodo-core, edition and rust-version taken from the workspace
   (`edition.workspace = true` and so on), dependencies with explicit versions added through `cargo add` (do not type
   version numbers from memory). Expected: serde (derive), serde_json, base64, thiserror. Nothing else without a reason.
2. src/lib.rs declares these public modules, in this order: emoji, format, backoff, jwt, session, machine, stats, particles,
   app, persist. You implement the first five. For machine, stats, particles, persist create a file with only a module doc
   comment naming the future task (T05, T06, T07, T22); for app create app/mod.rs the same way (T20). Later tasks then edit
   only their own file.
3. emoji: the palette of 8 in the old order, with id (the exact string of the old app, U+FE0F included where it has one),
   English name, and asset id (lowercase hex codepoints without FE0F, e.g. 2764); the extra asset ids 1f4aa and 2b50 of plan
   line 596 as constants; a function that strips U+FE0F for comparison.
4. format: count formatting as decided for B3 (plan line 473). State the rounding rule in the doc comment.
5. backoff: 1, 2, 4 ... 64 s doubling, stays at 64, reset on open (B16), with +-10 % jitter taken from a caller-supplied
   number in [0, 1) so tests are deterministic and the crate needs no RNG.
6. jwt: decode the payload of a JWT WITHOUT verifying it: exp, session_id, role (accept the claim name "role" and the long
   Microsoft role claim URI). An `is_expired(now)` helper (M2, M3). Malformed input returns an error, never panics.
7. session: Session { id, options } and VoteOption { emoji, count }; record_vote(emoji) -> bool that compares after stripping
   U+FE0F on both sides, counts a matching option and returns false without any change for anything else (B1, B20).
   Serde derives on the data types.

TESTS (unit tests in the crate; these exact names, each may hold several assertions)
- b1_unknown_vote_ignored, b20_non_option_vote_ignored, b3_count_format_goldens, b16_backoff_sequence,
  m2_exp_from_jwt, m5_palette_matches_server_regex (every palette id consists only of non-ASCII characters),
  plus a test that a vote without U+FE0F matches an option that has it, and one for a malformed JWT.
- Put a `file:line` comment pointing at the old JS next to each oracle-derived expectation.

IF IN DOUBT
- Where the plan and the old source disagree or leave a value open (for example the exact format of 999 999), do not invent:
  choose the reading closest to plan line 473, mark it with a `// OPEN:` comment, and name it in your report.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-core
- cargo clippy -p plodo-core --all-targets -- -D warnings
- cargo fmt -p plodo-core --check
- cargo tree -p plodo-core -e normal | grep -ciE 'rune|tokio|reqwest|axum'      (must print 0)

REPORT BACK in at most 15 lines: what changed (files and test names, no contents), the result of each acceptance command,
open points and blockers. Never paste code in the report.
```

---

## T03 — `plodo-mock`, the local API stub server (Sonnet)

```text
You are writing plodo-mock: a local stand-in for the plodo backend (.NET API), which is offline. It is a deliverable of the
project, not a throwaway: the Rust client's contract tests and day-to-day development run against it. It must speak the wire
contract exactly as the real server does, including its odd corners.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no person at a screen. Do not use sudo.
- Work only in /srv/dev/worktrees/plodo/slot-1/presenter/crates/plodo-mock/ (git worktree, branch rust-presenter). The workspace
  root presenter/Cargo.toml is written by another agent as its first action: before your first cargo command, wait until it
  exists (check every 20 s, up to 5 min; if it never appears, report that as a blocker and stop).
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.
- Other agents work in parallel in presenter/ root files, presenter/xtask, presenter/crates/plodo-core and presenter/spikes.
  Never write there, and do not depend on plodo-core: the stub shares no types with the client, so that a mistake in one
  cannot hide in the other. If cargo fails because a sibling crate is half-written, wait 60 s and retry (up to 5 times).
- Stop only processes you started yourself, by their PID.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/03-api-contract.md lines 16-73 (base URLs, token, roles, session ids), 77-213
  (endpoints), 215-253 (error format), 386-404 (mismatch list). This is your specification.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 439-463 (what the Rust client will send) and 805-807
  (what the contract tests will need from you).
- When 03 marks something "(inferred)", you may check the server source under /home/lars/Repos/plodo/api (read only).

BUILD
1. Create the crate: write Cargo.toml and src/lib.rs back to back, both valid, before any cargo command. Package plodo-mock,
   a library plus a binary of the same name. Add dependencies with `cargo add` (do not type versions from memory) and look
   up the current axum API for SSE responses in its documentation before you write the handler. Expected: axum, tokio,
   serde, serde_json, a JWT or HMAC-SHA256 crate, uuid, rand; reqwest and futures as dev-dependencies.
2. Library API: a config struct and `start(config) -> handle`, which binds 127.0.0.1 on a free port (or a given one), and
   whose handle gives the REST base URL, the stream URL and a clean shutdown. In-memory state only.
3. Endpoints, statuses, bodies and headers exactly as 03 describes them:
   - POST /v1/sessions (200, lowercases options, validates "every character non-ASCII", empty array accepted, missing or
     null array gives the 400 validation shape); session ids from the 34-character alphabet as XXX-XXX.
   - DELETE /v1/sessions/{id}: sends the SSE `terminate` to the session's group BEFORE it answers 200 with an empty body;
     401 with empty body and `WWW-Authenticate: Bearer` without a valid token; 403 with empty body for an audience token;
     401 problem+json for a host token of another session; 200 for an unknown session with a matching host token.
   - POST /v1/sessions/{id}/audience (200 with votingOptions, userId, accessToken; 404 problem+json for an unknown session).
   - POST /v1/sessions/{id}/votes (audience token of that session and a joined audience id, else 401; host token 403;
     non-ASCII check; the vote is NOT checked against the options; broadcasts `vote` with the lowercased string; 200 empty).
   - GET /session-stream: `text/event-stream`; framing as in 03 lines 197-206, no `id:` and no `retry:`; one group per
     session id; 401 with empty body when unauthenticated; the CORS headers of 03 line 187.
     Auth modes, as a config value and a CLI flag `--stream-auth`: `both` (Authorization header or `?access_token=`,
     the default) and `header-only` (the query token is ignored, as on a net8 build without the fix).
   - GET /health (200, body Healthy). GET /v1/app/latest (200, the shape of 03 lines 162-175, values from config).
   - Unknown route: 404 with empty body. problem+json bodies carry type null, title, status, detail, instance.
   - Tokens: HS256 JWT with claims session_id, audience_id, role (Host or Audience), iat, nbf, exp. The `expires` field
     says 3600 while the token really lives 3600 MINUTES (mismatch M2: reproduce it); the lifetime is configurable.
     The signing secret is random per start unless given.
4. Binary: `plodo-mock [--port N] [--stream-auth both|header-only] [--token-lifetime-secs N]`. On start it prints the two
   URLs and the line `PLODO_API=... PLODO_STREAM=...` that points a client at it. Ctrl-C shuts it down cleanly.
5. README.md in the crate (at most 60 lines): what it is, how to start it, a curl round trip, the flags, and a list
   "Differences from the real server" (in-memory, no Cassandra, anything else you know of).
6. smoke.sh in the crate (executable, bash, `set -euo pipefail`): builds and starts the binary on a free port, then with
   curl: create -> open the stream in the background -> join -> vote -> delete; asserts that the stream output holds one
   `event: vote` with the emoji and then `event: terminate`; stops the server by its PID; exits non-zero on any mismatch.
   Temporary files under $TMPDIR.

NOT IN THIS TASK (a later task, T08, adds them; leave room in the design): fault injection, a control API, forced statuses,
dropped or silent streams, split chunks, keep-alive comments, separate ports for REST and stream, a demo vote generator.

TESTS (integration tests in tests/, with reqwest and raw bytes, not with an SSE client library)
- Full round trip with the exact SSE bytes asserted, including the empty `data:` of terminate.
- `terminate` is on the stream before the DELETE response arrives.
- Every status of step 3: 400 (ASCII in an option, missing array), 401 empty and 401 problem+json, 403, 404 problem+json,
  404 unknown route; the vote of a non-member; a vote that is not a session option is still broadcast.
- Stream auth: header works in both modes; query token works in `both` and gives 401 in `header-only`.
- The emoji bytes of an option with U+FE0F (for example U+2764 U+FE0F) come back unchanged in join and in the vote event.
- The decoded JWT of a create response has role Host, the session id, and exp about 3600 minutes ahead.

IF IN DOUBT
- Where 03 says "(inferred)" and the server source does not settle it, follow 03, mark the spot with a `// INFERRED:`
  comment, and name it in your report. Do not guess silently.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo test -p plodo-mock
- cargo clippy -p plodo-mock --all-targets -- -D warnings
- cargo fmt -p plodo-mock --check
- crates/plodo-mock/smoke.sh
- cargo tree -p plodo-mock -e normal | grep -ciE 'rune|plodo-core'      (must print 0)

REPORT BACK in at most 15 lines: what changed (files, endpoints, test count; no contents), the result of each acceptance
command, the list of INFERRED points, blockers. Never paste code in the report.
```

---

## T04 — Rune on Linux: does the pinned rev build and render headless? (Sonnet)

```text
You are checking one fact for the plodo presenter rewrite: does the UI framework Rune (https://github.com/anomalyco/rune),
at the exact revision the plan pins, compile on this Linux box and render a window headlessly to a PNG? Nobody on the
project has compiled Rune yet. Your result decides whether UI work can be verified on this machine. You write a small
throwaway spike and a findings section; you do not build product code.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1 installed. No macOS or Windows machine, no display server to rely on, no
  person at a screen. Do NOT use sudo and do not install system packages: a missing library is a finding, not a task.
- Spike code goes in /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check/ (git worktree, branch rust-presenter).
  It is its OWN cargo workspace (put an empty `[workspace]` table in its Cargo.toml) so it builds into
  presenter/spikes/rune-linux-check/target and never touches the main workspace. Leave CARGO_TARGET_DIR unset
  (`unset CARGO_TARGET_DIR` if your shell has it). TMPDIR=/srv/dev/tmp, never /tmp. Extra clones go under /srv/dev/repos/.
- Disk is tight: run `df -h /srv/dev` first and after every build. If less than 10 GB is free, stop building and report.
- Other agents work in parallel in presenter/Cargo.toml, presenter/xtask and presenter/crates: never write there.
  Read-only for you: api/, client-app/, presenter-app/. Do not commit or push anything anywhere, and file no upstream issue.
- A cold build of a GUI framework can take 10 to 20 minutes: run cargo in the background or with a long timeout, and run
  the same command again to resume instead of starting over.

READ FIRST (only these)
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 131-133 (rev, toolchain), 208-221 (pin policy),
  344-348 (headless flags and the test Runtime), 167-198 (fallback rules and triggers T1-T5: you apply rule 1 and T5).
- /home/lars/Repos/plodo/docs/migration/05-rune-research.md (36 lines).

PINNED REV: eb4f479589ca25ded8e15c0324ee300c4e393581 (branch dev). Rust toolchain: 1.99.1.

STEPS
1. Fetchable and licensed (trigger T5). `git clone --mirror https://github.com/anomalyco/rune /srv/dev/repos/rune-mirror.git`
   (skip the clone if it exists; then `git remote update`). Check that the pinned rev is a commit in it, read the licence
   file and the rust-toolchain file AT THAT REV with `git show <rev>:<path>`. If the repo or the rev cannot be fetched, or
   the licence is not MIT: that is outcome D; write it down and stop.
2. A readable source tree, no build in it: `git clone --shared --no-checkout` from the mirror to /srv/dev/repos/rune-src,
   check out the pinned rev detached. Use it to READ: crates/rune/README.md ("Depending on Rune", "Agent tooling"),
   docs/api-index.md, and the smallest example that opens one window (look in examples/). Do not trust the API names in the
   plan: they were read, never compiled.
3. The spike: a binary crate `rune-linux-check` that depends on rune by git URL and the pinned rev (the form of plan lines
   211-216), with one window of 382x674 showing a coloured box and one line of text, modelled on the example you read.
   Add rust-toolchain.toml with 1.99.1 and a .gitignore with target/.
4. `cargo check` in the spike directory. Note wall time, warnings that look like real problems, and `du -sh target`.
5. Headless render, debug build: run the binary with `--snap <file>.png --size 382x674 --scale 1`, then `--tree <file>.json`,
   then `--list-windows`, writing under $TMPDIR. Check that the PNG has the requested size and is not blank (more than one
   colour: read it with the Read tool, or count colours with a few lines of Python), and that the tree JSON holds your text.
   Run with DISPLAY and WAYLAND_DISPLAY unset to prove that no display server is needed.
6. If time and disk allow (each is optional and is reported as run or not run): a `cargo test` in the spike that uses the
   in-process headless Runtime of plan line 347; `cargo check` with rune-kit and rune-update added at the same rev; where
   the `rune` CLI lives in the repo and how it is meant to be installed (do not install it globally).

OUTCOME: choose exactly one, by these rules
- A  PASS: step 4 is clean and step 5 gives a correct, non-blank PNG and a tree.
- B  ENVIRONMENT: the build or the run fails on a missing system library, header, tool or GPU/driver facility. List exactly
     what is missing (package names for Ubuntu if you can tell) and whether a feature flag or environment variable avoids it
     (try the documented ones once). Not a Rune defect.
- C  RUNE DEFECT ON LINUX: a compile error inside Rune's own crates with the pinned toolchain, or a crash or wrong output in
     headless mode that is not B. Record it as a defect (what was run, the first error with file and line, OS and build).
     Then make exactly two retries by changing only the rev in the spike's Cargo.toml: upstream dev HEAD (take the hash from
     the mirror), then 631a7a3bb3 (the rev OpenCode Desktop pins). Report each as pass or fail, and put the pinned rev back.
     Linux is a tier-2 platform in this project: outcome C blocks headless UI work on this box, it is NOT a trigger to
     change framework, and you must not present it as one.
- D  UPSTREAM GONE OR RELICENSED (step 1): trigger T5.
Stop after three failed build attempts of the same kind; do not patch Rune, do not vendor a fork.

WRITE THE FINDINGS to /home/lars/Repos/plodo/docs/migration/09-spike-results.md (create it; this is the one file under docs
you may write): a title, one paragraph on what the file is for (results of spikes and gate items, one row per criterion),
then a section "L0 - Rune on Linux, headless (tier 2, not a gate item)" with: date, machine (kernel, CPU, GPU or none), rev,
toolchain, a table of the steps (command, result, time, evidence path), the outcome letter with one sentence of reasoning,
every API name of plan lines 344-348 that turned out different in source, the sizes (target dir, mirror), and then an empty
section "Defects" with a table header (id, date, OS, build, what was done, what happened, trigger candidate). Under outcome
C or D the defect goes into that table. At most 80 lines; commands and short error excerpts are fine, no long logs.

ACCEPTANCE
- /srv/dev/repos/rune-mirror.git exists and `git -C /srv/dev/repos/rune-mirror.git cat-file -t eb4f479589ca25ded8e15c0324ee300c4e393581` prints commit
- 09-spike-results.md has the L0 section with exactly one outcome letter and a result for steps 1 to 5
- Under outcome A: `cargo check` in presenter/spikes/rune-linux-check exits 0, and the PNG path named in the table exists
- `git -C /srv/dev/worktrees/plodo/slot-1 status --short` shows changes only under presenter/spikes/rune-linux-check
  (apart from what the other agents made under presenter/)

REPORT BACK in at most 15 lines: the outcome letter, what was created (paths, no contents), build time and disk use, the
result of each acceptance line, API differences found (names only), blockers. Never paste code in the report.
```
