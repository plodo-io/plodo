---
name: mockup
description: Show a quick mockup and get the owner's verdict before building anything they will see. Use before writing Rust or Vue for a new or rearranged screen, a new component, motion or new wording, in the presenter app or on the website, and when asked what something could look like or to compare alternatives.
---

# Mockup first

A mockup costs seconds to change; a screen in Rune costs a compile, tests and renders. Get the verdict on the cheap one.

**Needed for:** a new or rearranged screen, a new component, motion, new wording.
**Not needed for:** a fix that restores what `docs/DESIGN.md` says, or wording the owner dictated.

Read `docs/DESIGN.md` first. Mark anything you invented (wording, sizes) as your proposal. No product code, tests or
documents until the owner says yes.

## The app
From the repository root:
```sh
cp web/design/mockup/app.html web/design/mockup/wip-<name>.html   # git-ignored; change its <template id="screen">
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --window-size=836,722 \
  --screenshot=<scratch dir>/mockup.png "file://$PWD/web/design/mockup/wip-<name>.html"
```
It draws the 382 × 674 window in light and dark. Alternatives: one file each, or a second pair of windows.
On Linux the program is `google-chrome` or `chromium`. Without a browser, open the file or publish it as an artifact (inline
the font first, or leave it to fall back).

## The website
A static page beside it, linking `../../src/client/styles/plodo.css` for the site's tokens and classes (the site's colours are
not the app's). Show it at 390 px and 1280 px wide, light and dark (`--blink-settings=preferredColorScheme=0` is dark).

## Motion
Animate it in the same page with CSS; say the durations and easing you propose.

## Show it
Look at the picture yourself, then give the owner the picture and what to decide, in one short question. After the yes, build,
and check the real thing with `render-screens`: a mockup is not a render, and never goes into a pull request as one.
Delete your `wip-` files when done.
