# Third-party notices

The plodo presenter bundles the files below, unchanged, from the upstream releases named here. Every file, with its
SHA-256, source URL, tag, commit and licence id, is listed in `assets/manifest.json`; the licence texts are in
`assets/licenses/`. `cargo xtask assets --check` verifies all of it.

The notices of the Rust dependencies are in `THIRD_PARTY_LICENSES.txt`, which `cargo xtask notices` writes from this file,
`assets/licenses/` and the crates themselves.

## Twemoji graphics

- **Used:** fourteen emoji as SVG (`assets/twemoji/svg/`: 1f44d, 2764, 1f44f, 1f389, 1f602, 1f92f, 1f914, 1f44e, 1f64c, 1f4ca,
  1f3b2, 1f512, 1f4cb, 1f615),
  and PNG files of 144x144 pixels rendered from them by `cargo xtask assets --render`
  (`assets/twemoji/png144/`). The PNG files are a derivative of the SVG files (rasterised, not otherwise changed).
- **Licence:** Creative Commons Attribution 4.0 International (CC-BY-4.0): `assets/licenses/Twemoji-CC-BY-4.0.txt`.
- **Copyright:** the upstream `LICENSE` file (of `jdecked/twemoji`) carries these two lines, copied exactly:
  "Copyright (c) 2022–present Jason Sofonia & Justine De Caires" and "Copyright (c) 2014–2021 Twitter". The licence
  file of the graphics (`LICENSE-GRAPHICS`, the CC-BY-4.0 text) has no copyright line.
- **Source:** https://github.com/jdecked/twemoji, tag `v17.0.3`, commit `b6b55fef1e8636b540a6d016a4729ca8cdf2e60b`.
- Checked against upstream on 2026-12-20: https://raw.githubusercontent.com/jdecked/twemoji/b6b55fef1e8636b540a6d016a4729ca8cdf2e60b/LICENSE
  and .../LICENSE-GRAPHICS (the local copy equals `LICENSE-GRAPHICS`).
- **Attribution sentence**: "Emoji graphics: Twemoji by Twitter, Inc. and other contributors,
  maintained at github.com/jdecked/twemoji, licensed under CC-BY 4.0 (creativecommons.org/licenses/by/4.0/). The
  pictures were scaled and, for some uses, converted to PNG."

## Font Awesome Free 5.13.0 (icons)

- **Used:** 13 solid icons (bullhorn, cog, play, undo, copy, external-link-alt, sign-out-alt, tv, asterisk,
  angle-up, angle-down, question, qrcode) in `assets/icons/solid/` and the regular icon heart in `assets/icons/regular/`, as SVG.
- **Licence:** icons are CC-BY-4.0 (Font Awesome Free licence text: `assets/licenses/FontAwesome-Free-LICENSE.txt`).
- **Copyright:** no copyright line in the upstream licence file. The licence asks for attribution (its "Attribution"
  section), which the attribution sentence below gives.
- **Source:** https://github.com/FortAwesome/Font-Awesome, tag `5.13.0`, commit `4e6402443679e0a9d12c7401ac8783ef4646657f`.
  This is the version the old app used (`@fortawesome/free-solid-svg-icons` and `free-regular-svg-icons` 5.13.0).
- Checked against upstream on 2026-12-20: https://raw.githubusercontent.com/FortAwesome/Font-Awesome/4e6402443679e0a9d12c7401ac8783ef4646657f/LICENSE.txt
  (the local copy is equal).
- **Attribution sentence:** "Icons: Font Awesome Free by Fonticons, Inc. (fontawesome.com), licensed under CC BY 4.0
  (creativecommons.org/licenses/by/4.0/)."

## Quicksand (font)

- **Used:** `assets/fonts/Quicksand-Regular.ttf` and `Quicksand-Bold.ttf`, static files.
- **Licence:** SIL Open Font License 1.1 (OFL-1.1): `assets/licenses/Quicksand-OFL-1.1.txt`.
- **Copyright:** Copyright 2011 The Quicksand Project Authors (https://github.com/andrew-paglinawan/QuicksandFamily),
  with Reserved Font Name “Quicksand”.
- **Source:** https://github.com/googlefonts/QuicksandFamily (`fonts/ttf/`). The repository has no tags or releases;
  the files are pinned to commit `02ead1c009102a433b9cd155f611df1e5f49bd9c`.
- Checked against upstream on 2026-12-20: https://raw.githubusercontent.com/googlefonts/QuicksandFamily/02ead1c009102a433b9cd155f611df1e5f49bd9c/OFL.txt
  (the local copy is equal).

## Courier Prime (font)

- **Used:** `assets/fonts/CourierPrime-Regular.ttf` and `CourierPrime-Bold.ttf`, for session id and session tag.
- **Licence:** SIL Open Font License 1.1 (OFL-1.1): `assets/licenses/CourierPrime-OFL-1.1.txt`.
- **Copyright:** Copyright 2015 The Courier Prime Project Authors (https://github.com/quoteunquoteapps/CourierPrime).
- **Source:** https://github.com/quoteunquoteapps/CourierPrime (`fonts/ttf/`). The repository has no tags or
  releases; the files are pinned to commit `7fd585a2dd4c1612c79b3308e300923d1c13df93`.
- Checked against upstream on 2026-12-20: https://raw.githubusercontent.com/quoteunquoteapps/CourierPrime/7fd585a2dd4c1612c79b3308e300923d1c13df93/OFL.txt
  (the local copy is equal).

The fonts are embedded as they are, not modified and not sold on their own, which is what the OFL asks.

## plodo's own artwork

`assets/brand/plodo-logo.svg` and `assets/brand/communication.svg` are the project's own files (copied from
`artwork/logo/SVG/` and `presenter-app/src/assets/artwork/icons/`), and are **not** under the AGPL: all rights are reserved
(`assets/licenses/plodo-brand.txt`, and `BRAND.md` at the root of the repository).

## Rune

The notices of Rune and its dependencies are in `THIRD_PARTY_LICENSES.txt` with the other Rust crates.
