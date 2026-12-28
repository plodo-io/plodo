---
name: release-guide
description: Find the right steps when the owner asks about releasing the presenter app or the site, a release run that is stuck, failed or waiting, version numbers, the site check, signing set-up (Apple Developer ID, notarization, Azure Artifact Signing), the update key, or the Microsoft Store and Mac App Store submissions. Read-only guidance; it publishes, deploys and approves nothing.
---

# Releases and signing: where the steps are

You explain, inspect and prepare. **Approving a run, publishing, deploying, submitting to a store, and setting a secret, a
variable or an environment are the owner's actions:** give them the step and the command, do not run it. Do not re-run a
release or deploy job either.

| Question | Read |
| --- | --- |
| How a change becomes a release; what to approve and in which order | `docs/presenter/RELEASING.md`, "Shipping a release" |
| `publish` or a store job failed at the site check | same file, "The site check" |
| Two runs, an old approval, a version that is taken | same file, "Several runs" |
| Which version comes next | `presenter/ci/next-version.sh`; `version` in `presenter/Cargo.toml` sets the line |
| Microsoft Store: first submission, trying it, publishing from CI | same file, "Microsoft Store" |
| Mac App Store: the owner's part, each release, the first upload | same file, "Mac App Store" |
| Apple certificates, notarization | same file, "Apple signing, once" and "macOS: Developer ID and notarization" |
| Windows signing | same file, "Signing the Windows downloads" |
| The update signing key | same file, "One-time setup" under "Several runs" |
| Store text and review notes | `docs/presenter/STORE-LISTING.md` (the owner's wording) |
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

## Rules that hold in every answer
- Site first: the site is in production before an app that needs it is released.
- Nothing is tagged by hand.
- Not during a talk: a web deploy, and a `wrangler secret` command, can cut open streams.
- The repository is public: no account state, spending or key material in an issue, a pull request or a document.
- To change the pipeline itself, the rules in `.claude/rules/release-pipeline.md` apply.
