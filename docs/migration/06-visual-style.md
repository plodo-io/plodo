# 06 — Visual style of `presenter-app` (for a non-web Rust GPU UI port)

> **Errata (2026-12-19; see `00-migration-plan.md` §9.1 "Disagreements with 06"; body below left as written).**
> 1. §3.2 converts `rem` with a 16 px root. Bulma applies `$body-size` to `html` and `plodo.scss:73` sets it to `11pt`, so 1rem = 14.667 px. Every px value in this document derived from `rem` should be multiplied by 0.917 (e.g. "Welcome to plodo" ≈ 29 px, not 32; the "Start session" button measures ≈49 px high in `start-session.png`, matching 14.667). To be confirmed by measurement in spike S6.
> 2. §6.3 describes the switch as a 4 px-radius track with a square thumb; `playing-session.png` shows a fully rounded track and round thumb (Buefy's `rounded` default). The screenshot wins.
> 3. §6.5 card radius 4 px is unconfirmed; the screenshot shows near-square corners.
> 4. §10 "Window size … not resizable by code" contradicts §4.3 ("Not `resizable: false`, so the user can resize"); §4.3 is right. Content size is 382×674 on Windows (framed) and 400×715 on macOS (hidden title bar).
> 5. §3.1: the session id's `monospace` resolves to a Courier-style face on Windows (see `playing-session.png`); the port bundles Courier Prime.
> 6. §6.5 / §9.2: the sparkline plots the **rate** (`changeRate`), every second animation-frame sample of the last 60 s, not 60 points and not the cumulative count.

Scope: `presenter-app/` (Electron 8 + Vue 2 + Bulma 0.7.5 + Buefy 0.8.17). Read-only source review. Citations are `file:line` relative to `/home/lars/Repos/plodo/`.

Pixel-faithful reproduction needs three things that are not in the CSS and must be treated as requirements: (1) the **window is 400×715 px**, not responsive; (2) text uses **Quicksand**, loaded from Google Fonts at runtime with only weights 400 and 700 (`presenter-app/src/assets/scss/plodo.scss:7`); (3) the **celebration overlay is a transparent, always-on-top, click-through full-screen canvas** driven by Two.js physics (not CSS animation).

---

## 0. Version facts that change the port

| Item | Value | Source |
|---|---|---|
| Bulma actually resolved | **0.7.5** (not 0.8). Buefy 0.8.17 pins `bulma "0.7.5"`. | `presenter-app/yarn.lock` (`buefy@^0.8.17` → `bulma "0.7.5"`, `bulma@0.7.5`) |
| Buefy | 0.8.17 | `presenter-app/package.json:33` |
| Font Awesome | 5 (`@fortawesome/*` ^5.13.0) | `presenter-app/package.json:29-30` |
| Electron | 8.2.5 | `presenter-app/package.json:59` |
| Two.js (celebration) | 0.7.0-stable.1 | `presenter-app/package.json:44` |
| Bulma defaults below | Taken from the **0.7.5 tarball** that the lockfile resolves to (`bulma/sass/utilities/initial-variables.sass`, `derived-variables.sass`, component `.sass` files). Where the task asked for "0.8 defaults", this is the version actually compiled. |

Note: Bulma 0.7.5's `$yellow` is `hsl(48,100%,67%)` = `#ffdd57` and `$cyan` is `hsl(204,86%,53%)` = `#3298dc`. The live site's CSS contains exactly these hexes (see §12), so the site and the app share the same Bulma 0.7.5 base.

---

## 1. Global styling entry points

- **`presenter-app/src/main.js:52`** imports `@/assets/scss/plodo.scss` after the icon library is registered (`main.js:34-50`). Buefy is installed with `defaultIconComponent: "vue-fontawesome"`, `defaultIconPack: "fas"` (`main.js:60-63`).
- **`presenter-app/src/assets/scss/plodo.scss`** is the single theme file. Import order: Bulma utilities (line 3), twemoji classes (line 4), Google Fonts (line 5), overrides (lines 7–78), then `~bulma` (line 79) and `~buefy/src/scss/buefy` (line 80). **Overrides must precede the Bulma import** to take effect. Every value below marked *override* is set in this file.
- **Global CSS** in `plodo.scss`: `.justify-content-center { justify-content: center; }` (lines 75–77). Nothing else is global apart from Bulma/Buefy/twemoji.
- **`public/index.html`**: `<title>plodo</title>` (line 8), favicon `favicon.ico` (line 7), `<noscript>` text (line 12). No inline styles.

---

## 2. Colour palette

### 2.1 Brand palette (overrides)

Defined at `presenter-app/src/assets/scss/plodo.scss:11-35`.

| Role name | Sass var | Hex | Where used |
|---|---|---|---|
| Primary (deep indigo) | `$primary` | **#1B1464** (`:11`) | Switch "on" track (Buefy `$switch-active-background-color: $primary`), card shadow tint (`:70`), Bulma `.has-text-primary` (reconnect icon, `SessionHealth.vue:8`), session ID monospace text is `has-text-secondary` (not primary) |
| Secondary (royal indigo) | `$secondary` | **#2E3192** (`:14`) | Headings (`has-text-secondary`, `Setup` h1 `SetupScreen.vue:12`), active tab text and underline (`$link`), End-session pill (`.button.is-secondary.is-rounded`, `PlayingSession.vue:68`), outlined "Open issue" (`SettingsScreen.vue:30`), sparkline gradient start (`SmileyCounter.vue:42`), select arrow `$input-arrow: $link`, focus border `$link-focus-border` (`:62`) |
| Danger | `$danger` | **#F02B5C** (`:17`) | Trend-down arrow `has-text-danger` (`SmileyCounter.vue:22`); heart emoji is Twemoji's own red |
| Success | `$success` | **#22D56D** (`:20`) | "Start session" button `is-success is-rounded is-large` (`SetupScreen.vue:16`); "Connected"/"Ready" tags `is-success` (`SessionHealth.vue:5,17`); trend-up arrow (`SmileyCounter.vue:22`) |
| Highlight | `$highlight` | **#97F2F1** (`:23`) | Declared, in `$colors` map (`:45`); not used directly in any template or style in presenter-app |
| Light blue | `$lightblue` | `lighten(#1B1464, 70%)` ≈ **#E5E3F9** (`:26`) | Declared, in `$colors` map; not used directly in presenter templates |
| Light blue darker | `$lightblue-darker` | `lighten(#1B1464, 65%)` ≈ **#D1CEF5** (`:29`) | "?" icon colour on unselected voting slot: `has-text-lightblue-darker` (`VotingConfigurator.vue:23`) |
| White | `$white` | **#FFF** (`:32`) | Card background, `$card-…` |
| Black | `$black` | **#000** (`:33`) | Declared; Bulma's `$black` is overridden to #000 in this file (Bulma default #0a0a0a) |

Hex values for `$lightblue` and `$lightblue-darker` were derived from Sass `lighten` (HSL lightness +70 / +65 points) and match `#e5e4fa` / `#d2cef5` counts in the live site CSS. Treat as ±1 per channel.

### 2.2 Bulma 0.7.5 neutral / semantic defaults that presenter-app inherits

From the Bulma 0.7.5 tarball, `sass/utilities/initial-variables.sass` (lines 1–20). Hex is the HSL converted to sRGB, confirmed where the live site CSS repeats it.

| Bulma var | HSL (source) | Hex | Used in presenter-app for |
|---|---|---|---|
| `$black` (overridden) | — | #000 | — |
| `$black-bis` | `hsl(0,0%,7%)` | #121212 | not used |
| `$black-ter` | `hsl(0,0%,14%)` | #242424 | not used |
| `$grey-darker` | `hsl(0,0%,21%)` | **#363636** | Titles (`$title-color`), input text (`$input-color`), button text (`$button-color`), hover/active text |
| `$grey-dark` | `hsl(0,0%,29%)` | **#4A4A4A** | Body text `$text`, subtitle (`$subtitle-color`), "Session ID" label in reference only |
| `$grey` | `hsl(0,0%,48%)` | **#7A7A7A** | `$text-light`, footer links `has-text-grey` (`SetupScreen.vue:27`, `PlayingSession.vue:26`) |
| `$grey-light` | `hsl(0,0%,71%)` | **#B5B5B5** | Switch "off" track (`_switch.scss`), `has-text-grey-light` footnote (`SetupScreen.vue:25`), hover border `$input-hover-border-color` |
| `$grey-lighter` | `hsl(0,0%,86%)` | **#DBDBDB** | Default control border `$border` / `$button-border-color`, `has-background-grey-lighter` on reconnect tag (`SessionHealth.vue:8`) |
| `$white-ter` | `hsl(0,0%,96%)` | **#F5F5F5** | `$background` (= `$white-ter`), `has-background-white-ter` on footer (`MainLayout.vue:7`), tag background, switch thumb (`$background`) |
| `$white-bis` | `hsl(0,0%,98%)` | **#FAFAFA** | App root background `#app { background-color: $white-bis }` (`MainLayout.vue:39`); footer background default |
| `$white` | `hsl(0,0%,100%)` | #FFF | — |
| `$turquoise` → `$primary` | `hsl(171,100%,41%)` | #00D1B2 | **overridden** → #1B1464 |
| `$cyan` → `$info` | `hsl(204,86%,53%)` | #3298DC | not used (no `is-info` in presenter) |
| `$green` → `$success` | `hsl(141,71%,48%)` | #23D160 | **overridden** → #22D56D |
| `$yellow` → `$warning` | `hsl(48,100%,67%)` | #FFDD57 | not used |
| `$red` → `$danger` | `hsl(348,100%,61%)` | #FF3860 | **overridden** → #F02B5C |

Bulma derived names: `$text` = `$grey-dark`, `$text-strong` = `$grey-darker`, `$border` = `$grey-lighter`, `$border-hover` = `$grey-light`, `$link` = `$blue` (**overridden** to `$secondary`, `plodo.scss:55`), `$link-hover` = `$grey-darker`, `$link-hover-border` = `$grey-light`, `$link-focus` = `$grey-darker`, `$link-active` = `$grey-darker`, `$link-active-border` = `$grey-dark` (all `derived-variables.sass`).

### 2.3 Other colours in the components

| Value | Where | Notes |
|---|---|---|
| `#2E3192` → `#FFF` | `SmileyCounter.vue:42` | Trend gradient, `:gradient="['#2E3192', '#FFF']"` |
| `rgba(27,20,100,…)` | `plodo.scss:70` | Card shadow (see §5) |
| Two.js emoji sprites | `CelebrationScreen.vue:75` | No colour; 72×72 PNG from Twemoji |
| `#603cba`, `#ff253a` | live site `<link rel="mask-icon" color="#603cba">` (`plodo.io/index.html`) and site CSS | Site-only; not in presenter-app. `#ff253a` usage in site CSS not traced |

No hex colour appears in any `.vue` file under `presenter-app/src`. Every colour is a Bulma/brand variable or a Bulma helper class (`has-text-*`, `has-background-*`, `is-*`).

---

## 3. Typography

### 3.1 Family

- `$family-sans-serif: "Quicksand", sans-serif;` and `$family-primary: $family-sans-serif;` (`plodo.scss:7-8`).
- Font loaded: `@import url('https://fonts.googleapis.com/css?family=Quicksand:400,700');` (`plodo.scss:5`). **Only weights 400 and 700 are requested.** Bulma's `$title-weight` is 600 (`title.sass:4`) and `$content-heading-weight` is 600; browsers will map 600 to 700 because no 600 face is loaded. The live site CSS shows `font-weight:600` ×56 on top of the same family, so the site renders the same way. **For a port, use Quicksand Bold for 600.** Quicksand is a Google Fonts family (OFL) that must be bundled; the app needs it offline.
- Fallback stack: `Quicksand, sans-serif` (site CSS also shows `Quicksand,sans-serif!important`).
- `$family-monospace: monospace` (Bulma default, `initial-variables.sass`). Used by `.is-family-monospace` on the session-ID tag (`TabMenu.vue:10`) and the session-ID button (`PlayingSession.vue:14`). **No specific mono font is named.** The screenshots show a Courier-like/IBM-like bold mono; the exact face is not defined in the app and renders with the OS `monospace` default.
- `$render-mode: optimizeLegibility` (Bulma default).

### 3.2 Sizes (Bulma 0.7.5, not overridden here unless stated)

Base: `$body-size: 11pt;` (**override**, `plodo.scss:73`) = 14.67 px. Bulma's `$size-*` are `rem`-based (root = 16 px in Electron).

| Token | Value | px (root 16) | Used by |
|---|---|---|---|
| `$size-1` | 3rem | 48 | — |
| `$size-2` | 2.5rem | 40 | — |
| `$size-3` | 2rem | 32 | `.title.is-3` "Welcome to plodo" (`SetupScreen.vue:12`) |
| `$size-4` | 1.5rem | 24 | `.button.is-large` font (see §6) |
| `$size-5` | 1.25rem | 20 | `.subtitle` default (`title.sass:13`); `.title.is-5` section headings (`SettingsScreen.vue:3,19,37`); `.button.is-large` font |
| `$size-6` | 1rem | 16 | `$size-normal`; `.title` at 1.5 em rendering; `.button` default font |
| `$size-7` | 0.75rem | 12 | `$size-small`; `.is-size-7` footnote (`SetupScreen.vue:26`); `.tag` default font; `.is-small` icon box |
| custom | 0.7rem | 11.2 | `.session-tag` (`TabMenu.vue:36`), `.subtitle-unit` (`/m` in counter, `SmileyCounter.vue:135`) |

Weights: `$weight-normal` 400, `$weight-semibold` 600 (→700 per above), `$weight-bold` 700.

Heading colours: `$title-color` = `$grey-darker` #363636; `$subtitle-color` = `$grey-dark` #4A4A4A (`title.sass:1,11`). `$title-line-height` 1.125; `$subtitle-line-height` 1.25.

Line heights: body/`.control` 1.5 (`$control-line-height`).

### 3.3 Text styles in components

| Element | Classes | Style | Source |
|---|---|---|---|
| Tab label | `<span>` inside `<a>` | inherits body, `$tabs-link-color` #4A4A4A; active = #2E3192 | `TabMenu.vue:4-19`, `tabs.sass:4,7` |
| Setup title | `title has-text-secondary is-3` | 32 px, 600 (→700), #2E3192, padding 1rem top/bottom | `SetupScreen.vue:12`, scoped `:65-68` |
| Setup subtitle | `subtitle` | 20 px, 400, #4A4A4A | `SetupScreen.vue:13` |
| Settings section title | `title is-5` | 20 px, 600, #363636 | `SettingsScreen.vue:3,19,37` |
| Settings sub-title | `title is-6` | 16 px, 600 | `SettingsScreen.vue:40` |
| Session ID label | `has-text-secondary has-text-weight-bold` | body size, 700, #2E3192 | `PlayingSession.vue:8` |
| Session ID value | `button is-family-monospace has-text-secondary has-text-weight-bold` | mono, bold, #2E3192 | `PlayingSession.vue:14` |
| Counter label | `heading` | Bulma `.heading` (small uppercase grey label in screenshots) | `SmileyCounter.vue:14,29` |
| Counter value | `title` | 2rem 600 #363636 (`title.sass` / `.title` default size = `$title-size`) | `SmileyCounter.vue:17,32` |
| Unit `/m` | `subtitle-unit` | 0.7rem | `SmileyCounter.vue:23,134-136` |
| Footnote | `content is-size-7 has-text-grey-light` | 12 px, #B5B5B5; links `has-text-grey` #7A7A7A | `SetupScreen.vue:25-29` |
| Footer logo | `img width=50px` | 50 px wide, logo.png | `MainLayout.vue:11` |
| Ready/Connected | `tag is-success` | 12 px, text `$success-invert` (findColorInvert of #22D56D — Bulma picks black or white by contrast) | `SessionHealth.vue:5,17` |
| Session tag | `tag is-family-monospace session-tag` | 11.2 px, mono, bg #F5F5F5, text #4A4A4A | `TabMenu.vue:10,34-37` |

Note: `.heading`, `.title` size and letter-spacing are Bulma class defaults; the exact `.heading` rule (uppercase, 11–12 px, `#7A7A7A`-ish) was not verified against the tarball in this pass. The screenshots show small uppercase grey labels ("RATE", "TOTAL") — treat that as the visual target.

---

## 4. Spacing and layout scale

### 4.1 Overrides (`plodo.scss:64-73`)

| Var | Override | Bulma 0.7.5 default | Source |
|---|---|---|---|
| `$block-spacing` | **1rem** (16 px) | 1.5rem | `plodo.scss:65` |
| `$section-padding` | **1rem 1rem** | 3rem 1.5rem | `plodo.scss:66` |
| `$card-content-padding` | **1rem** | 1.5rem | `plodo.scss:67` |
| `$hr-margin` | **1rem 0** | 1.5rem 0 | `plodo.scss:68` |
| `$body-overflow-y` | auto | — | `plodo.scss:72` |
| `$body-size` | 11pt | 1rem | `plodo.scss:73` |

Derived: `$level-item-spacing = $block-spacing / 2` = **0.5 rem (8 px)** (Bulma default 0.75 rem). `.level` items use this as margin.

### 4.2 Component spacing (scoped styles)

| Element | Value | Source |
|---|---|---|
| App root `#app` | `display:flex; min-height:100vh; flex-direction:column; background-color:$white-bis` | `MainLayout.vue:35-40` |
| Main section | `flex: 1 1 auto; overflow-y:auto; height:0` (scrolls) | `MainLayout.vue:42-46` |
| Footer | `padding: 0.5rem 1rem` (Bulma default `3rem 1.5rem 6rem`) | `MainLayout.vue:48-50` |
| Tabs bar | `padding-top: 1rem; -webkit-app-region: drag` | `TabMenu.vue:39-42` |
| Session tag | `margin-left: 0.5em` | `TabMenu.vue:34-37` |
| Setup title | `padding-top/bottom: 1rem` | `SetupScreen.vue:65-68` |
| Counter card gap | `.card + .card { margin-top: 0.8rem }` (12.8 px) | `SmileyCounter.vue:138-140` |
| Counter block | `.smiley { padding-right: 1rem }` | `SmileyCounter.vue:147-149` |
| Trend chart | `.trend { margin-left: -1rem; position:relative }` | `SmileyCounter.vue:142-145` |
| Connect tag | `cursor: pointer` | `SessionHealth.vue:37-40` |
| Logo | 50 px width | `MainLayout.vue:11` |

Hairline: `<hr />` uses Bulma `hr` = `height: 2px; background-color: $background (#F5F5F5); margin: $hr-margin (1rem 0)`. Bulma 0.7.5 `hr` defaults verified in `sass/elements/...`: `$hr-background-color: $background; $hr-height: 2px; $hr-margin: 1.5rem 0` (generic.sass:21–23). Override changes margin to 1rem 0.

### 4.3 Window and grid

- **Main window**: `width 400, height 715`, `maximizable: false`, `frame: true`, `titleBarStyle: "hidden"`, `setMenu(null)`, title "Welcome" (`presenter-app/src/windows/MainAppWindow.js:64-80`). Hide-on-close (`:89-95`). Not `resizable: false`, so the user can resize; the layout is fluid in height only.
- **Positioning**: macOS: tray-centre with `y + 4`; Windows: tray-bottom-centre; other: screen centre (`MainAppWindow.js:46-62`).
- **Celebration window**: created at the celebration display's `bounds` and `size`; `frame:false`, `transparent:true`, `alwaysOnTop:true`, `focusable:false`, `setIgnoreMouseEvents(true)`, level `screen-saver` (`CelebrationWindow.js:14-41`). Recreated on screen change (`:68-71`).
- **Layout grid**: no CSS grid. Bulma `.level` (flex row, `is-mobile` keeps row on small widths) with `level-left` / `level-right` gutters (`PlayingSession.vue:3-34`). `.buttons.is-centered` for the voting buttons (`VotingConfigurator.vue:2`). `.container.has-text-centered` for setup (`SetupScreen.vue:11`). No column grid.

---

## 5. Radii, shadows, borders

| Token | Value | Source |
|---|---|---|
| `$radius-small` | 2 px | Bulma 0.7.5 `initial-variables.sass` (site CSS shows `border-radius:2px` ×64) |
| `$radius` | **4 px** (not overridden) | `initial-variables.sass`; site CSS `border-radius:4px` ×100 |
| `$radius-large` | 6 px | Bulma default |
| `$radius-rounded` | 290486 px (pill) | Bulma default; used by `.is-rounded` buttons and Buefy switch dots |
| `$card-shadow` | **override**: `0 0.5em 1em -0.125em rgba(27,20,100,0.1), 0 0 0 1px rgba(27,20,100,0.02)` | `plodo.scss:70` (Bulma default: `0 2px 3px rgba(10,10,10,.1), 0 0 0 1px rgba(10,10,10,.1)`, `card.sass:3`) |
| `$control-height` | 2.25 em | Bulma 0.7.5 `utilities/controls.sass:6` |
| `$control-border-width` | **1 px** | `controls.sass:4` |
| `$control-padding-vertical` | `calc(0.375em - 1px)` | `controls.sass:9` |
| `$control-padding-horizontal` | `calc(0.625em - 1px)` | `controls.sass:10` |
| Input focus ring | `0 0 0 0.125em rgba($link, 0.25)` → rgba(46,49,146,0.25) | `form/shared.sass:13-14`, `button.sass:16-17` |
| Button focus ring | same | `button.sass:16-17` |
| Dropdown menu shadow | `0 2px 3px rgba(10,10,10,.1), 0 0 0 1px rgba(10,10,10,.1)` | `components/dropdown.sass:9` |
| Switch focus glow | `0 0 0.5em rgba($switch-active-background-color, 0.8)` → rgba(27,20,100,0.8) | `_switch.scss:71` |

Borders: default control border `1px solid #DBDBDB`; active tab underline `1px solid #2E3192` (`tabs.sass`, `$tabs-border-bottom-width: 1px`, `$tabs-link-active-border-bottom-color: $link`). Session ID button group and voting slots use the default 1 px `$border` (#DBDBDB), hover → `#B5B5B5`, focus/active → `#2E3192` / `#4A4A4A`.

---

## 6. Components

### 6.1 Buttons (Bulma 0.7.5 + presenter's `$colors` map)

Defaults (`elements/button.sass`, `$button-*` lines 1–33):

| State | Background | Border | Text | Other |
|---|---|---|---|---|
| Default | #FFF | 1px #DBDBDB | #363636 (`$button-color: $grey-darker`) | radius 4 px; padding `calc(0.375em - 1px) 0.75em`; height `2.25em` |
| Hover | (unchanged) | #B5B5B5 | #363636 | — |
| Focus | (unchanged) | **#2E3192** (overridden `$link-focus-border`) | #363636 | ring `0 0 0 0.125em rgba(46,49,146,0.25)` |
| Active | (unchanged) | #4A4A4A | #363636 | — |
| Disabled | #FFF | #DBDBDB | opacity 0.5 | `box-shadow: none` (`$button-disabled-opacity: 0.5`) |
| `.is-small` | — | — | font 0.75rem | |
| `.is-medium` | — | — | font 1rem | |
| `.is-large` | — | — | font 1.25rem; `:before` icon size 1.5em (in button groups) | |
| `.is-rounded` | — | — | padding `1em` horizontal | radius pill (290486 px) |
| `.is-success` (colour) | #22D56D | same | `$success-invert` (findColorInvert; Bulma picks black or white by contrast — not verified for this hex) | used by "Start session" |
| `.is-secondary` (colour, from `$colors`) | #2E3192 | #2E3192 | invert of #2E3192 (white) | `End session` (`PlayingSession.vue:68`) |
| `.is-secondary.is-outlined` | transparent (Bulma outlined: bg white) | #2E3192 | #2E3192 | `Open issue` (`SettingsScreen.vue:30`) |

Button usages:

- **Voting-slot buttons** `button is-outline is-large` (`VotingConfigurator.vue:7,19,38`). **Bug**: Bulma's class is `is-outlined` (verified at `button.sass:160`). `is-outline` is a no-op, so the slots render as plain white buttons, which is what the screenshots show. A Rust port should reproduce the **no-op** look (white bg, grey border), not the outlined variant.
- **Start session**: `button is-success is-rounded is-large` with `is-small` play icon (`SetupScreen.vue:15-22`). Disabled when no options chosen (`:17`). Visual: 1.25 rem text, pill, #22D56D, icon left.
- **End session**: `button is-secondary is-rounded` with `sign-out-alt` icon (`PlayingSession.vue:68-71`). Visual: indigo pill.
- **Session ID group**: `buttons has-addons` with three buttons: ID (monospace, bold, #2E3192), copy (`has-text-secondary`), open-in-browser (`has-text-grey`) (`PlayingSession.vue:12-31`). Adjacent buttons share borders (Bulma `has-addons`).
- **Reset** (`undo` icon, `has-text-secondary`) in the voting row (`VotingConfigurator.vue:45-56`).
- **Settings "Open issue"**: `button is-secondary is-outlined` + external-link icon (`SettingsScreen.vue:30-33`).
- **Dropdown trigger**: `<button class="button is-outline is-large">` with `question` icon (`VotingConfigurator.vue:17-25`).
- **Add option (+)**: `button is-large is-outline` with `icon="fa fa-plus"` attribute that is not a valid Buefy prop, so no icon renders (`VotingConfigurator.vue:36-44`). The screenshot shows no "+" button; `addingAllowed` is never set by the parent, so it's dead UI.

### 6.2 Dropdown (`b-dropdown` and `.select`)

- **Voting dropdown** (`b-dropdown` in `VotingConfigurator.vue:12-34`). Bulma 0.7.5 `dropdown` values (`components/dropdown.sass:1-18`):
  - Menu: min-width 12rem; background #FFF; padding `0.5rem 0`; radius 4 px; shadow `0 2px 3px rgba(10,10,10,.1), 0 0 0 1px rgba(10,10,10,.1)`; z 20; offset 4 px.
  - Item: text `$grey-dark` #4A4A4A; hover bg `$background` #F5F5F5, text `$black`; active bg `$link` (#2E3192), text white. Divider `$border`.
  - Buefy `_dropdown.scss:2`: overlay background `rgba(0,0,0,0.86)` on mobile breakpoint (`$dropdown-background-color`), disabled opacity 0.5.
  - Screenshot `artwork` (see §11, `screenshot-setup.png`): the emoji menu appears as a tall white card with the 6 items stacked and the hovered one with grey #F5F5F5 background.
- **Screen selector** (`ScreenSelectionDropdown.vue:4-13`) is a **`b-select`** wrapped in `.select`, `size` prop optional, `placeholder="Select screen"`. Bulma `.select` (`form/select.sass`): height 2.25 em, border 1 px #DBDBDB, radius 4 px, arrow colour `$input-arrow: $link` = #2E3192 (`form/shared.sass:21`), hover border `#B5B5B5`, focus border `#2E3192` + ring `0 0 0 0.125em rgba(46,49,146,.25)`. Text `$input-color` #363636. Option labels: `Primary (WxH)` and `External N: (WxH)` (`ScreenSelectionDropdown.vue:5-12`).

### 6.3 Switch (`b-switch`, Buefy 0.8.17 `_switch.scss`)

- Used once: "Show celebration" (`PlayingSession.vue:59-63`), `size="is-small"`.
- Track width `2.75em` (`:1-2`), padding `0.2em` (`:3`), height `width/2 + padding` = 1.575 em (`:27`), radius `$radius` 4 px (`:30`), track bg off = `$grey-light` #B5B5B5 (`:29`), on = `$primary` #1B1464 (`:5,50`).
- Thumb: bg `$background` (#F5F5F5), square `(width-2·padding)/2` = 1.175 em, radius 4 px (`:35-38`).
- Transition: `background $speed-slow $easing, box-shadow $speed-slow $easing` (`:31`) and thumb `transform $speed-slow $easing` (`:40`). `$easing` = `ease-out` (Bulma `initial-variables.sass`). **`$speed-slow` is not defined in Bulma 0.7.5 (`$speed: 86ms`) and was not found in buefy's `utils`/`variables`, so its value was not verified in this pass.** Measure from a running Buefy build before fixing the port's duration.
- Focus: `box-shadow: 0 0 0.5em rgba(27,20,100,0.8)` (`:71`).
- Screenshot (`playing-session.png`): on-state is a dark-indigo track with a light thumb on the right; off-state (in `screenshot-session.png`) is grey track with a light thumb on the left.

### 6.4 Tabs (`.tabs.is-centered`, `TabMenu.vue:2-21`)

Bulma 0.7.5 `components/tabs.sass:1-9`:
- Container: `border-bottom: 1px solid #DBDBDB`.
- Link: text `$tabs-link-color` #4A4A4A; padding `0.5em 1em`; hover text `$text-strong` #363636, border-bottom `$text-strong`.
- Active (`router-link` `active-class="is-active"`): text `$link` #2E3192; border-bottom `$link` #2E3192.
- `is-centered`: `justify-content: center`.
- Icons: `b-icon` `size="is-small"` before label: `bullhorn` (Session), `cog` (Settings). Session tab shows an optional monospace session tag (`TabMenu.vue:8-11`).

### 6.5 Cards and counters (`SmileyCounter.vue`)

- `div.card` (Bulma `card`): background #FFF; shadow overridden (see §5); radius 4 px; `.card-content` padding 1rem; `margin-top: 0.8rem` between cards.
- Layout (`:4-51`): `.level.is-mobile` with three `level-item`s: emoji (`twemoji` `twa-3x`, §8), "Rate" block (heading + value + trend arrow + `/m` unit), "Total" block; `level-right` holds the sparkline.
- Sparkline: `trend` component (`vuetrend`), `data` = 60 samples, `gradient ['#2E3192', '#FFF']` left→right (`gradient-direction="right"`), `smooth`, `radius 100`, `width 150`, `stroke-width 2` (`:40-48`). Visually a 2 px line from #2E3192 fading to white toward the left.
- Trend arrow: `angle-up` `has-text-success` (#22D56D) or `angle-down` `has-text-danger` (#F02B5C), size is-small (`:18-23`).
- Number formatting (`:80-86`): `>999` → `x.xxK`; `>9999` → `x.xK`; `>999999` → `x.xxM`. **Bug**: the branches are ordered so the `K` branch (`>999`) matches first and the `>9999` and `>999999` branches are unreachable; the `M` branch divides by 10 000. A port should decide the intended formatting; the screenshots show plain integers ("25", "14").

### 6.6 Connection tags (`SessionHealth.vue`)

- Connected: `tags has-addons` → `tag is-success` "Connected" + `tag has-background-grey-lighter has-text-primary connectBtn` with `undo` icon (click = reconnect). `SessionHealth.vue:3-14`.
- Not connected: single `tag is-success` "Ready" (`:15-19`). The `Connecting...` branch is unreachable because the inner ternary sits under the same `v-if`.
- Visually: green pill tags, #DBDBDB grey reconnect cell with indigo icon (screenshot `playing-session.png` bottom right).

### 6.7 Voting configurator (`VotingConfigurator.vue`)

Option list (emoji IDs, `:73-82`): 😀 Smile, 😡 Pouting, ❤️ Love, 👍 Like, 👎 Dislike, ☕️ Coffee, 💩 Poo, 🦅 Eagle. Max 3 slots (`SetupScreen.vue:14`). Unset slot = `?` in dropdown trigger; set slot = Twemoji. Reset button appears once any slot is set.

### 6.8 Celebration settings and About text (`SettingsScreen.vue`)

- Three `title is-5` headings (20 px). `level` rows for "Celebration screen" (tv icon + dropdown), "Open issue" button. Body text is default Bulma `.content` paragraphs (`SettingsScreen.vue:18-50`). Inline Twemoji 💪, ⭐, ❤ (`:22,48`).

### 6.9 Footer (`MainLayout.vue:7-20`)

`footer.footer.has-background-white-ter` (#F5F5F5, overridden default `$footer-background-color` #FAFAFA) with padding `0.5rem 1rem`; `.level.is-mobile` with logo (50 px) left and `SessionHealth` right.

### 6.10 Scroll and motion

- Main section scrolls internally (`MainLayout.vue:42-46`); whole window does not.
- No `@keyframes` or CSS `transition` in presenter-app scoped styles. The only transitions are Buefy switch (§6.3) and Bulma's `.button` `transition` (none defined by default in 0.7.5 beyond `$speed`). Animation is in Two.js (§9) and in `SmileyCounter` (rAF, §9).

---

## 7. Icons

**Icon set: Font Awesome 5** (Free), via `@fortawesome/vue-fontawesome` with Buefy `defaultIconPack: "fas"` (`main.js:9-10,34-63`). Solid set `fas` by default; `far` for `heart`. Only the registered icons are bundled (`main.js:12-50`). MDI and Buefy's built-in icon pack are not used.

Registered (`main.js:13-32,35-49`): `faPlay, faCog, faBullhorn, faAngleUp, faAngleDown, faQuestion, faUndo, faCopy, faSignOutAlt, faTv, faAsterisk, faInfoCircle, faSpinner, faExternalLinkAlt` (solid), `faHeart` (regular).

Icon name → usage (`b-icon icon="…"`):

| Icon (FA5) | Where | Size/colour |
|---|---|---|
| `bullhorn` | Session tab (`TabMenu.vue:6`) | is-small, inherits tab colour |
| `cog` | Settings tab (`TabMenu.vue:16`) | is-small |
| `play` | Start session (`SetupScreen.vue:20`) | is-small, inside green button |
| `question` | Unselected voting slot (`VotingConfigurator.vue:21-24`) | default size, `has-text-lightblue-darker` (#D1CEF5) |
| `undo` | Reset voting (`VotingConfigurator.vue:52-55`); reconnect tag (`SessionHealth.vue:12`) | is-small, `has-text-secondary` |
| `asterisk` | "Session ID" label (`PlayingSession.vue:6`) | is-small, `has-text-secondary` |
| `copy` | Copy session ID (`PlayingSession.vue:23`) | is-small, secondary |
| `external-link-alt` | Open session in browser (`PlayingSession.vue:30`) and Open issue (`SettingsScreen.vue:32`) | is-small; grey / secondary |
| `tv` | "Screen" row icon (`PlayingSession.vue:40`; `SettingsScreen.vue:7`) | is-small |
| `heart` (regular) | "Show celebration" row (`PlayingSession.vue:53`) | is-small |
| `sign-out-alt` | End session (`PlayingSession.vue:69`) | is-small |
| `angle-up` / `angle-down` | Counter trend (`SmileyCounter.vue:20`) | is-small, success / danger |

Sizes: Bulma `.icon.is-small` = 1 rem box, `.icon` default 1.5 rem, `.icon.is-medium` = 2 rem (`bulma/sass/elements/icon.sass:1-3`). Buefy forces `.icon svg { width: 1.5rem; height: 1.5rem; fill: currentColor }` (`buefy/src/scss/components/_icon.scss:…`, `$icon-svg-width: 1.5rem`). The `b-icon` size class is applied to the `span.icon`, so `is-small` boxes are 1 rem but the inner SVG is 1.5 rem; visual result is governed by overflow. **Verify in a running build before matching pixel sizes.** Screenshots show small glyphs (~14–16 px) for the is-small icons.

Stray icon: `button ... icon="fa fa-plus"` (`VotingConfigurator.vue:42`) is not a Buefy prop; no icon renders.

---

## 8. Emoji rendering (Twemoji)

- **Stylesheet**: `presenter-app/src/assets/scss/twemoji-amazing.scss` (9 137 lines, generated by twemoji-amazing, CC-BY 4.0). Imported at `plodo.scss:4`.
- **Base** `.twa` (lines 18–27): `display:inline-block; height:1em; width:1em; margin: 0 .05em 0 .1em; vertical-align: -0.1em; background: no-repeat center / 1em 1em`.
- **Sizes** (lines 29–75): `.twa-lg` 1.33em; `.twa-2x` 2em; `.twa-3x` 3em (margin `0 .15em 0 .3em`, vertical-align −0.3em at line 45–49); `.twa-4x` 4em; `.twa-5x` 5em; `.twa-30px` 30 px.
- **Per-emoji classes**: `.twa-grinning-face { background-image: url(…) }` etc. (~3 000 classes). Per-emoji URLs are CDN links (`twemoji.maxcdn.com/v/latest/svg/…` in the live site CSS). The app itself does not use the per-emoji classes; it builds inline `background-image` from `twemoji-parser` (see below).
- **Components**:
  - `Twemoji.vue` renders `<i class="{cssClass}" style="background-image: url('{url}')">` per parsed emoji (`:1-9,27-34`). Default `cssClass = "twa twa-30px"` (`:22-24`).
  - Usage: voting slots `<twemoji :emojis="…" />` → 30 px (`VotingConfigurator.vue:10,32`); counter `twemoji twa-3x` → 3 em (`SmileyCounter.vue:7-10`); settings `twa twa-1x` (`SettingsScreen.vue:22,48`).
- **Bug**: `twa-1x` is **not defined** in `twemoji-amazing.scss` (grep finds only `-lg`, `-2x`, `-3x`, `-4x`, `-5x`, `-30px`). It falls back to `.twa` = 1 em, which is the intended size.
- **Celebration sprites**: `twemoji-parser` `parse(id, {assetType: "png"})` → PNG URL → Two.js `makeSprite(url, 72, 72)` (`CelebrationScreen.vue:22-27,75`). So celebration emoji are 72×72 PNG, not SVG.
- Emoji IDs are Unicode strings (e.g. `"❤️"`, `"☕️"`).

---

## 9. Animations and motion

### 9.1 Celebration overlay (`CelebrationScreen.vue` + `CelebrationWindow.js`)

Source: `presenter-app/src/views/CelebrationScreen.vue`. Two.js `Two({type: canvas, fullscreen: true, autostart: true})` appended to `document.body` (`:14-18,38`).

- **Gravity**: `Vector(0, -0.1)` added to velocity every frame (`:13,49`). Note the sign: in Two.js coordinates y is down, so `-0.1` pulls **up**; the emoji rise and fade, and the `translation.y < 0` cull removes them as they leave the top.
- **Per-frame update**: `translation += velocity`; `velocity += gravity`; `scale *= 0.99` (`:46-51`). ≈ 1 % shrink per frame.
- **Spawn** (`:57-87`):
  - Margin `m = 0.1 * width`; usable width `w = width - 8m`; `x = rand * w + 7m` (so spawn is in the middle 80 %).
  - `y = height` (bottom edge).
  - `velocity.x = 4 * (rand - 0.7)` (range −2.8 … +1.2); `velocity.y = -(rand)` (range 0 … −1).
  - Scale starts at 1 (72 px base).
- **Cull**: before each spawn, remove emoji with `scale < 0.1` or `y < 0` (`:59-67`). **Bug**: `splice` inside an index loop skips the next element; harmless for a port, but the port should iterate in reverse.
- **Trigger**: any `recordVote` mutation from the Vuex store (`:22-28`). Each vote spawns one sprite.
- **Window**: full display, transparent, click-through, always on top (screen-saver level) (`CelebrationWindow.js:20-41`). Body background `none !important` (`plodo.scss:53-57`) keeps transparency.
- **Not present in code**: no easing curve, no fade keyframes. Motion is purely physics.

Screenshot evidence: `Session.png` (promo) shows red heart sprites (≈ #DB3545 to #F02B5C) rising over the desktop wallpaper, varied sizes with smaller ones further from the viewer.

### 9.2 Counter sparkline (`SmileyCounter.vue:88-128`)

- `requestAnimationFrame` loop: each frame pushes `{count, timestamp, changeRate}` into `historical`, computes `currentRate` over the last 60 s (`periodMs: 60000`), `trend` over the last 5 s, and rebuilds `spData` (60 points, every second sample). `vuetrend` draws the line.
- No CSS transitions. The `/m` rate is shown as a whole number.

### 9.3 Buefy / Bulma motion

- Switch transitions (see §6.3). Easing `ease-out`.
- Buefy `_animations.scss` has transitions with `$speed-slow $easing` (lines 90–122) used for dialogs/dropdowns; **not used** by presenter templates beyond the switch and default button transitions.
- Bulma `$speed` = 86 ms (`initial-variables.sass`); used by default interactive transitions. Not overridden.

---

## 10. Window chrome and tray

- **Main window**: `frame: true` + `titleBarStyle: "hidden"` (`MainAppWindow.js:70-76`). On macOS this hides the native title bar and keeps the traffic-light buttons (the screenshot `Set up.png` shows red and yellow dots at top-left, with the window title region absent). On Windows and Linux with `frame: true` you get the platform frame. `setMenu(null)` removes the menu bar. Title string "Welcome" (`:71`), but the visible title is removed by `titleBarStyle`.
- **Tabs as drag region**: `-webkit-app-region: drag` on `.tabs` (`TabMenu.vue:41`) lets the tab row move the window.
- **Window size**: 400 × 715 (`MainAppWindow.js:65-66`), not resizable by code, not maximizable (`:72`).
- **Tray**: `new Tray(path.join(__static, "icon.png"))`, tooltip "plodo" (`Tray.js:51-52`). Menu: Toggle plodo, Open DevTools (dev only), Check for updates (not Mac App Store / Windows Store), `plodo vX.Y.Z` (disabled label), separator, Quit (`Tray.js:22-49`). Left-click and double-click toggle the window (`:57-58`); right-click opens the menu (`:54-56`).
- **Tray icon asset**: `__static/icon.png`. In the repo that is `presenter-app/public/icon.png` (and `icon@2x.png`) — the static folder is `public/` in vue-cli. The tray icon in `Set up.png` top-centre is a white "p" on a dark-indigo square (`#1B1464`-style); this matches `presenter-app/public/icon.png` (not verified by pixel sampling).
- **Celebration window** has no chrome (frameless, transparent). See §9.1.

---

## 11. Icons, logos and artwork inventory

### 11.1 App assets

| File | Dimensions / format | Use |
|---|---|---|
| `presenter-app/src/assets/artwork/logo.png` | not measured | Footer logo, 50 px wide (`MainLayout.vue:11`) |
| `presenter-app/src/assets/artwork/icon.png` | not measured | Not referenced in `.vue`/`.js` (candidate for tray/app icon) |
| `presenter-app/src/assets/artwork/icon-small.png` | not measured | Not referenced |
| `presenter-app/src/assets/artwork/icons/communication.svg` | SVG, viewBox 0 0 256 145.5 | Setup illustration, 80 % width (`SetupScreen.vue:4-8`) |
| `presenter-app/public/icon.png`, `icon@2x.png` | — | Tray icon `__static/icon.png` (`Tray.js:51`, `MainAppWindow.js:74`) |
| `presenter-app/public/favicon.ico` | — | Browser favicon (`index.html:7`); not used by Electron |
| `presenter-app/src/static/config.*.json` | — | Config, not visual |

### 11.2 `communication.svg` (setup illustration)

Palette (`<style>`, lines 6–19): `#57F7FF` (cyan, opacity 0.2 and 0.3 layers), `#3D46A2` (indigo laptop/phone base), `#43418A` (outline strokes at 0.25 px), `#BCFCFF` (light cyan), `#242277` (deep indigo), `#6E74B9` (mid indigo), `#FFFFFF` (screens, speech bubbles), `#9AFAFF` (light cyan). Stroke width 0.25 in viewBox units. This is the "tech / communication" illustration: a phone and laptop with speech bubbles, emoji faces and a calendar, drawn flat with thin outlines and soft cyan halos. It is the only illustration in the presenter app.

### 11.3 Brand logo (`artwork/logo/SVG/plodo-logo.svg`)

viewBox 363.58 × 119.34. Colours: `#1B1464` (the two vertical bars "l" and the "p" bar, `:rect` at x=75 and 225), `#2E3192` (ring/bowl shapes for "o", "d", "o"), `#B3B3B3` (dots and the "i" dot/tail). Wordmark "plodo" with a small grey "i"-like tail; the wordmark is geometric and rounded, Quicksand-like. Use this SVG as the source of truth for the logo in the port, not the PNG.

### 11.4 Screenshots — `artwork/screenshots/`

Viewed (Read tool): `start-session.png` (382×674), `playing-session.png` (381×674), `Set up.png` (2880×1800), `Session.png` (2880×1800). Not viewed in this pass: `mobile-join-session.png`, `mobile-playing-session.png`, `WindowsStore Screenshot 1/2.png`, `StorePoster.png`, `StoreLogo.png`, `Square*.png`, `Wide310x150Logo.png`, `*.gif`.

- **`start-session.png`** (Setup screen, phone-sized crop): top tab bar with Session (active, indigo underline) and Settings; white-ish #FAFAFA page; centred purple/cyan illustration; "Welcome to plodo" in bold indigo; "Set up a new feedback session:" in grey; four square outlined buttons (heart, thumbs-down, smile, undo); green pill "Start session" with play triangle; grey footnote with links; footer with plodo logo left and green "Ready" tag right.
- **`playing-session.png`** (session screen): tab shows "Session" with a small monospace code tag; "Session ID" row with monospace bold ID and copy/open buttons; "Screen" row with a select showing "Primary (2560x1440)"; "Show celebration" switch on (dark indigo track); "End session" indigo pill; three white cards (heart, thumbs-down, smile) each with a 3× emoji, "RATE" and "TOTAL" small caps labels with large numerals ("6/m", "6"); sparkline at right in indigo fading to white; footer shows "Connected" green tag with reconnect cell.
- **`Set up.png`** (2880×1800 marketing render): macOS desktop (Catalina-style island wallpaper) with a white window 400×715-ish at top right with traffic-light dots. White headline: "Easily set up live feedback sessions in seconds." Left panel is a diagonal dark-navy gradient overlay (#0A0A4A to #1B1464 family) over the wallpaper. Mood: confident, clean, productivity app.
- **`Session.png`** (2880×1800): same window in its session state, with red heart sprites floating up over the desktop as the celebration overlay; headline "Turn on full-screen celebrations and cheer along with your audience in real-time." The sprites are red hearts (≈ #DB3545–#F02B5C), 3 sizes, scattered in the centre-right, showing the "rising hearts" motion.

### 11.5 Client-app artwork (`client-app/src/assets/artwork/`)

Coordinator note asked for these too. They show an **older visual language** that differs from presenter-app:

- **`screenshot-setup.png`** (800×1120): "Start a session" in dark slate-indigo, white card with thin blue-violet (#5b5bd6-ish) outlines around emoji buttons, a **navy (#1B2A4A-ish) "START" button**, a `?` dropdown popover with a stacked list of emojis (😡 👍 👎 ☕ 💩 🦅), and a purple/violet illustration with a "plodo" wordmark in grey. Not the presenter-app's green Start button.
- **`screenshot-session.png`** (800×1127): "Session" card with "In session" + monospace code `359-93M`, a Celebration toggle (grey off), a navy outlined "QUIT SESSION" button with sign-out icon, and three cards with emoji + small `RATE` label + `2/min` value + violet sparkline. Sparklines are violet-to-indigo gradients, same concept as presenter's.
- **`screenshot-feedback.png`** (800×1336): mobile voter page "Got feedback?" in bold dark grey (#333), three full-width violet-outlined boxes with emoji (😀 ❤ 👍), a "Your are playing in session `359-93M`" line, outlined "Leave session" button, and a light footer with `plodo.io` wordmark. This is the **participant web page**, not part of presenter-app.
- **`demo-recording.gif`** (800×484): Windows-style window ("plodo" title with min/max/close) over a Norwegian lake-town photo; it shows the Setup screen clicking emoji and "START". **Only the first frame could be read** (Read tool renders the first frame); PIL and ffmpeg are not installed here, so no further frames were extracted and **no celebration overlay was seen in the GIF**.
- **`logo.png`** (1092×359), **`icon.png`** (4267×4267), **`icon-small.png`** (144×191), **`og-image.psd`** — not reviewed in detail.

Conclusion: the client-app artwork (navy primary, violet accents, Helvetica-like UI font) is an earlier design. The presenter-app (`#1B1464` / `#2E3192` indigo, `#22D56D` green, Quicksand) is the current style. **Use presenter-app as the visual reference for the Rust port**; use the client-app screenshots only for the participant (voter) screen, which the presenter app does not contain.

---

## 12. Site reference (plodo.io)

Coordinator request: use https://www.plodo.io/#/start for look-and-feel. The site is a Vue SPA with hash routing; `curl https://www.plodo.io/` returns the shell (`/css/app.87f29748.css`, `/js/app.a326dfb1.js`, 24 KB HTML). The CSS (3.3 MB) was fetched and grepped for values; **no screenshots of the site were captured** (no browser available in this agent).

- Same brand palette: `#1b1464` (424 occurrences), `#2e3192` (414), `#f02b5c` (296), `#22d56d` (296), `#97f2f1` (296), `#e5e4fa` (296), `#d2cef5` (320). Matches presenter-app §2.1.
- Same Bulma 0.7.5 neutrals and info/warning (`#3298dc`, `#ffdd57`, `#363636`, `#4a4a4a`, `#7a7a7a`, `#b5b5b5`, `#dbdbdb`, `#f5f5f5`).
- Font: `Quicksand, sans-serif` (4 `font-family:Quicksand,sans-serif` declarations) — matches.
- Radii: 4 px (100), 290486 px (76), 2 px (64) — matches.
- Keyframes present: `fadeIn`, `fadeInDown`, `fadeInUp`, `fadeOut*`, `moveIndeterminate`, `spinAround` — these are site-only (Vue transitions / Buefy progress), **not in presenter-app**.
- Site favicon mask colour `#603cba` (`<link rel="mask-icon">`), og:image `banner.png`. These are site-only and not in the Electron app.
- Site loads Font Awesome 5.3.1 from `use.fontawesome.com`; presenter-app uses the npm packages (`presenter-app/package.json:28-31`).

---

## 13. Things a port must reproduce (checklist)

1. **Window**: 400 × 715, fixed width, frameless-looking header on macOS; tab row is a drag region.
2. **Background**: `#FAFAFA` app root; `#F5F5F5` footer.
3. **Typography**: Quicksand (bundle 400 and 700; use 700 for semibold/bold). Body 14.67 px; title 32 px; subtitle 20 px; section title 20 px; small 12 px; tag 11.2 px; monospace for session IDs.
4. **Buttons**: 4 px radius; 1 px `#DBDBDB` border; 2.25 em control height; focus ring `rgba(46,49,146,0.25)` 2 px; pill variant for Start/End; green (#22D56D), indigo (#2E3192 secondary), white (default).
5. **Voting slot** buttons are white with grey border (not outlined — see the `is-outline` bug §6.1).
6. **Dropdown** menus: white, 12 rem min width, 4 px radius, `0 2px 3px rgba(10,10,10,.1)` plus 1 px ring.
7. **Switch**: 2.75 em × 1.575 em track, indigo on / `#B5B5B5` off, `#F5F5F5` thumb, 4 px radius.
8. **Counter cards**: white, `0 0.5em 1em -0.125em rgba(27,20,100,0.1)` + 1 px `rgba(27,20,100,0.02)` ring, 1 rem padding, 0.8 rem gap; 3× emoji left, RATE/TOTAL values, sparkline 150 px wide gradient #2E3192→#FFF.
9. **Emoji**: Twemoji PNGs (CDN or bundled), 1 em base, 3 em for counters, 30 px for setup slots, 72 px sprites for the celebration.
10. **Icons**: Font Awesome 5 Free (solid + heart regular), 14–16 px glyphs, colours per §7.
11. **Celebration overlay**: transparent, borderless, always-on-top, click-through full-screen window; 72 px emoji sprites; gravity (0, −0.1) per frame; initial vx = 4·(rand−0.7), vy = −rand; scale ×0.99 per frame; cull at scale < 0.1 or y < 0; spawn across middle 80 % of width at bottom edge.
12. **Tray**: `icon.png` (white "p" on indigo), tooltip "plodo", menu with Toggle / Check for updates / version / Quit; left and double click toggle.
13. **Logo**: `artwork/logo/SVG/plodo-logo.svg` (bars `#1B1464`, rings `#2E3192`, dots `#B3B3B3`).

---

## 14. Open items / not verified in this pass

- Exact Buefy `$speed-slow` value (switch transition duration).
- Bulma `.heading` rule values (uppercase, size, letter-spacing). Visible in screenshots, not verified against the tarball.
- Exact `findColorInvert` result for `#22D56D` and `#2E3192` (Bulma picks black or white by contrast; the screenshots show white text on green and on indigo).
- Pixel-measured sizes of is-small icons (1 rem vs 1.5 rem SVG).
- Mobile and Windows Store screenshots not viewed.
- GIF frames beyond the first (no PIL/ffmpeg available).
- `presenter-app/src/assets/artwork/logo.png`, `icon.png` dimensions not measured.
- Google Fonts is fetched at runtime; a port must bundle Quicksand (OFL) and decide weight 600 handling (see §3.1).
