#!/usr/bin/env bash
# What web-ci and web-deploy require of collector/wrangler.json before wrangler may deploy it: it is plodo-collector, so no
# other Worker is overwritten; it has no address (no route, no workers.dev, no preview URL); and it runs no build command.
# Usage (in web/): scripts/check-collector-config.sh [config]
set -euo pipefail
config="${1:-collector/wrangler.json}"
jq -e '.name == "plodo-collector"
  and (has("routes") or has("route") | not)
  and .workers_dev == false and .preview_urls == false
  and .build.command == null' "$config" > /dev/null ||
  { echo "$config must be plodo-collector, without routes, workers_dev, preview_urls or a build command"; exit 1; }
