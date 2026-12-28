import type { Env } from "./env";
import { RESOURCE_NOT_FOUND, SERVER_ERROR, problem } from "./problem";

/**
 * `GET /v1/app/latest`: where to download the newest presenter. The release workflow attaches `downloads.json` to every presenter
 * release; this reads it from the repository's latest release and answers with the links, cached for 60 s at the edge (failures for
 * 30 s, so that a missing release cannot be used to make the Worker call GitHub on every request).
 *
 *   downloads.json  { "version": "2.0.0", "releaseDate": "2026-12-21T10:00:00Z",
 *                     "windows": { "path": "https://github.com/<repo>/releases/download/v2.0.0/plodo-2.0.0-setup.exe" },
 *                     "macOS":   { "path": ".../plodo-macos-aarch64.dmg" } }      (Apple silicon)
 *
 * The presenter's own updater does not use this: it reads the signed `latest.json` from the release. This is for the site's download
 * buttons and for the presenter's fallback (open the download page when the signed update cannot be used).
 */

const VERSION_RE = /^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]{1,40})?$/;

interface Platform {
  path: string;
  releaseDate: string;
}

function platform(value: unknown, prefix: string, releaseDate: string): Platform | undefined | "invalid" {
  if (value === undefined) return undefined;
  const path = (value as { path?: unknown } | null)?.path;
  if (typeof path !== "string" || path.includes("..") || /[\s"<>]/.test(path)) return "invalid";
  // Only files of this repository's releases: a wrong file cannot send people anywhere else. Checked, and handed on, as a
  // browser reads it: `%2e%2e` is a step up too.
  let href: string;
  try {
    href = new URL(path).href;
  } catch {
    return "invalid";
  }
  if (!href.startsWith(prefix)) return "invalid";
  return { path: href, releaseDate };
}

export function parseDownloads(text: string, repo: string): { version: string; windows?: Platform; macOS?: Platform } | null {
  let raw: Record<string, unknown>;
  try {
    const v = JSON.parse(text);
    if (typeof v !== "object" || v === null || Array.isArray(v)) return null;
    raw = v as Record<string, unknown>;
  } catch {
    return null;
  }
  const date = new Date(String(raw.releaseDate));
  if (typeof raw.version !== "string" || !VERSION_RE.test(raw.version) || Number.isNaN(date.getTime())) return null;
  const prefix = `https://github.com/${repo}/releases/download/`;
  const releaseDate = date.toISOString();
  const windows = platform(raw.windows, prefix, releaseDate);
  const macOS = platform(raw.macOS, prefix, releaseDate);
  if (windows === "invalid" || macOS === "invalid" || (!windows && !macOS)) return null;
  return { version: raw.version, ...(windows && { windows }), ...(macOS && { macOS }) };
}

export async function appLatest(env: Env, ctx: ExecutionContext): Promise<Response> {
  const cacheKey = new Request("https://cache.plodo.internal/v1/app/latest");
  const cache = (caches as unknown as { default: Cache }).default;
  const hit = await cache.match(cacheKey);
  if (hit) return hit;

  const answer = (res: Response, seconds: number) => {
    res.headers.set("cache-control", `public, max-age=${seconds}`);
    ctx.waitUntil(cache.put(cacheKey, res.clone()));
    return res;
  };

  let text: string | null = null;
  try {
    // Given up after 3 s, the body included: /go waits for this, and has the releases page to send people to.
    const res = await fetch(`https://github.com/${env.RELEASE_REPO}/releases/latest/download/downloads.json`, {
      redirect: "follow",
      signal: AbortSignal.timeout(3000),
    });
    text = res.ok ? await res.text() : null;
  } catch {
    text = null;
  }
  if (text === null) return answer(problem(404, RESOURCE_NOT_FOUND, "No presenter release was found."), 30);
  const parsed = parseDownloads(text, env.RELEASE_REPO);
  if (!parsed) return answer(problem(500, SERVER_ERROR), 30);
  return answer(
    new Response(JSON.stringify(parsed), { headers: { "content-type": "application/json; charset=utf-8" } }),
    60,
  );
}
