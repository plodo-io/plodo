#!/usr/bin/env bash
# Reminds of places a change usually reaches and this branch has not touched. Advice only: it never fails, and a reminder
# that does not apply is answered in the pull request, not by touching the file. It cannot see a place left out inside a file
# that did change; that is what the skill change-impact is for.
#
#   .githooks/change-impact.sh             this branch and the working tree, against origin/master
#   .githooks/change-impact.sh BASE HEAD   between two commits
#
# This script is the one home for these pairs: add one when a place was forgotten and a test cannot catch it.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
if [[ $# -eq 2 ]]; then
  changed="$(git diff --name-only "$1" "$2")"
else
  base="$(git merge-base origin/master HEAD 2>/dev/null)" || exit 0
  changed="$(git diff --name-only "$base"; git ls-files --others --exclude-standard)"
fi

# remind WHEN UNLESS MESSAGE: says MESSAGE when a changed file matches WHEN and none matches UNLESS.
remind() {
  grep -Eq "$1" <<< "$changed" || return 0
  grep -Eq "$2" <<< "$changed" && return 0
  echo "  - $3"
}

app='^presenter/crates'
worker='^web/src/worker/(index|session-object|validate|jwt|problem|cors)\.ts$'
screens="$app/(plodo-core/src/app/strings\.rs|plodo-ui/src/(screens|components)/)"

out="$(
  remind "$screens" '^(presenter/packaging/store-screenshots|web/design|web/src/client/assets)/' \
    "the app's screens or words changed: store screenshots, site pictures, explainer video (presenter/packaging/store-screenshots, web/design)"
  remind "$screens" '^web/src/client/(components|views)/' \
    "the site may describe what changed: web/src/client/components/Faq.vue, views/Start.vue, views/PrivacyPolicy.vue"
  remind "$screens" '^docs/presenter/(STORE-LISTING|manual-test-matrix)\.md$' \
    "docs/presenter/STORE-LISTING.md (text and review notes) and manual-test-matrix.md"
  remind "$app/plodo-core/src/persist\.rs$" "$app/plodo-app/src/persist\.rs$" \
    "preferences changed in the core only: the app's saver and its key lists (plodo-app/src/persist.rs)"
  remind "$app/plodo-core/src/app/telemetry\.rs$" '^web/src/worker/app-events\.ts$' \
    "the app's events changed: the server drops what web/src/worker/app-events.ts does not list"
  remind '(telemetry\.rs|app-events\.ts|site-events\.ts|session-analytics\.ts|request-context\.ts)$' '^docs/(web/ANALYTICS|superpowers/specs/.*usage-events)\.md$' \
    "what is recorded may have changed: docs/web/ANALYTICS.md, the usage-events spec, the privacy policy, App Privacy answers"
  remind "$worker" "$app/(plodo-api|plodo-mock)/" \
    "the Worker's behaviour changed: the app's client (plodo-api), the stub (plodo-mock) and released app versions"
  remind "$worker" '^docs/web/(ARCHITECTURE|SECURITY)\.md$' \
    "docs/web/ARCHITECTURE.md and SECURITY.md"
  remind '^web/src/client/styles/plodo\.css$' "$app/plodo-ui/src/theme\.rs$" \
    "site colours: the app's theme.rs and the table in docs/DESIGN.md"
  remind "$app/plodo-ui/src/theme\.rs$" '^web/src/client/styles/plodo\.css$' \
    "app colours: the site's plodo.css and the table in docs/DESIGN.md"
  remind "$app/plodo-core/src/motion\.rs$" '^web/design/explainer/' \
    "the motion model is ported in web/design/explainer/explainer.html"
  remind "$app/(plodo-core/src/(throttle|particles)\.rs|plodo-ui/src/overlay\.rs)$" '^docs/presenter/REACTIONS\.md$' \
    "docs/presenter/REACTIONS.md"
  remind '^(\.github/workflows/presenter\.yml|presenter/ci/)' '^docs/presenter/RELEASING\.md$' \
    "docs/presenter/RELEASING.md"
)"

[[ -z "$out" ]] || printf 'change-impact: not touched on this branch; check each (skill change-impact):\n%s\n' "$out"
