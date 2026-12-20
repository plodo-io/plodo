# Electron 8.2.5 baseline (proof gate PREP-3)

Throwaway app that reproduces the OLD celebration overlay technique (presenter-app 1.0.1, Electron 8.2.5): a
transparent, frameless, click-through, not-focusable, always-on-top full-screen window running the original Two.js
sprite loop, fed by a timer instead of votes. It records every `requestAnimationFrame` timestamp to a file. The
Rust overlay is compared with it (gate runbook P1 and P3.1). Not a Rust crate; nothing here is shipped.

Pinned: `electron` 8.2.5, `two.js` 0.7.0-stable.1 (the versions in presenter-app/yarn.lock). No other runtime dependency.
Written on a Linux box without a display: **it has never been started**. The start check (below) is yours.

## Install

Needs Node.js and npm. Electron's postinstall is approved in `package.json` (`allowScripts`) for npm 11+.

- **Windows 11** (PowerShell): `npm ci`
- **macOS (Apple Silicon)**: Electron 8.2.5 has no `darwin-arm64` build. Install the x64 build and run it under
  Rosetta, as 1.0.1 does: `npm_config_arch=x64 npm ci` (Rosetta must be installed). Same on Intel Macs without the variable.
- If `npx electron --version` complains that Electron failed to install, run `node node_modules/electron/install.js`
  and check that `node_modules/electron/path.txt` exists. (On Node 26 the zip extraction by electron's own installer
  silently stopped half way; use an LTS Node, 18 or 20.)

## Run (one command per sprite count)

Everything after `--` is ours. Run lengths follow the protocol: 5 s warm-up + 30 s measured, so the default 40 s covers it.

    npx electron . -- --sprites=100
    npx electron . -- --sprites=150      (and 200, 250, 300, 350, 400)

Options: `--sprites=<n>` 100 to 400 in steps of 50 (others are refused), `--seconds=<n>` run length (default 40),
`--display=<index>` display (0 = first of Electron's list; default the primary), `--out=<file>` (default
`frames-<sprites>.txt` in the current folder). The app quits itself and prints the file's path. To quit early:
Ctrl+C in the terminal (no timestamp file is written then). The window ignores the mouse and cannot take focus.

## Timestamp file

UTF-8 text. First line `# plodo-frames v1 app=electron-baseline sprites=<n> width=<px> height=<px> scale=<factor>`
(width and height are the window's CSS pixels, scale is `devicePixelRatio`), then one line per rAF callback with its
timestamp in ms. Collected in memory, written once at the end.

## How the sprite count is held

The old loop is frame based: a sprite starts at the bottom (y = height), vy = -rand (mean -0.5), gravity -0.1 is
added to vy every frame, scale shrinks by x0.99 per frame, and it is dropped when `scale < 0.1` or `y < 0` (old code
checks only when the next sprite is added). `lib/feed.js` computes the lifetime in frames for the mean sprite (about
150 on 1080 px, capped at 230 by the scale rule) and the rate `sprites / lifetime_seconds` at 60 fps; the timer
period is its inverse. On each tick a sprite is added only while fewer than `--sprites` are alive by the old rule,
so the count stays at the target on 60, 120 or 144 Hz displays. The first seconds are the ramp-up (the warm-up).

## Copied from the old code although it looks wrong

- `useContentSize` and `minWidth/minHeight` with `simpleFullscreen`; `simpleFullscreen` only has an effect on macOS.
- `nodeIntegration: true`; the removal loop in `addEmoji` splices inside the index loop and so skips the element after
  a removed one; removal happens only when a sprite is added; `translation.y < 0` removes sprites at the top edge.
- Old `OpenWindow` calls `win.webContents.send("celebration-started")` before the page loads (no listener, no effect): left out.

## Not in the old code

Command line, the timer feeder, the recorder, a fixed list of 8 Twemoji PNG URLs (`twemoji.maxcdn.com/v/12.1.3/72x72/`,
what twemoji-parser 12.1.3 yields; **needs network on the first run**, the browser caches them; if the CDN is gone
the sprites are blank and the frame load differs: write that down). Not copied: tray, store, plodo:// protocol, Vue.

## 10-minute start check (per gate machine OS)

1. `npm ci`, then `npx electron . -- --sprites=100 --seconds=15`.
2. Emoji sprites float up over everything, clicks pass through, no Dock icon on macOS.
3. `frames-100.txt` exists with the header and about 15 x refresh-rate lines.
4. If Electron 8 does not start on this OS, use the oldest Electron that does and record the difference in every
   result row that uses the baseline (runbook PREP-3 step 4).

## Tests

`npm test` (node's test runner, no dependency): option parsing and refusals, header and file format, feeding arithmetic.
