---
name: run-presenter-app
description: Start the plodo presenter app locally against the stub backend or the local web app, send it reactions, and drive or screenshot the live app from the shell. Use to try a change for real, reproduce a bug in the running app, watch the overlay under a flood of reactions, or test a flow end to end on this machine.
---

# Run and drive the presenter app

From `presenter/`. Debug builds only: no release build is needed to try something.

## Against the stub (no web server)
```sh
cargo run -p plodo-mock -- --demo-votes 2      # prints PLODO_API=... PLODO_STREAM=...; RATE is reactions a second per session
PLODO_API=<printed> PLODO_STREAM=<printed> PLODO_SHOW_WINDOW=1 cargo run -p plodo-app
```
The stub's flags, its fault injection (`/__stub/*`) and how it differs from the real server: `crates/plodo-mock/README.md`.
A flood, to watch sampling: `--demo-votes 50` (`../docs/presenter/REACTIONS.md`).

## Against the real web app, locally
```sh
(cd ../web && npm run dev -- --host 127.0.0.1)     # needs web/.dev.vars, see ../web/CLAUDE.md
PLODO_API=http://127.0.0.1:5173 PLODO_STREAM=http://127.0.0.1:5173/session-stream cargo run -p plodo-app
```
Without the two variables a debug build talks to QA. Do not point load at QA or production.

## Beside the installed app
Leave the copy in `/Applications` alone. A debug build shares its id, so it reads and writes the same preferences, saved
session, data folder and credential service. On Windows and Linux it also exits at once, forwarding to the running app
(single instance); on macOS a build run outside a bundle starts beside it. For a review copy, temporarily append `.dev` to:

| Constant | File (`crates/plodo-app/src/`) |
| --- | --- |
| `APP_ID` (single instance), `DATA_FOLDER` (log, updater store) | `app.rs` |
| `APP_ID` (preferences folder), `SERVICE` (credential store) | `persist.rs` |
| `APP_ID` (updater; only when trying an update) | `update.rs` |

`RUNE_PREFS_DIR=<scratch dir>` isolates the preferences alone, with no code change.

**Undo by editing those lines back**, then check with `git diff`. Never with `git checkout`, `git restore` or `git stash`:
they can discard the uncommitted work you are reviewing. Never commit the `.dev` values.

## Switches
`PLODO_SHOW_WINDOW=1` opens the window at launch, `PLODO_APPEARANCE=light|dark`, `PLODO_EMOJI=twemoji|native`,
`PLODO_UI_ZOOM=<k>`.

## Driving it on macOS (what worked)
- Each rebuilt binary triggers a keychain prompt: decline it.
- `screencapture -x f.png` needs Screen Recording for the terminal.
- Synthesized clicks through a small Swift `CGEvent` helper need Accessibility. `osascript` System Events hangs: do not use it.
- The tray icon cannot be found in a crowded menu bar: ask the owner to click it, or start with `PLODO_SHOW_WINDOW=1`.
- The log is `~/.local/share/plodo-presenter/logs/plodo.log` (Windows: `%LOCALAPPDATA%\plodo-presenter`).

For still pictures of a screen you do not need the live app: use the skill `render-screens`.
Stop the processes you started when you are done. Report what you saw, and what you could not try, as unverified.
