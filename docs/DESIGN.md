# plodo: design (visual identity and layout)

The owner's rules for everything a person sees: the website, the presenter app, screenshots and the video. Read it before you
change a colour, a layout, a component or wording on screen.

## Wording (owner)
- **Website:** speak to people hosting a session and presenting to a live or remote audience. Cut what is obvious, what is
  repeated and what the visitor can already see. No slogans, rhetorical hooks or filler. Prefer cutting to rewording.
- **Store listings:** start from why plodo exists, connection with the audience, not from what it does. A bit inspirational,
  down to earth. The approved text is in `presenter/STORE-LISTING.md`.

Short paths: `components/…`, `theme.rs` and `fonts.rs` are under `presenter/crates/plodo-ui/src/`, `plodo-app/…` is under
`presenter/crates/`, and `ci/` is `presenter/ci/`.

## Visual identity (CVI): Medium Blue on white; in dark a navy site and a grey glass app
The site and the presenter app look like one product, in light and in dark (owner decisions).

- **Light:** the base colour is **Medium Blue, `#0000cd`**, against white or near white. Headings on the site are a navy of the
  same hue (`#06064f`). Blue is for accents (links, buttons, ids, selection, the logo); surfaces stay white and near white.
- **Dark, site:** the page is a **deep navy of Medium Blue's own hue** (`#02022a`): darker, not paler, and easy on the eye.
- **Dark, app:** backgrounds, panels and glass are the **system's neutral greys, never navy** (owner: dark blue
  panels are ruled out). Blue is only the accent.
  **Medium Blue is not a text colour in dark**: text is white
  or a light neutral blue, accents are a light tone (`#c3d3ff`).
- No purple, violet or pink in the chrome. The logo's own two blues (`#1b1464`, `#2e3192`, in `artwork/`) are a little more violet
  than Medium Blue; the logo is not recoloured (owner: not now), and the QR badge (`plodo-app/src/qr.rs`) keeps the logo's blues.

