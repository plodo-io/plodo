<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="presenter/assets/brand/plodo-logo-dark.svg" />
    <img src="presenter/assets/brand/plodo-logo.svg" width="200" alt="plodo" />
  </picture>
</p>

<p align="center">
  <a href="https://sonarcloud.io/project/overview?id=plodo-io_plodo"><img src="https://sonarcloud.io/api/project_badges/measure?project=plodo-io_plodo&metric=alert_status" alt="Quality gate status" /></a>
  <a href="https://sonarcloud.io/component_measures?id=plodo-io_plodo&metric=coverage"><img src="https://sonarcloud.io/api/project_badges/measure?project=plodo-io_plodo&metric=coverage" alt="Coverage" /></a>
  <a href="https://github.com/plodo-io/plodo/actions/workflows/presenter.yml"><img src="https://github.com/plodo-io/plodo/actions/workflows/presenter.yml/badge.svg?branch=master" alt="presenter" /></a>
  <a href="https://github.com/plodo-io/plodo/actions/workflows/web-ci.yml"><img src="https://github.com/plodo-io/plodo/actions/workflows/web-ci.yml/badge.svg" alt="web-ci" /></a>
  <a href="https://github.com/plodo-io/plodo/actions/workflows/web-deploy.yml"><img src="https://github.com/plodo-io/plodo/actions/workflows/web-deploy.yml/badge.svg" alt="web-deploy" /></a>
</p>

# plodo

**Your audience reacts, and you see it on your slides.** Start a session, share the code, and the emoji people tap on their
phones float across your screen while you talk. It works for a room, for a call, or for both at once. No accounts, and nothing
for the audience to install.

<p align="center">
  <img src="presenter/packaging/store-screenshots/mac/1-reactions.png" width="820" alt="Emoji reactions floating over a slideshow" />
</p>

<p align="center">
  <img src="presenter/packaging/store-screenshots/mac/2-start.png" width="408" alt="Starting a session: the code and QR code to share" />
  <img src="presenter/packaging/store-screenshots/mac/3-live.png" width="408" alt="During the talk: reactions counted as they arrive" />
</p>
<p align="center">
  <img src="presenter/packaging/store-screenshots/mac/4-layouts.png" width="408" alt="Choosing where the reactions appear" />
  <img src="presenter/packaging/store-screenshots/mac/5-recap.png" width="408" alt="After the talk: a card with the total, the timeline and the loudest moment" />
</p>

## Get it

Download from [plodo.io](https://www.plodo.io) or [Releases](https://github.com/plodo-io/plodo/releases). The app updates itself.

- **macOS** (Apple silicon): open the `.dmg` and drag plodo to Applications.
- **Windows**: run the `-setup.exe`, signed by thinkability ApS. While it is new, SmartScreen may still warn: *More info*, *Run anyway*.

To show the reactions to people on a call, share your entire screen, not a single window.

Your audience opens [plodo.io](https://www.plodo.io) on any phone and types the code.

## How it is built

| Folder | What it is |
| --- | --- |
| [`presenter/`](presenter) | The presenter app, in Rust. A tray app that draws the emoji in a click-through overlay. macOS and Windows; Linux is best effort. |
| [`web/`](web) | The website, the audience page and the API: one Vite app on a Cloudflare Worker, with a Durable Object per session. |
| [`docs/`](docs) | Architecture, security and releasing ([web](docs/web), [presenter](docs/presenter)), and the [design rules](docs/DESIGN.md). |
| [`artwork/`](artwork) | Logos and icons. |

The app and the audience page talk to the Worker over REST and server-sent events.

## Run it locally

You need Node 22 and a recent Rust toolchain.

```sh
# Website and API
cd web
npm ci
echo "JWT_SECRET=$(openssl rand -base64 48)" > .dev.vars
npm run dev -- --host 127.0.0.1
```

```sh
# Presenter app, against that server (in a second terminal)
cd presenter
PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream cargo run -p plodo-app
```

No web server? `cargo run -p plodo-mock -- --demo-votes 2` starts a stub and prints the two variables to use.

The checks: [CONTRIBUTING.md](CONTRIBUTING.md#checks).

## Releasing

- **Web:** a merge to `master` that touches `web/` deploys to [QA](https://www-qa.plodo.io). Production follows when a reviewer
  approves the run.
- **App:** a merge to `master` builds and signs the release; approve that run of the `presenter` workflow to publish it
  ([details](docs/presenter/RELEASING.md)).

Do not deploy the web app during a talk: it can cut open streams.

## Security, contributing and licence

- [Security design](docs/web/SECURITY.md): what is protected and how.
- Issues and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md), which asks you to accept a
  [contributor agreement](CLA.md).
- Code and documentation: [AGPL-3.0-or-later](LICENSE). If you run a modified version as a network service, you must offer its
  users your source code.
- The name, logos and artwork are not under the AGPL: see [BRAND.md](BRAND.md).
- Third-party licences: [presenter](presenter/THIRD_PARTY_LICENSES.txt), [website](web/public/third-party-licenses.txt).

## Sponsors

<a href="https://www.thinkability.dk"><img src="artwork/logo/thinkability-logo.png" width="150" alt="thinkability" /></a>
