---
name: render-screens
description: Render the presenter app's screens to PNG without a display and look at them, or fetch the renders CI made for another platform. Use after changing a screen, a component, a colour or the overlay in presenter/, when asked what a screen looks like, to compare light and dark, or to check Linux or macOS renders of a pull request. Also says where the store screenshots and the explainer video are rendered.
---

# Render and check the app's screens

The tests check behaviour, not pixels, so a change to a screen is checked by looking. All commands run from `presenter/`.

## One scene
```sh
cargo run -p plodo-app -- --list-scenes
cargo run -p plodo-app -- --snap out.png --scene setup-3 --scale 1 --size 382x674
PLODO_APPEARANCE=dark cargo run -p plodo-app -- --snap out-dark.png --scene setup-3 --scale 1 --size 382x674
```
Write the PNG to a scratch folder, not into the repository, then open it with your image reader. The scenes are posed in
`crates/plodo-app/src/scenes.rs`: add a scene there when a new state deserves a picture.

## Every scene, light and dark
```sh
cargo build -p plodo-app            # debug, incremental
ci/render-scenes.sh OUT_DIR         # reads target/debug/plodo; overlay scenes become two-frame strips
```

## The other platforms
CI renders every scene on a pull request (Linux) and on `master` (macOS) and uploads them as artifacts of the `presenter` run:
```sh
gh run list --workflow presenter.yml --branch <branch> --limit 3
gh run download <run id> -n screens-ubuntu-24.04 -D <scratch dir>     # on master: screens-macos-latest
```
There is no Windows render. Everything must work on macOS, Windows and Linux: look at the other platform's renders, not only
at your own.

## What to look for
`docs/DESIGN.md` is the measure: the colour table in light and dark, one primary button, controls at the bottom, text
contrast, nothing clipped. Emoji differ by platform (the system's on macOS and Windows, Twemoji on Linux;
`PLODO_EMOJI=twemoji|native` switches). Say which scenes you looked at and on which platform; what you did not see is
unverified.

## Marketing pictures (rarely)
- Store screenshots: `packaging/store-screenshots/README.md` (`render.py`; needs macOS, Chrome and Pillow).
- The explainer video on the site: `../web/design/explainer/README.md`. Re-render it when the screens it shows change.
