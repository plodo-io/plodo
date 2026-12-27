#!/usr/bin/env bash
# Signs the Mac App Store bundle of the presenter and packs it into the installer package App Store Connect takes. Apple's
# tools only: the job that holds the certificates runs no code that cargo built.
#
#   ci/sign-mac-store.sh APP OUT.pkg          (APP is what `cargo xtask macapp` wrote; it is signed in place)
#
#   MAC_APP_IDENTITY        "Apple Distribution: ..." in the keychain. Unset: ad hoc, for dry runs and local sandbox tests.
#   MAC_INSTALLER_IDENTITY  "3rd Party Mac Developer Installer: ..." (the "Mac Installer Distribution" certificate).
#                           Unset: the package is unsigned and App Store Connect will not take it.
#   MAC_PROFILE             the Mac App Store provisioning profile of the app. Needed with MAC_APP_IDENTITY: the app and
#                           team identifiers in the signature come from it, so neither is written in the repository.
set -euo pipefail

app="${1:?usage: sign-mac-store.sh APP OUT.pkg}"; pkg="${2:?}"
identity="${MAC_APP_IDENTITY:--}"
here="$(cd "$(dirname "$0")" && pwd)"
[[ -d "$app" ]] || { echo "no such app: $app" >&2; exit 1; }
if [[ "$identity" != - && ( -z "${MAC_PROFILE:-}" || -z "${MAC_INSTALLER_IDENTITY:-}" ) ]]; then
  echo "with MAC_APP_IDENTITY, MAC_PROFILE and MAC_INSTALLER_IDENTITY are needed too" >&2; exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
entitlements="$work/plodo.entitlements"
cp "$here/../packaging/macos/plodo.entitlements" "$entitlements"

plist_value() { /usr/libexec/PlistBuddy -c "Print :$1" "$2"; }

rm -f "$app/Contents/embedded.provisionprofile"
if [[ -n "${MAC_PROFILE:-}" ]]; then
  decoded="$work/profile.plist"
  # A profile is a signed message around a plist; the tests hand in the plist itself.
  if [[ "$(head -c 5 "$MAC_PROFILE")" == '<?xml' ]]; then cp "$MAC_PROFILE" "$decoded"
  else security cms -D -i "$MAC_PROFILE" > "$decoded"; fi
  app_id="$(plist_value Entitlements:com.apple.application-identifier "$decoded")"
  team_id="$(plist_value Entitlements:com.apple.developer.team-identifier "$decoded")"
  bundle_id="$(plist_value CFBundleIdentifier "$app/Contents/Info.plist")"
  [[ "$app_id" == "$team_id.$bundle_id" ]] || { echo "the provisioning profile is not for $bundle_id" >&2; exit 1; }
  plutil -insert 'com\.apple\.application-identifier' -string "$app_id" "$entitlements"
  plutil -insert 'com\.apple\.developer\.team-identifier' -string "$team_id" "$entitlements"
  cp "$MAC_PROFILE" "$app/Contents/embedded.provisionprofile"
fi

# A quarantine attribute on a downloaded profile or artifact makes App Store Connect refuse the package.
xattr -cr "$app"
chmod 755 "$app/Contents/MacOS/"*
codesign --force --sign "$identity" --entitlements "$entitlements" "$app"
codesign --verify --strict "$app"

sign=()
[[ -z "${MAC_INSTALLER_IDENTITY:-}" ]] || sign=(--sign "$MAC_INSTALLER_IDENTITY")
productbuild --component "$app" /Applications ${sign[@]+"${sign[@]}"} "$pkg"
echo "wrote $pkg"
