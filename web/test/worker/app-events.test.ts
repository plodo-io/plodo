/** `POST /v1/app/events`, and the install ID on a presenter's session events. */
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { env } from "cloudflare:workers";
import { evictDurableObject, runInDurableObject } from "cloudflare:test";
import worker from "../../src/worker/index";
import type { Env } from "../../src/worker/env";
import appEventsJson from "../fixtures/app-events.json?raw";
import wranglerConfig from "../../wrangler.jsonc?raw";
import { SseReader, call, endSession, joinSession, openStream, postJson, sessionStub, vote, type Created } from "./helpers";
import { fakeContext, fakePostHog, type FakePostHog, type SentEvent } from "./fake-posthog";

const vars = env as unknown as Env;
const INSTALL = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";
// An address per test, so that the rate limit only meets the test that asks for it.
let IP = "";
let address = 0;
const TEXT = "Anna's secret ABC-DEF";

beforeEach(() => {
  IP = `203.0.113.${++address}`;
  vars.POSTHOG_TOKEN = "phc_test";
  vars.ANALYTICS_FLUSH_MS = 60_000;
});
afterEach(() => {
  vi.restoreAllMocks();
  vars.POSTHOG_TOKEN = "";
  delete vars.ANALYTICS_FLUSH_MS;
});

interface Init {
  body?: unknown;
  raw?: BodyInit;
  method?: string;
  headers?: Record<string, string>;
  country?: string;
  overrides?: Partial<Env>;
}

/** One request as the app sends it. `settled` resolves when the events are sent. */
async function post(init: Init = {}) {
  const { method = "POST", headers, country = "DK", overrides } = init;
  const request = new Request("https://api.example.test/v1/app/events", {
    method,
    headers: { "Content-Type": "application/json", "CF-Connecting-IP": IP, ...headers },
    body: method === "POST" ? (init.raw ?? JSON.stringify(init.body)) : undefined,
    cf: { country },
  } as RequestInit);
  const { ctx, settled } = fakeContext();
  const res = await worker.fetch(request, { ...vars, ...overrides }, ctx);
  return { res, settled };
}

async function send(init: Init = {}): Promise<Response> {
  const { res, settled } = await post(init);
  await settled();
  return res;
}

const now = () => Math.floor(Date.now() / 1000);

const envelope = (events: unknown, over: Record<string, unknown> = {}) => ({
  install: INSTALL,
  app_version: "2.0.0",
  os: "macos",
  os_version: "15.3",
  channel: "direct",
  events,
  ...over,
});

const ev = (name: unknown, props: unknown = {}, at: unknown = now()) => ({ name, props, at });

/** An event's properties without what the library adds to every event. */
const own = (e: SentEvent) =>
  Object.fromEntries(
    Object.entries(e.properties).filter(([k]) => !["$lib", "$lib_version", "$geoip_disable", "$is_server"].includes(k)),
  );

const COMMON = { app_version: "2.0.0", os: "macos", os_version: "15.3", channel: "direct", $geoip_country_code: "DK" };

/** Every name and value the app can send. A Rust test keeps the file equal to the app's own types (plodo-core, src/app/tests.rs). */
const LISTED = (JSON.parse(appEventsJson) as { name: string; props: Record<string, unknown> }[]).map(
  ({ name, props }): [string, Record<string, unknown>] => [name, props],
);

it("a_batch_is_forwarded_in_one_request", async () => {
  const posthog = fakePostHog();
  const at = now() - 100;
  const res = await send({ body: envelope([ev("app_opened", { first_run: true, displays: 2 }, at), ev("recap_copied", {}, at + 1)]) });
  expect(res.status).toBe(204);
  expect(await res.text()).toBe("");
  expect(posthog.requests).toHaveLength(1);
  const [first, second] = posthog.events();
  expect([first!.event, second!.event]).toEqual(["app_opened", "recap_copied"]);
  for (const e of [first!, second!]) {
    expect(e.distinct_id).toBe(INSTALL);
    expect(e.options).toEqual({ process_person_profile: false });
  }
  expect(own(first!)).toEqual({ ...COMMON, first_run: true, displays: 2 });
  expect(own(second!)).toEqual(COMMON);
  expect(Date.parse(first!.timestamp)).toBe(at * 1000);
  expect(posthog.text()).not.toContain(IP);
});

