# plodo: notes for Claude (whole repository)

`presenter/` is the Rust tray app (see `presenter/CLAUDE.md`), `web/` is the Cloudflare Worker and the audience website (see
`docs/web/ARCHITECTURE.md`), `artwork/` is the source of the logos (keep it, never edit the originals), `docs/` the documentation.

## Visual identity (CVI): Medium Blue on white, a deep navy in dark
The site and the presenter app look like one product, in light and in dark (owner decisions, 2026-12-26).

- **Light:** the base colour is **Medium Blue, `#0000cd`**, against white or near white. Headings on the site are a navy of the
  same hue (`#06064f`). Blue is for accents (links, buttons, ids, selection, the logo); surfaces stay white and near white.
- **Dark:** the page and the app's window are a **deep navy of Medium Blue's own hue** (`#02022a`): darker, not paler, and not a
  neutral grey. It has to be easy on the eye. Panels are a step lighter (`#10104e`). **Medium Blue is not a text colour in dark**: text is white
  or a light neutral blue, accents are a light tone (`#c3d3ff`).
- No purple, violet or pink in the chrome. The logo's own two blues (`#1b1464`, `#2e3192`, in `artwork/`) are a little more violet
  than Medium Blue; the logo is not recoloured (owner: not now), and the QR badge (`plodo-app/src/qr.rs`) keeps the logo's blues.

| Role | Light | Dark |
|---|---|---|
| Page / window | `#fbfcff` (site), `#fafafa` (app) | `#02022a` (site and app) |
| Panels | white glass, hairline `rgba(0,0,160,.1)` (site), white (app) | `rgba(255,255,255,.06)` glass (site), `#10104e` (app) |
| Headings | `#06064f` (site; the app's `primary`), `#363636` (app text) | `#ffffff` (site), `#f5f6fc` (app) |
| Body text | `#3d4663` (site), `#4a4a4a` (app) | `#cfd6f5` (site), `#e5e8f5` (app) |
| Muted text | `#5a6480` (site), `#7a7a7a` (app; placeholders `#6e6e73`) | `#9aa3cf` (site), `#a3aacb` (app) |
| Accent (links, ids, accent words) | `#0000cd` (site; the app's `secondary`) | `#c3d3ff` (site and app, both tokens) |
| Primary button | `#0000cd`, white text | white, text `#02022a` (site); `#3737d6`, white text (app) |
| Selected / hover tint (app) | `#e6efff` / `#d0defb`; selected tab white | `#1c1c7a` / `#2a2a96`; selected tab `#2a2a96` |
| Hairlines | `rgba(0,0,120,.1)` (site), `#dbdbdb` (app) | `rgba(255,255,255,.12)` (site), `#2a2a78` (app) |
| Good / bad | `#14b86b` / `#e5365f` (app: status dot `#22d56d`, words `#0c8a50` / `#d12a52`) | `#35d98a` / `#ff6b8b` |

Rules:
- Text meets WCAG AA in light and dark. Check a new pair before using it.
- Simple layouts (owner): backgrounds are almost flat. The site's aurora is two or three barely visible radials; there are no
  colour blobs behind sections. Do not add gradients: buttons, step numbers and the accent words of a heading are one colour.
- Pale tints in light (the app's selected and hover fills, the site's aurora) lean a little towards azure on purpose: a pale tint
  of pure `#0000cd` reads as lavender.
- In the app's light appearance, surfaces, text, borders and bars are neutral (white and greys) and blue is only the accent. In
  its dark appearance the surfaces are the deep navy of the table, never neutral grey. Colour variety comes from the emoji.
- The app's footer has no fill or hairline of its own: it shows the window's colour.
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
`components/glass.rs` (window veil, popovers), `tabs.rs` and `button.rs` (the dark button). Change a colour in both places, or neither, and update this table.
