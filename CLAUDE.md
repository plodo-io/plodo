# plodo: instructions for coding agents (whole repository)

plodo shows an audience's emoji reactions floating over a presenter's slides. You start with no memory of earlier sessions:
what you need is in these files, the documents they name, the code and the GitHub issues.

## Map
| Path | What it is | Its instructions |
|---|---|---|
| `presenter/` | The tray app (Rust, UI framework Rune) | `presenter/CLAUDE.md` |
| `web/` | The Cloudflare Worker (API, event stream) and the audience website (Vue) | `web/CLAUDE.md` |
| `docs/` | Reference: read the one the task touches (list below) | |
| `artwork/` | The source of the logos. Keep it; never edit the originals | |

Reference under `docs/`, read when the task touches it: `DESIGN.md` (everything a person sees, and the wording),
`presenter/REACTIONS.md` (the overlay under load), `presenter/RELEASING.md` (releases, signing, the updater, the stores),
`presenter/manual-test-matrix.md`, `web/ARCHITECTURE.md`,
`web/ANALYTICS.md`. The owner's internal documents (store listing text,
release set-up and store steps, security assessment, legal drafts, private items) are in `.private/`: git-ignored, on the owner's machine only.

Rules for particular files are in `.claude/rules/` and load when you open such a file; procedures done now and then are
skills in `.claude/skills/`. When you write a new rule, give it that kind of home, not this file.

## Status lives in GitHub issues only (owner rule)
- What is open, unverified, chosen without the owner or waiting is an issue (`gh issue list`). Do not add status files or status
  sections to the markdown files.
- An issue is a piece of work someone can finish and close: group what is done in one go, add to an open issue before creating
  one, and do not keep records (what was seen or chosen) there.
- Labels: `decision` waits for the owner, `verify` is built but not yet tried for real, `presenter` and `web` say where.
- **Do not decide for the owner.** The open decisions are the issues labelled `decision`. Ask, or record the choice you had to
  make on an issue.

## The repository is public
So are its issues and pull requests. Keep out of them: capacity figures and load tools, abuse thresholds beyond what the code
shows, open weaknesses and untested areas of the service, edge and spending settings, account state, cost and legal reasoning,
personal data and local paths. Keep those privately (`.private/` or `.strategy/`, both git-ignored) and ask the owner when in doubt.

## Never, in any session
- **Signing and store credentials** never go into a CI job that runs cargo, npm or rune code, and the jobs that hold them
  never run such code (`.claude/rules/release-pipeline.md`).
- **Publishing, deploying, approving a run, submitting to a store, and setting a secret or a variable are the owner's.**
  Explain the step; do not take it. Nothing is tagged by hand. Nothing is deployed, and no `wrangler secret` command run,
  during a talk: both can cut open streams.
- **No history rewrite and no force-push** unless the owner says so. Stack new commits.
- **No AI attribution** in commit messages or pull request descriptions: no co-author line, session link or "generated with"
  footer (owner). This overrides the tool's default.

## How to work (owner rules)
- **Mockup first, then build** (skill `mockup`): a new or rearranged screen, a new component, motion or new wording is shown as a
  mockup and built after the owner's yes; no Rust or Vue before. A large change nobody sees (workflows, architecture) starts
  with a short proposal. Then show renders of changed screens. The owner tries the app locally before it is committed (skill
  `run-presenter-app`, which also covers running beside the installed app).
- Work on a branch and a pull request unless the owner says to work directly on `master`.
- **Everything is released from `master`; there are no release branches** (owner). So merge no unfinished work that a user can
  reach. Keep the release process simple: one person runs this project in their spare time.
- Do not invent or reword product wording, or invent layout numbers, without saying so.
- Report honestly what is verified and what is not; record anything unverified on a GitHub issue.
- When you say why something is not collected or not allowed (analytics above all), say whether it is law, a grey legal
  reading or our own choice. Legislation is the only hard limit on analytics; our own earlier rules can be changed.
