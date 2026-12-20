"use strict";
// Feeding arithmetic. The old loop (CelebrationScreen.vue) is frame based: every `update` moves a sprite by its
// velocity, adds gravity (0, -0.1) to the velocity and multiplies scale by 0.99. A sprite is removable when
// scale < 0.1 or translation.y < 0 (checked only when the next sprite is added). It starts at y = height with
// vy = -(rand*1), mean -0.5.

const GRAVITY = -0.1;
const SCALE_STEP = 0.99;
const MIN_SCALE = 0.1;
const MEAN_VY = -0.5;

// Frames a sprite of mean initial velocity lives before the removal rule is true.
function lifetimeFrames(height) {
  let y = height;
  let vy = MEAN_VY;
  let scale = 1;
  let frames = 0;
  while (scale >= MIN_SCALE && y >= 0) {
    y += vy;
    vy += GRAVITY;
    scale *= SCALE_STEP;
    frames += 1;
  }
  return frames;
}

// Sprites per second needed so that `sprites` are alive at once: rate = sprites / lifetime_seconds.
function feedRate(sprites, height, fps = 60) {
  const lifetimeSeconds = lifetimeFrames(height) / fps;
  return sprites / lifetimeSeconds;
}

// Timer period in ms for that rate.
function feedIntervalMs(sprites, height, fps = 60) {
  return 1000 / feedRate(sprites, height, fps);
}

module.exports = { lifetimeFrames, feedRate, feedIntervalMs, GRAVITY, SCALE_STEP, MIN_SCALE };
