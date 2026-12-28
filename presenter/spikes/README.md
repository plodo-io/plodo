# Spikes

Small test programs ("spikes") for the presenter rewrite. They use the Rune GUI library.

The workspace **no longer loads** (`p4-update` depends on the removed crate `plodo-legacy`), so no command here or in the
members' READMEs runs as written. They are kept for their evidence. The Rune pin in `Cargo.toml` must still match
`presenter/Cargo.toml` (`cargo xtask pins`).

Members:
- p1-overlay: overlay window
- p2-shell: tray and app shell
- p3-sprites: sprite animation with frame timestamps
- p4-update: install and update
- frame-check: reads a timestamp file and applies the pass rule
- rune-linux-check: the Linux check of 2026-12-20
