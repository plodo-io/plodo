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

Web deploys are not published as releases, so nothing but the presenter can become "latest".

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

One workflow, `presenter` (`.github/workflows/presenter.yml`), takes a change from pull request to release.

- **Pull request:** Linux and Windows tests, no macOS (its runners are scarce). The check `presenter ok` sums them up. A pull request
  that changes the workflow or the packaging also builds and rehearses the Windows files.
- **Merge to `master`:** the tests again, and the release is built. One macOS job builds the download files and the Mac App Store
  app and then runs the macOS tests; the Windows jobs run beside it; then the files are signed. So a macOS-only failure shows here,
  after the merge, and nothing ships from a failed run. With nothing of the app changed since the last release, only the tests run.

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

One-time setup (the owner, once): `presenter/ci/setup-update-key.sh`. It makes the key pair, stores the private half as the secret
`UPDATE_SIGNING_KEY` of the GitHub environment `presenter-release` (you are its required reviewer, and only master may use it) and
prints the public half, which goes into `PUBLIC_KEY_HEX` (done). **With `PUBLIC_KEY_HEX` empty the workflow builds but publishes nothing.**
Back the key file up and delete it from the disk. **If the private key is lost, no installed app can be updated again; if it leaks,
anybody can sign an update.**

Dry run: *Actions, presenter, Run workflow* with *Dry run* ticked, on any branch, builds everything, macOS included, and uploads it
as workflow artifacts; nothing is published. On `master` it signs with the real Windows and Apple keys when they are set up.

## Microsoft Store

The Store version is the same app built without the self-updater (`--no-default-features`): no update check, no tray item, no
installer entry, and `rune-update` is not linked. The Store updates it and signs it, so it needs no certificate of ours. The
[Mac App Store version](#mac-app-store) is the same build.

Job `msix` of `presenter` makes the package on every run, dry runs included: artifact `store-msix`, holding
`plodo-<X.Y.Z>-x64.msix`. The version is the next release's (`X.Y.Z.0` in the package). It is not attached to the GitHub release,
and a failure there does not hold the release back.

The identity in `presenter/packaging/msix/AppxManifest.xml` is the listing's (Partner Center, the product, *Product management,
Product identity*). These values are public, every installed package carries them, so they are committed rather than kept in
repository variables:

| Manifest | Value |
| --- | --- |
| `Identity/Name` | `thinkabilityApS.plodo` |
| `Identity/Publisher` | `CN=5E388DCB-74D9-4FB1-AECC-D03E344D0121` |
| `PublisherDisplayName` | `thinkability ApS` |
| `Application/@Id` | `thinkabilityApS.plodo` (as in the old Electron package) |
| Store ID (in the workflow) | `9NFRDGCV70TZ` |

The logos in `packaging/msix/Assets` come from `artwork/icon/square.png` (`packaging/msix/make-assets.py`).

### First: one submission by hand

Site first: `presenter/ci/check-site.sh` must pass before you upload anything by hand.

The listing is retired, and Partner Center's submission API can only update an app that has a completed submission with its age
ratings. Do the first one in the browser. The order matters:

1. Get the package: open the latest successful run of *presenter* (a dry run will do) and download `store-msix`.
   `gh run download <run id> --repo plodo-io/plodo -n store-msix` gives you the `.msix`; the browser gives a zip, so unpack it
   first. Dry runs keep the number of the next release until that release is made. If Partner Center refuses a rebuilt package
   with a number it has already had, make a GitHub release to move the number on.
2. Partner Center, *Apps and games*, plodo, start a new submission. Do **not** make the product available yet: that would offer the
   old Electron app to new people.
3. *Packages*: upload the `.msix` and remove every old package.
4. *Properties*: the privacy policy is `https://www.plodo.io/privacy`. *Age ratings*: answer the questionnaire.
   *Store listings*: the text is in [`STORE-LISTING.md`](STORE-LISTING.md); take new screenshots.
