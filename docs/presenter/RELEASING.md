# Releasing the presenter, and how the app updates itself

The presenter updates itself from GitHub releases, and the website's download buttons read the same releases through the API.
The [Microsoft Store](#microsoft-store) and [Mac App Store](#mac-app-store) versions do not update themselves.

## What a release contains

A release `v<version>` of this repository (the repository's *latest* release) has:

| File | Used by |
| --- | --- |
| `latest.json` | The app's updater (`rune-update`). A signed manifest: for each platform the URL, size, SHA-256 and an Ed25519 signature of the update payload, and a sequence number that never goes down. |
| `plodo-macos-aarch64.app.zip`, `plodo-windows-x86_64.zip` | The update payloads the manifest points at. |
| `plodo-macos-*.dmg`, `plodo-windows-*-setup.exe` | The installers people download. |
| `downloads.json` | The Worker's `GET /v1/app/latest`, which feeds the website's download buttons and the app's fallback. |

Web deploys are not published as releases, so nothing but the presenter can become "latest". Linux has no installer and no
self-update.

## Icons

The app, the dmg and the Windows executable carry the square plodo logo (`artwork/icon/square.png`): `presenter/packaging/make-icons.py` makes
`plodo.icns` and `plodo.ico` from it (run it only when the artwork changes; the files are committed). The `.app` has the `.icns`; the
dmg is built by `ci/make-dmg.sh` so that its mounted volume has the logo as its icon, a link to Applications, and a window that shows the drag (a background and
icon places from `packaging/dmg`; run its `make-layout.py` on a Mac after a change to the look); `plodo.exe` has the
`.ico` as a Windows resource (`crates/plodo-app/windows/plodo.rc`). The self-extracting Windows setup has the icon of Rune's launcher,
which cannot be changed from here. In the app, the footer logo is `artwork/logo/SVG/plodo-logo.svg` (a copy in `assets/brand`), and in dark
appearance the same drawing with the word in white and the ".io" in white at 60 % opacity (`plodo-logo-dark.svg`; the website's
`logo-dark.svg` is the same file), because the dark navy stems vanish on a dark footer.

## How the app updates

- **Menu**: the tray menu's *Check for updates* runs a check by hand. A silent check also runs 30 seconds after the app starts and every six hours from then.
- **The check**: the app reads `https://github.com/plodo-io/plodo/releases/latest/download/latest.json`, verifies every signature against
  the public key compiled into the app (`PUBLIC_KEY_HEX` in `crates/plodo-app/src/update.rs`), refuses a sequence number lower than
  the last one it saw, and compares versions. A newer version is offered in the window (and as a dot on the tray icon), with no dialog. One
  press of *Update* downloads it and restarts the app in place; if a session has started meanwhile, *Restart* is offered after it. The new version
  is downloaded by the app itself, checked against the manifest's hash and signature and installed by Rune's updater (macOS: the
  `.app` is replaced; Windows: the installer's product entry is updated). A session that is running blocks the install until it ends.
- **The staged app is run once** before it is installed, and must answer and end: `--stage-warm` on macOS, `--version` on Windows and
  Linux (`crates/plodo-app/src/early.rs`). A release that does not answer starts a second app during the install.
- **Fallback**: a build without a key, or an OS without an update backend (Linux), asks `GET /v1/app/latest` and opens the download
  page for the newer installer. It never installs anything unsigned. That list is not signed, so it is asked **only** then: a signed check
  that fails (network, missing manifest, bad signature, older sequence) is shown as a failure and offers nothing. Download pages are opened
  only under this project's GitHub releases.
- **Release builds use no Actions cache** (the app, the `rune` CLI and the signer are built from source each time), so that nothing
  from another run can get into a signed build. They take longer for it.
- **Channels**: a build whose version has a pre-release part (`2.1.0-beta.1`) reads the beta feed (`plodo-beta`; there is no such repository,
  so there is no beta channel); a stable build only accepts `stable` manifests.

## Shipping a release

One workflow, `presenter` (`.github/workflows/presenter.yml`), takes a change from pull request to release.

- **Pull request:** Linux and Windows tests, no macOS (its runners are scarce) and no release build, so that it answers in minutes.
  The check `presenter ok` sums them up. To try a change to the release steps before it is merged: *Run workflow* on the branch with
  *Dry run* ticked.
- **Merge to `master`:** the release is built. One macOS job builds the download files (and the Mac App Store app
  [when wanted](#when-a-store-package-is-built)) and then runs the macOS tests; the Windows jobs run beside it; then the files are
  signed. So a macOS-only failure shows here, after the merge, and nothing ships from a failed run. Each built app (macOS, Windows, also the
  signed Windows one and the Microsoft Store one) is also started (`ci/smoke.sh`): right version, its window on screen, still up a
  few seconds later. Not checked: drawing with the GPU (it starts on the CPU), the tray icon, the overlay, updating, and the sandboxed Mac App Store app (Apple's review starts
  it). Linux ships no build. Try those yourself before approving a release that changed them. The Linux and Windows tests run
  again only when the pull request did not test this very content, or the Rust caches need making (`ci/plan.sh`, `tested`). With
  nothing of the app changed since the last release, nothing is built.

**Release when you like.** Leave a run unapproved and the next one includes it: a release holds everything since the last one, and
no version number is used up by a run you did not approve. A newer run that gets as far as "ready" cancels the older waiting one.

**Always from `master`.** There are no release branches. A hotfix is an ordinary fix on `master`, so do not merge unfinished work
that a user can reach. **A bad release** is answered with the next version: there is no downgrade, and the app never takes an older
one. To stop more people getting it meanwhile, mark the release before it as "Latest" again (not tried yet); those who already
updated stay until the fix is out.

**Nothing is released without your approval.** GitHub asks for it on each such run; ignore it to skip a release.

1. Open the run. Its summary names the version and the pull requests in it (`ci/release-summary.sh`). The signed files are its
   artifacts, to try first.
2. **Site first.** If the same commit has a *web-deploy* run, approve that one before this and let it finish: the app's join links
   need that site, and an installed app cannot be recalled. See [below](#the-site-check) for what happens otherwise.
3. *Review deployments* and approve `presenter-release` (the GitHub release). When the stores are switched on, `microsoft-store` and
   `mac-app-store` then ask together. They follow the GitHub release because it is what takes the version number.
4. `publish` signs `latest.json`, writes `downloads.json` and creates the release `v<version>` as *latest*; that creates the tag at
   the commit that was built. The Worker's `/v1/app/latest` shows it within a minute (60 s cache), and the next check of an
   installed app finds it.

### The site check

`publish` also stops unless the latest *web-deploy* run of a push reached production (`ci/check-deploy.sh`): one that waits, runs
or failed may leave production older than the server the app was built against. Approve or fix it, then *Re-run failed jobs*.

`publish` and both store jobs first ask `https://www.plodo.io/go/macos` (`ci/check-site.sh`): a site with the app's join links
answers `302`, an older one `200`. It tries six times, two minutes at most, so a short outage passes. It tells a site without those links
from one with them, not one commit from the next: a later change that the app needs from the site needs its own check there.

- **It fails in `publish`:** nothing was released and the stores are skipped. Deploy the site (or wait until it answers), then
  *Re-run failed jobs* in the same run and approve again. Nothing is built again.
- **It fails in a store job:** the GitHub release is out and stays; that store got nothing. The same button repeats only the failed
  store job, after a new approval.
- The deploy to approve is the newest *web-deploy* run that waits for `production`; it can belong to an older commit than the app.
  The run here must have finished before jobs can be re-run (approve or reject the other store first), and GitHub allows re-runs
  for 30 days only. After that *Run workflow* builds nothing new if nothing changed since the tag.
- **The site is rolled back after a release:** nothing here notices. Do not re-run an older *web-deploy* run once a newer commit is
  deployed.

### Several runs

A newer run that gets as far as asking for approval cancels older runs whose GitHub release was not approved. A run waits
30 days at most. If you approve an older run while a newer one is building, the newer one stops because its version number is taken:
*Actions, presenter, Run workflow* on `master` builds it again. The same button rebuilds after 30 days.

Nothing is tagged by hand. `presenter/ci/next-version.sh` decides the version: the line is the major.minor of `version` in
`presenter/Cargo.toml` (`2.0.0-dev.0` is the line 2.0), and the release is the next patch number after the highest tag `v2.0.*`.
To start a new line (2.1, 3.0) change that `version`.

**Which release has which pull request:** the release notes list them, and so does the summary page of the run that built it.

**With `PUBLIC_KEY_HEX` empty the workflow builds but publishes nothing.**

Dry run: *Actions, presenter, Run workflow* with *Dry run* ticked, on any branch, builds everything, macOS included, and uploads it
as workflow artifacts; nothing is published. On `master` it signs with the real Windows and Apple keys when they are set up.

## Microsoft Store

The Store version is the same app built without the self-updater (`--no-default-features`): no update check, no tray item, no
installer entry, and `rune-update` is not linked. The Store updates it and signs it, so it needs no certificate of ours. The
[Mac App Store version](#mac-app-store) is the same build.

Job `msix` of `presenter` makes the package when it can be wanted ([below](#when-a-store-package-is-built)): artifact
`store-msix`, holding `plodo-<X.Y.Z>-x64.msix`. The version is the next release's (`X.Y.Z.0` in the package). It is not attached to the GitHub release,
and a failure there does not hold the release back.

The identity in `presenter/packaging/msix/AppxManifest.xml` is the listing's (Partner Center, the product, *Product management,
Product identity*). These values are public, every installed package carries them, so they are committed rather than kept in
repository variables:

| Manifest | Value |
| --- | --- |
| `Identity/Name` | `thinkabilityApS.plodo` |
| `Identity/Publisher` | `CN=5E388DCB-74D9-4FB1-AECC-D03E344D0121` |
| `PublisherDisplayName` | `thinkability ApS` |
| `Application/@Id` | `thinkabilityApS.plodo` (as in the listing's earlier packages) |
| Store ID (in the workflow) | `9NFRDGCV70TZ` |

The logos in `packaging/msix/Assets` come from `artwork/icon/square.png` (`packaging/msix/make-assets.py`).

Publishing from CI is off until the repository variable `MS_STORE_PUBLISH` is `true`; then job `submit to Microsoft Store` waits for approval
after the GitHub release and submits the same version. The owner's set-up and submission steps are kept privately.

## Mac App Store

The store build (`--no-default-features`), sandboxed, for Apple silicon and Intel, macOS 13 or later, bundle id `io.plodo.presenter`,
the listing's own. It has no "Support plodo" link (App Review guideline 3.1.1).

The macOS build of `presenter` makes it when it can be wanted ([below](#when-a-store-package-is-built)): artifact `store-mac`,
holding the app
(`plodo.app.tar.gz`, ad hoc signed) and an unsigned package to look at. It cannot hold back the GitHub release. `cargo xtask macapp`
joins the two architectures and refuses a binary with the updater or a private Apple API in it; `ci/sign-mac-store.sh` signs with
`packaging/macos/plodo.entitlements` (the sandbox and outgoing connections, nothing else) and runs `productbuild`. The store
build compiles twice more, for Apple silicon and for Intel, about 12 minutes of macOS time.

Publishing from CI is off until the repository variable `MAC_STORE_PUBLISH` is `true`; then job `submit to Mac App Store` waits for approval
after the GitHub release, signs the app and uploads it. The owner's set-up and submission steps are kept privately.

## When a store package is built

A store package is a second release build, so a run makes one only when (`ci/plan.sh`, `ms_store` and `mac_store`):

- the run was started by hand. **To get a package to submit by hand: *Run workflow* with *Dry run* ticked** (without it, a run
  right after a release builds nothing);
- the store's publish variable is `true`;
- since the last release, how that store's package is made changed: its folder under `packaging/`,
  its `xtask` source or CI script, a `Cargo.toml` (features), the toolchain or the workflow.

Otherwise a change that breaks only a store build, such as the Intel macOS compile or a private Apple API, shows at the next
run that builds it. The Linux job still lints and tests the store variant on every pull request. A failed store build does not
hold a release back, so after that release later runs do not retry it: *Run workflow* with *Dry run* builds it again.

**Switch a store on before the merge** that is to be published there. A run decides at its start which packages it builds: one
that was started with the variable off has none, and publishes the GitHub release only (`publish` warns about it).

## Try an update on one machine

Debug builds accept `PLODO_UPDATE_FEED` (a manifest URL; `http` is allowed for `127.0.0.1`) and `PLODO_UPDATE_PUBKEY` (64 hex digits),
which release builds ignore. The commands below use the installed app's id: to leave an installed app alone, see the skill
`try-update-locally`. With a throwaway key:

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

Click *Update* in the window when the line appears, about 30 seconds after the start. `~/.local/share/plodo-presenter/logs/plodo.log` (Windows: `%LOCALAPPDATA%\plodo-presenter`)
and `updater-store.json` show what happened: after a verified check the store holds the manifest's sequence.

## macOS: Developer ID and notarization

Without it macOS (Gatekeeper) blocks the downloaded app until the user confirms it once; the dmg carries a note that says how. With
the repository variable `MAC_SIGNING=true`, job `sign and notarize macOS` of `presenter` (on `master` only, dry runs
included) takes the ad hoc signed app of the macOS build, signs it with the hardened runtime, notarizes and staples it, makes the
zip and the dmg again from it (the dmg notarized and stapled too), and puts the new size and hash into the receipt for the update
manifest (`ci/sign-mac-download.sh`). Its secrets are in the environment `macos-signing`, limited to `master`; nothing that cargo
built runs there. With the variable set, a failed signature stops the release. The job is a second macOS job: a few minutes, plus
however long Apple takes.

## Signing the Windows downloads

With [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/overview),
`presenter` signs `plodo.exe` before it goes into the zip and the setup, then signs the setup. The uninstaller is the
installed `plodo.exe`, so it is signed too, and the update manifest's hashes are taken from the signed files. The Store package
needs none of this.

**What it buys, and what it does not.** Smart App Control lets code signed with a certificate from a trusted authority run; it
blocks an unsigned setup. SmartScreen is separate: a new publisher's download may still show *Windows protected your PC*,
with the publisher's name and *Run anyway*, until enough people have installed it, often several weeks
([SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)). No certificate
removes that on day one; only the Store does.

No secret is stored: Azure trusts GitHub's token for the environment `windows-signing` of this repository. The jobs holding that
right run the repository's `ci/sign-windows.ps1`, `signtool` and Microsoft's plug-in (pinned by checksum), and no cargo, npm or
rune code.

Releases are signed when the five `AZURE_SIGNING_*` repository variables are set; a release stops if only some are. Without them (a
fork, say) they are not, the run's summary says so, and a dry run rehearses the same steps with a throwaway self-signed certificate
(artifact `rehearsal-windows-x64`): it checks the order of the steps, the receipt, and that the signed setup installs a signed
`plodo.exe`. It says nothing about Azure.
