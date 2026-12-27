#!/usr/bin/env bash
# Run this on a Mac before pushing a change to the app, its dependencies, packaging/ or the macOS scripts. Pull requests do not
# use macOS runners, so without it a macOS-only failure first shows on master.
#
#   ci/preflight.sh           the checks of `cargo xtask ci`, then the macOS release build
#   ci/preflight.sh --store   also the Mac App Store app (both architectures; for packaging and dependency changes)
set -euo pipefail

[[ "$(uname)" == Darwin ]] || { echo "preflight is for macOS; elsewhere run: cargo xtask ci" >&2; exit 2; }
cd "$(dirname "$0")/.."

want="$(sed -n 's/^rune  *= .*rev = "\([0-9a-f]*\)".*/\1/p' Cargo.toml | head -n 1)"
grep -q "${want:0:12}" <<< "$(rune --version 2>/dev/null || true)" || {
  echo "the rune CLI is missing or not at ${want:0:12}; install it with:" >&2
  echo "  cargo install --git https://github.com/anomalyco/rune --rev $want rune-cli --locked" >&2
  exit 2
}

work="$(mktemp -d)"
# The build writes the version into Cargo.toml: put your files back as they were, committed or not.
cp Cargo.toml Cargo.lock "$work/"
trap 'cp "$work/Cargo.toml" "$work/Cargo.lock" .; rm -rf "$work"' EXIT

cargo xtask ci
ci/build-mac.sh download 0.0.0-test "$work/download"
if [[ "${1:-}" == --store ]]; then ci/build-mac.sh store 0.0.0 "$work/store"; fi
echo "preflight: ok"
