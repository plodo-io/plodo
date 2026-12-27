#!/usr/bin/env bash
# Collects the files of a presenter release and signs its update manifest (run by the `publish` job of presenter-release.yml).
#
#   ci/make-release-files.sh BUNDLES_DIR OUT_DIR VERSION TAG REPOSITORY
#
# BUNDLES_DIR holds one folder per build (`bundle-macos-arm64`, ...) with the files `rune bundle` wrote and its receipt `*.bundle.json`.
# OUT_DIR gets every file of the release: the update payloads (*.zip), the installers (*.dmg, *-setup.exe), `latest.json` (signed
# manifest) and `downloads.json` (installer links for the API). The Ed25519 seed is read from the environment variable
# UPDATE_SIGNING_KEY and is never printed. Needs rune-update-sign and jq. ALLOW_MISSING=1 accepts a release without all platforms
# (for trying the script on one machine).
set -euo pipefail

bundles="${1:?usage: make-release-files.sh BUNDLES_DIR OUT_DIR VERSION TAG REPOSITORY}"
out="${2:?}"; version="${3:?}"; tag="${4:?}"; repo="${5:?}"
: "${UPDATE_SIGNING_KEY:?set UPDATE_SIGNING_KEY (base64 Ed25519 seed)}"

mkdir -p "$out"
base="https://github.com/$repo/releases/download/$tag/"

# Payloads and installers, flat in OUT_DIR. File names carry the platform, so they cannot collide.
find "$bundles" -type f \( -name '*.zip' -o -name '*.dmg' -o -name '*-setup.exe' -o -name '*setup*.exe' \) -exec cp {} "$out"/ \;

# A receipt's size and hash go into the manifest as they are. Signing a file after bundling changes both, so they are checked here:
# the app would refuse an update whose hash is not the file's.
while IFS= read -r receipt; do
  while IFS=$'\t' read -r path bytes sha; do
    file="$out/${path##*[\\/]}"
    [[ -f "$file" ]] || continue # a folder (the .app), or nothing that is released
    [[ "$(wc -c < "$file" | tr -d ' ')" == "$bytes" && "$( (sha256sum "$file" 2>/dev/null || shasum -a 256 "$file") | cut -d' ' -f1)" == "$sha" ]] \
      || { echo "$receipt does not match ${file##*/}: its size or sha256 is stale" >&2; exit 1; }
  done < <(jq -r '.artifacts[] | select(.sha256 != null and .bytes > 0) | [.path, (.bytes | tostring), .sha256] | @tsv' "$receipt" | tr -d '\r')
done < <(find "$bundles" -type f -name '*.bundle.json' | sort)

# The signed manifest, over every receipt. Sequence: seconds since 1970, so each release is higher than the one before.
args=()
while IFS= read -r receipt; do args+=(--from-bundle "$receipt@$base"); done < <(find "$bundles" -type f -name '*.bundle.json' | sort)
[[ "${#args[@]}" -gt 0 ]] || { echo "no *.bundle.json receipt under $bundles" >&2; exit 1; }
channel=stable
case "$version" in *-*) channel=beta ;; esac
rune-update-sign manifest --app plodo --artifact desktop --channel "$channel" \
  --version "$version" --sequence "$(date +%s)" --key-env UPDATE_SIGNING_KEY "${args[@]}" -o "$out/latest.json"

# The installer links for the API (`GET /v1/app/latest`). Each is a file of this release.
pick() { (cd "$out" && compgen -G "$1" | head -n 1) || true; }
win="$(pick '*setup*.exe')"; mac_arm="$(pick '*macos-aarch64*.dmg')"
if [[ "${ALLOW_MISSING:-0}" != 1 ]]; then
  [[ -n "$win" ]] && [[ -n "$mac_arm" ]] || { echo "missing an installer: windows='$win' macos-arm='$mac_arm'" >&2; exit 1; }
fi
jq -n --arg version "$version" --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --arg base "$base" \
  --arg win "$win" --arg arm "$mac_arm" '
  {version: $version, releaseDate: $date}
  + (if $win != "" then {windows: {path: ($base + $win)}} else {} end)
  + (if $arm != "" then {macOS: {path: ($base + $arm)}} else {} end)
  ' > "$out/downloads.json"

echo "release files:"; ls -l "$out"; cat "$out/downloads.json"