- Everything must work on macOS, Windows and Linux (`presenter/CLAUDE.md` says how to check the other platforms).
- You may cancel stale, superseded or stuck GitHub Actions runs without asking; say which and why. Cancelling only.
- A native GitHub stack of pull requests needs a special merge: skill `release-guide`. Merge only when asked.
- Keep these instruction files and the issues current. One home for each rule: link to it, do not copy it.
- Ask before archiving or unarchiving the repository `plodo-io/plodo`.

## Visual identity (CVI)
The site and the app look like one product, in light and dark. Read **`docs/DESIGN.md`** before changing anything seen.

## A change is done when everything it reaches is current (owner rule)
Before calling a feature or behaviour change done, run the skill `change-impact` (in code, tests, texts, pictures, documents
and issues, what else does this reach?), and state the result under **Impact** in the pull request. Where a test can catch a
forgotten place, add it.

## The local inner loop is sacred (firm owner rule)
Edit, check, repeat must stay as short and fast as possible. **CI is allowed to be slower; your machine is not.**
Use the cheapest step that can answer the question, and go down only when it says yes (commands: `presenter/CLAUDE.md`,
`web/CLAUDE.md`):

| When | What | Costs |
| --- | --- | --- |
| Is this what we want? | a mockup (skill `mockup`) | seconds |
| While editing | clippy of the crate, **one** filtered test or test file | seconds |
| Before a commit | fmt; tests and clippy of the changed crates; for the web, typecheck and both suites | under two minutes |
| In CI only | `cargo xtask ci`, release builds, the other platforms | |

- A test that takes more than a few seconds, or a step that makes the loop slower, is a defect: fix it or move it to CI.
- Never require a release build, a second architecture, packaging, signing or a full-suite run locally before a commit or a push.
  Those belong to CI. Do not add such a step to local hooks, scripts or these instructions.
- A new check goes where it costs the loop nothing: in seconds locally, or else in CI. If a local check gets slow, fix or move it.
- Two local hooks (owner requests), turned on once per clone with `git config core.hooksPath .githooks`. `pre-commit`
  regenerates the licence files (and checks the vendored assets) when a commit touches what they are made from; a new
  generated file that must stay current goes there. `pre-push` builds the app on a Mac, incrementally and in debug, when a
  push changes it, and prints what `.githooks/change-impact.sh` finds untouched. Do not add tests or a release build to either.

## Quality controls: shift left (owner rule)
Find a problem at the earliest point that can find it: while thinking, then in the seconds-long local checks, then on the pull
request, and only last on `master`. This is about how you work and what you tell the owner, as much as about CI.

**Before you propose or claim something**
- Verify it in the code, the workflow, the settings or the vendor's documentation. Say what is measured, what is an estimate and
  what is untried. "Should work" is not a result.
- Ask of your own design what a reviewer would ask: what if a step fails halfway, is re-run, is approved late or in part, or two
  runs overlap? What does it cost the owner (time, approvals, macOS runners)? Say the drawbacks with the proposal, not later.

**Before you push** (all quick; run what covers the change): for the crates you changed `cargo fmt`, their tests and clippy;
for the web `npm run typecheck` and the test files. The commands are in `presenter/CLAUDE.md` and `web/CLAUDE.md`, those for
workflows and scripts in `.claude/rules/release-pipeline.md`. A tool that is not installed: install it, or skip and say so.

**After something was found late** (on `master`, by the owner, or by a review that a test could have replaced): fix it, then add the
check that would have caught it earlier: a test, a lint, a CI job, or a rule here.

## Licensing (owner decision)
Code is AGPL-3.0-or-later (a major, well-known licence, on purpose), with contributions under `CLA.md` so it can be dual
licensed later. Name, logos and artwork are not under the AGPL (`BRAND.md`). The legal party is thinkability ApS. The terms in
force are `web/src/client/views/Terms.vue`, not the private drafts.