it("every listed value passes", async () => {
  const posthog = fakePostHog();
  expect(LISTED.length).toBeLessThanOrEqual(50);
  await send({ body: envelope(LISTED.map(([name, props]) => ev(name, props))) });
  expect(posthog.events().map((e) => [e.event, own(e)])).toEqual(LISTED.map(([name, props]) => [name, { ...props, ...COMMON }]));
});

it("only_listed_values_pass", async () => {
  const posthog = fakePostHog();
  const junk = [TEXT, 1.5, -1, true, null, ["code"], { a: TEXT }, "constructor", "__proto__", "toString"];
  const names = LISTED.map(([name]) => name);
  const events = [
    // Unknown names, the object's own members among them.
    ...[TEXT, "constructor", "__proto__", "toString", "", 7, null].map((name) => ev(name, { how: "code" })),
    // Not events at all.
    TEXT,
    null,
    7,
    [],
  ];
  const res = await send({ body: envelope(events) });
  expect(res.status).toBe(204);
  expect(posthog.events()).toEqual([]);

  // Free text in every listed property, and properties nobody listed.
  const extra = { [TEXT]: TEXT, $set: { name: TEXT }, $ip: IP, $process_person_profile: true, $geoip_country_code: "XX", app_version: TEXT };
  for (const value of junk) {
    const bad = [...new Map(LISTED).entries()].map(([name, props]) =>
      ev(name, { ...Object.fromEntries(Object.keys(props).map((k) => [k, value])), ...extra, ["constructor"]: value }),
    );
    await send({ body: envelope(bad) });
  }
  const sent = posthog.events();
  expect(new Set(sent.map((e) => e.event))).toEqual(new Set(names));
  for (const e of sent) {
    const props = own(e);
    // `true` and `["code"]` are junk except where a switch is listed.
    for (const [k, v] of Object.entries(props)) {
      if (k in COMMON) expect(v).toBe(COMMON[k as keyof typeof COMMON]);
      else expect([e.event, k, v]).toEqual([e.event, expect.stringMatching(/^(first_run|accept)$/), true]);
    }
  }
  expect(posthog.text()).not.toContain("secret");
  expect(posthog.text()).not.toContain(IP);
});

it.each<[string, unknown, Record<string, unknown>]>([
  ["a value of another setting", { name: "glow", value: "bottom-left" }, { name: "glow" }],
  ["a switch for the layout", { name: "layout", value: true }, { name: "layout" }],
  ["a value without a name", { value: true }, {}],
  ["a value of an unknown setting", { name: TEXT, value: true }, {}],
])("setting_changed: %s is dropped", async (_, props, kept) => {
  const posthog = fakePostHog();
  await send({ body: envelope([ev("setting_changed", props)]) });
  expect(own(posthog.events()[0]!)).toEqual({ ...COMMON, ...kept });
});

it.each<[unknown, unknown]>([
  [{ what: "stream", status: 500 }, { what: "stream" }],
  [{ status: 500 }, {}],
  [{ what: "create", status: 99 }, { what: "create" }],
  [{ what: "create", status: 600 }, { what: "create" }],
  [{ what: "create", status: "429" }, { what: "create" }],
])("failed: a status only of a create or an end, and in range: %o", async (props, kept) => {
  const posthog = fakePostHog();
  await send({ body: envelope([ev("failed", props)]) });
  expect(own(posthog.events()[0]!)).toEqual({ ...COMMON, ...(kept as object) });
});

it("strings are not switches, and counts are small whole numbers", async () => {
  const posthog = fakePostHog();
  await send({
    body: envelope([
      ev("app_opened", { first_run: "true", displays: "2" }),
      ev("app_opened", { first_run: 1, displays: 65 }),
      ev("app_opened", { displays: 2.5 }),
      ev("invite_used", null),
      ev("invite_used", TEXT),
    ]),
  });
  for (const e of posthog.events()) expect(own(e)).toEqual(COMMON);
  expect(posthog.events()).toHaveLength(5);
});

