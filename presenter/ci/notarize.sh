#!/usr/bin/env bash
# Sends a zip or disk image to Apple's notary service, waits, and staples the ticket.
#
#   ci/notarize.sh FILE [STAPLE_TARGET]
#
# STAPLE_TARGET is what gets the ticket: FILE itself by default, the app when FILE is a zip of it (a zip cannot be stapled).
# Needs APPLE_NOTARY_KEY (path of an App Store Connect API team key .p8), APPLE_NOTARY_KEY_ID and APPLE_NOTARY_ISSUER_ID.
set -euo pipefail

file="${1:?usage: notarize.sh FILE [STAPLE_TARGET]}"; target="${2:-$file}"
key=(--key "${APPLE_NOTARY_KEY:?}" --key-id "${APPLE_NOTARY_KEY_ID:?}" --issuer "${APPLE_NOTARY_ISSUER_ID:?}")
# `submit --wait` can end well although Apple said no: the status is what counts, and the log says why.
result="$(xcrun notarytool submit "$file" "${key[@]}" --wait --timeout 45m --output-format json)"
status="$(jq -r '.status // empty' <<< "$result")"
if [[ "$status" != Accepted ]]; then
  echo "notarization of ${file##*/}: ${status:-no status}" >&2
  id="$(jq -r '.id // empty' <<< "$result")"
  [[ -z "$id" ]] || xcrun notarytool log "$id" "${key[@]}" >&2 || true
  exit 1
fi
xcrun stapler staple "$target"
xcrun stapler validate "$target"
