"use strict";
// Command line options of the baseline (after `--`): --sprites, --seconds, --display, --out.

const DEFAULTS = { sprites: 100, seconds: 40, display: null };
const ALLOWED_SPRITES = [100, 150, 200, 250, 300, 350, 400];

function parseOptions(argv) {
  const opts = { sprites: DEFAULTS.sprites, seconds: DEFAULTS.seconds, display: null, out: null };
  for (const arg of argv) {
    const m = /^--([a-z]+)=(.*)$/.exec(arg);
    if (!m) continue; // electron's and node's own arguments are not ours
    const [, key, value] = m;
    switch (key) {
      case "sprites": {
        const n = toInt(value);
        if (n === null || !ALLOWED_SPRITES.includes(n)) {
          throw new Error(`--sprites must be one of ${ALLOWED_SPRITES.join(", ")} (got "${value}")`);
        }
        opts.sprites = n;
        break;
      }
      case "seconds": {
        const n = toInt(value);
        if (n === null || n < 1) throw new Error(`--seconds must be a whole number of at least 1 (got "${value}")`);
        opts.seconds = n;
        break;
      }
      case "display": {
        const n = toInt(value);
        if (n === null || n < 0) throw new Error(`--display must be a display index, 0 or more (got "${value}")`);
        opts.display = n;
        break;
      }
      case "out":
        if (!value) throw new Error("--out needs a file name");
        opts.out = value;
        break;
      default:
        break; // unknown --key=value pairs may belong to electron/chromium
    }
  }
  if (opts.out === null) opts.out = `frames-${opts.sprites}.txt`;
  return opts;
}

function toInt(s) {
  return /^\d+$/.test(s) ? Number(s) : null;
}

module.exports = { parseOptions, ALLOWED_SPRITES, DEFAULTS };