it("a bad value of the envelope is left out", async () => {
  const posthog = fakePostHog();
  const over = { app_version: TEXT, os: "beos", os_version: "15.3 " + TEXT, channel: "shop", user: TEXT };
  await send({ body: envelope([ev("recap_copied")], over), country: TEXT });
  expect(own(posthog.events()[0]!)).toEqual({});
  await send({ body: envelope([ev("recap_copied")], { os: "linux", os_version: "6.8", channel: "store" }), country: "SE" });
  expect(own(posthog.events()[1]!)).toEqual({
    app_version: "2.0.0",
    os: "linux",
    os_version: "6.8",
    channel: "store",
    $geoip_country_code: "SE",
  });
  expect(posthog.text()).not.toContain("secret");
});

it("the install ID is written in lower case", async () => {
  const posthog = fakePostHog();
  await send({ body: envelope([ev("recap_copied")], { install: INSTALL.toUpperCase() }) });
  expect(posthog.events()[0]!.distinct_id).toBe(INSTALL);
});

it("a time older than a day, in the future or not a time is now", async () => {
  const posthog = fakePostHog();
  const times = [now() - 90_000, now() + 3600, 0, -1, 1e30, 1.5, "yesterday", null, undefined];
  const before = Date.now();
  await send({ body: envelope(times.map((at) => ({ name: "recap_copied", props: {}, at }))) });
  const sent = posthog.events();
  expect(sent).toHaveLength(times.length);
  for (const e of sent) {
    expect(Date.parse(e.timestamp)).toBeGreaterThanOrEqual(before - 1000);
    expect(Date.parse(e.timestamp)).toBeLessThanOrEqual(Date.now() + 1000);
  }
  const old = now() - 86_000;
  await send({ body: envelope([ev("recap_copied", {}, old)]) });
  expect(Date.parse(posthog.events().at(-1)!.timestamp)).toBe(old * 1000);
});

it("limits", async () => {
  const posthog = fakePostHog();
  const fifty = Array.from({ length: 50 }, () => ev("recap_copied"));
  expect((await send({ body: envelope(fifty) })).status).toBe(204);
  expect(posthog.requests).toHaveLength(1);
  expect(posthog.events()).toHaveLength(50);
  expect((await send({ body: envelope([]) })).status).toBe(204);

  const padded = (bytes: number) => {
    const body = envelope([ev("recap_copied")], { pad: "" });
    return JSON.stringify({ ...body, pad: "a".repeat(bytes - JSON.stringify(body).length) });
  };
  expect((await send({ raw: padded(16 * 1024) })).status).toBe(204);

  const malformed: [string, Init][] = [
    ["51 events", { body: envelope([...fifty, ev("recap_copied")]) }],
    ["over 16 KB", { raw: padded(16 * 1024 + 1) }],
    ["not JSON", { raw: "{" }],
    ["empty", { raw: "" }],
    ["null", { body: null }],
    ["an array", { body: [] }],
    ["no events", { body: envelope(undefined) }],
    ["events not a list", { body: envelope({ length: 1 }) }],
    ["no install", { body: envelope(fifty, { install: undefined }) }],
    ["install not a UUID", { body: envelope(fifty, { install: TEXT }) }],
    ["install a number", { body: envelope(fifty, { install: 7 }) }],
    ["install with more after it", { body: envelope(fifty, { install: `${INSTALL}x` }) }],
  ];
  for (const [what, init] of malformed) expect((await send(init)).status, what).toBe(400);

  expect((await send({ body: envelope(fifty), headers: { "Content-Type": "text/plain" } })).status).toBe(415);
  const get = await send({ method: "GET" });
  expect(get.status).toBe(405);
  expect(get.headers.get("allow")).toBe("POST");
  expect(posthog.events()).toHaveLength(51);
});

it("a request over the limit per address is refused before it is read", async () => {
  const posthog = fakePostHog();
  const keys: string[] = [];
  const RL_EVENTS = {
    limit: async ({ key }: { key: string }) => {
      keys.push(key);
      return { success: false };
    },
  };
  const res = await send({ raw: "junk", overrides: { RL_EVENTS } });
  expect(res.status).toBe(429);
  expect(keys).toEqual([IP]);
  expect(posthog.requests).toEqual([]);
});

it("the limit is configured for both environments", async () => {
  const config = JSON.parse(wranglerConfig.replace(/^\s*\/\/.*$/gm, "")) as Record<string, any>;
  const limit = (list: { name: string }[]) => list.find((r) => r.name === "RL_EVENTS");
  expect(limit(config.ratelimits)).toEqual({ name: "RL_EVENTS", namespace_id: "1005", simple: { limit: 20, period: 60 } });
  expect(limit(config.env.staging.ratelimits)).toEqual({ name: "RL_EVENTS", namespace_id: "2005", simple: { limit: 20, period: 60 } });
  // The binding itself, as the runtime has it.
  const statuses: number[] = [];
  for (let i = 0; i < 41; i++) statuses.push((await send({ body: envelope([]), headers: { "CF-Connecting-IP": "198.51.100.1" } })).status);
  expect(statuses).toContain(429);
  expect(statuses[0]).toBe(204);
});

it.each(["hang", "503", "unreachable"] as const)("posthog_down_answers_204: %s", async (reply) => {
  fakePostHog(reply);
  vi.spyOn(console, "error").mockImplementation(() => {});
  // The answer does not wait for the sending, which is not awaited here.
  const { res } = await post({ body: envelope([ev("recap_copied")], { install: crypto.randomUUID() }) });
  expect(res.status).toBe(204);
});

it("without a token nothing is sent and the answers are the same", async () => {
  vars.POSTHOG_TOKEN = "";
  const posthog = fakePostHog();
  // Its own ID: a test before this one may still be retrying.
  const install = crypto.randomUUID();
  expect((await send({ body: envelope([ev("recap_copied")], { install }) })).status).toBe(204);
  expect((await send({ body: envelope(null) })).status).toBe(400);
  expect(posthog.text()).not.toContain(install);
});

// ---- the install ID on a session's events ----

async function create(headers: Record<string, string>): Promise<Created> {
  const res = await postJson("/v1/sessions", { votingOptions: ["👍"] }, { headers });
  expect(res.status).toBe(200);
  const body = (await res.json()) as { sessionId: string; userId: string; accessToken: { token: string } };
  return { sessionId: body.sessionId, userId: body.userId, token: body.accessToken.token, body };
}

const inside = <R>(sessionId: string, fn: (object: any, sql: SqlStorage) => R) =>
  runInDurableObject(sessionStub(sessionId), async (o: unknown, state: DurableObjectState) => fn(o, state.storage.sql));

const analyticsId = (sessionId: string) => inside(sessionId, (_, sql) => sql.exec("SELECT id FROM analytics").one().id as string);

async function present(s: Created) {
  const reader = new SseReader(await openStream(s.token));
  expect(await reader.next()).toBe(": connected\n\n");
  return reader;
}

/** A join, a vote, a second stream and both gone, then the end. */
async function talk(s: Created) {
  const first = await present(s);
  const second = await present(s);
  const a = await joinSession(s.sessionId);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  await first.cancel();
  await second.cancel();
  await vi.waitFor(async () => expect(await inside(s.sessionId, (o) => o.streamCount())).toBe(0), 5000);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);
}

async function sessionEvents(posthog: FakePostHog, id: string) {
  const mine = () => posthog.events().filter((e) => e.distinct_id === id);
  await vi.waitFor(() => expect(mine().map((e) => e.event)).toContain("session_ended"), 5000);
  return mine();
}

const installs = (events: SentEvent[]) => events.map((e) => [e.event, e.properties.install]);

