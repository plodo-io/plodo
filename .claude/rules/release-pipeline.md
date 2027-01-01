---
paths:
  - ".github/workflows/**"
  - "presenter/ci/**"
  - "presenter/packaging/**"
  - "presenter/xtask/src/{workflow,macapp,msix,applesign}.rs"
  - "presenter/crates/plodo-app/src/update.rs"
  - "web/scripts/**"
  - "web/wrangler.jsonc"
  - "web/collector/wrangler.json"
  - ".githooks/**"
---

# Workflows, CI scripts, signing and packaging

How the app ships: `docs/presenter/RELEASING.md`. How the site ships: `docs/web/ARCHITECTURE.md`, "Environments and releases".

- **Signing safety.** Never put Apple secrets in a job that runs cargo or rune. The jobs that hold signing or store credentials
  (`sign-mac`, `sign-exe`, `sign-setup`, `mac-store`, `store`) must never run cargo, npm or rune code. In `web-deploy.yml` the
  build has no secrets and the deploy runs no install scripts. macOS builds are signed ad hoc unless `MAC_SIGNING` is set;
  Windows builds are signed only once the Azure Artifact Signing variables are set.
- **A pull request answers fast.** Tests only: no release build, no macOS. What can break a release is found on `master`, where
  nothing is published without approval; nothing is run twice when it was already run on the same content.
- **macOS runners are scarce.** No macOS job on pull requests, and a merge takes two (`build-mac`, `sign-mac`). Do not add more.
  There are no nightly runs. What a run does not need it does not build: store packages only when wanted, no screen renders, and
  no Linux or Windows tests again on a merge whose content the pull request tested (`ci/plan.sh`). When in doubt, test.
- **Logic lives in scripts** (`presenter/ci/plan.sh`, `presenter/ci/build-mac.sh`), not inline in workflow YAML, so it can be tested.
- **Think through the run:** what if a step fails halfway, is re-run, is approved late or in part, or two runs overlap?
- A change to how releases are built, signed or published needs an independent review (a fresh agent) before it is pushed.
- The file names in the table "What a release contains" of `RELEASING.md` are read by `web/test/worker/collector.test.ts`.

Check before you push (seconds; from the repository root):
```sh
SHELLCHECK_OPTS=--severity=error actionlint -ignore 'unexpected key "cache-mode"'
shellcheck --severity=warning presenter/ci/*.sh web/scripts/*.sh .githooks/*
(cd presenter && cargo test -p xtask)    # runs ci/plan.sh and checks the rules of presenter.yml
```
`actionlint` and `shellcheck` may not be installed: install them, or skip and say so.
