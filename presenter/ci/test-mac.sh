#!/usr/bin/env bash
# The macOS tests of job `build-mac` (presenter.yml), from presenter/. Tested by `cargo test -p xtask` (xtask/src/workflow.rs).
#
# The test profile's optimised Rune crates (Cargo.toml) are switched off here: that job has no cache, and compiling them costs
# more than running the tests faster saves. CARGO overrides the program, for the test of this script.
set -euo pipefail

cd "$(dirname "$0")/.."
overrides="$(sed -n 's/^\[profile\.test\.package\.\(.*\)\]$/--config profile.test.package.\1.opt-level=0/p' Cargo.toml)"
[[ -n "$overrides" ]] || { echo "::error::no test profile overrides found in Cargo.toml"; exit 1; }
# shellcheck disable=SC2086 # one word per option
"${CARGO:-cargo}" $overrides test --workspace --exclude xtask
