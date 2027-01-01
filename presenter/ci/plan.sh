#!/usr/bin/env bash
# Job `plan` of presenter.yml: what a run does, decided from what started it. Tested by `cargo test -p xtask` (xtask/src/workflow.rs).
#
# Run at the repository root with full history and tags. Reads DRY_RUN, EVENT, GITHUB_REF, MAC_SIGNING, SIGNING_VARS,
# MS_STORE_PUBLISH and MAC_STORE_PUBLISH, on a push also BEFORE (the commit master was at), GITHUB_REPOSITORY and GH_TOKEN;
# writes to GITHUB_OUTPUT and GITHUB_STEP_SUMMARY, and uses RUNNER_TEMP.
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
  # Tests only, to answer quickly. Release builds are made on master, and by a dry run started by hand.
  run=false
  mac=false
fi
# semver: 2.0.0, 2.1.0-beta.1
grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' <<< "$version" || { echo "not a version: $version"; exit 1; }

# A store package takes a second release build on each platform, so it is made only when it can be wanted: a manual run, the
# store's publish variable, or a change to how that store's package is made. What can put a private API or the updater into a
# store build (a feature in a Cargo.toml, a new Rune, a new toolchain) counts for both.
both_stores='presenter/(.*/)?Cargo\.toml$|presenter/rust-toolchain\.toml$|\.github/workflows/presenter\.yml$'
since="$(value base)"
since_release=""
[[ -z "$since" ]] || since_release="$(git diff --name-only "$since" "$sha")"
# store_wanted PUBLISH FILES
store_wanted() {
  [[ "$EVENT" == workflow_dispatch || "$1" == true || -z "$since" ]] && return 0
  grep -Eq "^($both_stores|$2)" <<< "$since_release"
}
ms_store=false; mac_store=false
if [[ "$run" == true ]] && store_wanted "$MS_STORE_PUBLISH" 'presenter/(packaging/msix/|xtask/src/msix\.rs$)'; then ms_store=true; fi
if [[ "$mac" == true ]] && store_wanted "$MAC_STORE_PUBLISH" \
  'presenter/(packaging/macos/|xtask/src/(macapp|applesign)\.rs$|ci/(sign-mac-store|build-mac)\.sh$)'; then mac_store=true; fi

# A merge to master whose very content the pull request tested does not test it again on Linux and Windows. Every doubt, and
# every error, means "test". It tests also when the push changes what the Rust caches are made from, or when master has no
# cache left: master is the only writer of the caches that pull requests restore.
already_tested() {
  local head name passed hash keys os
  [[ "$EVENT" == push && -n "${BEFORE:-}" ]] || return 1
  git merge-base --is-ancestor "$BEFORE" "$sha" 2>/dev/null || return 1
  head="$(git rev-parse -q --verify "$sha^2")" || return 1
  [[ "$(git rev-parse "$sha^{tree}")" == "$(git rev-parse "$head^{tree}")" ]] || return 1
  # The checks ran on a merge of that head with an older master: the same content only if the head has that master in it.
  git merge-base --is-ancestor "$BEFORE" "$head" || return 1
  changed="$(git diff --name-only "$BEFORE" "$sha")" || return 1
  ! grep -Eq '^(presenter/(.*/)?Cargo\.toml$|presenter/Cargo\.lock$|presenter/rust-toolchain\.toml$|presenter/\.cargo/|\.github/workflows/presenter\.yml$)' \
    <<< "$changed" || return 1
  for name in Linux Windows; do
    # Every latest check of that name, by GitHub Actions: at least one, and all of them passed (a skipped one did not).
    passed="$(gh api "repos/$GITHUB_REPOSITORY/commits/$head/check-runs?check_name=$name%20tests&filter=latest&per_page=100" \
      --jq '[.check_runs[] | select(.app.id == 15368) | .conclusion] | length > 0 and all(. == "success")')" || return 1
    [[ "$passed" == true ]] || return 1
  done
  # The same key as rust-cache is given in presenter.yml: hashFiles('presenter/Cargo.toml').
  hash="$(openssl dgst -sha256 -binary presenter/Cargo.toml | openssl dgst -sha256 | sed 's/.* //')" || return 1
  keys="$(gh api "repos/$GITHUB_REPOSITORY/actions/caches?ref=refs/heads/master&key=v0-rust-rune-$hash&per_page=100" \
    --jq '.actions_caches[].key')" || return 1
  for os in ubuntu windows; do
    grep -q "^v0-rust-rune-$hash-$os-" <<< "$keys" || return 1
  done
}
tested=false
if already_tested; then tested=true; fi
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
  echo "test=$test"; echo "tested=$tested"; echo "mac=$mac"
  echo "ms_store=$ms_store"; echo "mac_store=$mac_store"
  echo "run=$run"; echo "publish=$publish"; echo "version=$version"; echo "sha=$sha"; echo "store_version=$store_version"
  echo "rune_rev=$(sed -n 's/^rune  *= .*rev = "\([0-9a-f]*\)".*/\1/p' presenter/Cargo.toml | head -n 1)"
} >> "$GITHUB_OUTPUT"
if [[ "$EVENT" == pull_request ]]; then exit 0; fi
case "$sign" in
  azure) echo $'\nWindows files: signed with Azure Artifact Signing.' ;;
  rehearsal) echo $'\nWindows files: **not signed** (rehearsal with a throwaway certificate).' ;;
  none) echo $'\nWindows files: **not signed**, the AZURE_SIGNING_* variables are not set.' ;;
esac >> "$GITHUB_STEP_SUMMARY"
if [[ "$tested" == true ]]; then
  echo $'\nLinux and Windows tests: **not run again**, they passed on the pull request for this very content.' >> "$GITHUB_STEP_SUMMARY"
fi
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
  # store_line NAME PUBLISH WANTED ARTIFACT
  store_line() {
    if [[ "$3" != true ]]; then
      echo $'\n'"$1: **no package built**, nothing of how it is made changed. Actions, presenter, \"Run workflow\" with Dry run makes one."
    elif [[ "$publish" == true && "$2" == true ]]; then
      echo $'\n'"$1: version $store_version will be offered for approval after the GitHub release."
    else
      echo $'\n'"$1: **skipped** (a dry run, or its publish variable is not \`true\`). The package is the artifact \`$4\`."
    fi >> "$GITHUB_STEP_SUMMARY"
  }
  store_line "Microsoft Store" "$MS_STORE_PUBLISH" "$ms_store" store-msix
  store_line "Mac App Store" "$MAC_STORE_PUBLISH" "$mac_store" store-mac
fi
