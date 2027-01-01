#!/usr/bin/env bash
# Did the latest deploy of the site reach production? If it waits, runs or failed, production may be older than the server this
# app was built against. Asked by `publish` of presenter.yml. A run started by hand stops at QA, so only pushes count.
# Tested in xtask/src/workflow.rs.
set -euo pipefail

last="$(gh run list --repo "$GITHUB_REPOSITORY" --workflow web-deploy.yml --branch master --event push --limit 1 \
  --json status,conclusion --jq '.[] | "\(.status) \(.conclusion)"')"
case "$last" in
  "completed success") ;;
  "") echo "::warning title=Site not checked::No deploy of the site is on record; not checked." ;;
  *) echo "::error title=The site is not in production::The latest web-deploy run has not reached production ($last). Approve it, or fix it, until it has succeeded; then choose Re-run failed jobs here and approve again. This job has published nothing."; exit 1 ;;
esac
