# Spikes

Experiments with the Rune GUI library: overlay window, tray and shell, sprite animation, install and update.

The workspace **does not load** (`p4-update` depends on the crate `plodo-legacy`, which is not in the tree), so no `cargo` command
here runs. Do not build on the code. It is kept for its evidence (`*/evidence/`). `cargo xtask pins` reads this workspace's
manifest and lock file, so the Rune pin in `Cargo.toml` must match `presenter/Cargo.toml`.

Members:
- p1-overlay: a transparent, click-through, topmost overlay window
- p2-shell: tray, hide to tray, single instance
- p3-sprites: sprite animation at the display rate, one timestamp per drawn frame
- p4-update: install, signed update, hand-over from the Electron app's updater
- frame-check: reads a timestamp file and applies the pass rule
- rune-linux-check: what Rune does on Linux
