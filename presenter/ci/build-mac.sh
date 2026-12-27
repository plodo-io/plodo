#!/usr/bin/env bash
# The macOS release build, as job `build-mac` of presenter.yml runs it and as `ci/preflight.sh` runs it on your own Mac.
# One script for both, so that a broken build shows before a push.
#
#   ci/build-mac.sh download VERSION OUT     the app zip and the dmg of the GitHub release (ad hoc signed)
#   ci/build-mac.sh store    VERSION OUT     the Mac App Store app, both architectures, sandboxed (ad hoc signed)
#
# Needs the `rune` CLI at the revision of Cargo.toml. It writes VERSION into Cargo.toml: the binary reports the version it was
# built with. OUT must not be inside the repository.
set -euo pipefail

usage='usage: build-mac.sh download|store VERSION OUT'
what="${1:?$usage}"; version="${2:?$usage}"; out="${3:?$usage}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
cd "$(dirname "$0")/.."

awk -v v="$version" '!d && /^version = /{print "version = \"" v "\""; d=1; next} {print}' Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml

bundle() { # the features and the rest that differ
  rune bundle --manifest-path crates/plodo-app/Cargo.toml --bin plodo --version "$version" \
    --name plodo --id io.plodo.presenter --icon packaging/plodo.icns \
    --resource THIRD_PARTY_LICENSES.txt --resource ../LICENSE:LICENSE.txt \
    --sign-identity - "$@"
}

case "$what" in
  download)
    # The Developer ID signature is job `sign-mac`, away from everything cargo builds and runs.
    bundle --format app,app-zip --out-dir "$out"
    # The dmg is made here, not by rune: it gets the square logo as the icon of the mounted volume and a link to /Applications.
    ci/make-dmg.sh "$out/plodo.app" "$out/plodo-macos-aarch64.dmg" packaging/plodo.icns
    rm -rf "$out/plodo.app"
    ls -l "$out"
    ;;
  store)
    rustup target add x86_64-apple-darwin
    work="$out/work"
    store() { local arch="$1"; shift
      bundle --no-default-features --category public.app-category.productivity --format app --out-dir "$work/$arch" "$@"; }
    store arm64
    # Without the target the Intel build looks for Swift libraries beside the app, and does not start.
    MACOSX_DEPLOYMENT_TARGET=13.0 store x86_64 --target x86_64-apple-darwin
    cargo xtask macapp --version "$version" --arm64 "$work/arm64/plodo.app" --x86_64 "$work/x86_64/plodo.app" \
      --out "$work/plodo.app"
    # An ad hoc signed, unsigned package to look at, and the app for the signing job (a tar keeps the executable bit).
    mkdir -p "$out/out"
    ci/sign-mac-store.sh "$work/plodo.app" "$out/out/plodo-$version-unsigned.pkg"
    tar -czf "$out/out/plodo.app.tar.gz" -C "$work" plodo.app
    ;;
  *) echo "$usage" >&2; exit 2 ;;
esac
