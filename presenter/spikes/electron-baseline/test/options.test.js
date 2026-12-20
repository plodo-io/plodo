"use strict";
const test = require("node:test");
const assert = require("node:assert");
const { parseOptions } = require("../lib/options");

test("defaults", () => {
  assert.deepStrictEqual(parseOptions([]), { sprites: 100, seconds: 40, display: null, out: "frames-100.txt" });
});
test("all options", () => {
  const o = parseOptions(["--sprites=250", "--seconds=12", "--display=1", "--out=x.txt"]);
  assert.deepStrictEqual(o, { sprites: 250, seconds: 12, display: 1, out: "x.txt" });
});
test("default out follows sprite count", () => {
  assert.strictEqual(parseOptions(["--sprites=400"]).out, "frames-400.txt");
});
test("refuses sprite counts off the grid", () => {
  for (const v of ["99", "125", "450", "50", "abc", "", "-100", "1e2"]) {
    assert.throws(() => parseOptions([`--sprites=${v}`]), /--sprites must be one of/, v);
  }
});
test("refuses bad seconds and display", () => {
  assert.throws(() => parseOptions(["--seconds=0"]), /--seconds/);
  assert.throws(() => parseOptions(["--seconds=x"]), /--seconds/);
  assert.throws(() => parseOptions(["--display=-1"]), /--display/);
  assert.throws(() => parseOptions(["--out="]), /--out/);
});
test("ignores foreign arguments", () => {
  assert.strictEqual(parseOptions([".", "--no-sandbox", "--enable-logging=file"]).sprites, 100);
});
