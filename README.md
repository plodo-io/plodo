<p align="center">
  <img src="artwork/logo/1x/plodo-logo.png" width="200" alt="plodo" />
</p>

[![web-ci](https://github.com/plodo-io/plodo/actions/workflows/web-ci.yml/badge.svg)](https://github.com/plodo-io/plodo/actions/workflows/web-ci.yml)
[![web-deploy](https://github.com/plodo-io/plodo/actions/workflows/web-deploy.yml/badge.svg)](https://github.com/plodo-io/plodo/actions/workflows/web-deploy.yml)
[![presenter-ci](https://github.com/plodo-io/plodo/actions/workflows/presenter-ci.yml/badge.svg)](https://github.com/plodo-io/plodo/actions/workflows/presenter-ci.yml)

# plodo

plodo lets an audience react to a talk while it happens. The presenter starts a session and gets a short code. People open
[plodo.io](https://www.plodo.io) on their phones, type the code and tap an emoji. The emoji float across the presenter's
screen on top of the slides, and the presenter's window keeps a running count for each one.

Nobody needs an account, and the audience needs no app.

<p align="center">
  <img src="web/src/client/assets/app-setup.png" width="300" alt="The presenter app, setting up a session" />
  <img src="web/src/client/assets/app-session.png" width="300" alt="The presenter app during a session" />
</p>

## Get the presenter app

The download buttons on [plodo.io](https://www.plodo.io) link to the latest release under
[Releases](https://github.com/plodo-io/plodo/releases): a `.dmg` for macOS (Apple silicon) and a `-setup.exe` for
Windows. The app updates itself from the same releases (tray menu, *Check for updates*); `docs/presenter/RELEASING.md` explains how.
The first release of the Rust presenter has not been published yet; until it is, build it from `presenter/` (see below).

**macOS asks you to confirm the first start.** The app is not signed with an Apple Developer ID yet. Open it from Applications, click Done on
the warning, then System Settings, Privacy & Security, *Open Anyway* (or, once, `xattr -dr com.apple.quarantine /Applications/plodo.app`).
Windows may show SmartScreen: *More info*, *Run anyway*. Updates the app fetches itself do not ask again.

## What is in this repository

| Folder | What it is |
| --- | --- |
| [`presenter/`](presenter) | The presenter app, written in Rust. It runs on macOS and Windows; Linux is best effort. It draws the floating emoji in a click-through overlay above other apps. |
| [`web/`](web) | The website, the audience page and the API in one Vite app that runs as a Cloudflare Worker. Each session is one Durable Object. |
| [`docs/`](docs) | Architecture, security and release notes ([web](docs/web), [presenter](docs/presenter)); the history of the rewrite is in [docs/migration](docs/migration). |
| [`artwork/`](artwork) | Logos, icons and screenshots. |

The presenter app and the website talk over a small REST and server-sent-events API, which the `web/` Worker serves. The earlier .NET API, Vue 2 client and Electron presenter are no longer in the tree; they are in the git
history before the merge of the Rust rewrite.

## Run it locally

You need Node 22 and a recent Rust toolchain.

The website and the API (one process):

```sh
cd web
npm ci
echo "JWT_SECRET=$(openssl rand -base64 48)" > .dev.vars   # base64, at least 32 random bytes
npm run dev -- --host 127.0.0.1
```

The presenter app, against that server:

```sh
cd presenter
PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream cargo run -p plodo-app
```

Without the web server, `cargo run -p plodo-mock -- --demo-votes 2` starts a stub backend and prints the two variables to use.

Checks:

```sh
cd web && npm run typecheck && npm test && npm run test:client
cd presenter && cargo xtask ci
```

`presenter/CLAUDE.md` and `docs/migration/HANDOVER.md` describe the presenter's layout and what has and has not been tested.

## Environments and releases

Nothing is tagged by hand. A merge to `master` does the rest, and the only manual step is a reviewer's approval.

| | Address | What happens |
| --- | --- | --- |
| QA | https://www-qa.plodo.io, API https://api-qa.plodo.io | Every merge that changes `web/`: tests, deploy, smoke test. |
| Production | https://www.plodo.io, API https://api.plodo.io | The same commit, after QA passed and a reviewer approves the run: deploy and smoke test. |
| Presenter app | GitHub releases | After the presenter tests pass on `master` and the app changed: build for macOS (Apple silicon) and Windows, and after a reviewer approves, a release `vX.Y.Z` that the installed apps update themselves from (`docs/presenter/RELEASING.md`). |

[Releases](https://github.com/plodo-io/plodo/releases) holds the presenter app only; web deploys are not published there.

Do not approve a deploy during a talk. A deploy can cut streams that are open at that moment. To skip a release, reject the approval.
A new minor or major line of the presenter (2.1, 3.0) starts by changing `version` in `presenter/Cargo.toml`.

## Security

`docs/web/SECURITY.md` has the review of the API, the site and the presenter: what is protected and how, what was fixed, what is
known and accepted, and how the service is expected to behave under load.

## Contributing

Open an issue for anything you would like to see or that does not work. Pull requests are welcome: see
[CONTRIBUTING.md](CONTRIBUTING.md), which asks you to accept a [contributor agreement](CLA.md).

## License

- **Code and documentation:** [GNU Affero General Public License v3.0 or later](LICENSE). If you run a modified version
  as a network service, you must offer its users your source code.
- **Name, logos and artwork:** not under the AGPL, all rights reserved. See [BRAND.md](BRAND.md).
- **Third-party software and assets:** [presenter](presenter/THIRD_PARTY_LICENSES.txt),
  [website](web/public/third-party-licenses.txt).

## Sponsors

<a href="https://www.thinkability.dk"><img src="artwork/logo/thinkability-logo.png" width="150" alt="thinkability" /></a>
