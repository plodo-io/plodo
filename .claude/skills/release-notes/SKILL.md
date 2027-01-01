---
name: release-notes
description: Draft the release notes of the presenter app from what was merged since the last release. Use when the owner wants to release, asks for release notes or a "What's new" text, or asks what the next release contains.
---

# Release notes

Draft them; the owner edits and publishes. Nothing here releases anything.

1. The last release and what came after it (from the repository root):
   ```sh
   git fetch -q --tags origin
   presenter/ci/release-summary.sh next origin/master
   ```
2. Read the pull requests it lists (`gh pr view <n>`), not only their titles. Check in the diff what a person would really notice.
3. Write for someone using the app, not for a developer:
   - One first line with the best reason to update.
   - Then `**New**` and `**Fixed**`, one line each, saying what the person can now do or what stopped going wrong.
   - Each line stands alone: people skip versions. Use the app's own words (`docs/DESIGN.md`).
   - Leave out internal work (CI, tests, refactoring, dependencies) unless it changes what a person sees.
   - At most 1500 characters: the Microsoft Store's limit. Claim nothing that was not checked.
4. Give the owner the text in the reply, with what you left out and what you are unsure of. After the release it goes into the
   GitHub release (`gh release edit`, the owner's act) and, by hand, into the stores' "What's new".
