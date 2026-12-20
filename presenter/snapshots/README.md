# Visual snapshots

Status: **INFERRED** until a human accepts it. `reference/*.boxes.json` was measured by a throw-away script
from the two screenshots (pixel rows and columns); nobody has checked it.

- `reference/setup-3.png`, `reference/session-live.png`: copies of `artwork/screenshots/start-session.png` (382x674)
  and `playing-session.png` (**381x674**, so `session-live` is rendered at 381 for the comparison).
- `reference/*.boxes.json`: per keyed element `[x, y, w, h]`, `"measured": "edge"` (a flat fill or border: exact
  to the pixel) or `"estimate"` (text, picture, tabs: by eye or by ink). `"kind": "ink"` means the box is the ink
  of the element, compared with the ink found in the element's rectangle of the render. `colours`: a point
  inside a flat fill, the theme token that fill should have, and what the screenshot has there.
- `review/`: pictures for a human (written by the ignored test `sheets`).
- `golden/`: absent on purpose. Goldens are made on the macOS runner after a human accepted the look.

Commands (in `presenter/`, always `-p plodo-app`):

    cargo test -p plodo-app --test snapshots                    # checks
    cargo test -p plodo-app --test snapshots -- --nocapture     # prints every difference and the whole-picture numbers
    cargo test -p plodo-app --test snapshots -- --ignored sheets  # writes review/

Checks: size and not blank (both sizes, five window scenes); (a) boxes within 2 px (edge) or 6 px (estimate);
(b) flat colours within 2 of 255 per channel, render against token (a pass or fail check); the screenshot against the token is printed (`INFO ... reference-colour`) and never fails; (c) mean
absolute difference per channel and the share of pixels that differ by more than 16, printed, no limit yet.
`KNOWN_DIFFERENCES` in the test lists what is off; the test fails when something new is off *or* a listed one is fixed.

Painters: this box paints on the CPU. Boxes and flat colours come from layout and fills and are expected to hold on
any painter. Ink boxes (text, emoji, sparkline) and the whole-picture numbers depend on the painter and on font
smoothing and are expected to move on a GPU or on macOS.

Colour decision (project manager, D34): **the theme tokens are the reference for colour, the screenshots are not.**
The tokens are the old app's SCSS values; the two screenshots were captured on a wide-gamut display and saved
without a colour profile (the PNGs carry an `sRGB` chunk and no ICC profile, so the shift cannot be undone), so all
their greens and indigos are more saturated in the same direction:

| token | screenshot |
|---|---|
| `#22D56D` (green: pill, Start button) | `#00D972` |
| `#1B1464` (switch on) | `#240062` |
| `#2E3192` (End button) | `#39218F` |

Geometry is the other way round: the screenshots are the reference for boxes.

## What is fixed and what is left (T64)

Whole-picture difference against the screenshots (mean per channel, share of pixels that differ by more than 16):
`setup-3` 0.0510 and 16.4 % before, 0.0221 and 10.8 % now; `session-live` 0.0454 and 14.9 % before, 0.0258 and 8.0 % now.

Fixed, each from the old app's CSS (Bulma 0.7.5 and Buefy 0.8.17 sources, the Vue files), with the source in a comment
at the value:

- the space under the tab bar (`.tabs:not(:last-child)`, 1 rem), the tab icon margin (0.5em), the small icons (1 rem);
- Setup: the inline illustration's line box, the title/subtitle margin that collapses to -0.25 rem, the subtitle's
  1 rem, the slot row (large buttons: 0.75em padding, 30 px emoji with margins, icon-only buttons 2.25em, the
  buttons' own 0.5 rem margins), the footnote's line height (1.5);
- Session: the id row's three buttons (0.75em padding, icon-only 2.25em), the `hr` margin that collapses with the
  level's, the switch's empty `.control-label` (0.5em), the select's 2.5em arrow room, the `.buttons` margins under
  "End session", the card (level items, `.smiley` padding, `.heading` line height and margin, sparkline 150 x 75 with the
  chart's own 8 px padding), the reconnect add-on (22.9 px: icon-only tag), shown whenever a session exists.

Two `estimate` entries of `reference/session-live.boxes.json` were mismeasured and are corrected (the rule is the
test's own: pixels more than 20 off the corner pixel, summed over the channels): the sparkline's ink starts at
x 216 in all three cards (rows 306, 422, 538), not 253, so its box is `[216, 306, 129, 61]` (and the same at y 422
and 538); the select's text ink is `[180, 156, 138, 14]`, not `[213, 157, 97, 13]`.

Left in `KNOWN_DIFFERENCES`, with the reasons in the test: the Setup tab bar and everything below it that has an edge
(2.3 to 2.9 px: the screenshot's top 2.3 px are cut off, the CSS gives 52.3 px, the other screenshot gives 51 px),
and the display select's left edge and text (the browser sizes a select by its widest option; the scene has one
display, the screenshot's machine had a longer option).

## Visual follow-ups (FU-visual, 2026-12-20)

Fixed from the old CSS, with a test:

- `setup-empty`: the third slot wrapped under the Start button because the slot row was as wide as its content, not as wide as
  its container (`.buttons` is a block-level flex box). The row is `w_full`, centred; `setup-3` is unchanged.
  Tests: `layout_*` in `plodo-ui/src/screens/tests.rs` (every pose at 382x674 and 400x715: tab bar, content and footer abut;
  elements that do not contain each other do not overlap; each lies in its parent; the scroll range is exactly what the
  screen overflows by) and `snapshots_layout_has_no_overlap_in_any_scene`.
- `session-reconnecting` (third card under the footer) and Settings (Credits cut by the footer) are **not overlaps**: the
  content is the scroll view of `MainLayout.vue` (`.main-section { flex: 1 1 auto; overflow-y: auto; height: 0 }`), the
  footer stays, the rest scrolls. The test checks that the range reaches the last line and no further. The "votes may be
  missing" line and the Credits are new content with no old source. Nothing was changed there.
- Start's play icon: `.button .icon` is a `1.5em` box in a button (33 px in a large one) with `margin-left: calc(-0.375em - 1px)`
  and `margin-right: 0.1875em`; Buefy gives the `fas` pack no size class for `is-small`, so the glyph keeps the button's
  font size (22 px, not 16). Box `setup-start-icon` (ink 20 x 22 at x 110, equal in both pictures). The same box now
  holds End session's icon and Open issue's. Consequence: Start is 205.1 px wide, the screenshot's 200 px: see the comment
  at `setup-3 box setup-start` in the test (the ink agrees; the label's box is wider in Rune).
- Trend arrow: `.trend { margin-left: -1rem }` on a 1 rem box, so it takes no room and hangs left of the number
  (`stat_card_arrow_hangs_left_of_the_number_and_takes_no_room`); its glyph is the size of `.title` (2 rem), as Buefy leaves
  it. No reference picture has an arrow, so its look is unchecked.
- Select arrow: Bulma's CSS arrow (`%arrow`: `0.5em` border-box square, 3 px left and bottom borders, 2 px radius,
  rotated -45 degrees, `right: 1.125em`, `top: 50%` and `margin-top: -0.375em`), drawn as an SVG built in code
  (`icon::select_arrow`), not Font Awesome. Box `session-select-arrow` (ink 12 x 8 at 340, 158).

Not fixed, not decidable here: the select is 10.7 px narrower than the screenshot's (the browser sizes it by its widest
option; the scene has one display; the check needs a second display in `scenes.rs`); the Windows screenshot of `session-live`
is 381 px wide, so its cards are 354 px wide against the UI's 351.7 px (inside the 2 px slack). The session-id divider
exists in both pictures (`#F5F5F5` on `#FAFAFA`, hardly visible).
