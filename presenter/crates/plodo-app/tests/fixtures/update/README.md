Test manifests for `plodo-app` (`src/update.rs`, tests `update_manifest_*`). They are made by `rune-update-sign`, the tool the release workflow
signs with (`ci/make-release-files.sh`), with a throw-away TEST key that signs nothing real. Its public half is `TEST_PUBKEY_HEX` in `update.rs`;
the private half was not kept: to change a fixture make a new key (`rune-update-sign keygen`), re-sign all of them and change the constant.

- `latest-stable.json` 2.1.0, sequence 7, a windows-x86_64 target; `latest-stable-older-sequence.json` the same release with sequence 3 (a rollback).
- `latest-beta.json` 2.1.0-beta.1, sequence 7. `latest-from-bundle-macos.json` is built with `--from-bundle` from the receipt `rune bundle` wrote
  for the macOS build, as the release job does: the production format, with a darwin-aarch64 target.
