/** The plodo Worker: the REST API, the event stream and the static site. */
import { appEvents } from "./app-events";
import { media } from "./media";
import { appLatest } from "./app";
import { preflight, withCors } from "./cors";
import { createRefused, goTo, joinFailed, latestRequested, pageLoad, trackVisitor } from "./site-events";
import { staleScript, staleStyle } from "./staleClient";
import type { Env } from "./env";
import { ID_RE, generateSessionId } from "./ids";
import { type Claims, type Role, issueToken, verifyToken } from "./jwt";
import {
  SERVER_ERROR,
  SESSION_NOT_FOUND,
  forbiddenForSession,
  problem,
  validationProblem,
} from "./problem";
import { appVersion, installId, requestContext } from "./request-context";
import { isJsonContentType, parseOptions, parseVote, readJson } from "./validate";

import type { SessionObject } from "./session-object";

export { SessionObject } from "./session-object";
export type { Env } from "./env";

const TOO_MANY = "It's busy right now. Wait a minute, then try again.";

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json; charset=utf-8" } });
}

function empty(status = 200, headers?: HeadersInit): Response {
  return new Response(null, { status, headers });
}

/** A path segment, decoded; null when it is not valid percent-encoding. */
function segment(raw: string): string | null {
  try {
    return decodeURIComponent(raw);
  } catch {
    return null;
  }
}

const unauthorized = () => empty(401, { "WWW-Authenticate": "Bearer" });

/**
 * The key rate limits are counted by. An IPv4 address is its own key. A person with IPv6 holds a whole /64 (2^64 addresses), so a limit
 * per address would not limit anyone: IPv6 is counted per /64.
 */
export function clientKey(request: Request): string {
  const ip = (request.headers.get("CF-Connecting-IP") ?? "unknown").trim().toLowerCase();
  const mapped = /^::ffff:(\d{1,3}(?:\.\d{1,3}){3})$/.exec(ip);
  if (mapped) return mapped[1];
  if (!ip.includes(":")) return ip;
  const [head, tail = ""] = ip.split("::");
  const groups = [...(head ? head.split(":") : []), ...Array(Math.max(0, 8 - (head ? head.split(":").length : 0) - (tail ? tail.split(":").length : 0))).fill("0"), ...(tail ? tail.split(":") : [])];
  return `v6:${groups.slice(0, 4).map((g) => g.replace(/^0+(?=.)/, "")).join(":")}`;
}

function secrets(env: Env): string[] {
  return [env.JWT_SECRET, env.JWT_SECRET_PREVIOUS ?? ""].filter(Boolean);
}

function lifetimeSeconds(env: Env): number {
  return (Number(env.TOKEN_LIFETIME_MIN) || 3600) * 60;
}

/** The hard lifetime of a session: after this long it is deleted whatever happens (default 30 days). */
function sessionTtlMs(env: Env): number {
  return (Number(env.SESSION_TTL_DAYS) || 30) * 24 * 3600 * 1000;
}

/** Without trailing slashes (a loop, not a regular expression: `/\/+$/` backtracks on long runs of slashes). */
function trimSlashes(text: string): string {
  let end = text.length;
  while (end > 0 && text[end - 1] === "/") end--;
  return text.slice(0, end);
}

/** The bearer token of the Authorization header, if any. */
function bearer(request: Request): string | null {
  const h = request.headers.get("Authorization");
  const m = h && /^Bearer\s+(\S.*)$/i.exec(h);
  return m ? m[1].trim() : null;
}

async function authenticate(request: Request, env: Env, token: string | null): Promise<Claims | null> {
  return token ? verifyToken(token, secrets(env)) : null;
}

function stubFor(env: Env, sessionId: string): DurableObjectStub<SessionObject> {
  return env.SESSIONS.get(env.SESSIONS.idFromName(sessionId)) as DurableObjectStub<SessionObject>;
}

// ---- routes -------------------------------------------------------------------------------------------------

