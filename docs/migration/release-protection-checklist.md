# Release protection checklist (presenter, `larsbaunwall/plodo`)

> **Superseded (2026-12-22).** Written for the Electron-era release design. The current one is in `docs/presenter/RELEASING.md`; kept for history.

This checklist protects the stable release channel of the presenter. Old installs update themselves to whatever release is marked latest, with no signature check on the client, so publishing a release must need two people. The repo owner does this by hand in the GitHub settings, once, before the first beta tag. Tick a box only when you have seen the result; the "Check:" line says how.

## Before you start

- [ ] Decide the second approver (owner question Q10). Without a second person, decide between a named second reviewer and a 24-hour wait timer (Q10).
- [ ] Decide who holds the signing credentials (owner question Q4) and confirm each one is available.
- [ ] Check whether the beta repo `larsbaunwall/plodo-beta` exists (Q10). The beta job publishes there with a token scoped to that repo only.

## 1. The protected job publishes

- [ ] Create the environment `release` in `larsbaunwall/plodo` (Settings: look up the current place in the GitHub docs).
- [ ] Check that the `publish` job of `presenter-release.yml` runs in the `release` environment.
- [ ] Check that the build jobs only upload artefacts and do not publish anything.
- [ ] Check that the `publish` job creates the draft, uploads all assets (`latest.yml`, `latest-mac.yml`, `latest.json`) and publishes, all inside that one protected job. No person publishes a draft.
- [ ] Check that the job verifies the release with the AppController-shaped test before it publishes.

Check: after a stable test tag run, the Releases page shows the release published by the `publish` job, and no draft waits for a person.

## 2. Two people

- [ ] In the `release` environment, add required reviewers: the second approver (Settings: look up the current place in the GitHub docs).
- [ ] Switch on "prevent self-review" for the `release` environment.
- [ ] Only if there is no second reviewer: set a 24-hour wait timer on the `release` environment and keep this checklist as the written record (Q10).

Check: a pushed stable tag shows the publish job as waiting for review, and the person who pushed the tag cannot approve it.

## 3. Immutable releases

- [ ] Switch on immutable releases for `larsbaunwall/plodo` (Settings: look up the current place in the GitHub docs).

Check: the repo's release settings show immutable releases on. After publishing, a release's assets and tag cannot be changed or replaced.

## 4. Tags

- [ ] Create a tag ruleset for `v*` that restricts who may create, move or delete release tags to the people who release (Settings: look up the current place in the GitHub docs).
- [ ] Check that the first step of the `publish` job runs `git merge-base --is-ancestor "$GITHUB_SHA" origin/master` and stops if the tag is not on the default branch.

Check: the tag ruleset lists the release people only; the dry run test B is refused (see "Dry run").

## 5. Access

- [ ] Cut write and admin access to the repo to the people who release.
- [ ] Revoke the old tokens, in particular the `GH_TOKEN` that electron-builder used for publishing (Q4).

Check: the repo's access list shows only the release people, and the old `GH_TOKEN` no longer works (Settings: look up the current place in the GitHub docs).

## 6. Legacy sign-off

- [ ] Add the M7 legacy sign-off as an item on the approver's checklist. The approver ticks it before approving any stable release.

Check: the approver ticks the M7 item on every stable release, and the sign-off below records it.

## Secrets

Names only. Never paste a value here.

- [ ] `APPLE_SIGN_IDENTITY`: the Apple signing identity of the Developer ID certificate, with the imported `.p12`.
- [ ] `APPLE_NOTARY_KEY`: the App Store Connect key used for notarization.
- [ ] `APPLE_NOTARY_KEY_ID`: the key ID of that App Store Connect key.
- [ ] `APPLE_NOTARY_ISSUER_ID`: the issuer ID of that App Store Connect key.
- [ ] `KV_URL`: the Azure Key Vault used for Windows signing.
- [ ] `KV_LOGIN`: the login for that Key Vault.
- [ ] `KV_PASSWORD`: the password for that Key Vault.
- [ ] `KV_KEYNAME`: the name of the signing key in that Key Vault.
- [ ] `PLODO_UPDATE_ED25519_KEY`: the Ed25519 private key that signs `latest.json`.

Check: all nine names appear where the workflow reads them (Settings: look up the current place in the GitHub docs).

## Dry run

Use test tags that match `v2.*` (so the release workflow runs) and `v*` (so the ruleset applies), and delete them afterwards.

Test A: a tag pushed by one person waits until another person approves.

- [ ] The pusher creates tag `v2.0.0-protection-test.1` on the tip of `master` and pushes it.
- [ ] The run shows the `publish` job waiting for review. Do not approve it yet.
- [ ] The pusher tries to approve the run. Expected: refused (self-review is blocked).
- [ ] The second person approves the run. Expected: the job publishes the test release with all assets.

Check: the run waits until the second person approves; the pusher's own approval is refused.

Test B: a tag that is not on `master` is refused.

- [ ] Create a branch with one new commit that is not merged into `master`, and tag that commit `v2.0.0-protection-test.2`.
- [ ] Push the tag and let the second person approve the run.
- [ ] Expected: the first step (`git merge-base --is-ancestor`) fails, and the job publishes nothing.

Check: the run's first step fails, and no new release appears on the Releases page.

Clean-up after both tests:

- [ ] Delete the test releases, if any were published.
- [ ] Delete tags `v2.0.0-protection-test.1` and `v2.0.0-protection-test.2`, locally and on origin.
- [ ] Delete the test branch from test B.
- [ ] Check that `larsbaunwall/plodo-beta` has no test release.

## What this does not close

Anyone with write access can still create a different release by hand and mark it "latest", or re-mark an existing release as Latest (immutable releases still allow that). No client-side fix exists for the old installs. Items 4 and 5 shrink the set of people; they do not remove the risk (R7). Getting the old installs onto 2.x, which verifies Ed25519 signatures, is what ends it.

## Sign-off

- Repo owner (name, date): ______________________
- Second approver (name): ______________________
- M7 legacy sign-off ticked on the dry run: [ ] yes
- Dry run test A (waits; self-approval refused): [ ] pass  [ ] fail
- Dry run test B (non-master tag refused): [ ] pass  [ ] fail
- Clean-up done: [ ] yes
- Notes:
