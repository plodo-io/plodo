"use strict";
// Main process: the old celebration overlay window, isolated. Each flag names the old file:line it was copied from.
// OLD = presenter-app/src/windows/CelebrationWindow.js, BG = presenter-app/src/background.js
const path = require("path");
const { app, BrowserWindow, screen, ipcMain } = require("electron");
const { parseOptions } = require("./lib/options");

let opts;
try {
  // `electron . -- --sprites=200`: argv holds everything after the app path.
  opts = parseOptions(process.argv.slice(1));
} catch (e) {
  console.error(`plodo baseline: ${e.message}`);
  app.exit(2);
}

// BG:21 `if (is.macos) app.dock.hide();` (accessory app; changes Spaces behaviour)
if (opts && process.platform === "darwin") app.dock.hide();

let win = null;

app.on("ready", () => {
  if (!opts) return;
  const displays = screen.getAllDisplays();
  let display = screen.getPrimaryDisplay();
  if (opts.display !== null) {
    if (opts.display >= displays.length) {
      console.error(`plodo baseline: --display=${opts.display} but only ${displays.length} display(s)`);
      app.exit(2);
      return;
    }
    display = displays[opts.display];
  }

  win = new BrowserWindow({
    x: display.bounds.x, // OLD:21
    y: display.bounds.y, // OLD:22
    minWidth: display.size.width, // OLD:23
    minHeight: display.size.height, // OLD:24
    width: display.size.width, // OLD:25
    height: display.size.height, // OLD:26
    simpleFullscreen: true, // OLD:27
    useContentSize: true, // OLD:28
    alwaysOnTop: true, // OLD:29
    transparent: true, // OLD:30
    frame: false, // OLD:31
    focusable: false, // OLD:32
    webPreferences: {
      nodeIntegration: true, // OLD:34 (the renderer needs require for two.js and fs)
    },
  });

  win.setMenu(null); // OLD:38
  win.setAlwaysOnTop(true, "screen-saver", 1); // OLD:39
  win.setIgnoreMouseEvents(true); // OLD:41

  win.loadFile(path.join(__dirname, "index.html"), {
    query: {
      sprites: String(opts.sprites),
      seconds: String(opts.seconds),
      out: path.resolve(opts.out),
    },
  });
});

ipcMain.on("baseline-done", (_e, file) => {
  console.log(file);
  app.quit();
});
ipcMain.on("baseline-error", (_e, message) => {
  console.error(`plodo baseline: ${message}`);
  app.exit(1);
});

// Not in the old overlay: quitting is by timer, by the window closing, or by Ctrl+C in the terminal.
app.on("window-all-closed", () => app.quit());
