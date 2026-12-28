#!/usr/bin/env bash
# Job `plan` of presenter.yml: what a run does, decided from what started it. Tested by `cargo test -p xtask` (xtask/src/workflow.rs).
#
# Run at the repository root with full history and tags. Reads DRY_RUN, EVENT, GITHUB_REF, MAC_SIGNING, SIGNING_VARS,
# MS_STORE_PUBLISH and MAC_STORE_PUBLISH; writes to GITHUB_OUTPUT and GITHUB_STEP_SUMMARY, and uses RUNNER_TEMP.
set -euo pipefail

sha="$(git rev-parse HEAD)"
if [[ "$DRY_RUN" != true ]]; then
  [[ "$GITHUB_REF" == refs/heads/master ]] || { echo "Releases are made from master (dry runs from any branch)."; exit 1; }
fi
presenter/ci/next-version.sh "$sha" > "$RUNNER_TEMP/plan.txt"
cat "$RUNNER_TEMP/plan.txt"
value() { sed -n "s/^$1=//p" "$RUNNER_TEMP/plan.txt"; }
version="$(value version)"; run="$(value run)"; publish="$(value publish)"
# The Store package has the next release's number, in a dry run too: it can be uploaded to Partner Center by hand.
store_version="$version"
# A dry run always builds and never publishes.
if [[ "$DRY_RUN" == true ]]; then run=true; publish=false; version=0.0.0-test; fi
test=true
mac="$run"
if [[ "$EVENT" == pull_request ]]; then
  # The checkout is the merge commit: its first parent is the base branch.
  changed="$(git diff --name-only HEAD^1 HEAD)"
  grep -Eq '^(presenter/|artwork/icon/|\.github/workflows/presenter\.yml$)' <<< "$changed" || test=false
  # Windows only, and only for a change to how a release is made. macOS is built after the merge.
  grep -Eq '^(\.github/workflows/presenter\.yml$|presenter/ci/(make-release-files\.sh|plan\.sh|next-version\.sh|release-summary\.sh|sign-windows\.ps1)$|presenter/packaging/|presenter/xtask/src/msix\.rs$)' <<< "$changed" \
    || run=false
  mac=false
fi
# semver: 2.0.0, 2.1.0-beta.1
grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' <<< "$version" || { echo "not a version: $version"; exit 1; }
# Windows signing: `azure` with all five variables (master only, as the environment allows), else a rehearsal in a dry run.
IFS=, read -r -a signing <<< "$SIGNING_VARS,end"
set_vars=0; for v in "${signing[@]:0:5}"; do [[ -z "$v" ]] || set_vars=$((set_vars + 1)); done
if [[ "$set_vars" != 0 && "$set_vars" != 5 ]]; then
  echo "::error::Windows signing is half set up: $set_vars of the 5 AZURE_SIGNING_* variables are set."; exit 1
fi
if [[ "$set_vars" == 5 && "$GITHUB_REF" == refs/heads/master ]]; then sign=azure
elif [[ "$DRY_RUN" == true ]]; then sign=rehearsal
else sign=none; fi
# macOS signing: the environment with its secrets is limited to master.
mac_sign=false
[[ "$MAC_SIGNING" == true && "$GITHUB_REF" == refs/heads/master ]] && mac_sign=true
{
  echo "sign=$sign"
  echo "mac_sign=$mac_sign"
  echo "test=$test"; echo "mac=$mac"
  echo "run=$run"; echo "publish=$publish"; echo "version=$version"; echo "sha=$sha"; echo "store_version=$store_version"
  echo "rune_rev=$(sed -n 's/^rune  *= .*rev = "\([0-9a-f]*\)".*/\1/p' presenter/Cargo.toml | head -n 1)"
} >> "$GITHUB_OUTPUT"
if [[ "$EVENT" == pull_request ]]; then exit 0; fi
case "$sign" in
  azure) echo $'\nWindows files: signed with Azure Artifact Signing.' ;;
  rehearsal) echo $'\nWindows files: **not signed** (rehearsal with a throwaway certificate).' ;;
  none) echo $'\nWindows files: **not signed**, the AZURE_SIGNING_* variables are not set.' ;;
esac >> "$GITHUB_STEP_SUMMARY"
if [[ "$mac_sign" == true ]]; then echo $'\nmacOS files: signed with the Developer ID and notarized.'
else echo $'\nmacOS files: **ad hoc signed** (MAC_SIGNING is not `true`, or this is not master).'
fi >> "$GITHUB_STEP_SUMMARY"
if [[ "$run" != true ]]; then
  echo "## Nothing to release"$'\n\n'"$(value reason)" >> "$GITHUB_STEP_SUMMARY"
else
  presenter/ci/release-summary.sh "$version" "$sha" >> "$GITHUB_STEP_SUMMARY"
  [[ "$publish" == true ]] || echo $'\n**Dry run or no signing key: nothing will be published.**' >> "$GITHUB_STEP_SUMMARY"
  if [[ "$publish" == true ]]; then
    echo $'\n**Site first:** approve the web-deploy run of this commit, if there is one, before this release. The app\'s join links need that site, and the release stops if production has an older one without them.' >> "$GITHUB_STEP_SUMMARY"
  fi
  if [[ "$publish" == true && "$MS_STORE_PUBLISH" == true ]]; then
    echo $'\nMicrosoft Store: version '"$store_version"' will be offered for approval after the GitHub release.' >> "$GITHUB_STEP_SUMMARY"
  else
    echo $'\nMicrosoft Store: **skipped** (a dry run, or MS_STORE_PUBLISH is not `true`). The package is the artifact `store-msix`.' >> "$GITHUB_STEP_SUMMARY"
  fi
  if [[ "$publish" == true && "$MAC_STORE_PUBLISH" == true ]]; then
    echo $'\nMac App Store: version '"$store_version"' will be offered for approval after the GitHub release.' >> "$GITHUB_STEP_SUMMARY"
  else
    echo $'\nMac App Store: **skipped** (a dry run, or MAC_STORE_PUBLISH is not `true`). The app is the artifact `store-mac`.' >> "$GITHUB_STEP_SUMMARY"
  fi
fi
