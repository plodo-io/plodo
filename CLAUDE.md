# plodo: notes for Claude (whole repository)

`presenter/` is the Rust tray app (see `presenter/CLAUDE.md`), `web/` is the Cloudflare Worker and the audience website (see
`docs/web/ARCHITECTURE.md`), `artwork/` is the source of the logos (keep it, never edit the originals), `docs/` the documentation.

## Visual identity (CVI): one family, blue
The site and the presenter app look like one product. The brand is the **logo's navy and blue**, not purple: `#1b1464` (navy, ink) and
`#2e3192` (blue). Calm, bright, simple: soft blue-white pages, white glass panels, one quiet aurora, the emoji as the colourful part.

| Role | Light | Dark |
|---|---|---|
| Ink / headings | `#1b1464` | `#f2f5ff` |
| Body text | `#46508a` (site), `#3f466b` (app) | `#bcc6ee` (site), `#d5dbf5` (app) |
| Muted text | `#7580ab` (site), `#6a75a0` (app) | `#8b97c8` |
| Accent (links, buttons, ids) | `#2e3192` | `#7d92ff` (site), `#8fa9ff` (app secondary) |
| Accent 2 (gradients) | `#3f6fe0` | `#5aa0ff` |
| Accent 3 (gradient end, highlights) | `#1fb4e6` | `#4fd8f5` |
| Page / window | `#f5f7ff` | `#0a0d2a` |
| Panels | white glass | navy `#151b47` (app), `rgba(30,27,72,.5)` glass (site) |
| Hairlines | `#d6dcf0` | `#2c3578` |
| Good / bad | `#14b86b` / `#e5365f` (the app's green start button `#22d56d`) | `#35d98a` / `#ff6b8b` |

Rules:
- No purple, violet or pink in the chrome (backgrounds, buttons, borders, shadows, the screenshots' wallpapers). Blue-tinted neutrals,
  never system greys, for surfaces and text in the app too. Colour variety comes from the emoji.
- Backgrounds stay quiet: the aurora is pale blue and cyan, blobs at about 0.2 to 0.3 opacity. Do not add more gradients.
- Gradients run navy to blue to cyan (`#1b1464` / `#2e3192`, `#3f6fe0`, `#1fb4e6`) and are for the headline accent and the primary button only.
- Logos come from `artwork/` (the web copies are `web/src/client/assets/logo*.svg`, the app's `presenter/assets/brand/`). Use the dark
  variant on dark backgrounds; the square logo for icons, the dmg, the installer and the QR badge.
- Fonts: Quicksand for headings, the system UI font for body text, mono for session codes.
- Marketing screenshots show a real macOS (or Windows) desktop with PowerPoint or Keynote and the audience's emoji floating over it;
  the app shots are rendered from the real app (`ci/render-scenes.sh`, `--snap`), never mocked up by hand. The scene source is
  `web/design/presentation.html`.

Where the tokens live: the site in `web/src/client/styles/plodo.css` (`:root` and the dark block), the app in
`presenter/crates/plodo-ui/src/theme.rs` (light tokens, and `Rgba::in_dark` for the dark ones) plus the glass tints in
`components/glass.rs`, `footer.rs`, `tabs.rs`. Change a colour in both places, or neither, and update this table.
