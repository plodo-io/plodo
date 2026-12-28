# plodo: instructions for coding agents (whole repository)

plodo shows an audience's emoji reactions floating over a presenter's slides. You start with no memory of earlier sessions:
what you need is in these files, the documents they name, the code and the GitHub issues.

## Map
| Path | What it is | Its instructions |
|---|---|---|
| `presenter/` | The tray app (Rust, UI framework Rune) | `presenter/CLAUDE.md` |
| `web/` | The Cloudflare Worker (API, event stream) and the audience website (Vue) | `web/CLAUDE.md` |
| `docs/` | Reference: read the one the task touches (table below) | |
| `artwork/` | The source of the logos. Keep it; never edit the originals | |

| Read | Before you |
|---|---|
| `docs/DESIGN.md` | change anything a person sees: colours, layout, components, wording on screen, screenshots, the video |
| `docs/presenter/REACTIONS.md` | touch the overlay, sampling or what happens under load |
| `docs/presenter/RELEASING.md` | touch `presenter.yml`, signing, the updater, versions or the store packages |
| `docs/presenter/STORE-LISTING.md` | touch the store submissions (the listing text is the owner's wording) |
| `docs/presenter/manual-test-matrix.md` | plan what a person must try by hand before a release |
| `docs/web/ARCHITECTURE.md` | touch routes, the session object, addresses, environments or `web-deploy.yml` |
| `docs/web/SECURITY.md` | touch tokens, roles, limits, request handling, or what CI jobs may hold |
| `docs/web/ANALYTICS.md` | add, change or read a usage event |

`docs/superpowers/specs/` holds the design specs for usage analytics; where a spec and the code differ, the code and
`docs/web/ANALYTICS.md` are right. `docs/legal/` holds drafts that are not in effect.

## Status lives in GitHub issues only (owner rule, 2026-12-28)
- What is open, unverified, chosen without the owner or waiting is an issue (`gh issue list`). Do not add status files or status
  sections to the markdown files.
- An issue is a piece of work someone can finish and close: group what is done in one go, add to an open issue before creating
  one, and do not keep records (what was seen or chosen) there.
- Labels: `decision` waits for the owner, `verify` is built but not yet tried for real, `presenter` and `web` say where.
- **Do not decide for the owner.** The open decisions are the issues labelled `decision` (among them: the Apple Developer ID,
  a beta channel, the Twemoji and Font Awesome wording). Ask, or record the choice you had to make on an issue.

## The repository is public
So are its issues and pull requests. Keep out of them: capacity figures and load tools, abuse thresholds beyond what the code
shows, open weaknesses and untested areas of the service, edge and spending settings, account state, cost and legal reasoning,
personal data and local paths. Keep those privately (`.strategy/`, git-ignored) and ask the owner when in doubt.

## How to work (owner rules)
- Work on a branch and a pull request unless the owner says to work directly on `master`.
- Do not invent product wording or layout numbers without saying so.
- Report honestly what is verified and what is not; record anything unverified on a GitHub issue.
- Everything must work on macOS, Windows and Linux (`presenter/CLAUDE.md` says how to check the other platforms).
- Keep these instruction files and the issues current. One home for each rule: link to it, do not copy it.
- The repository `plodo-io/plodo` was archived and unarchived by the owner on 2026-12-20; ask before changing that.

## Visual identity (CVI)
The site and the app look like one product, in light and in dark: Medium Blue (`#0000cd`) on white; in dark a navy site and a
neutral grey app. The colour table, the rules and the layout and component rules of the app are in **`docs/DESIGN.md`**. They
are owner decisions: read that file before changing anything that is seen, change a colour in the site and the app together
or not at all, and update its table.

## The local inner loop is sacred (firm owner rule, 2026-12-27)
Edit, check, repeat must stay as short and fast as possible. **CI is allowed to be slower; your machine is not.**
- Run only what covers the change, incrementally: `cargo test -p <crate>`, `cargo clippy -p <crate>`, one web test file.
- Never require a release build, a second architecture, packaging, signing or a full-suite run locally before a commit or a push.
  Those belong to CI. Do not add such a step to local hooks, scripts or these instructions.
- A new check goes where it costs the loop nothing: in seconds locally, or else in CI. If a local check gets slow, fix or move it.
- The one local hook (owner request): `.githooks/pre-push` builds the app on a Mac, incrementally and in debug, when a push changes
  it. Turn it on once per clone with `git config core.hooksPath .githooks`. Do not add tests or a release build to it.

## Quality controls: shift left (owner rule, 2026-12-27)
Find a problem at the earliest point that can find it: while thinking, then in the seconds-long local checks, then on the pull
request, and only last on `master`. This is about how you work and what you tell the owner, as much as about CI.

**Before you propose or claim something**
- Verify it in the code, the workflow, the settings or the vendor's documentation. Say what is measured, what is an estimate and
  what is untried. "Should work" is not a result.
- Ask of your own design what a reviewer would ask: what if a step fails halfway, is re-run, is approved late or in part, or two
  runs overlap? What does it cost the owner (time, approvals, macOS runners)? Say the drawbacks with the proposal, not later.
- For wording (site, store listings), start from why the thing exists and who reads it, not from what it does.

**Before you push** (all quick; run what covers the change)
```sh
# from the repository root
(cd presenter && cargo fmt && cargo test -p <crate> && cargo clippy -p <crate>)   # the crates you changed
(cd web && npm run typecheck && npx vitest run test/worker/<file>.test.ts)        # more in web/CLAUDE.md
# after a change to a workflow or a script:
SHELLCHECK_OPTS=--severity=error actionlint -ignore 'unexpected key "cache-mode"'
shellcheck --severity=warning presenter/ci/*.sh web/scripts/*.sh .githooks/*
(cd presenter && cargo test -p xtask)    # runs ci/plan.sh and checks the rules of presenter.yml
```
`actionlint`, `shellcheck` and `cargo deny` may not be installed: install them, or skip and say so.
A change to how releases are built, signed or published: have an independent review (a fresh agent).

**After something was found late** (on `master`, by the owner, or by a review that a test could have replaced): fix it, then add the
check that would have caught it earlier: a test, a lint, a CI job, or a rule here.

**CI itself:** logic lives in scripts (`presenter/ci/plan.sh`, `presenter/ci/build-mac.sh`), not inline in workflow YAML, so it
can be tested. The workflows are `presenter.yml`, `web-ci.yml`, `web-deploy.yml` and `sonar.yml`.

## Licensing (owner decision, 2026-12-23)
Code is AGPL-3.0-or-later (a major, well-known licence, on purpose), with contributions under `CLA.md` so it can be dual
licensed later. Name, logos and artwork are not under the AGPL (`BRAND.md`). The legal party is thinkability ApS. The terms in
force are `web/src/client/views/Terms.vue`, not the drafts in `docs/legal/`.
