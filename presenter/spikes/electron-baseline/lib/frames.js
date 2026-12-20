"use strict";
// The timestamp file: "# plodo-frames v1 ..." header, then one rAF timestamp (ms) per line.

function headerLine({ sprites, width, height, scale }) {
  return `# plodo-frames v1 app=electron-baseline sprites=${sprites} width=${width} height=${height} scale=${scale}`;
}

function formatFrames(meta, timestamps) {
  const lines = [headerLine(meta)];
  for (const t of timestamps) lines.push(String(t));
  return lines.join("\n") + "\n";
}

module.exports = { headerLine, formatFrames };