const WITH_INSTALL = [
  ["session_created", INSTALL],
  ["session_started", INSTALL],
  ["session_reconnected", undefined],
  ["join", undefined],
  ["reaction", undefined],
  ["presenter_disconnected", undefined],
  ["session_ended", INSTALL],
];

it("install_id_only_on_presenter_events", async () => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": INSTALL.toUpperCase() });
  const id = await analyticsId(s.sessionId);
  await talk(s);
  const events = await sessionEvents(posthog, id);
  expect(installs(events)).toEqual(WITH_INSTALL);
  for (const e of events.filter((e) => !e.properties.install)) expect(e.properties).not.toHaveProperty("install");
});

it.each(["", TEXT, `${INSTALL}x`, `${INSTALL}, ${INSTALL}`])("an X-Install-Token that is no UUID is ignored: %s", async (value) => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": value });
  const id = await analyticsId(s.sessionId);
  await present(s);
  await endSession(s.sessionId, s.token);
  for (const e of await sessionEvents(posthog, id)) expect(e.properties).not.toHaveProperty("install");
  expect(posthog.text()).not.toContain("secret");
});

it("the install ID survives a restart of the session object", async () => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": INSTALL });
  const id = await analyticsId(s.sessionId);
  await inside(s.sessionId, (o) => o.analytics.client.flush());
  await evictDurableObject(sessionStub(s.sessionId));
  await present(s);
  await endSession(s.sessionId, s.token);
  expect(installs(await sessionEvents(posthog, id))).toEqual([
    ["session_created", INSTALL],
    ["session_started", INSTALL],
    ["session_ended", INSTALL],
  ]);
});

it("a row stored before the install column still records", async () => {
  const posthog = fakePostHog();
  const s = await create({});
  const id = await analyticsId(s.sessionId);
  await inside(s.sessionId, async (o, sql) => {
    await o.analytics.client.flush();
    // The table as the deploy before this one made it.
    const row = sql.exec("SELECT id, salt, created_at FROM analytics").one();
    sql.exec("DROP TABLE analytics");
    sql.exec("CREATE TABLE analytics (id TEXT, salt TEXT, created_at INTEGER, started_at INTEGER)");
    sql.exec("INSERT INTO analytics (id, salt, created_at) VALUES (?, ?, ?)", row.id, row.salt, row.created_at);
  });
  await evictDurableObject(sessionStub(s.sessionId));
  await talk(s);
  const events = await sessionEvents(posthog, id);
  expect(events.map((e) => e.event)).toEqual(WITH_INSTALL.map(([name]) => name));
  for (const e of events) expect(e.properties).not.toHaveProperty("install");
});

// ---- sharing is switched off while a session runs ----

const forget = (sessionId: string, token?: string) => call(`/v1/sessions/${sessionId}/install`, { method: "DELETE", token });

it.each(["before the stream", "after the start"])("the install ID can be removed: %s", async (when) => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": INSTALL });
  const id = await analyticsId(s.sessionId);
  if (when === "after the start") await present(s);
  const res = await forget(s.sessionId, s.token);
  expect(res.status).toBe(204);
  expect(await res.text()).toBe("");
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  expect(await inside(s.sessionId, (_, sql) => sql.exec("SELECT install FROM analytics").one().install)).toBeNull();
  if (when === "before the stream") await present(s);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);

  const events = await sessionEvents(posthog, id);
  // What was recorded before the switch keeps the ID.
  expect(installs(events)).toEqual([
    ["session_created", INSTALL],
    ["session_started", when === "after the start" ? INSTALL : undefined],
    ["session_ended", undefined],
  ]);
});

it("a removed install ID stays removed after a restart", async () => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": INSTALL });
  const id = await analyticsId(s.sessionId);
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  await inside(s.sessionId, (o) => o.analytics.client.flush());
  await evictDurableObject(sessionStub(s.sessionId));
  await present(s);
  await endSession(s.sessionId, s.token);
  expect(installs(await sessionEvents(posthog, id)).slice(1)).toEqual([
    ["session_started", undefined],
    ["session_ended", undefined],
  ]);
});

