#!/usr/bin/env bash
# P4 spike: publish version N of p4-update to a SCRATCH GitHub repository (CI-like steps, for a person
# with a token). Bundle for this OS, write and sign latest.json, create a NORMAL release, upload.
#
#   P4_REPO_OWNER=<owner> P4_REPO_NAME=<scratch-repo> P4_SIGN_KEY=<base64 seed> ./release.sh
#
# Needs: cargo; `rune` (`cargo install --git <url> --rev <rev> rune-cli`); `rune-update-sign`
# (`cargo install --git <url> --rev <rev> rune-update --features manifest-sign --bin rune-update-sign`),
# url and rev from the `rune` line of presenter/spikes/Cargo.toml; and `gh` logged in to the scratch repository (`gh auth status`).
# The version is the one in p4-update/Cargo.toml. The signing seed comes from the environment only.
# Optional: P4_UPDATE_PUBKEY (64 hex digits, from `rune-update-sign keygen`) is baked into the build;
# P4_CHANNEL (stable|beta, default stable); P4_SIGN_KEY_VAR to name another variable than P4_SIGN_KEY.
set -euo pipefail

: "${P4_REPO_OWNER:?set P4_REPO_OWNER (scratch repository owner)}"
: "${P4_REPO_NAME:?set P4_REPO_NAME (scratch repository name)}"
key_var="${P4_SIGN_KEY_VAR:-P4_SIGN_KEY}"
if [ -z "${!key_var:-}" ]; then
  echo "set $key_var (base64 Ed25519 seed from 'rune-update-sign keygen'); it is never read from a file here" >&2
  exit 2
fi
: "${P4_UPDATE_PUBKEY:?set P4_UPDATE_PUBKEY (public key, 64 hex digits): it is compiled into the app}"
export P4_REPO_OWNER P4_REPO_NAME P4_UPDATE_PUBKEY
export P4_CHANNEL="${P4_CHANNEL:-stable}"

case "$P4_REPO_OWNER/$P4_REPO_NAME" in
  larsbaunwall/plodo | larsbaunwall/plodo/) echo "refusing: that is not a scratch repository" >&2; exit 2 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$here/Cargo.toml" | head -n1)"
[ -n "$version" ] || { echo "no version in Cargo.toml" >&2; exit 2; }
tag="v$version"
repo="$P4_REPO_OWNER/$P4_REPO_NAME"
out="$here/dist/$version"
rm -rf "$out"
mkdir -p "$out"

case "$(uname -s)" in
  Darwin) formats="app-zip,dmg" ;;
  MINGW* | MSYS* | CYGWIN*) formats="win-zip,win-setup" ;;
  *) echo "Windows or macOS only (Linux is not part of this spike)" >&2; exit 2 ;;
esac

# 1. Bundle (builds p4-update in release mode, with the P4_* values above compiled in).
#    On macOS add --sign-identity - for an ad-hoc signature.
sign_args=()
[ "$(uname -s)" = Darwin ] && sign_args=(--sign-identity -)
rune bundle --manifest-path "$here/Cargo.toml" --bin p4-update --version "$version" \
  --name plodo --id io.plodo.presenter --format "$formats" --out-dir "$out" ${sign_args[@]+"${sign_args[@]}"}

# 2. Signed manifest over every *.bundle.json receipt, with the asset URLs of this release.
#    Sequence is the time in seconds, so each release is higher than the last one.
base="https://github.com/$repo/releases/download/$tag/"
args=()
for r in "$out"/*.bundle.json; do args+=(--from-bundle "$r@$base"); done
rune-update-sign manifest --app plodo --artifact plodo --channel "$P4_CHANNEL" \
  --version "$version" --sequence "$(date +%s)" --key-env "$key_var" \
  "${args[@]}" -o "$out/latest.json"

# 3. A NORMAL release (not --draft, not --prerelease: neither shows under releases/latest) and upload.
#    The payloads are the zips; the setup, the dmg and latest.json go with them.
assets=("$out/latest.json")
while IFS= read -r f; do assets+=("$f"); done < <(find "$out" -maxdepth 1 -type f \
  \( -name '*.zip' -o -name '*-setup.exe' -o -name '*.dmg' -o -name '*.bundle.json' \) | sort)
gh release create "$tag" --repo "$repo" --title "p4-update $version" --notes "P4 spike release $version" \
  --latest "${assets[@]}"
echo "released $tag in $repo"
