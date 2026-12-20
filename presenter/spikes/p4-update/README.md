# p4-update: the P4 gate spike (install, update, hand-over)

Version N updates itself to N+1 from a signed `latest.json` in a scratch GitHub repository. Not run yet:
the Linux box that wrote it can only compile it. Never use the real plodo repository.

## Build per OS
Tools: `rune`, `rune-update-sign`, `gh` (install lines are at the top of `release.sh`).
- Key: `rune-update-sign keygen` prints a seed (secret, keep it in the environment) and `public_key_hex`.
- Windows (Git Bash): `P4_REPO_OWNER=.. P4_REPO_NAME=.. P4_UPDATE_PUBKEY=<hex> P4_SIGN_KEY=<seed> ./release.sh`
- macOS: the same; the script signs ad hoc (`--sign-identity -`).
  Gatekeeper and SmartScreen are bypassed by hand; the trust policies stay `Disabled` in this spike.
- Variables at build time: `P4_REPO_OWNER`, `P4_REPO_NAME`, `P4_UPDATE_PUBKEY` (compiled in), `P4_CHANNEL`
  (`stable` default, or `beta`). Without `P4_UPDATE_PUBKEY` the app refuses to check.

## Order
1. Release N: keep `version = "0.1.0"` in `Cargo.toml`, run `release.sh`. Install `p4-update-0.1.0-setup.exe`
   (Windows) or open the dmg and run the app (macOS).
2. Release N+1: set `version = "0.1.1"`, run `release.sh` again (same key, same variables).
3. In the installed N press "Check for updates". Every state is a line in `p4-report.txt`, in
   Windows `%LOCALAPPDATA%\plodo-presenter-p4`, macOS `~/.local/share/plodo-presenter-p4`.

## Refusal check (one flipped byte)
Release N+1, then download its `*.zip` asset, flip one byte (`printf '\x00' | dd of=FILE bs=1 seek=1000 conv=notrunc`),
and upload it over the original (`gh release upload v0.1.1 FILE --clobber --repo OWNER/REPO`). The check must
end in "Update refused or failed" and the app stays on N. Redo the release afterwards.

## What to look at
- P4.1 install: Windows installs to `%LOCALAPPDATA%\Programs\plodo-presenter` (also next to a 1.0.1 in `...\Programs\plodo`,
  which stays untouched); Start menu starts it; `HKCU\Software\Classes\plodo` does NOT exist. macOS: dmg opens, app runs.
  The window shows the version and the install folder.
- P4.2 publish: the release is a normal one (not draft, not pre-release); `latest.json` lists the zip payloads.
- P4.3 update: N finds N+1 (state "found, signature verified"), downloads, verifies, restarts as N+1 (window version).
  Windows after N to N+1: still no `HKCU\Software\Classes\plodo`; the Uninstall entry (`io.plodo.presenter`)
  points at `plodo-presenter`, publisher "Thinkability ApS". The flipped-byte payload is refused.
- P4.4 hand-over (Windows): point the old app's `resources\app-update.yml` at the scratch repo, run 1.0.1
  "Check for updates" and 0.7.3 start-and-quit. The window of the new app says "Arrived from the old app";
  check the arguments (`--quiet --no-launch [--desktop-shortcut]` for 0.7.3), no window when silent,
  `plodo.lnk` in Start menu starts 2.0. `p4-report.txt` has the loop-breaker line (the Rune part only; the rest is S5a-rest).