it("only the session's presenter removes its install ID", async () => {
  const s = await create({ "X-Install-Token": INSTALL });
  const other = await create({});
  const a = await joinSession(s.sessionId);
  expect((await forget(s.sessionId)).status).toBe(401);
  expect((await forget(s.sessionId, "junk")).status).toBe(401);
  expect((await forget(s.sessionId, a.token)).status).toBe(403);
  expect((await forget(s.sessionId, other.token)).status).toBe(401);
  expect(await inside(s.sessionId, (_, sql) => sql.exec("SELECT install FROM analytics").one().install)).toBe(INSTALL);
  const get = await call(`/v1/sessions/${s.sessionId}/install`, { token: s.token });
  expect(get.status).toBe(405);
  expect(get.headers.get("allow")).toBe("DELETE");
});

it("removing is fine with nothing to remove: no ID, an old row, an ended session", async () => {
  const s = await create({});
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  await inside(s.sessionId, async (o, sql) => {
    sql.exec("DROP TABLE analytics");
    sql.exec("CREATE TABLE analytics (id TEXT, salt TEXT, created_at INTEGER, started_at INTEGER)");
    sql.exec("INSERT INTO analytics (id, salt, created_at) VALUES ('i', 's', 1)");
    o.analytics.row = undefined;
  });
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  await endSession(s.sessionId, s.token);
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  const tables = await inside(s.sessionId, (_, sql) => [...sql.exec("SELECT name FROM sqlite_master WHERE type = 'table'")].map((r) => r.name));
  expect(tables).not.toContain("analytics");
});

it.each(["restarted", "ended halfway"])("a removal that storage refuses is not reported as done: %s", async (state) => {
  const s = await create({ "X-Install-Token": INSTALL });
  // Reads fail too, so the ID cannot be seen to be there.
  await inside(s.sessionId, (o) => {
    o.analytics.row = undefined;
    if (state === "ended halfway") o.analytics.isEnded = true;
    o.analytics.realSql = o.analytics.sql;
    o.analytics.sql = {
      exec() {
        throw new Error("storage");
      },
    };
  });
  vi.spyOn(console, "error").mockImplementation(() => {});
  expect((await forget(s.sessionId, s.token)).status).toBe(500);
  await inside(s.sessionId, (o) => (o.analytics.sql = o.analytics.realSql));
  expect((await forget(s.sessionId, s.token)).status).toBe(204);
  expect(await inside(s.sessionId, (_, sql) => sql.exec("SELECT install FROM analytics").one().install)).toBeNull();
});

it("a session that expires sends no install ID: its presenter may have said no when the token was gone", async () => {
  const posthog = fakePostHog();
  const s = await create({ "X-Install-Token": INSTALL });
  const id = await analyticsId(s.sessionId);
  await present(s);
  await inside(s.sessionId, async (o, sql) => {
    sql.exec("UPDATE session SET expires_at = ?", Date.now() - 1);
    o.cached = undefined;
    await o.alarm();
  });
  const events = await sessionEvents(posthog, id);
  expect(events.at(-1)!.properties.reason).toBe("expired");
  expect(installs(events.filter((e) => e.event.startsWith("session_")))).toEqual([
    ["session_created", INSTALL],
    ["session_started", INSTALL],
    ["session_ended", undefined],
  ]);
  expect(events.at(-1)!.properties).not.toHaveProperty("install");
});

it("an old host token does not touch a later session with the same code", async () => {
  const s = await create({});
  await endSession(s.sessionId, s.token);
  const args = { sessionId: s.sessionId, hostId: "h", options: ["🎉"], epoch: "e", expiresAt: Date.now() + 60_000, install: INSTALL };
  const again = sessionStub(s.sessionId) as unknown as { create(a: typeof args): Promise<string> };
  expect(await again.create(args)).toBe("created");
  expect((await forget(s.sessionId, s.token)).status).toBe(401);
  expect(await inside(s.sessionId, (_, sql) => sql.exec("SELECT install FROM analytics").one().install)).toBe(INSTALL);
});
