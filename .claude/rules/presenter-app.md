---
paths:
  - "presenter/crates/plodo-app/**"
  - "presenter/crates/plodo-ui/**"
  - "presenter/Cargo.toml"
  - "presenter/crates/*/Cargo.toml"
---

# The app's code: Rune, and the two variants

- **Rune shows a change at once, without transitions,** when no input in that window caused it (a timer, another thread,
  `AppHandle::update`) and on a window's first frame. Call `tx.animated()` for the former; headless tests do not catch it.
- **Two variants.** The default build updates itself from GitHub. A store build (`--no-default-features`: feature
  `self-update` off) has no updater and does not link `rune-update`. Anything about updating, installing or downloading goes
  behind that feature. `cargo xtask ci` tests both.
- **The Mac App Store variant is sandboxed:** keep to public APIs, and never enable Rune's `apple-private-apis` or
  `macos-background-cursor`.
- **Rune is pinned to one git rev** (`presenter/Cargo.toml`; `presenter/spikes/Cargo.toml` must match). `cargo xtask pins`
  enforces it. After a dependency change run `cargo xtask notices`.
- Tools must pass Rune flags as `--out=<file>`: a bare `--out` is taken by Rune's own parser.
- The tests check behaviour, not pixels: after a change to a screen, look at it (skill `render-screens`).
- A new or changed setting: skill `add-presenter-setting`.
