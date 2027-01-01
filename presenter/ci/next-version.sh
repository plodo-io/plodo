#!/usr/bin/env bash
# Decides what the release workflow does for a commit on master, so that nobody tags anything by hand.
#
#   presenter/ci/next-version.sh [COMMIT]        (run at the repository root, with the tags fetched)
#
# Prints `key=value` lines: run, publish, version, reason, base.
#   version  the release line is the major.minor of `version` in presenter/Cargo.toml (2.0.0-dev.0 is the line 2.0); the release is
#            that line with the patch one higher than the highest tag `v<line>.*`, or `.0` when there is none. To start a new line
#            (2.1, 3.0) change the version in presenter/Cargo.toml.
#   run      false when nothing of the app changed since the last release of the line (only *.md files, experiments, set-up
#            scripts, store screenshots, or other folders)
#   base     the tag of the last release of the line, empty when there is none
#   publish  false while PUBLIC_KEY_HEX in update.rs is empty: without the key the app cannot verify an update, so the builds run
#            (to catch a broken release early) but nothing is signed or published
set -euo pipefail

sha="${1:-HEAD}"
line="$(sed -n 's/^version = "\([0-9][0-9]*\.[0-9][0-9]*\)\..*/\1/p' presenter/Cargo.toml | head -n 1)"
[[ -n "$line" ]] || { echo "no version in presenter/Cargo.toml" >&2; exit 1; }
last="$(git tag --list "v${line}.*" | sed "s/^v${line}\.//" | grep -E '^[0-9]+$' | sort -n | tail -n 1 || true)"
if [[ -z "$last" ]]; then next=0; base=""; else next=$((last + 1)); base="v${line}.${last}"; fi

run=true; publish=true; reason=""
if ! grep -Eq 'PUBLIC_KEY_HEX: &str = "[0-9a-fA-F]{64}"' presenter/crates/plodo-app/src/update.rs; then
  publish=false
  reason="PUBLIC_KEY_HEX in presenter/crates/plodo-app/src/update.rs is empty: build only (presenter/ci/setup-update-key.sh makes the key)"
fi
if [[ -n "$base" ]]; then
  changed="$(git diff --name-only "$base" "$sha" -- presenter artwork/icon \
    | grep -vE '\.md$|^presenter/(spikes/|packaging/store-screenshots/|ci/setup-[^/]*\.sh$)' || true)"
  if [[ -z "$changed" ]]; then run=false; reason="nothing of the app changed since $base"; fi
fi
echo "run=$run"
echo "publish=$publish"
echo "version=${line}.${next}"
echo "reason=$reason"
echo "base=$base"
