#!/usr/bin/env bash
# Prepares the patched copy of api/ and runs the SSE contract tests. Extra arguments go to `dotnet test`.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
. "$here/env.sh"
"$here/prepare-api-copy.sh"
exec dotnet test "$here/SseContract.Tests" "$@"