async function createSession(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  if (!(await env.RL_CREATE.limit({ key: clientKey(request) })).success) return problem(429, TOO_MANY);
  if (!isJsonContentType(request.headers.get("Content-Type"))) return empty(415);
  const parsed = parseOptions(await readJson(request));
  if (!parsed.ok) {
    createRefused(request, env, ctx);
    return validationProblem("votingOptions", "The field VotingOptions is invalid.");
  }

  const hostId = crypto.randomUUID();
  const epoch = crypto.randomUUID();
  const expiresAt = Date.now() + sessionTtlMs(env);
  const lifetime = Math.min(lifetimeSeconds(env), Math.floor(sessionTtlMs(env) / 1000));
  const origin = {
    appVersion: appVersion(request),
    country: requestContext(request).country,
    // Sent only by an app whose user shares usage data.
    install: installId(request.headers.get("x-install-token")),
  };
  for (let attempt = 0; attempt < 6; attempt++) {
    const sessionId = generateSessionId();
    const r = await stubFor(env, sessionId).create({ sessionId, hostId, options: parsed.value, epoch, expiresAt, ...origin });
    if (r === "exists") continue;
    const token = await issueToken(env.JWT_SECRET, { sessionId, audienceId: hostId, role: "Host", epoch }, lifetime);
    return json({ sessionId, userId: hostId, accessToken: { token, type: "Bearer", expires: lifetime } });
  }
  return problem(500, SERVER_ERROR);
}

async function joinSession(request: Request, env: Env, ctx: ExecutionContext, sessionId: string): Promise<Response> {
  const miss = async () => {
    // Only the recording is limited. A correct code is answered whatever the misses, so refusing them would guard nothing, and a
    // hall with a dead link would be told "busy" instead of "no such session".
    try {
      if ((await env.RL_JOIN_MISS.limit({ key: clientKey(request) })).success) joinFailed(request, env, ctx);
    } catch (e) {
      // The answer matters more than the record: the page ends a session on this 404.
      console.error("RL_JOIN_MISS", e);
    }
    return problem(404, SESSION_NOT_FOUND, `The session '${sessionId}' does not exist.`);
  };
  // Counted before the code is looked up: a limit that is only consulted on a miss still answers a correct guess. It is high because a whole hall can share one address.
  if (!(await env.RL_JOIN.limit({ key: clientKey(request) })).success) return problem(429, TOO_MANY);
  if (!ID_RE.test(sessionId)) return miss();
  const audienceId = crypto.randomUUID();
  const r = await stubFor(env, sessionId).join(audienceId, requestContext(request));
  if (r.status !== "ok") return miss();
  // A token never outlives its session.
  const lifetime = Math.min(lifetimeSeconds(env), Math.floor((r.expiresAt - Date.now()) / 1000));
  if (lifetime < 1) return miss();
  const token = await issueToken(env.JWT_SECRET, { sessionId, audienceId, role: "Audience", epoch: r.epoch }, lifetime);
  return json({ votingOptions: r.options, userId: audienceId, accessToken: { token, type: "Bearer", expires: lifetime } });
}

async function castVote(request: Request, env: Env, sessionId: string): Promise<Response> {
  const claims = await authenticate(request, env, bearer(request));
  if (!claims) return unauthorized();
  if (claims.role !== "Audience") return empty(403);
  if (!isJsonContentType(request.headers.get("Content-Type"))) return empty(415);
  const parsed = parseVote(await readJson(request));
  if (!parsed.ok) return validationProblem("vote", "The field Vote is invalid.");
  if (claims.session_id !== sessionId) return forbiddenForSession();
  // The session object limits each member too, but it has to be woken to say no; this stops a flood with one token before it.
  // It fails open: a limiter that is broken must not lose reactions, and the object's own limit still holds.
  let allowed = true;
  try {
    allowed = (await env.RL_VOTE.limit({ key: claims.audience_id })).success;
  } catch (e) {
    console.error("RL_VOTE", e);
  }
  if (!allowed) return problem(429, "Too many votes. Slow down.");
  const r = await stubFor(env, sessionId).vote(claims.audience_id, claims.epoch, parsed.value);
  switch (r) {
    case "ok":
      return empty(200);
    case "badOption":
      return validationProblem("vote", "The field Vote is invalid.");
    case "tooFast":
      return problem(429, "Too many votes. Slow down.");
    default:
      return forbiddenForSession();
  }
}

