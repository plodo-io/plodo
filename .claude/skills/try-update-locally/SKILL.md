---
name: try-update-locally
description: Try the presenter app's self-update on one machine with a throwaway key and a local manifest server, without touching the real release feed. Use after changing the updater (update.rs), the update manifest or the release files script, or when asked to check that an update is found, verified, refused or installed.
---

# Try an update on one machine

The steps and commands are in `docs/presenter/RELEASING.md`, section "Try an update on one machine": read it and follow it.
What that section assumes:

- **The tools,** at the Rune rev of `presenter/Cargo.toml` (as `presenter.yml` installs them):
  `cargo install --git https://github.com/anomalyco/rune --rev <rev> rune-cli --locked` and
  `cargo install --git https://github.com/anomalyco/rune --rev <rev> rune-update --features manifest-sign --bin rune-update-sign --locked`.
- **The installed app is left alone:** the bundle id in that section is the installed app's. Change the constants first, and
  use the same id in `rune bundle --id` (skill `run-presenter-app`, "Beside the installed app").
- **Debug builds only.** `PLODO_UPDATE_FEED` and `PLODO_UPDATE_PUBKEY` are ignored by release builds.
- **A throwaway key** from `rune-update-sign keygen`. Never the real `UPDATE_SIGNING_KEY`, and never change `PUBLIC_KEY_HEX`
  in `update.rs` for a trial.
- Build, serve and unpack in a scratch folder outside the repository. Stop the local server afterwards.
- The store build (`--no-default-features`) has no updater: there is nothing to try in it.

Cases worth trying, beside the good one: a manifest with a lower sequence (refused), a wrong key (refused, and nothing
offered), no server (shown as a failure). The test manifests for the unit tests are described in
`presenter/crates/plodo-app/tests/fixtures/update/README.md`; `cargo test -p plodo-app update_manifest` runs them.

Report which platform you tried and how far it got (check, download, install, restart).
