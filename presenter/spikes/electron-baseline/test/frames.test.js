"use strict";
const test = require("node:test");
const assert = require("node:assert");
const { headerLine, formatFrames } = require("../lib/frames");

const meta = { sprites: 300, width: 1920, height: 1080, scale: 2 };

test("header line is exactly the agreed format", () => {
  assert.strictEqual(
    headerLine(meta),
    "# plodo-frames v1 app=electron-baseline sprites=300 width=1920 height=1080 scale=2"
  );
});
test("file: header then one decimal timestamp per line, newline terminated", () => {
  const text = formatFrames(meta, [16.5, 33.2, 50]);
  assert.strictEqual(text.split("\n").length, 5);
  const lines = text.trimEnd().split("\n");
  assert.ok(lines[0].startsWith("# plodo-frames v1 "));
  assert.deepStrictEqual(lines.slice(1), ["16.5", "33.2", "50"]);
  assert.ok(text.endsWith("\n"));
  for (const l of lines.slice(1)) assert.ok(/^\d+(\.\d+)?$/.test(l));
});
test("empty run gives header only", () => {
  assert.strictEqual(formatFrames(meta, []).trimEnd().split("\n").length, 1);
});
