# plodo presenter: what is open, unverified or decided

The one place for this. Keep it current: record here what you could not verify and every wording or number you chose yourself.
How the app is built is in `../../presenter/CLAUDE.md`, releases in `RELEASING.md`, the manual checks in `manual-test-matrix.md`.
The plans, gate runbook, spike results and batch logs of the finished Electron to Rust rewrite are in the git history, before the
merge of PR #95.

## Verified on real hardware (macOS, Apple M2, one built-in display)

With the spikes (small test programs, 2026-12-20), not with the app:

- A transparent, click-through overlay stayed above Keynote (also in its own full-screen Space) and PowerPoint slideshows,
  advancing by key and click.
- Tray icon and menu, window placement by the tray, close hides, Quit, second launch raises the first.
- Overlay cost (release build): about 4.5 % of one core with the live window alone, about 16 % with about 25 emoji in flight.

With the app:

- 2026-12-20, against the stub, on screens that predate the redesign: the tray opens the window, setup, session and settings work,
  the overlay draws over other apps with click-through, a session resumes after a restart, the reconnect status works.
- Later: the Dock icon policy in a bundle, the pin over a full-screen test app, the QR picture on the macOS clipboard.
- Releases v2.0.0 to v2.0.12 are published (macOS Apple silicon and Windows); v2.0.12 (2026-12-27) was the first from the single
  workflow `presenter.yml`.

## Never verified

- The celebration being on in a new installation (2026-12-27): covered by tests, not tried in a running app. An installation
  that already saved it as off stays off.
- **Windows on a real machine**: overlay, tray, clipboard (QR), screen names, dialogs, scaling at 125 % and 150 %. CI builds and
  tests it only. A machine without a GPU has not been tried.
- **External display or projector**: overlay placement, the screen list, unplugging mid-talk (unit tests only).
- PowerPoint in its own full-screen Space; PowerPoint's presenter view with a real tray click and Cmd-Tab; Teams and Zoom sharing
  (M-18, M-19 are not recorded as run. The owner states that the overlay is visible to remote viewers when the entire screen is
  shared, 2026-12-26; the website says so, and says that sharing a single window leaves the reactions out).
- With the app: the tray menu items (Toggle, Update, Quit), second launch, Keynote and PowerPoint, and the overlay after the
  app switches from accessory to regular at run time (the Dock icon appearing).
- A real talk in the running app, scanning the QR code with a phone, pasting the QR code into Keynote or PowerPoint.
- The overlay's layouts and edge glow over a real slide (light and dark), and their frame cost on a large screen.
- A real update from a released build: the dialogs, download, install and restart on macOS and Windows.
- Screen readers (VoiceOver, Narrator), Reduce Transparency, Increase Contrast.
- Linux as a whole. Fonts and layout on Windows (Segoe UI, system emoji) and Linux were looked at in CI renders only
  (2026-12-26); Linux without Cantarell falls back to Quicksand for body text.
- The live test against QA (`plodo-api/tests/live.rs`) is not recorded as run. No workflow runs it: the nightly workflow was removed
  (2026-12-26), and with it the early build against Rune's `dev` branch.
- The single workflow `presenter.yml` (2026-12-27): the macOS build, signing, approval and publish have run on `master`. Not yet
  seen: the store jobs, `ready` cancelling an older run that waits for approval, and re-running a failed job after its uploads.
  GitHub dropped macOS jobs without giving them a runner several times that day.
