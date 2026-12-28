// `POST /v1/app/events`: the usage events of a presenter app whose user said yes (docs/superpowers/specs/2026-12-28-usage-events.md).
// Anyone can post here, so only listed names, properties and values are passed on; the rest is dropped.
import { sendBatch } from "./analytics";
import type { Env } from "./env";
import { installId, requestContext, version } from "./request-context";
import { isJsonContentType, readJson } from "./validate";
import { problem } from "./problem";

export const MAX_EVENTS = 50;
const MAX_AGE_SECONDS = 24 * 3600;
const MAX_DISPLAYS = 64;

/** A property's value if it is one of those listed, else undefined. */
type Check = (value: unknown, props: Record<string, unknown>) => unknown;

const oneOf =
  (...allowed: string[]): Check =>
  (v) =>
    typeof v === "string" && allowed.includes(v) ? v : undefined;

const flag: Check = (v) => (typeof v === "boolean" ? v : undefined);

const whole = (v: unknown, min: number, max: number) =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : undefined;

/** The settings and what each can be set to. */
const SETTINGS = new Map<unknown, Check>([
  ["layout", oneOf("bottom-right", "bottom-left", "full-width", "all-sides")],
  ["glow", flag],
  ["density", oneOf("calm", "lively", "full")],
  ["celebrate", flag],
  ["pinned", flag],
  ["display", oneOf("changed")],
]);

const capability = oneOf("supported", "unsupported", "failed");

/** The events of the app and their properties. Maps, so that a name like `constructor` finds nothing. */
const EVENTS = new Map<unknown, Map<string, Check>>(
  Object.entries<Record<string, Check>>({
    app_opened: { first_run: flag, displays: (v) => whole(v, 0, MAX_DISPLAYS) },
    tour_done: { left: oneOf("finished", "skipped"), page: oneOf("welcome", "what", "how", "where", "support") },
    overlay_checked: { click_through: capability, on_top: capability, placement: capability },
    setting_changed: {
      name: (v) => (SETTINGS.has(v) ? v : undefined),
      value: (v, props) => SETTINGS.get(props.name)?.(v, props),
    },
    invite_used: { how: oneOf("code", "qr", "page") },
    recap_copied: {},
    failed: {
      what: oneOf("create", "stream", "end", "update_check", "update_download", "update_restart"),
      status: (v, props) => (props.what === "create" || props.what === "end" ? whole(v, 100, 599) : undefined),
    },
    update_answered: { step: oneOf("install", "restart"), accept: flag },
    link_opened: { link: oneOf("support", "issue", "source", "licences", "site", "terms", "privacy") },
  }).map(([name, checks]) => [name, new Map(Object.entries(checks))]),
);

const os = oneOf("macos", "windows", "linux");
const channel = oneOf("direct", "store");

const record = (v: unknown): Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Record<string, unknown>) : {};

/** The app's time of the event (Unix seconds); now if it is older than a day, in the future or not a time. */
function when(at: unknown, now: number): Date {
  const seconds = whole(at, Math.floor(now / 1000) - MAX_AGE_SECONDS, Math.floor(now / 1000));
  return new Date(seconds === undefined ? now : seconds * 1000);
}

function forward(request: Request, env: Env, ctx: ExecutionContext, install: string, body: Record<string, unknown>): void {
  try {
    const { os_version: osVersion } = body;
    const common = {
      app_version: version(body.app_version),
      os: os(body.os, body),
      os_version: typeof osVersion === "string" && /^\d{1,5}\.\d{1,5}$/.test(osVersion) ? osVersion : undefined,
      channel: channel(body.channel, body),
      $geoip_country_code: requestContext(request).country,
    };
    const now = Date.now();
    const events = (body.events as unknown[]).flatMap((item) => {
      const { name, props, at } = record(item);
      const checks = EVENTS.get(name);
      if (!checks) return [];
      const given = record(props);
      const properties: Record<string, unknown> = {};
      for (const [key, check] of checks) {
        const value = Object.hasOwn(given, key) ? check(given[key], given) : undefined;
        if (value !== undefined) properties[key] = value;
      }
      // The common ones last: nothing of an event's own can replace them.
      return [{ distinctId: install, event: name as string, properties: { ...properties, ...common }, timestamp: when(at, now) }];
    });
    sendBatch(env, ctx, events);
  } catch {
    // Analytics must not fail a request.
  }
}

/** 204 whether or not anything is passed on; 400 for an envelope that is not one. The caller has counted the request. */
export async function appEvents(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
  if (!isJsonContentType(request.headers.get("Content-Type"))) return new Response(null, { status: 415 });
  const body = record(await readJson(request));
  const install = installId(body.install);
  if (!install || !Array.isArray(body.events) || body.events.length > MAX_EVENTS) return problem(400, "Malformed usage events.");
  forward(request, env, ctx, install, body);
  return new Response(null, { status: 204 });
}
