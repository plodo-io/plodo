#!/usr/bin/env bash
# Export the plodo API's swagger v1 file: builds a COPY of api/ (never api/ itself),
# starts it on 127.0.0.1 with a free port and a dummy secret, fetches the file, stops it.
# Usage: export-swagger.sh <out-file>
set -euo pipefail

out="${1:?usage: export-swagger.sh <out-file>}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

. "$here/env.sh"
echo "dotnet SDK: $(dotnet --version)" >&2
work="$PLODO_API_BUILD_DIR"
"$here/prepare-api-copy.sh"
rm -rf "$work/out"; mkdir -p "$work/out"
dotnet build "$work/src/plodo.Backend.API/plodo.Backend.API.csproj" -c Release \
  -o "$work/out" -v q --nologo >&2

port="$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')"
pid=""
cleanup() { [ -n "$pid" ] && kill "$pid" 2>/dev/null && wait "$pid" 2>/dev/null || true; }
trap cleanup EXIT

( cd "$work/out" && \
  ASPNETCORE_URLS="http://127.0.0.1:$port" ASPNETCORE_ENVIRONMENT=Development \
  Jwt__SigningSecret="$(printf 'drift-guard-dummy-secret-not-used-for-anything-real' | base64 -w0)" \
  Jwt__ExpiryDuration=60 \
  exec dotnet plodo.Backend.API.dll >"$work/api.log" 2>&1 ) &
pid=$!

raw="$work/swagger.raw.json"
for _ in $(seq 1 60); do
  if curl -fsS "http://127.0.0.1:$port/swagger/v1/swagger.json" -o "$raw" 2>/dev/null; then break; fi
  kill -0 "$pid" 2>/dev/null || { echo "API exited early, see $work/api.log" >&2; tail -20 "$work/api.log" >&2; exit 1; }
  sleep 1
done
[ -s "$raw" ] || { echo "no swagger file after 60 s, see $work/api.log" >&2; exit 1; }
python3 -I -c 'import json,sys;d=json.load(open(sys.argv[1],encoding="utf-8"));open(sys.argv[2],"w",encoding="utf-8").write(json.dumps(d,indent=2,sort_keys=True,ensure_ascii=False)+"\n")' "$raw" "$out"
echo "wrote $out" >&2
