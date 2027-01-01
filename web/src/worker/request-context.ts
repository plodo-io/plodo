// What a request says about where it came from. Every value is from a fixed set or matches a strict pattern, else it is
// absent: nothing a client writes reaches an event as free text.
import { ID_RE } from "./ids";

export interface RequestContext {
  country?: string;
  device?: "desktop" | "mobile" | "tablet" | "bot";
  os?: "windows" | "macos" | "ios" | "android" | "linux" | "other";
  browser?: "chrome" | "safari" | "firefox" | "edge" | "other";
  language?: string;
  referrer_host?: string;
  utm_source?: string;
  utm_medium?: string;
  utm_campaign?: string;
}

// Order matters: a Googlebot says Android, an iPhone says "like Mac OS X", Android says Linux, Edge says Chrome and
// Chrome says Safari.
const BOT = /(?<!cu)bot|crawl|spider|slurp|facebookexternalhit|^curl\/|HeadlessChrome|Lighthouse|python-requests|Wget|BingPreview/i;
const OS: [RegExp, NonNullable<RequestContext["os"]>][] = [
  [/iPhone|iPad|iPod/, "ios"],
  [/Android/, "android"],
  [/Windows/, "windows"],
  [/Macintosh|Mac OS X/, "macos"],
  [/Linux/, "linux"],
];
const BROWSER: [RegExp, NonNullable<RequestContext["browser"]>][] = [
  [/Edg(e|A|iOS)?\//, "edge"],
  [/Firefox\/|FxiOS\//, "firefox"],
  [/Chrome\/|CriOS\//, "chrome"],
  [/Safari\//, "safari"],
];

function userAgent(ua: string): Pick<RequestContext, "device" | "os" | "browser"> {
  const tablet = /iPad|Tablet/.test(ua) || (/Android/.test(ua) && !/Mobi/.test(ua));
  return {
    device: BOT.test(ua) ? "bot" : tablet ? "tablet" : /Mobi|iPhone|iPod/.test(ua) ? "mobile" : "desktop",
    os: OS.find(([re]) => re.test(ua))?.[1] ?? "other",
    browser: BROWSER.find(([re]) => re.test(ua))?.[1] ?? "other",
  };
}

/** The hostname of another site. Never an IP address, never our own. */
function referrerHost(referer: string): string | undefined {
  let host: string;
  try {
    host = new URL(referer).hostname;
  } catch {
    return undefined;
  }
  if (!/^[a-z0-9.-]{1,100}$/.test(host) || !host.includes(".")) return undefined;
  if (!/[a-z]/.test(host.slice(host.lastIndexOf(".") + 1))) return undefined;
  return host === "plodo.io" || host.endsWith(".plodo.io") ? undefined : host;
}

/** A campaign tag; one shaped like a session code is dropped, as a code must never reach an event. */
function utm(value: string | null): string | undefined {
  return value && /^[A-Za-z0-9_.-]{1,40}$/.test(value) && !ID_RE.test(value.toUpperCase()) ? value : undefined;
}

export function requestContext(request: Request): RequestContext {
  const header = (name: string) => request.headers.get(name) ?? "";
  const country = (request.cf as { country?: unknown } | undefined)?.country;
  const language = header("accept-language").split(/[,;]/)[0]!.trim().split("-")[0]!.toLowerCase();
  const query = new URL(request.url).searchParams;
  const ua = header("user-agent");

  const all: RequestContext = {
    country: typeof country === "string" && /^([A-Z]{2}|T1)$/.test(country) ? country : undefined,
    ...(ua ? userAgent(ua) : {}),
    language: /^[a-z]{2,3}$/.test(language) ? language : undefined,
    referrer_host: referrerHost(header("referer")),
    utm_source: utm(query.get("utm_source")),
    utm_medium: utm(query.get("utm_medium")),
    utm_campaign: utm(query.get("utm_campaign")),
  };
  return Object.fromEntries(Object.entries(all).filter(([, v]) => v !== undefined)) as RequestContext;
}

/** A place name as Cloudflare gives it: letters, marks, digits, spaces and the punctuation names are written with. */
const PLACE = /^[\p{L}\p{M}\p{N} .,'’()/-]{1,80}$/u;

/**
 * Where Cloudflare places the request, as PostHog's own property names. Apart from `requestContext`, so that only the
 * visitor events that ask for it carry a city.
 */
export function visitorPlace(request: Request) {
  const cf = request.cf as { city?: unknown; region?: unknown; regionCode?: unknown } | undefined;
  const match = (value: unknown, re: RegExp) => (typeof value === "string" && re.test(value) ? value : undefined);
  return {
    $geoip_city_name: match(cf?.city, PLACE),
    $geoip_subdivision_1_name: match(cf?.region, PLACE),
    $geoip_subdivision_1_code: match(cf?.regionCode, /^[A-Z0-9]{1,3}$/),
  };
}

/** `value` if it is a version of the presenter app. Every part has a limited length. */
export function version(value: unknown): string | undefined {
  return typeof value === "string" && /^\d{1,5}\.\d{1,5}\.\d{1,5}(-(alpha|beta|rc|dev|nightly)(\.\d{1,8}){0,3})?$/.test(value) ? value : undefined;
}

/** The presenter app's version, from the header it sends with every request. */
export function appVersion(request: Request): string | undefined {
  return version(request.headers.get("x-app-version"));
}

/** `value` in lower case if it is a UUID: the random ID of an installation that shares usage data. */
export function installId(value: unknown): string | undefined {
  return typeof value === "string" && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(value)
    ? value.toLowerCase()
    : undefined;
}
