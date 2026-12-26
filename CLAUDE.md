# plodo: notes for Claude (whole repository)

`presenter/` is the Rust tray app (see `presenter/CLAUDE.md`), `web/` is the Cloudflare Worker and the audience website (see
`docs/web/ARCHITECTURE.md`), `artwork/` is the source of the logos (keep it, never edit the originals), `docs/` the documentation.

## Visual identity (CVI): Medium Blue on white, neutral surfaces
The site and the presenter app look like one product. The base colour is **Medium Blue, `#0000cd`** (owner decision, 2026-12-26),
against a near-white page; headings are a navy of the same hue (`#06064f`). No purple or violet. The logo's own two blues
(`#1b1464`, `#2e3192`, in `artwork/`) are a little more violet than these; the logo is not recoloured (owner: not now), and the QR
badge (`plodo-app/src/qr.rs`) keeps the logo's blues. **Blue is for ACCENTS** (links, buttons, ids, selection, the logo). In the
presenter app, surfaces, text, borders, bars and glass stay neutral greys (light and dark). The website's page is near white in
light and a deep blue of Medium Blue's own hue in dark.

**In dark, Medium Blue is not a text colour** (it does not reach the contrast, and the owner said so): text is white or a light
neutral blue, links and accents are a light tone, and the website's primary button is white with navy text.

| Role | Light | Dark |
|---|---|---|
| Ink / headings | `#06064f` (site; the app's `primary`) | `#ffffff` (site) |
| Body text | `#3d4663` (site), `#4a4a4a` (app) | `#cfd6f5` (site), `#e5e5ea` (app) |
| Muted text | `#5a6480` (site), `#7a7a7a` (app) | `#9aa3cf` (site), `#a1a1a6` (app) |
| Accent (links, ids, accent words) | `#0000cd` (site; the app's `secondary`) | `#c3d3ff` (site and app, both tokens) |
| Primary button | `#0000cd`, white text | white, text `#03033f` (site); `#2d2deb`, white text (app) |
| Selected / hover tint (app) | `#e6efff` / `#d0defb` | `#1c305e` / `#2b4788` |
| Page / window | `#fbfcff` (site), `#fafafa` (app) | `#03033f` (site), `#1c1c1e` (app) |
| Panels | white glass, hairline `rgba(0,0,160,.1)` (site), white (app) | `rgba(255,255,255,.06)` glass (site), `#2c2c2e` (app) |
| Hairlines | `rgba(0,0,120,.1)` (site), `#dbdbdb` (app) | `rgba(255,255,255,.12)` (site), `#48484a` (app) |
| Good / bad | `#14b86b` / `#e5365f` (app: status dot `#22d56d`, words `#0c8a50` / `#d12a52`) | `#35d98a` / `#ff6b8b` |

Rules:
- No purple, violet or pink in the chrome (backgrounds, buttons, borders, shadows, the screenshots' wallpapers). In the app, surfaces, text, borders and bars are neutral greys; blue is only the accent. Colour variety comes from the emoji.
- Pale tints (the app's selected and hover fills, the site's aurora) lean a little towards azure on purpose: a pale tint of pure
  `#0000cd` reads as lavender.
- Simple layouts (owner): backgrounds are almost flat. The site's aurora is two or three barely visible pale radials; there are
  no colour blobs behind sections. Do not add gradients: buttons, step numbers and the accent words of a heading are one colour.
- Logos come from `artwork/` (the web copies are `web/src/client/assets/logo*.svg`, the app's `presenter/assets/brand/`). Use the dark
  variant (the word white, the ".io" white at 60 %) on dark backgrounds; the square logo for icons, the dmg, the installer and the QR badge.
- Fonts: Quicksand for headings and big numbers, the system UI font for body text, mono for session codes. In the app the
  system font is asked for by family name (`fonts.rs`): `system-ui` does not resolve in Rune; "System Font" is San Francisco.
- Emoji: the operating system draws them on macOS and Windows; Twemoji is the Linux fallback (there may be no emoji font).
  The eight reactions are what an audience says to a talk: 👍 ❤️ 👏 🎉 😂 🤯 🤔 👎.
- Marketing screenshots show a real macOS (or Windows) desktop with PowerPoint or Keynote and the audience's emoji floating over it;
  the app shots are rendered from the real app (`ci/render-scenes.sh`, `--snap`), never mocked up by hand. The scene source is
  `web/design/presentation.html`.
- The one-minute explainer video on the site is rendered from `web/design/explainer/` (its README says how, and which wording
  was written for it). It uses the same real app renders and site screenshots; re-render it when the screens it shows change.

## Layout and components (presenter app; the website follows where it applies)
- Think like an Apple designer: one idea per screen, generous space, the content is the decoration.
- **Grouped cards** (`components/list.rs`): rounded, hairlines between rows. Settings are rows (label left, control right);
  prose becomes a short link row or one footnote line.
- **One primary button per screen**, accent blue. Secondary actions are tinted chips (`lightblue` fill, accent text) or plain
  accent text. The action that ends something is quiet red text at the bottom, never a filled button.
- **Controls live at the bottom**, under the content they act on. Status is a dot and words, not a coloured pill.
- **The screen follows the moment**: before anyone reacts it is the invitation (large code and QR); during the talk the numbers
  lead and the invitation shrinks to a strip; after it, a recap.
- **Data**: the number is the hero. One blue: the peak at full strength, the other bars softened, nothing as a hairline stub.
  Bars take the free width; totals share one column; large counts are shortened (`plodo_core::format::format_count`). A warning
  must not move the numbers.
- **QR codes** are dark on white with a quiet zone in light and dark alike.

Where the tokens live: the site in `web/src/client/styles/plodo.css` (`:root` and the dark block), the app in
`presenter/crates/plodo-ui/src/theme.rs` (light tokens, and `Rgba::in_dark` for the dark ones) plus the glass tints in
`components/glass.rs`, `tabs.rs` (the footer has no fill or hairline of its own: it shows the window's colour). Change a colour in both places, or neither, and update this table.
