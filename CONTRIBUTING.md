# Contributing

Issues and pull requests are welcome.

## Before your first pull request

Read the [contributor licence agreement](CLA.md) and accept it with the box in the pull request description. In short:
you keep your copyright, the project stays available under the [AGPL](LICENSE), and the maintainer may also license the
code on other terms, including commercial ones. Pull requests without the box ticked are not merged.
Automated dependency updates (Dependabot) are exempt.

The name, logos and artwork are not under the AGPL: see [BRAND.md](BRAND.md).

## Dependencies and assets

- Add only dependencies with permissive licences (the list is in `presenter/deny.toml`).
- After changing the app's dependencies run `cargo xtask notices` in `presenter/`; after changing the website's runtime
  dependencies run `npm run notices` in `web/`. CI fails if either file is out of date.
- Say where any asset comes from and under which licence.

## Checks

Working with a coding agent? Its instructions are in [CLAUDE.md](CLAUDE.md).

```sh
(cd web && npm run typecheck && npm test && npm run test:client)
(cd presenter && cargo test -p <crate> && cargo clippy -p <crate> --all-targets)   # the crates you changed
```

The pull request's checks run everything.
