#!/usr/bin/env bash
# Does the server in this checkout still serve the app? The app's own client creates a session, collects votes and ends it,
# against a Worker started here on this machine: once as the app is in this checkout, once as it was last released (installed
# apps cannot be recalled). Nothing leaves the machine. Needs node_modules, the Rust toolchain and the release tags.
#
#   web/scripts/app-compat.sh       (anywhere in the repository)
set -euo pipefail

root="$(git rev-parse --show-toplevel)"; cd "$root/web"
port="${PORT:-5199}"; base="http://127.0.0.1:$port"; work="$(mktemp -d)"
[[ -f .dev.vars ]] || echo "JWT_SECRET=$(openssl rand -base64 48)" > .dev.vars
./node_modules/.bin/vite dev --host 127.0.0.1 --port "$port" --strictPort > "$work/vite.log" 2>&1 & server=$!
trap 'kill "$server" 2>/dev/null || true; git -C "$root" worktree remove --force "$work/released" 2>/dev/null || true; rm -rf "$work" || true' EXIT
up=false
for _ in $(seq 60); do curl -s -m 2 -o /dev/null "$base/" && { up=true; break; }; sleep 1; done
[[ "$up" == true ]] || { cat "$work/vite.log"; echo "::error::the local Worker did not start"; exit 1; }

say() { echo "$1"; [[ -z "${GITHUB_STEP_SUMMARY:-}" ]] || echo "$1" >> "$GITHUB_STEP_SUMMARY"; }
run() { # $1: the checkout whose client runs, $2: what to call it
  echo "== the app $2"
  ( cd "$1/presenter" && PLODO_API="$base" PLODO_STREAM="$base/session-stream" CARGO_TARGET_DIR="$root/presenter/target" \
    cargo test --locked -p plodo-api --features live -- --ignored live_scripted_run ) 2>&1 | tee "$work/run.log" ||
    { say "❌ The check of the app $2 against this server failed (see the log)."; echo "::error title=App against the server::the check of the app $2 failed"; exit 1; }
  # A filter that matches nothing also succeeds.
  grep -q 'test result: ok. 1 passed' "$work/run.log" || { echo "::error::the app $2 was not run"; exit 1; }
  say "✅ The app $2 works against this server."
}
run "$root" "in this checkout"
released="$(git -C "$root" tag --list 'v[0-9]*' --sort=-v:refname | head -n 1)"
[[ -n "$released" ]] || { echo "no release yet"; exit 0; }
git -C "$root" worktree add -q --detach "$work/released" "$released"
run "$work/released" "as released ($released)"
