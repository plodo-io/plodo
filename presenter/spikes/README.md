# Spikes

Small test programs ("spikes") for the presenter rewrite. They use the Rune GUI library.

ONE workspace, ONE target folder. A Rune build alone takes 3.3 GB of disk, so all spikes share this workspace and
its `target/`. Do not add a second workspace or a separate target folder here.

`cargo check` is the normal command. Run `cargo build` only when a task says so.

The Rune pin is in `Cargo.toml` under `[workspace.dependencies]`. It must match the pin in `presenter/Cargo.toml`.
Change both places together.

The workspace no longer loads: `p4-update` depends on the removed crate `plodo-legacy`.

Members:
- p1-overlay: overlay window
- p2-shell: tray and app shell
- p3-sprites: sprite animation with frame timestamps
- p4-update: install and update
- frame-check: reads a timestamp file and applies the pass rule
- rune-linux-check: the Linux check of 2026-12-20
