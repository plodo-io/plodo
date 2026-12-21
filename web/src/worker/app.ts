import { parse } from "yaml";
import type { Env } from "./env";
import { RESOURCE_NOT_FOUND, SERVER_ERROR, problem } from "./problem";
import { APP_VERSION_RE } from "./validate";

/** `GET /v1/app/{version}`: the download links of a release, from the GitHub release files, cached 60 s at the edge. */

interface Asset {
  path: string;
  releaseDate: string;
}

/** `2020-05-12T16:28:53.878Z` → `2020-05-12T16:28:53.878+00:00`: how System.Text.Json writes a DateTimeOffset. */
function dotnetDate(value: unknown): string {
  const d = new Date(String(value));
  if (Number.isNaN(d.getTime())) throw new Error("bad releaseDate");
  return d.toISOString().replace("Z", "+00:00");
}

async function getText(url: string): Promise<string | null> {
  try {
    const res = await fetch(url, { redirect: "follow" });
    return res.ok ? await res.text() : null;
  } catch {
    return null;
  }
}

export async function appVersion(request: Request, version: string, env: Env, ctx: ExecutionContext): Promise<Response> {
  // Every unknown version costs two requests to GitHub, so misses are limited per client like failed joins.
  const miss = async (detail?: string) => {
    const key = `app:${request.headers.get("CF-Connecting-IP") ?? "unknown"}`;
    if (!(await env.RL_JOIN_MISS.limit({ key })).success) return problem(429, "Too many requests.");
    return problem(404, RESOURCE_NOT_FOUND, detail);
  };
  if (!APP_VERSION_RE.test(version)) return miss();
  const cacheKey = new Request(`https://cache.plodo.internal/v1/app/${version}`);
  const cache = (caches as unknown as { default: Cache }).default;
  const hit = await cache.match(cacheKey);
  if (hit) return hit;

  const base =
    version === "latest"
      ? `https://github.com/${env.RELEASE_REPO}/releases/latest/download`
      : `https://github.com/${env.RELEASE_REPO}/releases/download/${version}`;
  const [winText, macText] = await Promise.all([getText(`${base}/latest.yml`), getText(`${base}/latest-mac.yml`)]);
  if (winText === null || macText === null) return miss(`App version '${version}' not found.`);

  let body: { version: string; windows: Asset; macOS: Asset };
  try {
    const win = parse(winText) as Record<string, unknown>;
    const mac = parse(macText) as Record<string, unknown>;
    const dmg = (mac.files as Array<{ url?: string }>).map((f) => String(f.url)).find((u) => u.endsWith("dmg"));
    if (!dmg || typeof win.path !== "string") throw new Error("unexpected release file");
    body = {
      version: String(win.version),
      windows: { path: `${base}/${win.path}`, releaseDate: dotnetDate(win.releaseDate) },
      macOS: { path: `${base}/${dmg}`, releaseDate: dotnetDate(mac.releaseDate) },
    };
  } catch {
    return problem(500, SERVER_ERROR);
  }
  const res = new Response(JSON.stringify(body), {
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "public, max-age=60" },
  });
  ctx.waitUntil(cache.put(cacheKey, res.clone()));
  return res;
}