- To do by the owner: require the check `presenter ok` on `master`.
- The restored layout and edge glow at start-up (fixed 2026-12-26: they were dropped when the settings were read before the
  overlay's handler was registered; the saved screen was re-sent by the screen list and was not lost). A debug run on macOS showed
  the commands arriving; how they look on screen at launch, above all with a saved second monitor, has not been looked at.
- The manual matrix has never been filled in.
- macOS signing with a Developer ID and notarization: job `sign-mac` and `ci/setup-apple-signing.sh` are tested with self-signed
  certificates and a stand-in for Apple's notary (`cargo test -p xtask`, on macOS). Not run with Apple's certificates, key or
  service; the signed update on an installed ad hoc copy has not been tried. A hardened-runtime build was only started (ad hoc).
- The Medium Blue palette, the deep navy dark appearance, the white dark-appearance logo and the footer without a fill or
  hairline (2026-12-26) were looked at in headless renders on macOS only (light and dark). Windows and Linux: look at the
  `screens-<os>` artifacts of `presenter`. Not seen at all: the real window on macOS in dark, where the system's popover
  material lies under a navy veil (`components/glass.rs`); it may come out greyer than the renders.
  The owner set the base, Medium Blue `#0000cd`, and approved the darker navy from renders (2026-12-26); the other values in the
  table in `../../CLAUDE.md` were chosen without the owner.
- The edge glow is on by default (owner decision, 2026-12-26). A settings file that says `"glow": false` keeps it off: the app
  always wrote the key, so an installation that saved its settings before this change keeps the glow off until it is switched on.

## Usage data (in progress, 2026-12-28)

The app asks after the tour (an older installation: once, at a start without a saved session) whether it may share usage data. The
answer, the events and the rules are in `plodo-core/src/app/telemetry.rs`; `plodo-app/src/usage.rs` makes the installation ID on a
yes, and `plodo-api/src/telemetry.rs` sends (tested against the stub only; our server's endpoint is a task of its own). Quitting
waits up to 2 seconds for the last request. Windows reports 11.0 from build 22000 on, Linux its kernel's version; the Windows code
has not been compiled or run on this machine, nor the Linux code. Unverified in the running app: sending, the last request at quit, the
question on a real first start and on an older installation, and the hourly clock (`plodo-app/src/app.rs`), which no test runs.
The switch in Settings (disabled until the saved settings are read) has not been tried in the running app either, and the Windows and
Linux renders of both screens have not been looked at. The store pictures `4-layouts.png` were made before that row existed.
The tooltips of the two answers, of the switch and of the ID's `Copy`, and the notice `ID copied`, are our wording.

## First-run tour (2026-12-27)

Four pages (three in the Mac App Store build) for a new installation, and "Show the tour" in Settings. New means no settings
file at all (nor one Rune moved aside as unreadable), so an older installation that never saved anything sees the tour once.
Seen when shown: closing the window or quitting half way does not bring it back. Hiding the window from the tray keeps it.

Seen on macOS (debug build from a terminal, empty `RUNE_PREFS_DIR`, dark appearance): the first launch shows the tour, all four
pages animate, forwards and one step back (paged by a temporary timer, not by clicking); the second launch shows New session.
Both launches opened a window, so opening at launch is not new with the tour.

Not verified:

- In the running app: clicking the buttons, Skip, the close button, a tray hide in the middle, the replay from Settings, dragging
  the window by the top strip. Tests cover Next, Skip, the replay and the close handler; nothing covers the tray hide or the drag.
- A bundled app (signed or store variant) on first launch. Windows: not seen at all. Linux: only the CI renders (light pages and
  Settings looked at, 2026-12-27: the taskbar picture and its wording are fine); not run.
- Reduce Motion (left to Rune, which turns entrances into a short fade).
- Store and site pictures of Settings do not show the new "Show the tour" row.

Chosen without the owner: the timings (parts arrive 0.1 to 0.2 s apart; the first page's emoji float up over about 2.5 s; a
250 ms pause between the window and the first page), the tooltips of the tour and of the settings row, the line breaks of two
titles, "Page n of m" for screen readers. The page wording is the mockup's, which the owner approved.

## Store screenshots (2026-12-27)

`presenter/packaging/store-screenshots/` (`render.py`). The headlines and the slide text were written for them, not by the owner.
The desktop, the menu bar and task bar are drawn in `stage.html`; the app's window and overlay are headless renders, so the
window's frame (traffic lights, the Windows title bar) is drawn too and the macOS window material is not in them.

The overlay of the first picture is posed on a small screen (896x504 points), so its emoji look larger than on a typical display;
the others are at 1344x756 points. The QR code shown is for www.plodo.io with the invented code ZIT-JH7.

The `windows/` set is provisional: the app was rendered on macOS (San Francisco, Twemoji instead of Segoe emoji), and without the
"Support plodo" link, which the real Windows store build does show in Settings. Render it again from Windows renders before
submitting.

## Microsoft Store (built 2026-12-27, nothing submitted)

**Parked (2026-12-27, owner):** the company's Microsoft partner profile is waiting for compliance verification. When it is
approved: the manual first submission with the CI-built package, try it, make the product available, then the Entra app, the
environment `microsoft-store` and `MS_STORE_PUBLISH`, and after that the website's download links. The Mac App Store comes after.

Setup and the order of steps: `RELEASING.md`. Unverified:

- The package has not been installed on any Windows machine: start, tray, overlay, clipboard, the saved session and settings
  under the Store's file redirection, the logos on the Start menu and taskbar.
- Partner Center has not seen it: the identity, the reserved name `plodo`, certification, `runFullTrust`, and whether the retired
  product can be made available again.
- The upgrade from the old Electron package. History has the appx settings that match the listing (commit `0baf5a2`, branch
  `cookie-consent`, version 1.0.1: identity name `thinkabilityApS.plodo`, the same Publisher; with no `applicationId`,
  electron-builder 22 uses the identity name, so the Application Id was `thinkabilityApS.plodo` too). The config on `master`
  before the rewrite signed with the company's certificate instead. Not determined: which build the listing actually has, its
  version (ours must be higher) and architectures: look at the old submission in Partner Center. The old package also
  registered the `plodo://` scheme, which this app does not handle.
- The CI submission (`msstore`) has never run: no credentials.

Chosen without the owner: Windows 10 2004 (build 19041, as Rune's own MSIX template) as the lowest version, x64 only, language `en-us`, the tile description, the logos'
margins, the listing text in `STORE-LISTING.md`. The Store version keeps the "Support plodo" link to GitHub Sponsors; whether
certification accepts it is not known (and Apple's rules are stricter, so look again for the Mac App Store).

## Windows signing (built 2026-12-27, no Azure account yet)

**Parked:** Azure identity validation is pending; next steps in issue #102. Setup: `RELEASING.md`, "Signing the Windows downloads". A dry run rehearses the order of the steps with a self-signed
certificate. Cannot be verified before the Azure account, identity validation and variables exist: the federated login (its
subject in particular), the role, Microsoft's plug-in signing with `signtool`, the timestamp, the certificate's publisher name,
and how Smart App Control and SmartScreen treat the signed download. Not looked at either: an update from an unsigned installed
version to a signed one (the updater's publisher check is off by default, so it should pass).

## Mac App Store (2.0.11 submitted for review 2026-12-27)

Release is manual. Seen in TestFlight by the owner: the overlay works over a full-screen slideshow. Before releasing: Apple has to
change the developer name shown in App Store Connect to the company's, and the EU trader status should be checked. After the
release: the website's link, then `MAC_STORE_PUBLISH`.

Setup: `RELEASING.md`. The owner's list is in the issue "Mac App Store: in review; steps to release".

Seen on macOS 27 (Apple silicon), with an **ad hoc signed, sandboxed** store build (sandbox and outgoing connections only)
against the stub: the window, session setup, a session with live reactions, the overlay window on screen above the normal
window level with the emoji in a capture of that window alone (not looked at over another app's content), the pin, the
screen name, settings and the session restored after a restart, the token written to and deleted from the login keychain, a
click on the menu bar icon placing the window by it, ending a session. No sandbox denial was found in the system log. The
binary has no private API of the kind Rune has behind its features, and no updater. The universal build made afterwards
starts on Apple silicon and, for the Intel half, under Rosetta (start only).

Not verified:

- The result of Apple's review. The CI upload job (`altool` flags included) has not run: the 2.0.10 and 2.0.11 uploads were signed on a developer Mac
  and sent through the App Store Connect API.
- The menu bar icon's menu and Quit; copying the QR code (the clipboard was left alone); that the browser really opened for a
  link (the app reported no failure).
- The Intel half on an Intel Mac.
- Whether App Review accepts the menu bar app and the overlay. The window does open at launch: seen 2026-12-27 from a temporary
  app bundle of the store variant (not sandboxed, ad hoc signed).

Chosen without the owner: Intel as well as Apple silicon (Apple allows Apple silicon alone only for an app that never ran on
Intel; the old Electron app most likely did: its config named no architecture), macOS 13, no "Support plodo" link, the AGPL `LICENSE.txt` left in the bundle, the listing and
review texts in `STORE-LISTING.md`, no export compliance answer in Info.plist.

## CI configuration still open (recorded 2026-12-27; take it up when Apple's review is done)

The jobs exist in `presenter.yml`; each stays off until its setting is there. Commands: `RELEASING.md`.

| Feature | In place | Still to set | Waits for | Issue |
|---|---|---|---|---|
| Mac App Store upload | environment `mac-app-store` (reviewer) and its seven secrets, `MAC_STORE_APPLE_ID` | variable `MAC_STORE_PUBLISH=true` | approval and release of 2.0.11 | #103 |
| Windows signing | environment `windows-signing`, app registration with federated credential | certificate profile, signer role, the five `AZURE_SIGNING_*` variables | Microsoft's identity validation | #102 |
| Microsoft Store upload | the `Microsoft Store` job and the package | environment `microsoft-store` (reviewer, master only) with its four secrets, `MS_STORE_PUBLISH=true`; first submission by hand | Partner Center verification | #102 |
| Required check | the job `presenter ok` | require it on `master` | nothing | |

Done and working: macOS signing and notarization (`MAC_SIGNING`), the GitHub release (`UPDATE_SIGNING_KEY`).

## The disk image's window (2026-12-27)

The dmg opens with a background, an arrow and fixed icon places (`presenter/packaging/dmg`). Seen on the owner's Mac (dark
appearance) from a locally built, ad hoc signed image, also when it mounted as `plodo 2`. Not seen: the signed and notarized
image of a release, older macOS versions, an unsigned image (with the text file). The words and the emoji were chosen without
the owner.

## Open owner decisions (do not decide for them)

- Windows signing is chosen (Azure Artifact Signing) and waits for Microsoft's validation. macOS downloads are signed and notarized.
- Mac App Store: whether the AGPL text stays in the Store bundle beside Apple's terms (2.0.11 was submitted with it).
- Signing the Mac download on Linux (`rcodesign`) to spare a macOS runner: an idea, not tried; the disk image is the unknown.
- Beta channel: `plodo-beta` does not exist, although a pre-release build would read its feed.
- Store listings. Microsoft Store: see below. Mac App Store: submitted, see below. `../legal/EULA.md` is a draft for them.
- Twemoji and Font Awesome attribution sentences differ from the upstream LICENSE files: keep ours or take theirs.
- Release protection: the branch and tag rulesets are active and the environment `presenter-release` needs a reviewer; immutable releases are off.
  Whether the old electron-builder `GH_TOKEN` was revoked is not known.
- A mirror of the Rune repository and a `cargo vendor` snapshot per release (bus factor of the UI library). Neither exists.
- Legal: a lawyer's review of `CLA.md`, `BRAND.md`, `docs/legal/` and the privacy policy; a private contact address for the
  privacy policy; the company's CVR number, address and contact email for the terms and privacy pages.
  (The assignment of the code to thinkability ApS is done: the owner states that all rights are signed over to the company,
  which publishes the app, 2026-12-27.)

## Waiting for the owner's approval (invented wording and numbers)

- Session screen and recap (2026-12-26; the mockup was approved): the newer strings in `plodo-core/src/app/strings.rs`; "Copy
  code", "Copy QR", "Open page", "Start", "Now", "Report a bug or idea", "Source code on GitHub", "Celebration"; a moment needs 3
  reactions in 30 s; a lane has 14 to 28 bars. The mockup's "toughest minute" and "ended on a high" were left out (they do not
  fit every reaction). The recap is free.
- Front page: "New session", "Pick up to three reactions", "0 of 3", "Support plodo", "Three at most. Remove one first.", tile sizes.
- Tooltips, "Code copied", "QR code copied", "Stay on top" (pin button, its place and icon), the update dialogs' wording.
- Older: the notices "Could not create the session", "Could not end the session", "Session expired"; "Dismiss"; "votes may be
  missing"; "Celebration unavailable: …".

## Behaviour chosen without the owner

- Retry: backoff plus jitter, rounded up to whole seconds, at least 1 s. A stream the client ends on its own read timeout
  reconnects at once and sets no "votes may be missing" mark unless that connect fails.
- Counts: the tier follows the rounded value (9 995 is `10.0K`), `M` is the top unit.
- REST timeout 15 s, stream connect timeout 10 s, stream read timeout off.
- A saved screen is found by name, position and size, else by name and size if only one matches, else the primary.
- If the OS credential store refuses, the token is kept in memory and the session does not survive a restart.
- Log `logs/plodo.log`, 1 MiB, tokens masked.

## Known gaps and backlog

- **Stream idle limit**: the Worker sends a keep-alive comment every 20 s; the client's read timeout could now be set from that
  (`read_timeout_for_idle_limit`), and is still off.
- **No-GPU cap**: `CPU_PAINTER_CAP` (100) is never applied, because Rune does not tell the app which painter runs. The rule for
  switching the overlay off on a slow machine does not exist.
- macOS: the default cap of 400 sprites is more than an M2 holds at 60 frames a second; the adaptive limit settles near 150 to 215.
- Dock: with the window closed during a session, Cmd-Tab only activates the app and does not open the window.
- "Stay on top" is macOS only (no public Rune handle for the window on Windows).
- After a recovered panic the user sees Rune's own fallback screen, without a "Report issue" link.
- Edge glow and layouts, the session screen: tuned by headless renders, not by eye on a projector.
- `presenter/spikes/` no longer loads as a Cargo workspace: `p4-update` depends on the removed crate `plodo-legacy`. `cargo xtask
  pins` still checks its Rune rev. Its evidence folders are the record of the macOS results above.
- Until 2026-12-27 the released Windows `plodo.exe` was a console program (seen in the v2.0.x zip), so starting it opened a
  console window too. Release builds are now windowed; not looked at on a Windows machine.
- Old Electron installs: the hand-over code (`plodo-legacy`) is gone from the tree.
- The dropdown component (`components/dropdown.rs`) is no longer used by any screen; its focus ring helpers still are.
- Linux: best effort, no installer, no self-update.
