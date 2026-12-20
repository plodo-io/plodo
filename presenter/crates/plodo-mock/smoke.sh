#!/usr/bin/env bash
# Smoke test: build and start plodo-mock, run create -> stream -> join -> vote -> delete with curl.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ws="$(cd "$here/../.." && pwd)"
tmp="$(mktemp -d "${TMPDIR:-/srv/dev/tmp}/plodo-mock-smoke.XXXXXX")"
pids=()
cleanup() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  rm -rf "$tmp"
}
trap cleanup EXIT
fail() { echo "SMOKE FAIL: $*" >&2; exit 1; }

(cd "$ws" && cargo build -q -p plodo-mock)
bin="$ws/target/debug/plodo-mock"
[ -x "$bin" ] || fail "binary not found at $bin"

port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')"
"$bin" --port "$port" >"$tmp/server.out" 2>&1 &
pids+=("$!")
api="http://127.0.0.1:$port"
for _ in $(seq 50); do
  curl -fsS "$api/health" >/dev/null 2>&1 && break
  sleep 0.1
done
[ "$(curl -fsS "$api/health")" = "Healthy" ] || fail "health"
grep -q "^PLODO_API=$api PLODO_STREAM=$api/session-stream$" "$tmp/server.out" || fail "PLODO_ line missing"

emoji='👍'
created="$(curl -fsS -X POST "$api/v1/sessions" -H 'Content-Type: application/json' -d "{\"votingOptions\":[\"$emoji\"]}")"
sid="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["sessionId"])' <<<"$created")"
host="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["accessToken"]["token"])' <<<"$created")"

curl -sSN "$api/session-stream" -H "Authorization: Bearer $host" -H 'Accept: text/event-stream' >"$tmp/stream.out" &
pids+=("$!")
sleep 0.5

joined="$(curl -fsS -X POST "$api/v1/sessions/$sid/audience")"
aud="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["accessToken"]["token"])' <<<"$joined")"

curl -fsS -X POST "$api/v1/sessions/$sid/votes" -H "Authorization: Bearer $aud" \
  -H 'Content-Type: application/json' -d "{\"vote\":\"$emoji\"}" >/dev/null
code="$(curl -sS -o /dev/null -w '%{http_code}' -X DELETE "$api/v1/sessions/$sid" -H "Authorization: Bearer $host")"
[ "$code" = "200" ] || fail "delete returned $code"
sleep 0.5

printf 'event: vote\ndata: %s\n\nevent: terminate\ndata:\n\n' "$emoji" >"$tmp/expected.out"
cmp -s "$tmp/stream.out" "$tmp/expected.out" || { echo "--- stream output:"; cat -A "$tmp/stream.out"; fail "stream mismatch"; }
echo "SMOKE OK"
