# plodo presenter (Rust): pick-up notes for Claude

You have no memory of earlier sessions. Everything you need is in the repo. Read this file, then `docs/web/ARCHITECTURE.md` and
`docs/web/SECURITY.md` for the backend, `docs/presenter/REACTIONS.md` for how reactions reach the screen and `docs/presenter/RELEASING.md` for how the app ships and updates itself. What is open,
unverified or waiting for the owner is in the GitHub issues (`gh issue list`).

## What this is
The plodo presenter: a tray app that shows the audience's emoji reactions floating over the slides (macOS and Windows; Linux is best
effort). UI framework **Rune** (pinned git rev in `presenter/Cargo.toml`, enforced by `cargo xtask pins`). The backend is `../web`
(a Cloudflare Worker: API, event stream and the audience website). The previous Electron app, Vue client and .NET API are gone from
the tree; they are in git history before the merge of PR #79 if anyone needs them.

Two variants: the default one updates itself from GitHub; a **store build** (`--no-default-features`, feature `self-update` off)
has no updater and does not link `rune-update`. Anything about updating, installing or downloading goes behind that feature.
`cargo xtask ci` tests both. The Microsoft Store package is `packaging/msix/` plus `cargo xtask msix` (RELEASING.md). The Mac App Store
variant is `cargo xtask macapp` plus `ci/sign-mac-store.sh` with `packaging/macos/` (sandboxed: keep to public APIs, never enable
Rune's `apple-private-apis` or `macos-background-cursor`).

The colours and the look of the app follow the repository's visual identity: see the CVI section in `../CLAUDE.md`.

## Layout (`presenter/`)
`plodo-core` pure logic (no Rune/tokio) · `plodo-api` REST+SSE client · `plodo-mock` stub backend that speaks the same contract
(use it for development and tests) · `plodo-ui` Rune screens (start, session, recap, settings, the first-run tour), theme, overlay · `plodo-app` the shell (tray, windows, overlay, net
thread, updater; a lib and a thin binary) · `xtask` (ci, assets, notices, pins) · `spikes/` its own workspace (old experiments with their evidence;
it no longer loads: `p4-update` depends on the removed `plodo-legacy`) · `ci/` scripts
used by the workflows. Assets and licences: `assets/`.

## Commands
`cd presenter && cargo xtask ci` (fmt, clippy -D warnings, tests, Rune check, cargo deny). Also `cargo xtask notices` (run it after a dependency change; `--check` is part
of `ci`), `assets --check`, `pins`,
`--help`. Stub: `cargo run -p plodo-mock -- --demo-votes 2` prints `PLODO_API=... PLODO_STREAM=...`; app:
`PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app`. Against the real web app locally: `cd ../web && npm run dev -- --host 127.0.0.1`
and `PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream`. Scenes headless:
`cargo run -p plodo-app -- --list-scenes`, `-- --snap out.png --scene setup-3 --scale 1 --size 382x674`. Tools must pass Rune flags as
`--out=<file>` (a bare `--out` is taken by Rune's own parser).

The tests check behaviour (state machine, flows through the real runtime, accessibility, overlay motion, persistence), not pixels or
layout numbers. To look at the screens, CI renders every scene to PNG (light and dark) and uploads them as the artifacts `screens-<os>`
of the `presenter` run on master (macOS) or a pull request (Linux); locally `ci/render-scenes.sh OUT_DIR`. `cargo deny` and `actionlint` may not be installed: install or skip
and say so.

Environment switches: `PLODO_SHOW_WINDOW=1` opens the window at launch, `PLODO_APPEARANCE=light|dark`, `PLODO_EMOJI=twemoji|native`,
`PLODO_UI_ZOOM=<k>`. In debug builds `PLODO_UPDATE_FEED=<url>` and `PLODO_UPDATE_PUBKEY=<64 hex>` point the updater at a local manifest
(see RELEASING.md). Each rebuilt binary triggers a keychain prompt on macOS: decline it.

Driving the live app from the shell (what worked): `screencapture -x f.png` needs Screen Recording for the terminal; synthesized clicks
via a small Swift `CGEvent` helper need Accessibility (`osascript` System Events hangs). The tray icon cannot be found in a crowded menu
bar: ask the owner to click it.

## CI and releases
One workflow, `presenter.yml`: pull requests test on Linux and Windows; a merge to master builds, tests on macOS and signs; publishing
waits for approval on that run (`docs/presenter/RELEASING.md`). There are no nightly runs. macOS runners are scarce: no macOS job on
pull requests, and a merge takes two (`build-mac`, `sign-mac`). Do not add more.

## Traps
- Rune shows a change at once, without transitions, when no input in that window caused it (a timer, another thread, `AppHandle::update`)
  and on a window's first frame. Call `tx.animated()` for the former; headless tests do not catch it.
- An Intel macOS build without `MACOSX_DEPLOYMENT_TARGET` (12 or later) links Swift libraries from `@rpath` and dies in dyld at
  start. The release workflow sets it, and `cargo xtask macapp` refuses such a binary.
- `.cargo/config.toml` only defines the `xtask` alias.
- Text files are LF on every platform (`.gitattributes`): the asset checksums depend on it.
- The workflow signs macOS builds ad hoc unless `MAC_SIGNING` is set (job `sign-mac`; never put Apple secrets in a job
  that runs cargo or rune). Windows builds are signed only once the Azure Artifact Signing variables are set
  (`docs/presenter/RELEASING.md`); the two signing jobs must never run cargo, npm or rune code.

## Licensing (owner decision, 2026-12-23)
Code is AGPL-3.0-or-later (a major, well-known licence, on purpose), with contributions under `../CLA.md` so it can be dual
licensed later. Name, logos and artwork are not under the AGPL (`../BRAND.md`). The legal party is
thinkability ApS. `../docs/legal/` holds drafts that are not in effect; the terms in force are
`../web/src/client/views/Terms.vue`.

## Rules the owner set (keep following them)
- Everything must work on macOS, Windows and Linux. Check the CI renders of the other platforms, not only that tests pass.
- Do not invent product wording or layout numbers without saying so.
- Report honestly what is verified and what is not; record anything unverified on a GitHub issue.
- Work on branches and pull requests unless the owner says to work directly on master. Keep this file and the issues current.
- The repository `plodo-io/plodo` was archived and unarchived by the owner on 2026-12-20; ask before changing that.

## Open owner decisions (do not decide for them)
Apple Developer ID (macOS is ad hoc signed; Windows signing waits for its Azure setup), a beta channel
(`plodo-beta` repository does not exist), Twemoji/Font Awesome wording. The full list: issues labelled `decision`.
