#!/usr/bin/env bash
# Stops a release of code that `presenter-ci` has not passed on master.
#
#   presenter/ci/check-ci-passed.sh [COMMIT]     (at the repository root with full history; needs gh and GH_TOKEN)
#
# presenter-ci runs only for pushes that touch the paths below, so the commit itself may have no run of its own. The newest run of a
# commit in this history counts, as long as nothing under those paths changed after it.
set -euo pipefail

sha="$(git rev-parse "${1:-HEAD}")"
paths=(presenter .github/workflows/presenter-ci.yml)
runs="$(gh run list --workflow presenter-ci --branch master --event push --limit 30 \
  --json headSha,status,conclusion,url --jq '.[] | [.headSha, .status, .conclusion // "-", .url] | @tsv')"
while IFS=$'\t' read -r head status conclusion url; do
  if [[ -z "$head" ]] || ! git merge-base --is-ancestor "$head" "$sha" 2>/dev/null; then continue; fi
  if ! git diff --quiet "$head" "$sha" -- "${paths[@]}"; then
    echo "The app changed after the newest presenter-ci run ($url). Wait for presenter-ci on master, then run the release again." >&2
    exit 1
  fi
  if [[ "$status" != completed ]] || [[ "$conclusion" != success ]]; then
    echo "presenter-ci has not passed on this code (status: $status, result: $conclusion): $url" >&2
    exit 1
  fi
  echo "presenter-ci passed: $url"
  exit 0
done <<< "$runs"
echo "No presenter-ci run on master was found for this code." >&2
exit 1