async function endSession(request: Request, env: Env, sessionId: string): Promise<Response> {
  const claims = await authenticate(request, env, bearer(request));
  if (!claims) return unauthorized();
  if (claims.role !== "Host") return empty(403);
  if (claims.session_id !== sessionId) return forbiddenForSession();
  const r = await stubFor(env, sessionId).end(claims.epoch);
  return r === "ok" ? empty(200) : forbiddenForSession();
}

async function sessionStream(request: Request, env: Env): Promise<Response> {
  const claims = await authenticate(request, env, bearer(request));
  if (!claims) return unauthorized();
  // Only the presenter reads the stream. Audience tokens are handed to anyone who types a session code, so letting them
  // open streams would let one of them take all the stream slots of the session and lock the presenter out.
  if (claims.role !== "Host") return empty(403);
  if (!(await env.RL_STREAM.limit({ key: clientKey(request) })).success) return problem(429, TOO_MANY);
  return stubFor(env, claims.session_id).fetch(
    new Request("https://session.plodo.internal/stream", {
      headers: { "x-plodo-epoch": claims.epoch, "x-plodo-exp": String(claims.exp) },
      signal: request.signal,
    }),
  );
}

// ---- routing --------------------------------------------------------------------------------------------------

async function route(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  const url = new URL(request.url);
  const path = trimSlashes(url.pathname) || "/";
  const m = request.method;

  if (path === "/health") return m === "GET" ? new Response("Healthy", { headers: { "content-type": "text/plain; charset=utf-8" } }) : empty(405, { Allow: "GET" });
  if (path === "/session-stream") return m === "GET" ? sessionStream(request, env) : empty(405, { Allow: "GET" });

  if (path === "/v1/sessions") return m === "POST" ? createSession(request, env, ctx) : empty(405, { Allow: "POST" });
  let g = /^\/v1\/sessions\/([^/]+)$/.exec(path);
  if (g) {
    const id = segment(g[1]);
    if (id === null) return empty(404);
    return m === "DELETE" ? endSession(request, env, id) : empty(405, { Allow: "DELETE" });
  }
  g = /^\/v1\/sessions\/([^/]+)\/audience$/.exec(path);
  if (g) {
    const id = segment(g[1]);
    if (id === null) return empty(404);
    return m === "POST" ? joinSession(request, env, ctx, id) : empty(405, { Allow: "POST" });
  }
  g = /^\/v1\/sessions\/([^/]+)\/votes$/.exec(path);
  if (g) {
    const id = segment(g[1]);
    if (id === null) return empty(404);
    return m === "POST" ? castVote(request, env, id) : empty(405, { Allow: "POST" });
  }
  // The old site's files (2020): a browser that cached its page keeps asking for them. See staleClient.ts.
  if (/^\/js\/[^/]+\.js$/.test(path)) return staleScript();
  if (/^\/css\/[^/]+\.css$/.test(path)) return staleStyle();

  if (path === "/v1/app/latest") {
    if (m !== "GET") return empty(405, { Allow: "GET" });
    latestRequested(request, env, ctx);
    return appLatest(env, ctx);
  }

  if (path === "/v1/app/events") {
    if (m !== "POST") return empty(405, { Allow: "POST" });
    if (!(await env.RL_EVENTS.limit({ key: clientKey(request) })).success) return problem(429, TOO_MANY);
    return appEvents(request, env, ctx);
  }

  if (path.startsWith("/v1/")) return empty(404);
  if (path.startsWith("/media/")) {
    const res = await media(request, env.ASSETS);
    // A player asks for the start first: all of it (bytes=0-), or Safari two bytes (bytes=0-1).
    if (m === "GET" && res.status === 206 && path.endsWith(".mp4") && /^bytes=0-1?$/.test(request.headers.get("Range") ?? "")) {
      trackVisitor(env, ctx, request, "video_played", "home", {});
    }
    return res;
  }
  if (path === "/go" || path.startsWith("/go/")) {
    const target = path.slice("/go/".length);
    if (target !== "macos" && target !== "windows") return empty(404);
    return m === "GET" || m === "HEAD" ? goTo(target, request, env, ctx) : empty(405, { Allow: "GET, HEAD" });
  }
  const res = await siteFile(request, env);
  // As good as a throw: the last resort below answers instead.
  if (res.status >= 500) throw new Error(`assets answered ${res.status}`);
  pageLoad(request, path, env, ctx);
  return res;
}