| Role | Light | Dark |
|---|---|---|
| Page / window | `#fbfcff` (site), `#fafafa` (app) | `#02022a` (site), `#1c1c1e` (app) |
| Panels | white glass, hairline `rgba(0,0,160,.1)` (site), white (app) | `rgba(255,255,255,.06)` glass (site), `#2c2c2e` (app) |
| Headings | `#06064f` (site; the app's `primary`), `#363636` (app text) | `#ffffff` (site), `#f5f5f7` (app) |
| Body text | `#3d4663` (site), `#4a4a4a` (app) | `#cfd6f5` (site), `#e5e5ea` (app) |
| Muted text | `#5a6480` (site), `#7a7a7a` (app; placeholders `#6e6e73`) | `#9aa3cf` (site), `#a1a1a6` (app) |
| Accent (links, ids, accent words) | `#0000cd` (site; the app's `secondary`) | `#c3d3ff` (site and app, both tokens) |
| Primary button | `#0000cd`, white text | white, text `#02022a` (site); `#3737d6`, white text (app) |
| Selected / hover tint (app) | `#e6efff` / `#d0defb`; selected tab white | `#1c305e` / `#2b4788`; selected tab `#636368` |
| Hairlines | `rgba(0,0,120,.1)` (site), `#dbdbdb` (app) | `rgba(255,255,255,.12)` (site), `#48484a` (app) |
| Good / bad | `#14b86b` / `#e5365f` (app: status dot `#22d56d`, words `#0c8a50` / `#d12a52`) | `#35d98a` / `#ff6b8b` |

Rules:
- Text meets WCAG AA in light and dark. Check a new pair before using it.
- Simple layouts (owner): backgrounds are almost flat. The site's aurora is two or three barely visible radials; there are no
  colour blobs behind sections. Do not add gradients: buttons, step numbers and the accent words of a heading are one colour.
- Pale tints in light (the app's selected and hover fills, the site's aurora) lean a little towards azure on purpose: a pale tint
  of pure `#0000cd` reads as lavender.
- In the app's light appearance, surfaces, text, borders and bars are neutral (white and greys) and blue is only the accent. In
  its dark appearance they are neutral greys too. Colour variety comes from the emoji.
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
- Think like an Apple designer: one idea per screen, generous space, the content is the decoration. Use native, system-like
  controls, not custom ones (owner: no custom slider).
- **Grouped cards** (`components/list.rs`): rounded, hairlines between rows. Settings are rows (label left, control right);
  prose becomes a short link row or one footnote line.
- **Reactions on the presenter's screen** (owner): the presenter's one control is *Reactions on screen*, a
  segmented control, *Calm*, *Lively* or *Full* (the default). A choice among a few named levels is a segmented control, not a
  slider. How reactions are sampled under load: `presenter/REACTIONS.md`.
- **One primary button per screen**, accent blue. Secondary actions are tinted chips (`lightblue` fill, accent text) or plain
  accent text. The action that ends something is quiet red text at the bottom, never a filled button.
- **A screen's main button is in view without scrolling** (owner): keep the content short enough; no bar or band that
  cuts it off. A screen too short for the window gets the whole window drawn smaller. Nothing moves when a line comes or
  goes: keep its place.
- **Controls live at the bottom**, under the content they act on. The connection
  status is a dot, never a coloured pill (see below).
- **Alerts and toasts** are one design (owner): an emoji that pops in like a reaction, a few words in body text,
  no box, and an edge glow. Red glow (`danger`) means something went wrong; otherwise the glow takes the emoji's colour,
  except the update alert, whose glow is the neutral blue `secondary` (owner). An alert may offer one action, as plain `secondary`
  text before the ×; the update alert is not shown during a session or beside another alert.
  - **Alert: needs the presenter.** At the top of the screen, pushing the content down (never over it), with a glow at the
    left and right edges three times its height, and a quiet × to put it away. It stays until dismissed or until its cause
    is gone (a session that cannot be created, has expired, was closed or cannot be brought back; a connection that was lost or
    never came up; a part of the app that could not be restarted). A loss that mends itself within a few seconds is not said.
    One at a time.
  - **Toast: passes by itself.** In the footer, with a glow along the bottom edge; nothing to press, moves nothing. For the
    answer to a press (copied, thanks: 1.6 s), for good news that comes by itself (connected again: 4 s) and for a wait that
    needs no action (a session that is slow to start).
  - Anything that may take the presenter a moment to notice is an alert, not a toast. No glow with reduced motion or
    transparency; the words stay. A change that no input caused asks to be animated (`tx.animated()`).
- **Trouble is silent when it mends itself** (owner): show the result at once and let the network catch up; say something only
  when the person needs to know or act, warmly and without blame. The site says it the same way: one emoji, a few words, no box.
- **The connection dot** (footer): solid green when ready or connected, a grey ring while starting or connecting, a red ring
  with a reconnect button when offline or reconnecting. Shape as well as colour carries it; the words are its tooltip and
  accessible name, never a visible label. A lost connection shows only after ten
  seconds: a blip changes nothing on screen (owner).
- **The screen follows the moment**: before anyone reacts it is the invitation (large code and QR); during the talk the numbers
  lead and the invitation shrinks to a strip; after it, a recap.
- **Motion answers and connects** (presenter app): a control answers the pointer and the press, screens and tabs move
  into each other, and during a talk a new vote rolls the number, hops the face and grows its bar. Springs, short, and
  nothing moves under reduced motion. At rest the window is still, save the logo's glint and the recap's copy button.
- **The recap is a moment, not a task** (owner): the title *Take a bow*, one 4:5 card to keep, and *Done* as the only
  button. The card is navy in light and dark, and signed bottom right with the logo's dark variant. A copy icon on its corner copies it as a 1080 × 1350 picture with its
  rounded corners, and asks to be seen every few seconds. Under the pointer the card leans in 3D with a broad reflection,
  which are not part of the picture.
- **Data**: the number is the hero. One blue: the peak at full strength, the other bars softened, nothing as a hairline stub.
  Bars take the free width; totals share one column; large counts are shortened (`plodo_core::format::format_count`). A warning
  must not move the numbers.
- **QR codes** are dark on white with a quiet zone in light and dark alike.

Where the tokens live: the site in `web/src/client/styles/plodo.css` (`:root` and the dark block), the app in
`presenter/crates/plodo-ui/src/theme.rs` (light tokens, and `Rgba::in_dark` for the dark ones) plus the glass tints in
`components/glass.rs` (window veil, popovers), `tabs.rs` and `button.rs` (the dark button). Change a colour in both places, or neither, and update this table.
- **Sharing the join code** (owner). Before the first reaction: the code, large, with *Show on screen*, *Copy link* and
  *Copy QR*. After it, the strip has one copy button in two halves (*Link*, *QR*) and *Show* / *Hide* with a QR code icon,
  filled while the code is on screen. No thumbnail too small to scan.
- **The code on screen** (owner): a floating card, not a system window: no title bar or frame, rounded corners, a shadow,
  above the slides, dragged by any part, resized, closed with its own ×. White in light and dark, so that a phone reads it,
  with a faint reflection now and then (none with Reduce Motion). The QR code is the branded one everywhere, as copied.
