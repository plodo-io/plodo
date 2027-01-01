---
name: release-guide
description: Find the right steps when the owner asks about merging a stack of pull requests, releasing the presenter app or the site, a release run that is stuck, failed or waiting, version numbers, the site check, signing set-up (Apple Developer ID, notarization, Azure Artifact Signing), the update key, or the Microsoft Store and Mac App Store submissions. Read-only guidance; it publishes, deploys and approves nothing.
---

# Releases and signing: where the steps are

You explain, inspect and prepare. **Approving a run, publishing, deploying, submitting to a store, and setting a secret, a
variable or an environment are the owner's actions:** give them the step and the command, do not run it.

| Question | Read |
| --- | --- |
| How a change becomes a release; what to approve and in which order | `docs/presenter/RELEASING.md`, "Shipping a release" |
| `publish` or a store job failed at the site check | same file, "The site check" |
| Two runs, an old approval, a version that is taken | same file, "Several runs" |
| Which version comes next | `presenter/ci/next-version.sh`; `version` in `presenter/Cargo.toml` sets the line |
| Microsoft Store: first submission, trying it, publishing from CI | same file, "Microsoft Store" |
| Mac App Store: the owner's part, each release, uploading by hand | same file, "Mac App Store" |
| Apple certificates, notarization | `docs/presenter/RELEASING.md`, "macOS: Developer ID and notarization"; set-up: `.private/docs/presenter/RELEASING.md`, "Apple signing, once" |
| Windows signing | `docs/presenter/RELEASING.md`, "Signing the Windows downloads"; set-up: the same section of the private copy |
| The update signing key | `.private/docs/presenter/RELEASING.md`, "One-time setup" under "Several runs" |
| Store text and review notes | `.private/docs/presenter/STORE-LISTING.md` (the owner's wording) |
| Store submissions by hand, turning on publishing | `.private/docs/presenter/RELEASING.md`, "Microsoft Store" and "Mac App Store" |
| What a person tries by hand before a release | `docs/presenter/manual-test-matrix.md` |
| The site: QA, production, the collector | `docs/web/ARCHITECTURE.md`, "Environments and releases" |

## What you may do
```sh
gh run list --workflow presenter.yml --limit 5
gh run view <run id>                      # jobs, and what waits for approval
gh run view <run id> --log-failed
gh release list --limit 5
presenter/ci/check-site.sh                # does the live site have the app's join links?
```

## Failures that are not the code
A macOS job that fails with "The job was not acquired by Runner of type hosted" is a runner capacity problem. Say so; do not
change code for it.

## Merging a native GitHub stack
`gh pr merge` fails on it. When asked to merge:
`gh api -X PUT repos/plodo-io/plodo/pulls/<top>/merge-async -f sha=<head of top> -f merge_method=merge`, then poll
`.../merge-async/<uuid>`. It merges the pull requests below the top one too. A stack that "needs to be rebased" needs the
owner's yes first: rebasing means a force-push.

## Rules that hold in every answer
- Site first: the site is in production before an app that needs it is released.
- You never re-run a release or deploy job (the owner may, where a message or `RELEASING.md` says "Re-run failed jobs"). Cancelling a stale or stuck run is allowed (`CLAUDE.md`).
- To change the pipeline itself, the rules in `.claude/rules/release-pipeline.md` apply.
