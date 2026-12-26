# The one-minute explainer video

The video in the "How it works" section of the website (`src/client/components/ExplainerVideo.vue`). It is 60 seconds, 1920 x 1080,
30 frames a second, H.264, and has no sound: the captions are part of the picture.

| File | What it is |
| --- | --- |
| `explainer.html` | The film: one page whose picture depends only on the time (`window.seek(seconds)`). Scenes, wording and timing are here. |
| `render.mjs` | Screenshots every frame in headless Chrome and pipes them to ffmpeg. Writes `public/media/explainer.mp4` and `src/client/assets/explainer-poster.jpg`. |
| `phone-shots.mjs` | Takes the two phone pictures from the real website. |
| `cdp.mjs` | The little Chrome driver both scripts use (no npm packages). |
| `assets/` | The pictures in the film: renders of the real app and screenshots of the real site. |

## Render it again

You need Node 22 or later, Chrome or Chromium (`CHROME=/path/to/chrome` if it is not in the usual place) and `ffmpeg` with libx264.
From `web/`:

```sh
node design/explainer/render.mjs                      # the video and the poster (about six minutes)
node design/explainer/render.mjs --stills /tmp/stills # a PNG every two seconds, to look at; or a list: --stills DIR 12,38.6
node design/explainer/render.mjs --poster              # only the poster
node design/explainer/render.mjs --serve              # serves the page: open the printed address, it plays; ?t=38 stands still
```

The emoji are drawn by the operating system, so a render on macOS has Apple's and one on Windows has Microsoft's. The committed
video was rendered on macOS.

## The pictures

- **App windows** (`assets/setup-empty.png`, `setup-3.png`, `session-waiting.png`, `session-live.png`, `recap.png`): the real app,
  never drawn by hand. From `presenter/`, after `cargo build -p plodo-app`:

  ```sh
  for scene in setup-empty setup-3 session-waiting session-live recap; do
    PLODO_APPEARANCE=light target/debug/plodo --snap ../web/design/explainer/assets/$scene.png --scene $scene --scale 3 --size 382x674
  done
  ```

- **Phone screens** (`assets/phone-join.png`, `phone-react.png`): the real website in a phone-sized Chrome. Only the API is answered
  by the script, so that the code is the one of the app's scenes (ZIT-JH7). From `web/`:

  ```sh
  npm run dev -- --host 127.0.0.1 &
  node design/explainer/phone-shots.mjs http://127.0.0.1:5173
  ```

  If the page of the session changes its layout, copy the button centres the script prints into `BUTTONS` in `explainer.html`.

- **The desktop and the slide**: `../presentation.html`, the scene of the marketing screenshot, loaded as it is (its still emoji
  hidden; the slide alone for the slideshow).

## What is drawn in the film itself

- The window frame around the app renders and the phone's bezel.
- The rings that show a tap, and the little emoji that fly up from a tapped button (the site does the same).
- The reactions over the slide. They follow the app's own motion model, ported to JavaScript with the same constants
  (`presenter/crates/plodo-core/src/motion.rs`, layout "bottom right", which is the default; the emoji size of
  `plodo-ui/src/overlay.rs` on a screen of 960 x 540 points). If the app's motion changes, change `spawn` and `pose` in
  `explainer.html` too. It is a port, not a recording of the overlay.
- The film closes the app window in on the invitation (code and QR) after "Start session"; the rest of that screen is cut off.

## Wording

The captions use the website's own sentences where there is one (`src/client/views/Start.vue`). These lines were written for the
film: "You're giving a talk.", "But what does the room think?", "No app. No account.", "Your audience joins in the browser and
taps an emoji.", "See what landed", "And afterwards, a recap", "The totals and the biggest moments of your talk.", and
"For macOS and Windows." The text under the video on the site (`ExplainerVideo.vue`) says the same in prose: change both together.

## How the site serves it

The video is `public/media/explainer.mp4`, not a hashed asset, because of byte ranges: Safari (every browser on an iPhone) plays a
video only from a server that answers `Range` requests with `206`, and Cloudflare's static assets answer them with the whole file.
Paths under `/media/` therefore go to the Worker first (`run_worker_first` in `wrangler.jsonc`), and `src/worker/media.ts` cuts the
range out of the asset. Browsers keep the file for a day (`public/_headers`). The page fetches nothing of it before someone presses
play (`preload="none"`); only the poster loads.
