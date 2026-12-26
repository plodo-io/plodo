#!/usr/bin/env bash
# Writes (to standard output, as Markdown) what a release contains, for the person who approves it.
#
#   presenter/ci/release-summary.sh VERSION [COMMIT]     (at the repository root, with full history and tags)
set -euo pipefail

version="${1:?usage: release-summary.sh VERSION [COMMIT]}"
sha="$(git rev-parse "${2:-HEAD}")"
# The newest release before this commit (not one of the commit itself).
last="$(git tag --list 'v[0-9]*' --merged "$sha" --no-contains "$sha" --sort=-v:refname | head -n 1)"
if [[ -n "$last" ]]; then since="changes since $last"; range="$last..$sha"; else since="the first release"; range="$sha"; fi

echo "## plodo v$version"
echo
echo "Commit \`${sha:0:7}\`, $since."
echo
# One line per merged pull request (its title is the body of GitHub's merge commit) or per commit made directly on the branch.
git log --first-parent --format='%h%x1f%s%x1f%b%x1e' "$range" |
  awk 'BEGIN { RS = "\036"; FS = "\037" }
    { sub(/^\n/, "", $1) }
    $1 == "" { next }
    $2 ~ /^Merge pull request #/ {
      split($2, w, " "); split($3, b, "\n")
      print "- " w[4] " " b[1]; next
    }
    { print "- " $2 " (" $1 ")" }'
