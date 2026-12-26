// Renders explainer.html to the video on the website: every frame is a screenshot of the page at that moment (the page's
// picture depends on the time only), piped to ffmpeg. Needs Chrome or Chromium (CHROME=<path> if it is not found) and ffmpeg.
//   node design/explainer/render.mjs                 the video (public/media/explainer.mp4) and its poster (src/client/assets/)
//   node design/explainer/render.mjs --stills DIR    one PNG every two seconds into DIR, to look at (no video)
//   node design/explainer/render.mjs --poster         only the poster
//   node design/explainer/render.mjs --serve         only serves the page, to open and edit it in a browser
import { spawn } from "node:child_process";
import { createReadStream, existsSync, mkdirSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { openPage } from "./cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..", "..");
const assets = join(repo, "web", "src", "client", "assets");
const FPS = 30;
const POSTER_AT = 3.6; // seconds: the logo and the tagline, in the middle of the picture (the player's controls cover the bottom of a poster)

const TYPES = { ".html": "text/html; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".ttf": "font/ttf", ".js": "text/javascript" };
// The page reads the logo, the fonts and the slide from their places in the repository, so the repository is what is served.
const server = createServer((req, res) => {
  const path = normalize(join(repo, decodeURIComponent(new URL(req.url, "http://x").pathname)));
  if (!path.startsWith(repo + sep) || !existsSync(path) || !statSync(path).isFile()) return void res.writeHead(404).end();
  res.writeHead(200, { "Content-Type": TYPES[extname(path)] ?? "application/octet-stream", "Cache-Control": "no-store" });
  createReadStream(path).pipe(res);
});
await new Promise((resolve) => server.listen(process.argv.includes("--serve") ? 5180 : 0, "127.0.0.1", resolve));
const base = `http://127.0.0.1:${server.address().port}/web/design/explainer/explainer.html`;

if (process.argv.includes("--serve")) {
  console.log(`${base}   (add ?t=38 to stand still at a moment; Ctrl-C to stop)`);
} else {
  const stillsAt = process.argv.indexOf("--stills");
  const page = await openPage({ url: `${base}?render`, width: 1920, height: 1080 });
  try {
    await page.eval("window.ready");
    const duration = await page.eval("window.DURATION");
    const frame = async (t) => {
      await page.eval(`window.seek(${t})`);
      return page.shot("png");
    };

    if (stillsAt > 0) {
      const dir = process.argv[stillsAt + 1];
      mkdirSync(dir, { recursive: true });
      const times = process.argv[stillsAt + 2]?.split(",").map(Number) ?? Array.from({ length: duration / 2 }, (_, i) => i * 2 + 1);
      for (const t of times) writeFileSync(join(dir, `t${t.toFixed(1).padStart(4, "0")}.png`), await frame(t));
      console.log(`${times.length} stills in ${dir}`);
    } else {
      const out = join(repo, "web", "public", "media", "explainer.mp4");
      // The poster: one frame as a JPEG.
      const poster = join(assets, "explainer-poster.jpg");
      await page.eval(`window.seek(${POSTER_AT})`);
      writeFileSync(poster, await page.shot("jpeg", 84));
      console.log(poster);

      if (!process.argv.includes("--poster")) {
        // H.264, 8 bit 4:2:0, the index at the front: plays everywhere and starts before the whole file has arrived.
        const ffmpeg = spawn(
          "ffmpeg",
          ["-y", "-loglevel", "error", "-f", "image2pipe", "-framerate", String(FPS), "-c:v", "png", "-i", "-",
            "-c:v", "libx264", "-preset", "slow", "-crf", "23", "-profile:v", "high", "-pix_fmt", "yuv420p",
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-g", String(FPS * 2),
            "-movflags", "+faststart", "-an", out],
          { stdio: ["pipe", "inherit", "inherit"] },
        );
        const done = new Promise((resolve, reject) => ffmpeg.on("close", (code) => (code === 0 ? resolve() : reject(new Error(`ffmpeg: ${code}`)))));
        const total = duration * FPS;
        for (let i = 0; i < total; i++) {
          const png = await frame(i / FPS);
          if (!ffmpeg.stdin.write(png)) await new Promise((resolve) => ffmpeg.stdin.once("drain", resolve));
          if (i % 150 === 0) process.stdout.write(`\r${Math.round((i / total) * 100)} %`);
        }
        ffmpeg.stdin.end();
        await done;
        console.log(`\r${out} (${(statSync(out).size / 1e6).toFixed(1)} MB)`);
      }
    }
  } finally {
    await page.close();
    server.close();
  }
}
