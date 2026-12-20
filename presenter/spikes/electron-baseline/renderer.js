"use strict";
// Renderer: the ORIGINAL Two.js loop of presenter-app/src/views/CelebrationScreen.vue (CSV below), fed by a timer
// instead of votes, plus the rAF timestamp recorder.
const fs = require("fs");
const { ipcRenderer } = require("electron");
const Two = require("two.js");
const { formatFrames } = require("./lib/frames");
const { feedIntervalMs, MIN_SCALE } = require("./lib/feed");

const q = new URLSearchParams(location.search);
const sprites = Number(q.get("sprites"));
const seconds = Number(q.get("seconds"));
const outFile = q.get("out");

// The old app gets Twemoji PNG URLs from twemoji-parser 12.1.3 (parse(..., {assetType: "png"})); a fixed set of
// such URLs stands in for the votes' emoji.
const TWEMOJI = "https://twemoji.maxcdn.com/v/12.1.3/72x72/";
const EMOJI_URLS = ["1f600", "2764", "1f44d", "1f389", "1f525", "1f602", "1f60d", "1f44f"].map(c => `${TWEMOJI}${c}.png`);

// CSV data(): gravity and canvas Two instance
const gravity = new Two.Vector(0, -0.1);
const two = new Two({ type: Two.Types["canvas"], fullscreen: true, autostart: true });
const emojis = [];

two.appendTo(document.body); // CSV mounted()

// CSV mounted(): the update binding
two.bind("update", function () {
  for (let i = 0; i < emojis.length; i++) {
    const emoji = emojis[i];
    emoji.translation.addSelf(emoji.velocity);
    emoji.velocity.addSelf(gravity);
    emoji.scale = emoji.scale * 0.99;
  }
});

// CSV addEmoji(): removal rule first (splice inside the loop, as in the original), then a new sprite
function addEmoji(emojiPng) {
  for (let i = 0; i < emojis.length; i++) {
    const emoji = emojis[i];
    if (emoji.scale < 0.1 || emoji.translation.y < 0) {
      two.scene.remove(emoji);
      emojis.splice(i, 1);
    }
  }

  const m = two.width * 0.1; // margin
  const w = two.width - 8 * m;

  const x = Math.random() * w + 7 * m;
  const y = two.height * 1.0;

  const shape = two.makeSprite(emojiPng, 72, 72);
  shape.velocity = new Two.Vector();
  shape.velocity.x = 4 * (Math.random() - 0.7);
  shape.velocity.y = -(Math.random() * 1);

  shape.scale = 1;
  shape.translation.x = x;
  shape.translation.y = y;

  two.add(shape);
  emojis.push(shape);
}

// Sprites the old rule would still keep (not removable yet).
function aliveCount() {
  let n = 0;
  for (const e of emojis) if (!(e.scale < MIN_SCALE || e.translation.y < 0)) n++;
  return n;
}

// Feeding: one tick per lib/feed.js period (= sprites / lifetime), and a tick adds a sprite only while fewer
// than `sprites` are alive, so the count stays at the target whatever the display's refresh rate is.
let n = 0;
const feeder = setInterval(() => {
  if (aliveCount() < sprites) addEmoji(EMOJI_URLS[n++ % EMOJI_URLS.length]);
}, Math.max(1, feedIntervalMs(sprites, two.height)));

// Recorder: one timestamp per requestAnimationFrame callback, kept in memory until the end.
const stamps = [];
let running = true;
function onFrame(ts) {
  if (!running) return;
  stamps.push(ts);
  requestAnimationFrame(onFrame);
}
requestAnimationFrame(onFrame);

setTimeout(() => {
  running = false;
  clearInterval(feeder);
  try {
    const text = formatFrames(
      { sprites, width: window.innerWidth, height: window.innerHeight, scale: window.devicePixelRatio },
      stamps
    );
    fs.writeFileSync(outFile, text, "utf8");
    ipcRenderer.send("baseline-done", outFile);
  } catch (e) {
    ipcRenderer.send("baseline-error", `could not write ${outFile}: ${e.message}`);
  }
}, seconds * 1000);