5. *Submission options*: explain `runFullTrust` and how to test (also in `STORE-LISTING.md`). Submit for certification.
6. When it has passed, try it (below).
7. *App overview*, *Store presence*, **Make product available**. Microsoft documents that a product made unavailable can be
   offered again this way ([removing an app](https://learn.microsoft.com/windows/apps/publish/publish-your-app/remove-an-app-and-add-on)).
   It does not say what happens to a name or identity over a long retirement. That you can still see *Product identity* suggests
   both are kept; before you start, check that `plodo` is listed under *Manage app name reservations*. If there is no such button
   or the name is gone, stop: a new identity would not upgrade existing installs, and the manifest would have to change.

### Trying it on a Windows PC before others can get it

Best, because the Store signs the package and Smart App Control accepts it:

- **After certification, while the product is still unavailable**: order a promotional code (Partner Center, *Attract, Promo
  codes*) and redeem it on the PC. Microsoft documents that a code works for an app set to *Stop acquisition* once the
  submission has been published ([promotional codes](https://learn.microsoft.com/windows/apps/publish/generate-promotional-codes)),
  and that *Make product unavailable* has the same effect as that setting. Redeeming one for this product has not been tried.
- **A package flight** (*App overview, Package flights*): the packages go only to the Microsoft accounts in your flight group.
  Flights need an app that has a published submission, and they go through certification too. Whether a flight reaches a person
  who does not have the app while the product is unavailable is not documented.

Without the Store, do not count on it: the package is unsigned. Developer Mode lets you register an unpacked package
(`makeappx unpack /p plodo-….msix /d plodo`, then `Add-AppxPackage -Register plodo\AppxManifest.xml`), but `plodo.exe` is still
unsigned code, and Smart App Control blocks unsigned code that Microsoft does not know, Developer Mode or not. A self-signed
certificate does not help with that either: Smart App Control wants a certificate from a trusted authority. It works on a PC
where Smart App Control is off.

### Then: publishing from CI

Off until `MS_STORE_PUBLISH` is `true`. Then job `Microsoft Store` waits for your approval after the GitHub release, and submits the same version with the `msstore` CLI, replacing the packages in the submission.

1. Partner Center, *Account settings*: associate your Microsoft Entra tenant, then *User management*, add a Microsoft Entra
   application with the role **Manager**. Note its tenant ID and client ID and make a client secret (it expires; put the date in
   your calendar). The Seller ID is under *Account settings, Identifiers*.
2. Create the environment **before** anything else, or GitHub creates it on the first run without a reviewer:

   ```sh
   repo=plodo-io/plodo
   gh api -X PUT "repos/$repo/environments/microsoft-store" --input - <<JSON
   {"reviewers":[{"type":"User","id":$(gh api user --jq .id)}],
    "deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
   JSON
   gh api -X POST "repos/$repo/environments/microsoft-store/deployment-branch-policies" -f name=master
   ```

3. The four secrets (each command asks for the value):

   ```sh
   gh secret set AZURE_AD_TENANT_ID --repo plodo-io/plodo --env microsoft-store
   gh secret set AZURE_AD_APPLICATION_CLIENT_ID --repo plodo-io/plodo --env microsoft-store
   gh secret set AZURE_AD_APPLICATION_SECRET --repo plodo-io/plodo --env microsoft-store
   gh secret set SELLER_ID --repo plodo-io/plodo --env microsoft-store
   ```

4. After the manual submission is certified and published:

   ```sh
   gh variable set MS_STORE_PUBLISH --repo plodo-io/plodo --body true
   ```

A version can be submitted once. If the package you uploaded by hand was `2.0.N`, set the variable after release `2.0.N` is out,
so that the first CI submission is a later one. Submitting from CI deletes a draft submission that is open in Partner Center.
With the variable set and a secret missing, the job says so and submits nothing.

## Mac App Store

The store build (`--no-default-features`), sandboxed, for Apple silicon and Intel, macOS 13 or later, bundle id `io.plodo.presenter`
as the old listing had. It has no "Support plodo" link (App Review guideline 3.1.1).

The macOS build of `presenter` makes it on every run, dry runs included: artifact `store-mac`, holding the app
(`plodo.app.tar.gz`, ad hoc signed) and an unsigned package to look at. It cannot hold back the GitHub release. `cargo xtask macapp`
joins the two architectures and refuses a binary with the updater or a private Apple API in it; `ci/sign-mac-store.sh` signs with
`packaging/macos/plodo.entitlements` (the sandbox and outgoing connections, nothing else) and runs `productbuild`. This adds macOS time to each run
(the store build compiles twice more, for Apple silicon and for Intel), and about 3 minutes for the upload job on a release.

### The owner's part, once

Site first: `presenter/ci/check-site.sh` must pass before you upload a package by hand.

1. **App Store Connect**: check that the old record is still there, under the company's team, with the bundle id
   `io.plodo.presenter`, and whether its platform is macOS. Check that it still accepts a new version: if the record was deleted
   rather than removed from sale, find out first whether its bundle id can be used again. Note the record's numeric *Apple ID* (*App Information*).
2. **Certificates, profile, API key and secrets**: [Apple signing, once](#apple-signing-once). It fills the environment
   `mac-app-store` (limited to `master`, with you as the reviewer; it exists).
3. **Export compliance.** The app carries its own TLS cryptography (`rustls` with AWS-LC), not only Apple's. Apple's
   [table](https://developer.apple.com/help/app-store-connect/reference/app-information/export-compliance-documentation-for-encryption/)
   asks for a French encryption declaration for that if the app is sold in France. Info.plist therefore says nothing
   (`ITSAppUsesNonExemptEncryption` is not set) and App Store Connect asks for each build. It is your declaration to make: upload
   the French one, leave France out of the availability, or have the Mac version use Apple's TLS (a code change).
4. Turn on the upload: `gh variable set MAC_STORE_PUBLISH --repo plodo-io/plodo --body true`. With the variable set and a secret
   missing, the job says so and uploads nothing.

### Each release

Job `Mac App Store` waits for your approval after the GitHub release; approved, it signs the app and uploads it. The build number
is the release's version, so a version can be uploaded once. Submitting for review stays yours: in App Store Connect pick the
build, check the listing ([`STORE-LISTING.md`](STORE-LISTING.md)) and submit. Try it through TestFlight first: it is the first
place the app runs with Apple's signature and profile.

**The first upload**, without waiting for a release: sign on your own Mac. Download `store-mac` from a run (dry runs will do),
then

```sh
tar -xzf plodo.app.tar.gz
MAC_APP_IDENTITY="Apple Distribution: …" MAC_INSTALLER_IDENTITY="3rd Party Mac Developer Installer: …" \
  MAC_PROFILE=plodo.provisionprofile presenter/ci/sign-mac-store.sh plodo.app plodo.pkg
```

and upload `plodo.pkg` with Apple's Transporter app. Its number is the next release's: set `MAC_STORE_PUBLISH` after that release
is out, so that CI's first upload is a later one.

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

## macOS: Developer ID and notarization

Without it macOS (Gatekeeper) blocks the downloaded app until the user confirms it once; the dmg carries a note that says how. With
the repository variable `MAC_SIGNING=true`, job `sign and notarize macOS` of `presenter` (on `master` only, dry runs
included) takes the ad hoc signed app of the macOS build, signs it with the hardened runtime, notarizes and staples it, makes the
zip and the dmg again from it (the dmg notarized and stapled too), and puts the new size and hash into the receipt for the update
manifest (`ci/sign-mac-download.sh`). Its secrets are in the environment `macos-signing`, limited to `master`; nothing that cargo
built runs there. With the variable set, a failed signature stops the release. The job is a second macOS job: a few minutes, plus
however long Apple takes. **It has not run with Apple's credentials.**

Set it up with [Apple signing, once](#apple-signing-once).

Installed copies that are signed ad hoc take a signed update: the updater checks the release key and the bundle id, not who
signed. macOS may ask once for access to the keychain item after the first signed version.

## Apple signing, once

For the downloads and the Mac App Store together. You click in Apple's pages; `ci/setup-apple-signing.sh` does the rest, on your
Mac, and prints no secret.

1. As the Account Holder, accept any waiting agreement at developer.apple.com and App Store Connect.
2. `presenter/ci/setup-apple-signing.sh prepare` makes three private keys and certificate requests in `~/plodo-apple-signing`.
3. developer.apple.com, *Certificates*: *Developer ID Application* (only the Account Holder can), *Apple Distribution* and *Mac
   Installer Distribution*, each from its request. Download the `.cer` files into that folder.
4. For the Store: check the app record (below, step 1 of *Mac App Store*), then *Profiles*: distribution, *Mac App Store Connect*,
   app id `io.plodo.presenter`, the new *Apple Distribution* certificate. Download it into the folder.
5. App Store Connect, *Users and Access, Integrations*: a **team** key (not an individual one, which `notarytool` does not take)
   with access *App Manager*. Download `AuthKey_….p8` (offered once) into the folder; note the issuer id shown above the list.
6. `presenter/ci/setup-apple-signing.sh finish` checks the certificates, the keys, the team and the profile against each other,
   then sets the secrets. With only the Developer ID certificate and the key it sets up the downloads and says what the Store
   still misses; run it again later.
7. Turn on the downloads: `gh variable set MAC_SIGNING --repo plodo-io/plodo --body true`, then run *presenter* with *Dry
   run* on `master`. Download `bundle-macos-arm64` and open the dmg on a Mac. If it fails, delete the variable until it is fixed.

Keep the folder somewhere safe (a password manager, an encrypted disk), not in the repository.

## Signing the Windows downloads

What is left to do is tracked in [issue #102](https://github.com/plodo-io/plodo/issues/102).

With [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/overview) (formerly Trusted Signing),
`presenter` signs `plodo.exe` before it goes into the zip and the setup, then signs the setup. The uninstaller is the
installed `plodo.exe`, so it is signed too, and the update manifest's hashes are taken from the signed files. The Store package
needs none of this.

**What it buys, and what it does not.** Smart App Control lets code signed with a certificate from a trusted authority run, which
is what blocks the setup today. SmartScreen is separate: a new publisher's download may still show *Windows protected your PC*,
with the publisher's name and *Run anyway*, until enough people have installed it, often several weeks
([SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)). No certificate
removes that on day one; only the Store does.

No secret is stored: Azure trusts GitHub's token for the environment `windows-signing` of this repository. The jobs holding that
right run the repository's `ci/sign-windows.ps1`, `signtool` and Microsoft's plug-in (pinned by checksum), and no cargo, npm or
rune code.

### One-time setup (the owner)

You need an Azure subscription of thinkability ApS (the service is billed monthly, see
[pricing](https://azure.microsoft.com/pricing/details/artifact-signing/); the Basic tier is enough) and the Azure CLI.

1. The provider, a resource group and the account, in an EU region. The account name is global, 3 to 24 letters and digits.

   ```sh
   az login
   az account set --subscription <subscription id>
   az extension add --name artifact-signing
   az provider register --namespace Microsoft.CodeSigning --wait
   az group create --name plodo-signing --location westeurope
   az artifact-signing create --name <account> --resource-group plodo-signing --location westeurope --sku Basic
   ```

2. **In the Azure portal** (the CLI cannot do this): on the account, *Access control (IAM)*, give yourself **Artifact Signing
   Identity Verifier** (you also need *Reader* on the subscription). Then *Identity validations*, *Organization*, *New identity*,
   *Public*: the legal name, website, a personal e-mail address on the company's domain, business identifier and address, and the
   person who proves their identity with an ID document. Microsoft says 1 to 30 business days, longer if it asks for documents,
   which must be less than 12 months old. The name entered here is what Windows shows as the publisher.
3. When the validation is *Completed*, copy its id and make a certificate profile (`PublicTrust`, not the test type):

   ```sh
   az artifact-signing certificate-profile create --resource-group plodo-signing --account-name <account> \
     --name plodo-public --profile-type PublicTrust --identity-validation-id <id>
   ```

4. The identity CI signs with: an app registration without a secret, which only this repository's environment may use, and which
   may only sign with this profile. GitHub's subject for this repository carries numeric ids, so it is asked for rather than
   written out; if the login fails with a subject mismatch, compare it with the subject in the error.

   ```sh
   prefix=$(gh api repos/plodo-io/plodo/actions/oidc/customization/sub --jq .sub_claim_prefix)
   app=$(az ad app create --display-name plodo-windows-signing --query appId --output tsv)
   az ad sp create --id "$app"
   az ad app federated-credential create --id "$app" --parameters "{
     \"name\": \"github-windows-signing\",
     \"issuer\": \"https://token.actions.githubusercontent.com\",
     \"subject\": \"$prefix:environment:windows-signing\",
     \"audiences\": [\"api://AzureADTokenExchange\"]
   }"
   subscription=$(az account show --query id --output tsv)
   az role assignment create --assignee-object-id "$(az ad sp show --id "$app" --query id --output tsv)" \
     --assignee-principal-type ServicePrincipal --role "Artifact Signing Certificate Profile Signer" \
     --scope "/subscriptions/$subscription/resourceGroups/plodo-signing/providers/Microsoft.CodeSigning/codeSigningAccounts/<account>/certificateProfiles/plodo-public"
   ```

5. The environment, limited to `master`, without a reviewer (the release has its own approval). Make it before the variables:

   ```sh
   gh api -X PUT repos/plodo-io/plodo/environments/windows-signing --input - <<JSON
   {"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}
   JSON
   gh api -X POST repos/plodo-io/plodo/environments/windows-signing/deployment-branch-policies -f name=master
   ```

6. Five repository variables (none is secret). All five or none: a release stops if only some are set. The endpoint is the
   account's region (`weu` West Europe, `neu` North Europe).

   ```sh
   gh variable set AZURE_SIGNING_TENANT_ID --repo plodo-io/plodo --body "$(az account show --query tenantId --output tsv)"
   gh variable set AZURE_SIGNING_CLIENT_ID --repo plodo-io/plodo --body "$app"
   gh variable set AZURE_SIGNING_ENDPOINT --repo plodo-io/plodo --body https://weu.codesigning.azure.net
   gh variable set AZURE_SIGNING_ACCOUNT --repo plodo-io/plodo --body <account>
   gh variable set AZURE_SIGNING_PROFILE --repo plodo-io/plodo --body plodo-public
   ```

7. Try it without releasing: *presenter*, *Run workflow* on `master` with *Dry run*. Download `bundle-windows-x64` and
   look at *Properties, Digital Signatures* of the setup, then run it on a PC with Smart App Control on. After that, release as
   usual.

Until the variables are set, releases are unsigned as before, and the run's summary says so. A dry run then rehearses the same
steps with a throwaway self-signed certificate (artifact `rehearsal-windows-x64`): it checks the order of the steps, the
receipt, and that the signed setup installs a signed `plodo.exe`. It says nothing about Azure.

## Not done

- **Signing certificates.** macOS builds are signed ad hoc until the Apple setup above is done, Windows builds are unsigned until
  the Azure setup is. Updates fetched by the app itself show neither warning.
- **Linux** has no installer and no self-update.
- **The app's side of an update has been tried on one Mac only**, against a local server (the check, the signature and the sequence record).
  The workflow publishes releases, but the download, the install and the restart on macOS and Windows are not recorded as seen working.
