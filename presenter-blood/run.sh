#!/usr/bin/env bash
# Builds the Blood presenter if needed, starts the stub backend and the app, and stops the stub when the app quits.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
rust="$here/../presenter"
bin="$here/target/plodo-blood"

# The Blood build cache is refused inside the checkout.
export BLOOD_CACHE_DIR="${BLOOD_CACHE_DIR:-${TMPDIR:-/tmp}/plodo-blood-cache}"
export BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$BLOOD_CACHE_DIR/pkgs}"
blood="${BLOOD:-$here/.toolchain/blood}"

if [[ ! -x "$bin" ]] || [[ -n "$(find "$here/app" "$here/api" "$here/core" -newer "$bin" \( -name '*.blood' -o -name '*.m' \) | head -1)" ]]; then
  mkdir -p "$here/target"
  (cd "$here" && "$blood" build app -o "$bin")
fi

(cd "$rust" && cargo build -q -p plodo-mock)
log="$(mktemp)"
"$rust/target/debug/plodo-mock" --demo-votes "${DEMO_VOTES:-2}" >"$log" 2>&1 &
mock=$!
trap 'kill "$mock" 2>/dev/null || true; wait "$mock" 2>/dev/null || true; rm -f "$log"' EXIT

for _ in $(seq 100); do
  api="$(grep -o 'PLODO_API=[^ ]*' "$log" | head -1 | cut -d= -f2- || true)"
  stream="$(grep -o 'PLODO_STREAM=[^ ]*' "$log" | head -1 | cut -d= -f2- || true)"
  [[ -n "$api" && -n "$stream" ]] && break
  kill -0 "$mock" 2>/dev/null || { cat "$log"; exit 1; }
  sleep 0.1
done
[[ -n "${api:-}" && -n "${stream:-}" ]] || { echo "the stub did not start:"; cat "$log"; exit 1; }

PLODO_API="$api" PLODO_STREAM="$stream" PLODO_BLOOD_ASSETS="$rust/assets" "$bin"
