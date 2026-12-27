#!/usr/bin/env bash
# Signs the macOS downloads of a release with the Developer ID and notarizes them (job `sign-mac` of presenter.yml).
#
#   ci/sign-mac-download.sh BUNDLE_DIR ICNS
#
# BUNDLE_DIR is what the macOS build made: the app as a zip (the update payload), the disk image and the receipt `*.bundle.json`.
# The app is signed with the hardened runtime, notarized and stapled; zip and image are made again from it, and the receipt gets the
# new size and hash, which go into the update manifest. It runs nothing that cargo built.
#
# APPLE_SIGN_IDENTITY ("Developer ID Application: ..." in the keychain; `-` signs ad hoc, for tests) and the variables of
# ci/notarize.sh.
set -euo pipefail

bundle="${1:?usage: sign-mac-download.sh BUNDLE_DIR ICNS}"; icns="${2:?}"
: "${APPLE_SIGN_IDENTITY:?}" "${APPLE_NOTARY_KEY:?}"
ci="$(cd "$(dirname "$0")" && pwd)"
# shellcheck disable=SC2206 # $1 is a glob, on purpose
only() { local found=("$bundle"/$1); [[ ${#found[@]} == 1 && -f "${found[0]}" ]] || { echo "not one $1 in $bundle" >&2; exit 1; }; printf %s "${found[0]}"; }
zip="$(only '*.app.zip')"; dmg="$(only '*.dmg')"; receipt="$(only '*.bundle.json')"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
ditto -x -k "$zip" "$work/unpacked"
app="$work/unpacked/plodo.app"
[[ -d "$app" ]] || { echo "no plodo.app in ${zip##*/}" >&2; exit 1; }
xattr -cr "$app"

timestamp=(--timestamp); [[ "$APPLE_SIGN_IDENTITY" != - ]] || timestamp=()
codesign --force --options runtime ${timestamp[@]+"${timestamp[@]}"} --sign "$APPLE_SIGN_IDENTITY" "$app"
codesign --verify --strict --deep "$app"

pack() { rm -f "$1"; ditto -c -k --norsrc --noextattr --keepParent "$app" "$1"; } # no __MACOSX folder for the updater to trip on
pack "$work/submit.zip"
"$ci/notarize.sh" "$work/submit.zip" "$app"
pack "$zip" # again: the app has its ticket now
"$ci/make-dmg.sh" "$app" "$dmg" "$icns"
[[ "$APPLE_SIGN_IDENTITY" == - ]] || spctl --assess --type execute --verbose=2 "$app"

jq --arg name "${zip##*/}" --argjson bytes "$(wc -c < "$zip" | tr -d ' ')" --arg sha "$(shasum -a 256 "$zip" | cut -d' ' -f1)" '
  .signed = true | .notarized = true
  | .artifacts |= map(if .format == "app-zip" and (.path | endswith($name)) then .bytes = $bytes | .sha256 = $sha | .blake3 = null else . end)
' "$receipt" > "$work/receipt.json"
jq -e --arg sha "$(shasum -a 256 "$zip" | cut -d' ' -f1)" 'any(.artifacts[]; .sha256 == $sha)' "$work/receipt.json" >/dev/null \
  || { echo "${receipt##*/} has no entry for ${zip##*/}" >&2; exit 1; }
cp "$work/receipt.json" "$receipt"
echo "signed and notarized: ${zip##*/}, ${dmg##*/}"
