# plodo: notes for Claude (whole repository)

`presenter/` is the Rust tray app (see `presenter/CLAUDE.md`), `web/` is the Cloudflare Worker and the audience website (see
`docs/web/ARCHITECTURE.md`), `artwork/` is the source of the logos (keep it, never edit the originals), `docs/` the documentation.

## Visual identity (CVI): blue accents, neutral surfaces
The site and the presenter app look like one product. The brand is **navy and blue**, not purple or violet: `#0f2a6e` (navy, ink) and
`#1d4ed8` (blue). The logo's own two blues (`#1b1464`, `#2e3192`, in `artwork/`) are a little more violet than these; the logo is
not recoloured, and the QR badge (`plodo-app/src/qr.rs`) keeps the logo's blues. **Blue is for ACCENTS** (links, buttons, ids, selection, gradients, the logo), **not for filling backgrounds.** In the
presenter app, surfaces, text, borders, bars and glass stay neutral greys (light and dark). The website keeps its own soft blue-white
page and navy dark page.

| Role | Light | Dark |
|---|---|---|
| Ink / headings | `#0f2a6e` (site; the app's `primary`) | `#f2f5ff` (site) |
| Body text | `#40537f` (site), `#4a4a4a` (app) | `#bac8ea` (site), `#e5e5ea` (app) |
| Muted text | `#566690` (site), `#7a7a7a` (app) | `#8a9bc6` (site), `#a1a1a6` (app) |
| Accent (links, buttons, ids) | `#1d4ed8` | `#6b9dff` (site, app primary), `#8ab0ff` (app secondary) |
| Accent 2 (gradients) | `#4169e1` | `#5aa0ff` |
| Accent 3 (gradient end, highlights) | `#1fb4e6` | `#4fd8f5` |
| Selected / hover tint (app) | `#e6efff` / `#d0defb` | `#1c305e` / `#2b4788` |
| Page / window | `#f4f8ff` (site), `#fafafa` (app) | `#07122e` (site), `#1c1c1e` (app) |
| Panels | white glass (site), white (app) | `rgba(20,32,74,.5)` glass (site), `#2c2c2e` (app) |
| Hairlines | `#d6dcf0` (site), `#dbdbdb` (app) | `#2c3578` (site), `#48484a` (app) |
| Good / bad | `#14b86b` / `#e5365f` (app: status dot `#22d56d`, words `#0c8a50` / `#d12a52`) | `#35d98a` / `#ff6b8b` |

Rules:
- No purple, violet or pink in the chrome (backgrounds, buttons, borders, shadows, the screenshots' wallpapers). In the app, surfaces, text, borders and bars are neutral greys; blue is only the accent. Colour variety comes from the emoji.
- Backgrounds stay quiet: the aurora is pale blue and cyan, blobs at about 0.2 to 0.3 opacity. Do not add more gradients.
- Gradients run navy to blue to cyan (`#0f2a6e` / `#1d4ed8`, `#4169e1`, `#1fb4e6`) and are for the headline accent and the primary button only.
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
