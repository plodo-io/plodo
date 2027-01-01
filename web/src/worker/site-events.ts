// The events of the site (docs/web/ANALYTICS.md). Nothing here throws or is waited for, and a
// request is only looked at when there is a POSTHOG_TOKEN.
import { sendNow } from "./analytics";
import { appLatest } from "./app";
import type { Env } from "./env";
import { appVersion, requestContext, visitorPlace } from "./request-context";

export type Page = "home" | "privacy" | "terms";

/** The address a visitor's event names: made from the kind of page, never from the request. */
const PATHS: Record<Page, string> = { home: "/", privacy: "/privacy", terms: "/terms" };

const PAGES = new Map<string, Page>([
  ["/", "home"],
  ["/start", "home"],
  ["/privacy", "privacy"],
  ["/terms", "terms"],
]);

function safely(env: Env, fn: () => void): void {
  if (!env.POSTHOG_TOKEN) return;
  try {
    fn();
  } catch {
    // Analytics must not fail a request.
  }
}

/** One event about no one in particular: a new random id each time. */
export function track(env: Env, ctx: ExecutionContext, name: string, properties: Record<string, unknown>): void {
  safely(env, () => sendNow(env, ctx, { distinctId: crypto.randomUUID(), event: name, properties }));
}

/**
 * One event of a visitor, counted without a cookie: PostHog makes a daily anonymous id from the IP address and the browser
 * string, and drops both. These are the only events that carry them.
 */
export function trackVisitor(
  env: Env,
  ctx: ExecutionContext,
  request: Request,
  name: string,
  page: Page,
  properties: Record<string, unknown>,
): void {
  safely(env, () => {
    const ip = request.headers.get("CF-Connecting-IP");
    const agent = request.headers.get("User-Agent");
    if (!ip || !agent) return;
    const { country, browser, os, device, referrer_host, utm_source, utm_medium, utm_campaign } = requestContext(request);
    sendNow(env, ctx, {
      distinctId: "$posthog_cookieless",
      event: name,
      properties: {
        $cookieless_mode: true,
        $ip: ip,
        $raw_user_agent: agent,
        $host: "www.plodo.io",
        $current_url: `https://www.plodo.io${PATHS[page]}`,
        $pathname: PATHS[page],
        ...(referrer_host && { $referring_domain: referrer_host, $referrer: `https://${referrer_host}/` }),
        utm_source,
        utm_medium,
        utm_campaign,
        $geoip_country_code: country,
        ...visitorPlace(request),
        $browser: browser,
        $os: os,
        $device_type: device,
        ...properties,
      },
    });
  });
}

/** A join answered 404. Never the code. */
export function joinFailed(request: Request, env: Env, ctx: ExecutionContext): void {
  safely(env, () => {
    const { country, device } = requestContext(request);
    track(env, ctx, "join_failed", { country, device });
  });
}

/** Create answered 400. */
export function createRefused(request: Request, env: Env, ctx: ExecutionContext): void {
  safely(env, () =>
    track(env, ctx, "session_create_refused", { app_version: appVersion(request), country: requestContext(request).country }),
  );
}

/** Who asks for the newest release: the site's page, the presenter app, or something else. */
export function latestRequested(request: Request, env: Env, ctx: ExecutionContext): void {
  safely(env, () => {
    const version = appVersion(request);
    const fromSite = request.headers.has("Origin") || request.headers.has("Sec-Fetch-Mode");
    track(env, ctx, "latest_requested", {
      from: fromSite ? "site" : version ? "app" : "other",
      app_version: version,
      country: requestContext(request).country,
    });
  });
}

/** A page is being served. `path` has no trailing slash. */
export function pageLoad(request: Request, path: string, env: Env, ctx: ExecutionContext): void {
  safely(env, () => {
    if (request.method !== "GET" || !request.headers.get("Accept")?.includes("text/html")) return;
    // The API hosts serve the site's files too; a look at them is not a visit.
    if (new URL(request.url).hostname.startsWith("api")) return;
    const page = PAGES.get(path);
    if (page) return trackVisitor(env, ctx, request, "$pageview", page, {});
    // These addresses can hold a session code: the segment is only matched, never taken out.
    const kind = /^\/start\/[^/]+$/.test(path) ? "join" : /^\/session(\/[^/]+)?$/.test(path) ? "session" : undefined;
    if (!kind) return;
    const { country, device, os, browser, language } = requestContext(request);
    track(env, ctx, "page_load", { page: kind, country, device, os, browser, language });
  });
}

/** `/go/macos` and `/go/windows`: on to the newest release's file, or to the list of releases when there is none to name. */
export async function goTo(target: "macos" | "windows", request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  // HEAD is a link checker or the deploy's smoke test, not a click.
  if (request.method === "GET") trackVisitor(env, ctx, request, "download_click", "home", { target });
  let location = `https://github.com/${env.RELEASE_REPO}/releases`;
  try {
    const latest = await appLatest(env, ctx);
    if (latest.ok) {
      const files = (await latest.json()) as { macOS?: { path: string }; windows?: { path: string } };
      const path = files[target === "macos" ? "macOS" : "windows"]?.path;
      // Checked and percent-encoded by appLatest, so a header can carry it.
      if (path) location = path;
    }
  } catch {
    // The list of releases still has the file.
  }
  return new Response(null, { status: 302, headers: { location, "cache-control": "no-store" } });
}
