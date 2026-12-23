#!/usr/bin/env bash
# One-time setup of the key that signs presenter updates. Run it yourself, once, on a machine where `gh` is logged in with admin
# rights on the repository:
#
#   presenter/ci/setup-update-key.sh
#
# It
#   1. creates an Ed25519 key pair with `rune-update-sign keygen` and keeps BOTH halves in a backup file (mode 600; default
#      ~/plodo-update-signing-key.txt, override with PLODO_KEY_BACKUP). Keep that file somewhere safe (a password manager) and then
#      delete it from the disk: if the private key is lost no installed app can ever be updated again, and if it leaks anybody can
#      sign an update;
#   2. creates the GitHub environment `presenter-release` with you as the required reviewer (a release needs your approval) that
#      only runs on master may use, and stores the private half in it as the secret UPDATE_SIGNING_KEY;
#   3. prints the public half. Put it into `PUBLIC_KEY_HEX` in presenter/crates/plodo-app/src/update.rs (every build checks signatures
#      against it) and commit that before the first release.
# It refuses to overwrite an existing backup file.
set -euo pipefail

repo="${PLODO_REPO:-plodo-io/plodo}"
backup="${PLODO_KEY_BACKUP:-$HOME/plodo-update-signing-key.txt}"
command -v rune-update-sign >/dev/null || { echo "rune-update-sign is not installed (see .github/workflows/presenter-release.yml, 'Install rune-update-sign')" >&2; exit 2; }
command -v gh >/dev/null || { echo "gh is not installed" >&2; exit 2; }
[[ ! -e "$backup" ]] || { echo "$backup exists: not overwriting. Move it away first (or use the key in it by hand)." >&2; exit 2; }

umask 077
rune-update-sign keygen > "$backup"
chmod 600 "$backup"
seed="$(sed -n 's/^secret_key_base64: //p' "$backup")"
pub="$(sed -n 's/^public_key_hex: //p' "$backup")"
[[ -n "$seed" ]] && [[ -n "$pub" ]] || { echo "unexpected keygen output in $backup" >&2; exit 1; }

me="$(gh api user --jq .id)"
gh api -X PUT "repos/$repo/environments/presenter-release" --input - >/dev/null <<JSON
{"reviewers":[{"type":"User","id":$me}],"prevent_self_review":false,"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
JSON
gh api -X POST "repos/$repo/environments/presenter-release/deployment-branch-policies" -f name=master -f type=branch >/dev/null 2>&1 || true
printf %s "$seed" | gh secret set UPDATE_SIGNING_KEY --env presenter-release --repo "$repo"

echo
echo "Done. The private key is the secret UPDATE_SIGNING_KEY of the environment presenter-release, and in $backup."
echo "Back that file up, then delete it."
echo
echo "Public key (PUBLIC_KEY_HEX in presenter/crates/plodo-app/src/update.rs):"
echo "  $pub"
