#!/usr/bin/env bash
# Makes the macOS disk image of a presenter release: the app, a link to /Applications to drag it onto, and the square logo as the
# icon of the mounted volume (`.VolumeIcon.icns`). `rune bundle` builds a plain dmg without a volume icon, so the image is built here.
#
#   ci/make-dmg.sh APP_DIR OUT.dmg ICNS [VOLUME_NAME]
set -euo pipefail

app="${1:?usage: make-dmg.sh APP_DIR OUT.dmg ICNS [VOLUME_NAME]}"; out="${2:?}"; icns="${3:?}"; name="${4:-plodo}"
[ -d "$app" ] || { echo "no such app: $app" >&2; exit 1; }
[ -f "$icns" ] || { echo "no such icon: $icns" >&2; exit 1; }

work="$(mktemp -d)"
trap 'hdiutil detach "$work/mnt" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT
mkdir -p "$work/stage" "$work/mnt"
cp -R "$app" "$work/stage/"
ln -s /Applications "$work/stage/Applications"
cp "$icns" "$work/stage/.VolumeIcon.icns"

# A writable image first: the "custom icon" flag has to be set on the mounted volume's root.
hdiutil create -quiet -srcfolder "$work/stage" -volname "$name" -fs HFS+ -format UDRW -ov "$work/rw.dmg"
hdiutil attach -quiet -nobrowse -mountpoint "$work/mnt" "$work/rw.dmg"
SetFile -a C "$work/mnt"
sync
hdiutil detach -quiet "$work/mnt"
rm -f "$out"
hdiutil convert -quiet "$work/rw.dmg" -format UDZO -imagekey zlib-level=9 -o "$out"
echo "wrote $out"
