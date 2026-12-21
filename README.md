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
[Releases](https://github.com/plodo-io/plodo/releases): a `.dmg` for macOS (Apple silicon and Intel) and a `-setup.exe` for
Windows. The app updates itself from the same releases (tray menu, *Check for updates*); `docs/presenter/RELEASING.md` explains how.
The first release of the Rust presenter has not been published yet; until it is, build it from `presenter/` (see below).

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

| | Address | Deployed |
| --- | --- | --- |
| QA | https://www-qa.plodo.io, API https://api-qa.plodo.io | Automatically on every push to `master` that changes `web/`, after the tests pass, followed by a smoke test. |
| Production | https://www.plodo.io, API https://api.plodo.io | When a tag `web-v*` is pushed on a commit that is on `master`, after a reviewer approves the run in GitHub. |

Each deploy is also published under [Releases](https://github.com/plodo-io/plodo/releases) with the built files attached.
QA has one rolling pre-release called `web-qa`, which always matches what is on www-qa. Production gets one release per
`web-v*` tag. Both are published as pre-releases on purpose: the site's download buttons read the presenter app downloads
from the repository's latest release, and a pre-release can never become it.

The presenter app ships separately: a tag `v<version>` builds it for macOS and Windows and, after your approval, publishes the release
that the app updates itself from (`docs/presenter/RELEASING.md`).

To ship the site, push a tag and approve the run:

```sh
git tag web-v1.0.0 && git push origin web-v1.0.0
```

Do not approve a deploy during a talk. A deploy can cut streams that are open at that moment.

## Security

`docs/web/SECURITY.md` has the review of the API, the site and the presenter: what is protected and how, what was fixed, what is
known and accepted, and how the service is expected to behave under load.

## Contributing

Open an issue for anything you would like to see or that does not work. Pull requests are welcome.

## License

[GNU Affero General Public License v3.0](LICENSE).

## Sponsors

<a href="https://www.thinkability.dk"><img src="artwork/logo/thinkability-logo.png" width="150" alt="thinkability" /></a>
