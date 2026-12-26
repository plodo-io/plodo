# Releasing the presenter, and how the app updates itself

The presenter updates itself from GitHub releases, and the website's download buttons read the same releases through the API.

## What a release contains

A release `v<version>` of this repository (the repository's *latest* release) has:

| File | Used by |
| --- | --- |
| `latest.json` | The app's updater (`rune-update`). A signed manifest: for each platform the URL, size, SHA-256 and an Ed25519 signature of the update payload, and a sequence number that never goes down. |
| `plodo-macos-aarch64.app.zip`, `plodo-windows-x86_64.zip` | The update payloads the manifest points at. |
| `plodo-macos-*.dmg`, `plodo-windows-*-setup.exe` | The installers people download. |
| `downloads.json` | The Worker's `GET /v1/app/latest`, which feeds the website's download buttons and the app's fallback. |

Web deploys are not published as releases, so nothing but the presenter can become "latest".

## Icons

The app, the dmg and the Windows executable carry the square plodo logo (`artwork/icon/square.png`): `presenter/packaging/make-icons.py` makes
`plodo.icns` and `plodo.ico` from it (run it only when the artwork changes; the files are committed). The `.app` has the `.icns`; the
dmg is built by `ci/make-dmg.sh` so that its mounted volume has the logo as its icon and a link to Applications; `plodo.exe` has the
`.ico` as a Windows resource (`crates/plodo-app/windows/plodo.rc`). The self-extracting Windows setup has the icon of Rune's launcher,
which cannot be changed from here. In the app, the footer logo is `artwork/logo/SVG/plodo-logo.svg` (a copy in `assets/brand`), and in dark
appearance the same drawing with the word in white and the ".io" in white at 60 % opacity (`plodo-logo-dark.svg`; the website's
`logo-dark.svg` is the same file), because the dark navy stems vanish on a dark footer.

## How the app updates

- **Menu**: the tray menu's *Check for updates* runs a check by hand. A silent check also runs once, 30 seconds after the app starts.
- **The check**: the app reads `https://github.com/plodo-io/plodo/releases/latest/download/latest.json`, verifies every signature against
  the public key compiled into the app (`PUBLIC_KEY_HEX` in `crates/plodo-app/src/update.rs`), refuses a sequence number lower than
  the last one it saw, and compares versions. A newer version is offered; the user picks *download*, then *restart*. The new version
  is downloaded by the app itself, checked against the manifest's hash and signature and installed by Rune's updater (macOS: the
  `.app` is replaced; Windows: the installer's product entry is updated). A session that is running blocks the install until it ends.
- **Fallback**: a build without a key, or an OS without an update backend (Linux), asks `GET /v1/app/latest` and opens the download
  page for the newer installer. It never installs anything unsigned. That list is not signed, so it is asked **only** then: a signed check
  that fails (network, missing manifest, bad signature, older sequence) is shown as a failure and offers nothing. Download pages are opened
  only under this project's GitHub releases.
- **Release builds use no Actions cache** (the app, the `rune` CLI and the signer are built from source each time), so they take longer.
- **Channels**: a build whose version has a pre-release part (`2.1.0-beta.1`) reads the beta feed (`plodo-beta`, which does not exist
  yet); a stable build only accepts `stable` manifests.

## Shipping a release

**Merging releases nothing.** When you want to ship, open *Actions, presenter-release*, press *Run workflow* on `master`, and approve.

1. `plan` refuses code that `presenter-ci` has not passed on `master` (`ci/check-ci-passed.sh`), picks the version and writes it to
   the run's summary page with the pull requests since the last release (`ci/release-summary.sh`). When nothing of the app has changed
   (only `*.md` files, or other folders) it stops there.
2. macOS (Apple silicon only; there is no Intel build any more) and Windows are built. The binary reports the version it was built
   with: the workflow writes it into `Cargo.toml` first, so the app and the manifest agree.
3. `publish v<version>` waits for your approval: *Review deployments* on the run page. Approved, it signs `latest.json`, writes
   `downloads.json` and creates the release `v<version>` as *latest*; that creates the tag at the tested commit. To skip a release,
   reject it. Running the workflow again cancels a run that still waits.
4. The Worker's `/v1/app/latest` shows it within a minute (60 s cache), and the next check of an installed app finds it.

Nothing is tagged by hand. `presenter/ci/next-version.sh` decides the version: the line is the major.minor of `version` in
`presenter/Cargo.toml` (`2.0.0-dev.0` is the line 2.0), and the release is the next patch number after the highest tag `v2.0.*`.
To start a new line (2.1, 3.0) change that `version`.

**Which release has which pull request:** the release notes list them, and so does the summary page of the run that built it.

One-time setup (the owner, once): `presenter/ci/setup-update-key.sh`. It makes the key pair, stores the private half as the secret
`UPDATE_SIGNING_KEY` of the GitHub environment `presenter-release` (you are its required reviewer, and only master may use it) and
prints the public half, which goes into `PUBLIC_KEY_HEX` (done). **With `PUBLIC_KEY_HEX` empty the workflow builds but publishes nothing.**
Back the key file up and delete it from the disk. **If the private key is lost, no installed app can be updated again; if it leaks,
anybody can sign an update.**

Dry run: *Actions, presenter-release, Run workflow* with *Dry run* ticked (or a pull request that changes the workflow or its
scripts) builds both
platforms and uploads them as workflow artifacts; nothing is signed or published.

## Try an update on one machine

Debug builds accept `PLODO_UPDATE_FEED` (a manifest URL; `http` is allowed for `127.0.0.1`) and `PLODO_UPDATE_PUBKEY` (64 hex digits),
which release builds ignore. With a throwaway key:

```sh
cd presenter
rune-update-sign keygen                                  # note both halves; this is a test key
# build version A and version B (change `version` in Cargo.toml between the two), as debug bundles
rune bundle --manifest-path crates/plodo-app/Cargo.toml --bin plodo --version 2.0.0 --name plodo --id io.plodo.presenter \
  --format app-zip --sign-identity - --debug --out-dir /tmp/upd/a
rune bundle ... --version 2.0.1 ... --out-dir /tmp/upd/b
mkdir /tmp/upd/serve && cp /tmp/upd/b/*.zip /tmp/upd/serve/
TESTKEY=<secret> rune-update-sign manifest --app plodo --artifact desktop --channel stable --version 2.0.1 --sequence 1 \
  --from-bundle /tmp/upd/b/plodo.bundle.json@http://127.0.0.1:8099/ --key-env TESTKEY -o /tmp/upd/serve/latest.json
(cd /tmp/upd/serve && python3 -m http.server 8099 --bind 127.0.0.1) &
cd /tmp/upd/a && unzip plodo-macos-aarch64.app.zip
PLODO_UPDATE_FEED=http://127.0.0.1:8099/latest.json PLODO_UPDATE_PUBKEY=<public hex> plodo.app/Contents/MacOS/plodo
```

Click *Check for updates* in the tray menu. `~/.local/share/plodo-presenter/logs/plodo.log` (Windows: `%LOCALAPPDATA%\plodo-presenter`)
and `updater-store.json` show what happened: after a verified check the store holds the manifest's sequence.

## Signing and notarization (what is needed to remove the macOS warning)

Without an Apple Developer ID macOS (Gatekeeper) blocks the downloaded app until the user confirms it once; the dmg carries a note that says
how, and the site's FAQ and the README explain it. To remove the warning, enrol in the Apple Developer Program (about 99 USD a year), and put
these secrets in the repository (Settings, Secrets and variables, Actions): `APPLE_CERT_P12_BASE64` (a *Developer ID Application* certificate
exported with its private key as .p12, base64), `APPLE_CERT_PASSWORD`, `APPLE_SIGN_IDENTITY` (for example
`Developer ID Application: Name (TEAMID)`), and for notarization an App Store Connect API key: `APPLE_NOTARY_KEY_P8_BASE64`,
`APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER_ID`. `presenter-release` then imports the certificate into a temporary keychain, signs the app
with it (rune bundle), and `ci/make-dmg.sh` signs, notarizes and staples the dmg. Without the secrets nothing changes (ad hoc signature, note
in the dmg). **This path has not been run**: it needs the credentials, which this repository does not have. Windows is the same story with a
code-signing certificate (`WINDOWS_SIGN_*` variables of `rune bundle`): SmartScreen warns on the setup until then.

## Not done

- **Signing certificates.** macOS builds are signed ad hoc (no Developer ID, no notarization) and Windows builds are unsigned: see the
  section above. Updates fetched by the app itself show neither warning.
- **Linux** has no installer and no self-update.
- **The app's side of an update has been tried on one Mac only**, against a local server (the check, the signature and the sequence record).
  The workflow publishes releases, but the download, the install and the restart on macOS and Windows are not recorded as seen working.
