#!/usr/bin/env bash
# Sets up Apple signing for the workflow `presenter`. Run it yourself, on a Mac where `gh` is logged in with admin rights on the
# repository. You only click in Apple's pages in between.
#
#   presenter/ci/setup-apple-signing.sh prepare [DIR]   make private keys and certificate requests
#   presenter/ci/setup-apple-signing.sh finish [DIR]    check what Apple issued and store it as GitHub secrets
#
# DIR (default ~/plodo-apple-signing, readable only by you) holds the keys: never put it in the repository, and keep a copy somewhere
# safe. `finish` sets the secrets of the environments `macos-signing` (Developer ID downloads) and `mac-app-store`, whichever it has
# everything for, and prints no secret. It turns nothing on: the last lines say how. The full steps are in the owner's private notes.
# ASC_ISSUER_ID and MAC_STORE_APPLE_ID are asked for unless set.
set -euo pipefail

usage="usage: setup-apple-signing.sh prepare|finish [DIR]"
step="${1:?$usage}"; dir="${2:-$HOME/plodo-apple-signing}"
repo="${PLODO_REPO:-plodo-io/plodo}"
bundle_id=io.plodo.presenter
openssl=/usr/bin/openssl # macOS's own: the key bundles of newer OpenSSL do not import into a keychain
umask 077
die() { echo "$*" >&2; exit 1; }

if [[ "$step" == prepare ]]; then
  mkdir -p "$dir"; chmod 700 "$dir"
  for name in developer-id distribution installer; do
    [[ -e "$dir/$name.key" ]] || "$openssl" genrsa -out "$dir/$name.key" 2048 2>/dev/null
    "$openssl" req -new -key "$dir/$name.key" -subj "/CN=plodo $name" -out "$dir/$name.certSigningRequest"
  done
  cat <<TXT
Keys and requests are in $dir. Now, at https://developer.apple.com/account/resources (signed in as the Account Holder):

  Certificates, +        Developer ID Application     upload developer-id.certSigningRequest
                         Apple Distribution           upload distribution.certSigningRequest
                         Mac Installer Distribution   upload installer.certSigningRequest
  Profiles, +            Distribution > Mac App Store Connect, app id $bundle_id, the new Apple Distribution certificate
  and at https://appstoreconnect.apple.com/access/integrations/api
                         Team Keys, +                 name plodo-ci, access App Manager

Download the three .cer files, the .provisionprofile and the AuthKey_....p8 (offered once) into $dir, then:

  presenter/ci/setup-apple-signing.sh finish "$dir"
TXT
  exit 0
fi
[[ "$step" == finish ]] || die "$usage"
[[ -d "$dir" ]] || die "$dir does not exist: run prepare first"
command -v gh >/dev/null || die "gh is not installed"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Which certificate is which, by what Apple wrote in it, not by the file's name.
team=; devid=; distribution=; installer=
subject() { "$openssl" x509 -inform der -in "$1" -noout -subject -nameopt multiline,utf8 | sed -n "s/^ *$2 *= //p" | head -n 1; }
for cer in "$dir"/*.cer; do
  [[ -f "$cer" ]] || continue
  name="$(subject "$cer" commonName)"
  case "$name" in
    "Developer ID Application:"*) kind=developer-id ;;
    "Apple Distribution:"* | "3rd Party Mac Developer Application:"*) kind=distribution ;;
    "3rd Party Mac Developer Installer:"* | "Mac Installer Distribution:"*) kind=installer ;;
    *) echo "${cer##*/}: not a certificate used here, left alone"; continue ;;
  esac
  public="$("$openssl" x509 -inform der -in "$cer" -pubkey -noout)"
  key=
  for candidate in "$dir"/*.key; do
    [[ -f "$candidate" && "$("$openssl" rsa -in "$candidate" -pubout 2>/dev/null)" == "$public" ]] && key="$candidate"
  done
  [[ -n "$key" ]] || die "${cer##*/} was not made from a request in $dir"
  unit="$(subject "$cer" organizationalUnitName)"
  [[ -z "$team" || "$team" == "$unit" ]] || die "the certificates are of two different teams"
  team="$unit"
  cp "$cer" "$work/$kind.cer"; cp "$key" "$work/$kind.key"
  case "$kind" in developer-id) devid=yes ;; distribution) distribution=yes ;; installer) installer=yes ;; esac
done

