#!/usr/bin/env bash
# Is the site that the app's links need in production? The app makes `/start/CODE`; a site from before those addresses shows its front
# page instead, and an installed app cannot be recalled. `/go/macos` came with them: that site answers 302, an older one 200 (its page).
# Asked by `publish`, `store` and `mac-store` of presenter.yml, before they publish anything. Tested in xtask/src/workflow.rs.
#
#   presenter/ci/check-site.sh [URL]     (CHECK_SITE_PAUSE: seconds between two tries, 10)
#
# Six tries, two minutes at most: a short outage passes. Changes nothing, so it can be run again at any time.
set -euo pipefail

url="${1:-https://www.plodo.io/go/macos}"
for try in 1 2 3 4 5 6; do
  [[ "$try" == 1 ]] || sleep "${CHECK_SITE_PAUSE:-10}"
  # HEAD: not counted as a download. curl prints 000 when there was no answer.
  code="$(curl -sI -m 10 -o /dev/null -w '%{http_code}' "$url" || true)"
  echo "try $try: $url answered $code"
  if [[ "$code" == 302 ]]; then exit 0; fi
done
if [[ "$code" == 200 ]]; then
  echo "::error title=The site is older than the app::The site in production is older than this app: its join links would not work. This job has published nothing. Approve the newest web-deploy run that waits for production, then choose Re-run failed jobs here and approve again."
else
  echo "::error title=The site did not answer::$url did not answer as expected ($code instead of 302), so it is not known whether the app's join links work. This job has published nothing. When the site answers, choose Re-run failed jobs here and approve again."
fi
exit 1
