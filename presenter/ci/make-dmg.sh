#!/usr/bin/env bash
# Makes the macOS disk image of a presenter release: the app, a link to /Applications to drag it onto, and the square logo as the
# icon of the mounted volume (`.VolumeIcon.icns`), and a window that shows the drag: a background picture and fixed icon places
# (`packaging/dmg`, made by its `make-layout.py`; the places hold for the volume name "plodo"). `rune bundle` builds a plain dmg
# without them, so the image is built here.
#
#   ci/make-dmg.sh APP_DIR OUT.dmg ICNS [VOLUME_NAME]
#
# With APPLE_SIGN_IDENTITY set (a "Developer ID Application: ..." identity in the keychain) the image itself is signed; with the
# notary credentials as well (APPLE_NOTARY_KEY = path of the App Store Connect API key .p8, APPLE_NOTARY_KEY_ID, APPLE_NOTARY_ISSUER_ID)
# it is notarized and stapled, which is what lets Gatekeeper open it without a warning. Without an identity the image carries a short
# text that tells people how to open an app that macOS has not seen before.
set -euo pipefail

app="${1:?usage: make-dmg.sh APP_DIR OUT.dmg ICNS [VOLUME_NAME]}"; out="${2:?}"; icns="${3:?}"; name="${4:-plodo}"
[[ -d "$app" ]] || { echo "no such app: $app" >&2; exit 1; }
[[ -f "$icns" ]] || { echo "no such icon: $icns" >&2; exit 1; }
layout="$(cd "$(dirname "$0")/../packaging/dmg" && pwd)"

work="$(mktemp -d)"
trap 'hdiutil detach "$work/mnt" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT
mkdir -p "$work/stage" "$work/mnt"
cp -R "$app" "$work/stage/"
ln -s /Applications "$work/stage/Applications"
cp "$icns" "$work/stage/.VolumeIcon.icns"
mkdir "$work/stage/.background"
cp "$layout/background.tiff" "$work/stage/.background/background.tiff"
cp "$layout/DS_Store" "$work/stage/.DS_Store"
if [[ -z "${APPLE_SIGN_IDENTITY:-}" ]]; then
  cat > "$work/stage/If macOS will not open plodo.txt" <<'TXT'
plodo is not signed with an Apple Developer ID yet, so macOS asks you to confirm the first start:

1. Drag plodo onto Applications, and open it. macOS says it cannot verify it. Click Done (or OK).
2. Open System Settings > Privacy & Security, scroll down to "plodo was blocked", and click Open Anyway. Confirm with your password.
   (On macOS 14 and older you can instead right-click plodo in Applications and choose Open.)

Or in Terminal, once:   xattr -dr com.apple.quarantine /Applications/plodo.app

Later updates are fetched by the app itself and need none of this.
TXT
fi

# A writable image first: the "custom icon" flag has to be set on the mounted volume's root.
hdiutil create -quiet -srcfolder "$work/stage" -volname "$name" -fs HFS+ -format UDRW -ov "$work/rw.dmg"
hdiutil attach -quiet -nobrowse -mountpoint "$work/mnt" "$work/rw.dmg"
SetFile -a C "$work/mnt"
sync
hdiutil detach -quiet "$work/mnt"
rm -f "$out"
hdiutil convert -quiet "$work/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$out"
echo "wrote $out"
if [[ -n "${APPLE_SIGN_IDENTITY:-}" ]]; then
  timestamp=(--timestamp); [[ "$APPLE_SIGN_IDENTITY" != - ]] || timestamp=() # ad hoc: tests
  codesign --force ${timestamp[@]+"${timestamp[@]}"} --sign "$APPLE_SIGN_IDENTITY" "$out"
  if [[ -n "${APPLE_NOTARY_KEY:-}" ]]; then
    "$(dirname "$0")/notarize.sh" "$out"
  fi
fi
