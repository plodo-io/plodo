# p1-overlay: P1 spike (celebration overlay window)

A control window plus one transparent, click-through, topmost, full-screen overlay with six squares
(A-D corners, E centre, F off-centre, 72 pt each). Pass rules: `docs/migration/gate-runbook.md`, section P1.

## Build (macOS and Windows)
    cd presenter/spikes
    cargo run -p p1-overlay -- --show --display 0
Run it from the folder where you want `p1-report.txt` (appended to at start and at every change).

## Flags
- `--display <index>`: start on display N of the list (default 0).
- `--show`: overlay visible from the start.
- Headless on Linux: `--list-windows`, `--window <name> --snap file.png`.

## Control window
- Show overlay / Hide overlay; Log capabilities.
- Display list: click a row to move the overlay. Re-read on every display change.
- Re-assert topmost: "1 hide then show", "2 macOS level 1000". There is no button 3 (raw handle): Rune
  has no raw-handle access on `OverlayHandle` at this rev.

## Checklist
- P1.1 transparent: Show; look for any black/white/opaque frame; repeat at 100 % and 150 % scale.
- P1.2 click-through: put a button under a square and click it; hover under the overlay.
- P1.3 no activation: Show; focus must stay in PowerPoint/Keynote; check alt-tab/cmd-tab, taskbar, Dock.
- P1.4 / P1.4a above the slideshow: Show, start the slideshow, advance by click and key, switch away and back.
- P1.5 external display: pick the external display in the list.
- P1.6 capabilities: copy the `capability ...` lines of `p1-report.txt` next to what you saw.
- P1.7 topmost lost: press button 1, then button 2 (macOS), in that order; note which one worked.
