#!/usr/bin/env bash
# Does the built app start? Run on each built app before it can be released (macOS, Windows, and on Windows also on the one
# packed from the signed program): it must answer with its version, then open its window and stay up. A build that cannot
# load, carries another version, never draws or dies right after stops the run. Tested in xtask/src/workflow.rs.
#
#   presenter/ci/smoke.sh DIR VERSION     (DIR holds the one .zip that rune bundle wrote, or the program itself)
set -euo pipefail

dir="${1:?usage: smoke.sh DIR VERSION}"; version="${2:?usage: smoke.sh DIR VERSION}"
seconds="${SMOKE_SECONDS:-60}"; settle="${SMOKE_SETTLE:-5}"
dir="$(cd "$dir" && pwd)" # one form of the path, also when Windows gives it with backslashes
work="$(mktemp -d)"; pid=""
stop() {
  if [[ -n "$pid" ]]; then kill -9 "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  rm -rf "$work" || true
}
trap stop EXIT
fail() { echo "::error title=Start check failed::$*"; exit 1; }

shopt -s nullglob
zips=("$dir"/*.zip)
shopt -u nullglob
# Always a copy: what is released must be as it was built.
native() { if command -v cygpath >/dev/null; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
# Git Bash on a Windows runner has no unzip; 7-Zip is installed there.
unpack() {
  if command -v unzip >/dev/null; then unzip -q "$1" -d "$2"; else 7z x -bso0 -bsp0 "-o$(native "$2")" "$(native "$1")"; fi
}
if [[ "${#zips[@]}" == 1 ]]; then unpack "${zips[0]}" "$work/app" || fail "could not unpack ${zips[0]}"
elif [[ "${#zips[@]}" == 0 ]]; then cp -R "$dir" "$work/app"
else fail "more than one .zip in $dir: ${zips[*]}"; fi
from="$work/app"
app="$(find "$from" -type f \( -name plodo -o -name plodo.exe \) | head -n 1)"
[[ -n "$app" ]] || fail "no plodo program in $dir"
chmod +x "$app"
# macOS releases run with the hardened runtime (ci/sign-mac-download.sh, later and with the real identity): start it that way.
if [[ "$app" == */plodo.app/Contents/MacOS/plodo ]] && command -v codesign >/dev/null; then
  codesign --force --options runtime --sign - "${app%/Contents/MacOS/plodo}"
fi

# 1. The version. A program that never answers must not hold the job (macOS has no `timeout`).
"$app" --version > "$work/banner" 2>&1 & pid=$!
for _ in $(seq "$seconds"); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
kill -0 "$pid" 2>/dev/null && fail "--version did not end in $seconds s"
status=0; wait "$pid" || status=$?; pid=""
banner="$(tr -d '\r' < "$work/banner")"
echo "smoke: --version: exit $status: $banner"
[[ "$status" == 0 && "$banner" == "plodo $version ("* ]] || fail "the built app did not answer as plodo $version."

# macOS: the updater starts a downloaded app this way before it swaps it in. An app that fails it cannot be updated to.
if [[ "$(uname -s)" == Darwin ]]; then
  "$app" --stage-warm > "$work/warm.log" 2>&1 & pid=$!
  for _ in $(seq "$seconds"); do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
  kill -0 "$pid" 2>/dev/null && fail "--stage-warm did not end in $seconds s"
  status=0; wait "$pid" || status=$?; pid=""
  [[ "$status" == 0 ]] || { cat "$work/warm.log"; fail "--stage-warm: exit $status"; }
fi

# 2. The app itself, with its window. Rune writes a receipt into RUNE_READY_DIR once it is up; `presented` means a frame is on
# screen. Its server is a closed
# port; it is normally killed before the update check (30 s after the start), which asks GitHub for the latest version.
mkdir -p "$work/ready" "$work/prefs"
RUNE_READY_DIR="$(native "$work/ready")" RUNE_PREFS_DIR="$(native "$work/prefs")" RUNE_CPU_FIRST=only PLODO_SHOW_WINDOW=1 \
  PLODO_API=http://127.0.0.1:9 PLODO_STREAM=http://127.0.0.1:9/session-stream "$app" > "$work/run.log" 2>&1 & pid=$!
up=""
for _ in $(seq "$seconds"); do
  up="$(cat "$work"/ready/* 2>/dev/null || true)"
  [[ -n "$up" ]] && break
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
sleep "$settle"
alive=true; kill -0 "$pid" 2>/dev/null || alive=false
echo "smoke: started: ${up:-no receipt}; still running: $alive"
if [[ "$up" != *'"source":"presented"'* || "$alive" != true ]]; then
  cat "$work/run.log"
  # The app writes what went wrong to its own log (crates/plodo-app/src/log.rs).
  tail -n 50 "${LOCALAPPDATA:-${HOME:-}/.local/share}/plodo-presenter/logs/plodo.log" 2>/dev/null || true
  fail "the built app did not open its window and stay up."
fi
ms="$(sed -n 's/.*"ready_ms":\([0-9]*\).*/\1/p' <<< "$up")"
[[ -z "${GITHUB_STEP_SUMMARY:-}" ]] ||
  echo "✅ ${RUNNER_OS:-} app starts: \`$banner\`, window drawn${ms:+ after $ms ms}." >> "$GITHUB_STEP_SUMMARY"
