"use strict";
const test = require("node:test");
const assert = require("node:assert");
const { lifetimeFrames, feedRate, feedIntervalMs } = require("../lib/feed");

test("lifetime on 1080 px is bounded by the y<0 rule, below the scale rule's 230 frames", () => {
  const f = lifetimeFrames(1080);
  assert.ok(f > 100 && f < 230, String(f));
});
test("tall screens are bounded by scale < 0.1 (229 frames)", () => {
  assert.strictEqual(lifetimeFrames(100000), 230);
});
test("rate times lifetime equals the sprite count", () => {
  for (const n of [100, 250, 400]) {
    const life = lifetimeFrames(1080) / 60;
    assert.ok(Math.abs(feedRate(n, 1080) * life - n) < 1e-9);
  }
});
test("rate is proportional to sprites; interval is its inverse", () => {
  assert.ok(Math.abs(feedRate(400, 1080) / feedRate(100, 1080) - 4) < 1e-9);
  assert.ok(Math.abs(feedIntervalMs(200, 1080) * feedRate(200, 1080) - 1000) < 1e-9);
});