const NOT_FOUND = () =>
  new Response("Not found", {
    status: 404,
    headers: { "content-type": "text/plain; charset=utf-8", "cache-control": "no-store", "x-content-type-options": "nosniff" },
  });

/**
 * A file of the site, or index.html for an address that is no file: the single page app's pages. A file of the build
 * (`/assets/*`, hashed names) that is not there, such as an older or newer build's around a deploy, is a 404 that nothing
 * keeps: `_headers` calls everything there immutable, so anything else would be kept as that file for a year. A missing
 * text, JSON or XML file, or anything under `/.well-known/`, is a 404 too: crawlers and agents ask for those by name, and
 * would read the page as a broken one.
 */
async function siteFile(request: Request, env: Env): Promise<Response> {
  const res = await env.ASSETS.fetch(request);
  // Only a GET or HEAD gets the app's page: a request with a body has used it up on the first look.
  if (res.status !== 404 || (request.method !== "GET" && request.method !== "HEAD")) return res;
  const { pathname } = new URL(request.url);
  if (pathname.startsWith("/assets/") || pathname.startsWith("/.well-known/") || /\.(txt|json|xml)$/i.test(pathname)) return NOT_FOUND();
  return env.ASSETS.fetch(new Request(new URL("/", request.url), request));
}

/**
 * The last resort for anything that is not the API: the static page, whatever else broke, and if even that fails a small
 * page that loads itself again. Someone who scanned a QR code must never be shown a problem document.
 */
async function pageAnyway(request: Request, env: Env): Promise<Response> {
  try {
    const res = await siteFile(request, env);
    if (res.status < 500) return res;
  } catch (e) {
    console.error("assets", e);
  }
  // Random, so that a hall does not come back in the same second.
  const seconds = 45 + Math.floor(Math.random() * 45);
  const html = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><meta http-equiv="refresh" content="${seconds}"><title>plodo</title><style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#fbfcff}body{flex-direction:column;text-align:center;color:#3d4663;font:1.0625rem/1.6 system-ui,sans-serif}p{margin:0;padding:0 1rem}span{font-size:1.5rem;margin-right:.4rem}a{font-size:3rem;line-height:1;color:#0000cd;text-decoration:none;padding:1rem}@media (prefers-color-scheme:dark){body{background:#02022a;color:#cfd6f5}a{color:#c3d3ff}}</style><p role="status"><span aria-hidden="true">&#128584;</span>Give us a moment. This page tries again by itself.</p><a href="" aria-label="Reload">&#8635;</a></html>`;
  return new Response(html, {
    status: 503,
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "no-store",
      "retry-after": String(seconds),
      "content-security-policy": "default-src 'none'; style-src 'unsafe-inline'",
    },
  });
}

/** QA must stay out of search engines: all of it, not only the pages that carry the robots meta tag. */
function hideFromRobots(res: Response): Response {
  const hidden = new Response(res.body, res);
  hidden.headers.set("X-Robots-Tag", "noindex, nofollow");
  return hidden;
}

const app = {
  async fetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    const url = new URL(request.url);
    const isApi = url.pathname.startsWith("/v1/") || url.pathname === "/session-stream" || url.pathname === "/health";
    if (isApi && request.method === "OPTIONS") return preflight(request, env);
    let res: Response;
    try {
      res = await route(request, env, ctx);
    } catch (e) {
      console.error("unhandled", e);
      res = isApi ? problem(500, SERVER_ERROR) : await pageAnyway(request, env);
    }
    if (!isApi) return res;
    if (url.pathname !== "/session-stream") res = withCors(res, request, env);
    res = new Response(res.body, res);
    if (!res.headers.has("cache-control")) res.headers.set("cache-control", "no-store");
    res.headers.set("X-Content-Type-Options", "nosniff");
    return res;
  },
} satisfies ExportedHandler<Env>;

export default {
  async fetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    if (!env.NOINDEX) return app.fetch(request, env, ctx);
    if (new URL(request.url).pathname === "/robots.txt") {
      return hideFromRobots(new Response("User-agent: *\nDisallow: /\n", { headers: { "content-type": "text/plain; charset=utf-8" } }));
    }
    return hideFromRobots(await app.fetch(request, env, ctx));
  },
} satisfies ExportedHandler<Env>;

export type { Role };
