# p2-shell: tray, hide-to-tray, single instance (gate P2)

Tray icon (blue disc) with four items, one 382x674 window (400x715 on macOS) that opens next to the
icon, close = hide, single instance id `io.plodo.presenter.spike-p2`. The window shows six status
lines; each change is appended to `p2-report.txt` in the current folder (attach it as evidence).

## Build
- Windows: `cargo build -p p2-shell` in `presenter/spikes`; run `target\debug\p2-shell.exe`.
  For P2.5 run that installed/copied exe twice (no `cargo run`).
- macOS: `cargo build -p p2-shell`; `cargo run` only exercises the socket path.
  For P2.4 and P2.5 you need a bundled `.app`: install `rune` (`cargo install --git
  https://github.com/anomalyco/rune --rev <rev> rune-cli`), then in `presenter/spikes/p2-shell` run
  `rune bundle` (crates/rune-cli/README.md; macOS gives `.app`). Not run on the dev box.
  The spike sets no `LSUIElement` itself: check the bundle's Info.plist for it (OPEN).

## Checklist (runbook section 3.2)
- **P2.1 icon and menu.** Start; find the icon. Left-click: line `last tray event` reads
  `Activate at ...` and the window toggles. Right-click: menu with Toggle plodo, Check for updates,
  `plodo v0.0.0` (greyed), separator, Quit. On macOS write down what each click does.
- **P2.2 anchoring.** Click the icon to open. Read `tray rectangle` (must not be `none`) and
  `window origin`; the window sits under the icon on macOS, above it on Windows.
- **P2.3 close hides, Quit exits.** Close the window: `hidden by a close: true`, process and icon
  stay. Click the icon: it comes back. Quit: process and icon gone, no error dialog.
- **P2.4 no Dock icon (macOS, bundled).** Look at the Dock while it runs: no icon.
- **P2.5 second launch.** Launch again (Windows: second exe start; macOS: `open p2-shell.app` or
  Finder double-click, never `open -n`). First window comes up; `reopen events` (and on Windows
  `second-launch events`) goes up by one; Task Manager / Activity Monitor shows one process.

"Check for updates" only appends a line. Nothing here touches the network.
