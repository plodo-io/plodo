// A very small Chrome DevTools Protocol client: starts a headless Chrome and drives one page. No dependencies (Node 22 or
// later has WebSocket and fetch built in). Used by render.mjs and phone-shots.mjs.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CANDIDATES = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
];

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Opens `url` in a headless Chrome with a viewport of `width` x `height` CSS pixels at `scale` device pixels each. */
export async function openPage({ url, width, height, scale = 1, mobile = false, dark = false }) {
  const chrome = CANDIDATES.find((p) => p && existsSync(p));
  if (!chrome) throw new Error("Chrome not found: set CHROME to the path of a Chrome or Chromium binary");
  const profile = mkdtempSync(join(tmpdir(), "plodo-explainer-"));
  const child = spawn(
    chrome,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--hide-scrollbars",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-extensions",
      "--force-color-profile=srgb",
      "about:blank",
    ],
    { stdio: "ignore" },
  );

  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 200 && !existsSync(portFile); i++) await sleep(50);
  if (!existsSync(portFile)) throw new Error("Chrome did not start");
  const port = readFileSync(portFile, "utf8").split("\n")[0];
  const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const target = targets.find((t) => t.type === "page");

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(new Error("could not connect to Chrome"));
  });
  let nextId = 1;
  const waiting = new Map();
  const listeners = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    if (msg.id && waiting.has(msg.id)) {
      const { resolve, reject } = waiting.get(msg.id);
      waiting.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message));
      else resolve(msg.result);
    } else if (msg.method) {
      for (const fn of listeners.get(msg.method) ?? []) fn(msg.params);
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      waiting.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  const once = (event) =>
    new Promise((resolve) => {
      const fn = (p) => {
        listeners.set(event, (listeners.get(event) ?? []).filter((f) => f !== fn));
        resolve(p);
      };
      listeners.set(event, [...(listeners.get(event) ?? []), fn]);
    });

  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile });
  await send("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }],
  });

  const page = {
    send,
    /** Runs `script` before any script of every page that loads from now on. */
    preload: (script) => send("Page.addScriptToEvaluateOnNewDocument", { source: script }),
    async goto(to) {
      const loaded = once("Page.loadEventFired");
      await send("Page.navigate", { url: to });
      await loaded;
    },
    /** Evaluates `expression` in the page (promises are awaited) and returns its value. */
    async eval(expression) {
      const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
      return r.result.value;
    },
    /** A screenshot of the viewport as a Buffer. */
    async shot(format = "png", quality) {
      const r = await send("Page.captureScreenshot", { format, quality, optimizeForSpeed: false });
      return Buffer.from(r.data, "base64");
    },
    async close() {
      try {
        await send("Browser.close");
      } catch {
        /* already gone */
      }
      child.kill();
      await sleep(200);
      rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
    },
  };
  if (url) await page.goto(url);
  return page;
}
