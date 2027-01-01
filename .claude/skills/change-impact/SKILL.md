---
name: change-impact
description: Find every place a change reaches (code, tests, texts, pictures, documents, issues) so that nothing is left behind or out of date. Use before calling any feature, behaviour change, rename or removal done, before opening a pull request, and when reviewing one.
---

# What else does this change reach?

A green build says the diff works, not that it is complete. Look for what is **missing** from it. Three passes, then the report.

## 1. Compare with a sibling, line by line
Pick the established thing most like the new one (for a new setting, `glow`; for a new event, route or screen, its nearest
neighbour). Run `git grep -n` for the sibling and for the new name, and account for **every** line where the sibling appears and
the new one does not. Compare lines, not files: a file can be changed and still miss its list, match arm, key, fixture or test.
For a new field, variant or route, ask of each list it might belong to what fails if it is left out; if nothing does, add the test.

## 2. Search for what is no longer true
For a change, rename or removal: `git grep -in` the old name, the old wording and the old claim, comments, documents, rules
and skills included. A sentence like "the app only ...", a default, or a limit stated somewhere is a dependant.

## 3. Walk the kinds that apply
| The change | Also reaches |
| --- | --- |
| A presenter setting | skill `add-presenter-setting` |
| A usage event, property or value | skill `add-usage-event` |
| Anything a person sees or reads in the app | `plodo-core/src/app/strings.rs`, the scenes in `plodo-app/src/scenes.rs`, the first-run tour, accessible names, the site's copy and FAQ (`web/src/client/components/Faq.vue`), `.private/docs/presenter/STORE-LISTING.md` (private), the store screenshots and the explainer video (skill `render-screens`), `docs/presenter/manual-test-matrix.md` |
| The Worker's routes, stream or answers | `plodo-api`, `plodo-mock`, the contract tests, `docs/web/ARCHITECTURE.md`, the private security notes, app versions already released, what ships first |
| What is collected or kept | `docs/web/ANALYTICS.md`, the privacy policy and terms (`web/src/client/views/`), the stores' privacy answers: the owner's to decide |
| Colours or motion | `docs/DESIGN.md`, `web/src/client/styles/plodo.css`, `plodo-ui/src/theme.rs`, the port in `web/design/explainer/explainer.html` |
| Workflows, file names, versions | `docs/presenter/RELEASING.md`, `cargo test -p xtask`, `web/test/worker/collector.test.ts` |
| Dependencies or assets | the licence files (the `pre-commit` hook), `cargo deny`, `presenter/spikes/Cargo.toml` for the Rune pin |

Always ask: both app variants (self-updating and store), macOS, Windows and Linux, open issues the change closes or adds to,
and whether an instruction, rule or skill now says something false.

Then run `.githooks/change-impact.sh` and answer each reminder.

## Report it in the pull request
Under **Impact**: what was updated; what was checked and needed nothing; what is left, with its issue. Never leave out the
third silently. When asking for an independent review, ask the reviewer what is missing from the diff, not only whether the
diff is right.
