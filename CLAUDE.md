# plodo: notes for Claude (whole repository)

`presenter/` is the Rust tray app (see `presenter/CLAUDE.md`), `web/` is the Cloudflare Worker and the audience website (see
`docs/web/ARCHITECTURE.md`), `artwork/` is the source of the logos (keep it, never edit the originals), `docs/` the documentation.

**Status lives in GitHub issues only** (owner rule, 2026-12-28): what is open, unverified, chosen without the owner or waiting.
Do not add status files or status sections to the markdown files. An issue is a piece of work someone can finish and close: group
what is done in one go, add to an open issue before creating one, and do not keep records (what was seen or chosen) there.

## The repository is public
So are its issues and pull requests. Keep out of them: capacity figures and load tools, abuse thresholds beyond what the code
shows, open weaknesses and untested areas of the service, edge and spending settings, account state, cost and legal reasoning,
personal data and local paths. Keep those privately (`.strategy/`, git-ignored) and ask the owner when in doubt.

## Visual identity (CVI): Medium Blue on white; in dark a navy site and a grey glass app
The site and the presenter app look like one product, in light and in dark (owner decisions, 2026-12-26).

- **Light:** the base colour is **Medium Blue, `#0000cd`**, against white or near white. Headings on the site are a navy of the
  same hue (`#06064f`). Blue is for accents (links, buttons, ids, selection, the logo); surfaces stay white and near white.
- **Dark, site:** the page is a **deep navy of Medium Blue's own hue** (`#02022a`): darker, not paler, and easy on the eye.
- **Dark, app:** backgrounds, panels and glass are the **system's neutral greys, never navy** (owner, 2026-12-27: dark blue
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
- Think like an Apple designer: one idea per screen, generous space, the content is the decoration.
- **Grouped cards** (`components/list.rs`): rounded, hairlines between rows. Settings are rows (label left, control right);
  prose becomes a short link row or one footnote line.
- **Reactions on the presenter's screen** (owner, 2026-12-28; details in `docs/presenter/REACTIONS.md`): under load, sample
  the incoming reactions; never scale back how one looks (the edge glow is the owner's favourite part). A small session is
  never sampled, unless the presenter chose *Calm*. The presenter's one control is *Reactions on screen*: a segmented
  control, *Calm*, *Lively* or *Full* (the default). A choice among a few named levels is a segmented control, not a slider.
- **One primary button per screen**, accent blue. Secondary actions are tinted chips (`lightblue` fill, accent text) or plain
  accent text. The action that ends something is quiet red text at the bottom, never a filled button.
- **Controls live at the bottom**, under the content they act on. The connection
  status is a dot, never a coloured pill (see below).
- **Alerts and toasts** are one design (owner, 2026-12-28): an emoji that pops in like a reaction, a few words in body text,
  no box, and an edge glow. Red glow (`danger`) means something went wrong; otherwise the glow takes the emoji's colour.
  - **Alert: needs the presenter.** At the top of the screen, pushing the content down (never over it), with a glow at the
    left and right edges three times its height, and a quiet × to put it away. It stays until dismissed or until its cause
    is gone (a session that cannot be created or ended, has expired or was closed; a lost connection). One at a time.
  - **Toast: passes by itself.** In the footer, with a glow along the bottom edge; nothing to press, moves nothing. For the
    answer to a press (copied, thanks: 1.6 s) and for good news that comes by itself (connected again: 4 s).
  - Anything that may take the presenter a moment to notice is an alert, not a toast. No glow with reduced motion or
    transparency; the words stay. A change that no input caused asks to be animated (`tx.animated()`).
- **The connection dot** (footer): solid green when ready or connected, a grey ring while starting or connecting, a red ring
  with a reconnect button when offline or reconnecting. Shape as well as colour carries it; the words are its tooltip and
  accessible name, never a visible label.
- **The screen follows the moment**: before anyone reacts it is the invitation (large code and QR); during the talk the numbers
  lead and the invitation shrinks to a strip; after it, a recap.
- **Data**: the number is the hero. One blue: the peak at full strength, the other bars softened, nothing as a hairline stub.
  Bars take the free width; totals share one column; large counts are shortened (`plodo_core::format::format_count`). A warning
  must not move the numbers.
- **QR codes** are dark on white with a quiet zone in light and dark alike.

Where the tokens live: the site in `web/src/client/styles/plodo.css` (`:root` and the dark block), the app in
`presenter/crates/plodo-ui/src/theme.rs` (light tokens, and `Rgba::in_dark` for the dark ones) plus the glass tints in
`components/glass.rs` (window veil, popovers), `tabs.rs` and `button.rs` (the dark button). Change a colour in both places, or neither, and update this table.

## The local inner loop is sacred (firm owner rule, 2026-12-27)
Edit, check, repeat must stay as short and fast as possible. **CI is allowed to be slower; your machine is not.**
- Run only what covers the change, incrementally: `cargo test -p <crate>`, `cargo clippy -p <crate>`, one web test file.
- Never require a release build, a second architecture, packaging, signing or a full-suite run locally before a commit or a push.
  Those belong to CI. Do not add such a step to local hooks, scripts or these instructions.
- A new check goes where it costs the loop nothing: in seconds locally, or else in CI. If a local check gets slow, fix or move it.
- The one local hook (owner request): `.githooks/pre-push` builds the app on a Mac, incrementally and in debug, when a push changes
  it. Turn it on once per clone with `git config core.hooksPath .githooks`. Do not add tests or a release build to it.

## Quality controls: shift left (owner rule, 2026-12-27)
Find a problem at the earliest point that can find it: while thinking, then in the seconds-long local checks, then on the pull
request, and only last on `master`. This is about how you work and what you tell the owner, as much as about CI.

**Before you propose or claim something**
- Verify it in the code, the workflow, the settings or the vendor's documentation. Say what is measured, what is an estimate and
  what is untried. "Should work" is not a result.
- Ask of your own design what a reviewer would ask: what if a step fails halfway, is re-run, is approved late or in part, or two
  runs overlap? What does it cost the owner (time, approvals, macOS runners)? Say the drawbacks with the proposal, not later.
- For wording (site, store listings), start from why the thing exists and who reads it, not from what it does.

**Before you push** (all quick)
- The tests and clippy of the crates you changed, `cargo fmt`.
- Workflows and scripts: `SHELLCHECK_OPTS=--severity=error actionlint -ignore 'unexpected key "cache-mode"'`, `shellcheck --severity=warning presenter/ci/*.sh web/scripts/*.sh .githooks/*`,
  and `cd presenter && cargo test -p xtask` (it runs `ci/plan.sh` and checks the rules of `presenter.yml`).
- A change to how releases are built, signed or published: have an independent review (a fresh agent).

**After something was found late** (on `master`, by the owner, or by a review that a test could have replaced): fix it, then add the
check that would have caught it earlier: a test, a lint, a CI job, or a rule here.

**CI itself:** logic lives in scripts (`ci/plan.sh`, `ci/build-mac.sh`), not inline in workflow YAML, so it can be tested.