profile=
for file in "$dir"/*.provisionprofile; do
  [[ -f "$file" ]] || continue
  [[ -z "$profile" ]] || die "more than one .provisionprofile in $dir"
  profile="$file"
done
if [[ -n "$profile" && -n "$distribution" ]]; then
  if [[ "$(head -c 5 "$profile")" == "<?xml" ]]; then cp "$profile" "$work/profile.plist"; else security cms -D -i "$profile" > "$work/profile.plist"; fi
  app_id="$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$work/profile.plist")"
  [[ "$app_id" == "$team.$bundle_id" ]] || die "the profile is not for $bundle_id of the certificates' team"
  wanted="$(base64 -i "$work/distribution.cer" | tr -d '\n')"
  found=; i=0
  while has="$(plutil -extract "DeveloperCertificates.$i" raw -o - "$work/profile.plist" 2>/dev/null)"; do
    [[ "$(tr -d ' \n\t' <<< "$has")" != "$wanted" ]] || found=yes
    i=$((i + 1))
  done
  [[ -n "$found" ]] || die "the profile does not include this Apple Distribution certificate: make the profile again"
fi

api_key=
for file in "$dir"/AuthKey_*.p8; do
  [[ -f "$file" ]] || continue
  [[ -z "$api_key" ]] || die "more than one AuthKey_*.p8 in $dir"
  api_key="$file"
done

download=; store=
[[ -n "$devid" && -n "$api_key" ]] && download=yes
[[ -n "$distribution" && -n "$installer" && -n "$profile" && -n "$api_key" ]] && store=yes
for missing in "devid:Developer ID Application certificate" "distribution:Apple Distribution certificate" \
  "installer:Mac Installer Distribution certificate" "profile:provisioning profile" "api_key:AuthKey_*.p8 API key"; do
  var="${missing%%:*}"
  [[ -n "${!var}" ]] || echo "not in $dir yet: ${missing#*:}"
done
[[ -n "$download$store" ]] || die "nothing is complete yet; no secret was set"

issuer="${ASC_ISSUER_ID:-}"
[[ -n "$issuer" ]] || { read -r -p "Issuer ID (shown above the list of team keys): " issuer; }
[[ "$issuer" =~ ^[0-9a-fA-F-]{36}$ ]] || die "that is not an issuer id (8-4-4-4-12 characters)"
key_id="${api_key##*/AuthKey_}"; key_id="${key_id%.p8}"

[[ -s "$dir/p12-password" ]] || "$openssl" rand -hex 24 > "$dir/p12-password"
p12() { # kind
  "$openssl" x509 -inform der -in "$work/$1.cer" -out "$work/$1.pem"
  "$openssl" pkcs12 -export -inkey "$work/$1.key" -in "$work/$1.pem" -out "$dir/$1.p12" -passout "file:$dir/p12-password"
}
secret() { # environment name, the value on standard input
  gh secret set "$2" --env "$1" --repo "$repo" >/dev/null
  echo "set $2 in $1"
}

if [[ -n "$download" ]]; then
  p12 developer-id
  base64 -i "$dir/developer-id.p12" | secret macos-signing APPLE_CERT_P12_BASE64
  tr -d '\n' < "$dir/p12-password" | secret macos-signing APPLE_CERT_PASSWORD
  base64 -i "$api_key" | secret macos-signing APPLE_NOTARY_KEY_P8_BASE64
  printf %s "$key_id" | secret macos-signing APPLE_NOTARY_KEY_ID
  printf %s "$issuer" | secret macos-signing APPLE_NOTARY_ISSUER_ID
fi
if [[ -n "$store" ]]; then
  p12 distribution; p12 installer
  base64 -i "$dir/distribution.p12" | secret mac-app-store MAC_APP_CERT_P12_BASE64
  base64 -i "$dir/installer.p12" | secret mac-app-store MAC_INSTALLER_CERT_P12_BASE64
  tr -d '\n' < "$dir/p12-password" | secret mac-app-store MAC_CERT_PASSWORD
  base64 -i "$profile" | secret mac-app-store MAC_PROVISIONING_PROFILE_BASE64
  base64 -i "$api_key" | secret mac-app-store ASC_API_KEY_P8_BASE64
  printf %s "$key_id" | secret mac-app-store ASC_API_KEY_ID
  printf %s "$issuer" | secret mac-app-store ASC_API_ISSUER_ID
  apple_id="${MAC_STORE_APPLE_ID:-}"
  [[ -n "$apple_id" || ! -t 0 ]] || { read -r -p "The app record's numeric Apple ID (App Information; empty to set later): " apple_id; }
  [[ -z "$apple_id" ]] || gh variable set MAC_STORE_APPLE_ID --repo "$repo" --body "$apple_id" >/dev/null
fi

echo
echo "Keep a copy of $dir somewhere safe. Nothing is turned on yet:"
[[ -z "$download" ]] || echo "  Developer ID downloads:  gh variable set MAC_SIGNING --repo $repo --body true   (then a dry run on master)"
[[ -z "$store" ]] || echo "  Mac App Store upload:    gh variable set MAC_STORE_PUBLISH --repo $repo --body true"
