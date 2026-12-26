# The one-minute explainer video

The video in the "How it works" section of the website (`src/client/components/ExplainerVideo.vue`). It is 62.4 seconds (a title card of one bar, 2.4 s, then the film's minute), 1920 x 1080,
30 frames a second, H.264 with AAC sound: a narrator over quiet music. It also works without sound: short captions are part of
the picture, and the narrator's words are a captions track (`public/media/explainer.en.vtt`) and are written out under the video.

It is one continuous film, not a row of scenes: one "world" (the Mac's screen, the app's window under its menu bar icon, a phone
beside it) and a camera that travels through it. Things that matter are carried from one moment to the next: the code flies from
the app to the phone, a tap flies from the phone to the screen, the slide grows from the editor into the slideshow.

| File | What it is |
| --- | --- |
| `explainer.html` | The film: one page whose picture depends only on the time (`window.seek(seconds)`). The world, the camera's path (`CAMERA`), the moments (`T`), the on-screen wording. |
| `narration.json` | What the narrator says, and when each line starts. The captions track and the sound are made from it. |
| `narrate.py` | Speaks those lines with Kokoro, on your own machine, into `assets/narration/*.flac` (committed, so a render needs no voice model). |
| `music.mjs` | The music: written in code, original, the same every time (100 beats a minute; the film's taps and cuts sit on its beats). |
| `audio.mjs` | The mix: narration over music, the music turned down while the narrator speaks, the whole at -16 LUFS. Writes the captions too. |
| `render.mjs` | Screenshots every frame in headless Chrome, pipes them to ffmpeg and puts the sound under it. Writes `public/media/explainer.mp4`, `public/media/explainer.en.vtt` and `src/client/assets/explainer-poster.jpg`. |
| `phone-shots.mjs` | Takes the three phone pictures from the real website. |
| `cdp.mjs` | The little Chrome driver the scripts use (no npm packages). |
| `assets/` | The pictures in the film (renders of the real app, screenshots of the real site) and the narrator's lines. |

## Render it again

You need Node 22 or later, Chrome or Chromium (`CHROME=/path/to/chrome` if it is not in the usual place) and `ffmpeg` with libx264
(and `ffprobe`). From `web/`:

```sh
node design/explainer/render.mjs                      # the video, the captions and the poster (about six minutes)
node design/explainer/render.mjs --stills /tmp/stills # a PNG every two seconds, to look at; or a list: --stills DIR 12,38.6
node design/explainer/render.mjs --poster              # only the poster
node design/explainer/render.mjs --captions            # only the captions track
node design/explainer/render.mjs --serve              # serves the page: open the printed address, it plays (silent); ?t=38 stands still
node design/explainer/audio.mjs /tmp/sound.wav /tmp    # only the sound, and next to it the voice and the music on their own
node design/explainer/music.mjs /tmp/music.wav         # only the music
```

Look at motion in strips of frames through each change (`--stills DIR 22.7,22.9,23.1,...`), not one still per moment.

The emoji are drawn by the operating system, so a render on macOS has Apple's and one on Windows has Microsoft's. The committed
video was rendered on macOS.

## The narration

To change what is said, edit `narration.json` (`text` is what the captions show, `say` what the voice is given where that differs:
"plodo dot I O" for "plodo.io"; `at` is the second the line starts), speak the lines again, and render:

```sh
# once, in a folder of your own (not in the repository): the tool, the model and the voices
python3 -m venv venv && venv/bin/pip install kokoro-onnx==0.7.0 soundfile
curl -LO https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/kokoro-v1.0.onnx
curl -LO https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/voices-v1.0.bin
# then
venv/bin/python <repo>/web/design/explainer/narrate.py <that folder>
```

It prints each line's length and phonemes. Keep a line shorter than the gap to the next one, and move the `at` of a line with the
picture (`T`, `CAMERA` and the captions' `data-in` in `explainer.html`; those are on the film's own clock, which starts `LEAD` = 2.4 s
after the video does, while `at` counts from the video's start). The voice is `af_heart` at speed 1. It says "plodo" as
PLOH-doh (`plˈoʊdoʊ`): that pronunciation is an assumption, nobody has confirmed it. Nothing is sent to a service: the voice runs
on your machine. The text under the video on the site repeats the lines; a test (`test/client/explainer-video.test.ts`) fails if
they differ.

## Licences of what the sound is made with

| What | Licence | Note |
| --- | --- | --- |
| Kokoro-82M, the model and its voices (`kokoro-v1.0.onnx`, sha256 `beb0d184…f0df3a`; `voices-v1.0.bin`, sha256 `bca610b8…1fbf7d`) | Apache-2.0 | Stated on the model card (https://huggingface.co/hexgrad/Kokoro-82M) and in kokoro-onnx's README ("kokoro model and voices: Apache 2.0"). The model card lists its training data as permissive or non-copyrighted audio. Not in the repository; only the spoken lines are. |
| kokoro-onnx 0.7.0 (runs the model) | MIT | A tool; not distributed with plodo. |
| espeak-ng (kokoro-onnx uses it to turn text into phonemes) | GPL-3.0 | A tool run locally; nothing of it is in the lines or the video. |
| The music | plodo's own | Synthesized by `music.mjs`; no samples, no third-party recording or composition. |
| ffmpeg with libx264 and its AAC encoder | LGPL/GPL | Tools; not distributed with plodo. |

## The pictures

- **App windows** (`assets/setup-empty.png`, `setup-3.png`, `session-waiting.png`, `session-live.png`, `recap.png`): the real app,
  never drawn by hand. From `presenter/`, after `cargo build -p plodo-app`:

  ```sh
  for scene in setup-empty setup-3 session-waiting session-live recap; do
    PLODO_APPEARANCE=light target/debug/plodo --snap ../web/design/explainer/assets/$scene.png --scene $scene --scale 3 --size 382x674
  done
  ```

- **Phone screens** (`assets/phone-join-empty.png`, `phone-join.png`, `phone-react.png`): the real website in a phone-sized Chrome. Only the API is answered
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
  `plodo-ui/src/overlay.rs` on a screen of 1600 x 1000 points). If the app's motion changes, change `spawn` and `pose` in
  `explainer.html` too. It is a port, not a recording of the overlay.
- The code that flies from the app to the phone, and the emoji that fly from the phone to the screen: they show what belongs
  together. Nothing flies in the product.
- The app's window is shown as the tray popover it is, without a title bar. Between two of its screens the film dips through the
  window's own colour; the app itself switches at once.
- The slideshow fills a 16 to 10 screen; the slide of `presentation.html` is 16 to 9 and is given the extra height.

## Wording

The captions in the picture use the website's own sentences where there is one (`src/client/views/Start.vue`). These were written
for the film: "Explained in one minute" (the title card, which is also the poster), "You're giving a talk.", "But what does the room think?", "No app. No account.", "Then they tap an emoji",
"The app counts the reactions as you go", "And afterwards, a recap of your talk" and "For macOS and Windows." The narration
(`narration.json`) was written for the film as a whole. The text under the video on the site (`ExplainerVideo.vue`) says the same
in prose and repeats the narration: change them together.

## How the site serves it

The video is `public/media/explainer.mp4`, not a hashed asset, because of byte ranges: Safari (every browser on an iPhone) plays a
video only from a server that answers `Range` requests with `206`, and Cloudflare's static assets answer them with the whole file.
Paths under `/media/` therefore go to the Worker first (`run_worker_first` in `wrangler.jsonc`), and `src/worker/media.ts` cuts the
range out of the asset. Browsers keep the file for a day (`public/_headers`). The page fetches nothing of it before someone presses
play (`preload="none"`); only the poster loads. The captions track is next to the video (`/media/explainer.en.vtt`) and is not on
by default, so it is fetched only when someone turns captions on.
