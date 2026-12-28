# plodo presenter (Rust): instructions for coding agents

The tray app that shows the audience's emoji reactions floating over the slides. macOS and Windows; Linux is best effort.
The repository's rules (`../CLAUDE.md`) apply here too. The crates and what each holds: `README.md`. The backend is `../web`;
`plodo-mock` is a stub that speaks the same contract: use it for development and tests.

## Commands (from `presenter/`)
```sh
cargo test -p <crate> && cargo clippy -p <crate> && cargo fmt   # the inner loop: only the crates you changed
cargo xtask ci                # the full suite of the Linux job (steps: README.md, "Checks")
cargo xtask notices           # after a dependency change (ci runs it with --check)
cargo xtask assets --check    # the vendored assets; `cargo xtask --help` lists the rest
cargo run -p plodo-mock -- --demo-votes 2                # the stub; prints PLODO_API=... PLODO_STREAM=...
PLODO_API=... PLODO_STREAM=... cargo run -p plodo-app    # the app against it
```
`cargo xtask ci` is the full suite: CI runs it, you do not have to before a push (the inner loop rule). `cargo deny` may not
be installed: install it, or skip and say so.

## Checking your work
- The tests check behaviour (state machine, flows through the real runtime, accessibility, overlay motion, persistence), not
  pixels or layout numbers. After a change to a screen, look at it: skill `render-screens`.
- Check the CI results and renders of the other platforms, not only that the tests pass on yours.
- To try something in the running app, also beside the installed one: skill `run-presenter-app`. An update: skill
  `try-update-locally`.
- A new or changed setting has many places to be wired through, and the compiler misses some: skill `add-presenter-setting`.

## Traps
- An Intel macOS build without `MACOSX_DEPLOYMENT_TARGET` (12 or later) links Swift libraries from `@rpath` and dies in dyld at
  start. The release workflow sets it, and `cargo xtask macapp` refuses such a binary.
- Text files are LF on every platform (`../.gitattributes`): the asset checksums depend on it.
- `.cargo/config.toml` only defines the `xtask` alias. Leave `CARGO_TARGET_DIR` unset.
- `spikes/` holds old experiments in a workspace that no longer loads (`spikes/README.md`): do not build on it or copy from it.

## Where the rest is
- Rune's traps, the two variants (self-updating and store) and the sandbox: `../.claude/rules/presenter-app.md`, which loads
  with the app's code.
- The workflow, signing safety and the scarce macOS runners: `../.claude/rules/release-pipeline.md`; how the app ships:
  `../docs/presenter/RELEASING.md` (skill `release-guide`).
- The look of the app: `../docs/DESIGN.md`. How reactions are sampled and drawn: `../docs/presenter/REACTIONS.md`.
