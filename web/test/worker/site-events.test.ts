/** The events of the site: page loads, download clicks, the video, update checks and failed joins. */
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { env } from "cloudflare:workers";
import worker from "../../src/worker/index";
import type { Env } from "../../src/worker/env";
import wranglerConfig from "../../wrangler.jsonc?raw";
import downloadsJson from "../fixtures/downloads.json?raw";
import robots from "../../public/robots.txt?raw";
import { fakeContext, fakePostHog, type FakePostHog, type SentEvent } from "./fake-posthog";

const vars = env as unknown as Env;
const IP = "203.0.113.99";
const UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";
const HTML = "text/html,application/xhtml+xml,*/*;q=0.8";
const RELEASES = "https://github.com/plodo-io/plodo/releases";
const CODE = "ABC-DEF";

const PLACE = { city: "Aarhus", region: "Central Jutland", regionCode: "82" };

let assetAnswer: () => Response;
const ASSETS = { fetch: async () => assetAnswer() } as unknown as Fetcher;

beforeEach(async () => {
  vars.POSTHOG_TOKEN = "phc_test";
  assetAnswer = () => new Response("<title>plodo</title>", { headers: { "content-type": "text/html" } });
  await (caches as unknown as { default: Cache }).default.delete(new Request("https://cache.plodo.internal/v1/app/latest"));
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vars.POSTHOG_TOKEN = "";
  delete vars.ANALYTICS_FLUSH_MS;
});

interface Init extends RequestInit {
  country?: string;
  /** What Cloudflare adds about the place, beyond the country. */
  place?: Record<string, unknown>;
  overrides?: Partial<Env>;
}

const video = () => new Response("0123456789", { headers: { "content-type": "video/mp4" } });

/** One request from a visitor to the Worker; resolves when its events are sent. */
async function send(path: string, init: Init = {}): Promise<Response> {
  const { country = "DK", place = PLACE, overrides, ...rest } = init;
  const headers = new Headers({ "CF-Connecting-IP": IP, "User-Agent": UA });
  new Headers(rest.headers).forEach((value, name) => headers.set(name, value));
  const request = new Request(`https://www.example.test${path}`, { ...rest, headers, cf: { country, ...place } } as RequestInit);
  const { ctx, settled } = fakeContext();
  const res = await worker.fetch(request, { ...vars, ASSETS, ...overrides }, ctx);
  await settled();
  return res;
}

const page = (path: string, headers: Record<string, string> = {}, init: Init = {}) =>
  send(path, { ...init, headers: { Accept: HTML, ...headers } });

/** GitHub's answer for downloads.json. Call before fakePostHog, which passes other requests on to the fetch it finds. */
function release(body: string | null) {
  vi.stubGlobal("fetch", async () => (body === null ? new Response("not found", { status: 404 }) : new Response(body)));
}

/** An event's properties without what the library adds to every event. */
const own = (e: SentEvent) =>
  Object.fromEntries(
    Object.entries(e.properties).filter(([k]) => !["$lib", "$lib_version", "$geoip_disable", "$is_server"].includes(k)),
  );
const only = (posthog: FakePostHog) => {
  const events = posthog.events();
  expect(events).toHaveLength(1);
  return events[0]!;
};

const VISITOR = {
  $ip: IP,
  $raw_user_agent: UA,
  $host: "www.plodo.io",
  $geoip_country_code: "DK",
  $geoip_city_name: "Aarhus",
  $geoip_subdivision_1_name: "Central Jutland",
  $geoip_subdivision_1_code: "82",
  $browser: "chrome",
  $os: "macos",
  $device_type: "desktop",
};

it("a_page_load_is_recorded_once", async () => {
  const posthog = fakePostHog();
  const res = await page("/", { Referer: "https://news.ycombinator.com/item?id=1" });
  expect(await res.text()).toBe("<title>plodo</title>");
  await send("/favicon.ico", { headers: { Accept: "image/*" } });
  await send("/", { headers: { Accept: "image/*" } });
  await send("/", { headers: { Accept: "*/*" } });
  await page("/", {}, { method: "HEAD" });
  await page("/some/other/page");

  const e = only(posthog);
  expect(e.event).toBe("$pageview");
  expect(e.distinct_id).toBe("$posthog_cookieless");
  expect(e.options).toMatchObject({ cookieless_mode: true, process_person_profile: false });
  expect(own(e)).toEqual({
    ...VISITOR,
    $current_url: "https://www.plodo.io/",
    $pathname: "/",
    $referring_domain: "news.ycombinator.com",
    $referrer: "https://news.ycombinator.com/",
  });
});

it("a place that is no name is left out", async () => {
  const posthog = fakePostHog();
  await page("/", {}, { place: { city: "<script>", region: "x".repeat(81), regionCode: "not a code" } });
  const e = only(posthog);
  for (const key of ["$geoip_city_name", "$geoip_subdivision_1_name", "$geoip_subdivision_1_code"]) expect(e.properties).not.toHaveProperty(key);
});

it("a_revalidated_page_is_a_page_load_and_is_returned_unchanged", async () => {
  const posthog = fakePostHog();
  const answer = new Response(null, { status: 304, headers: { etag: '"a"' } });
  assetAnswer = () => answer;
  const res = await page("/privacy");
  expect(res).toBe(answer);
  expect(posthog.events()).toHaveLength(1);
});

it.each([
  ["/", "$pageview", "/"],
  ["/start", "$pageview", "/"],
  ["/start/", "$pageview", "/"],
  ["/privacy", "$pageview", "/privacy"],
  ["/terms", "$pageview", "/terms"],
  ["/start/ABC-DEF", "page_load", "join"],
  ["/session", "page_load", "session"],
  ["/session/ABC-DEF", "page_load", "session"],
])("each_path_gets_its_page: %s", async (path, event, expected) => {
  const posthog = fakePostHog();
  await page(path, { "Accept-Language": "da-DK", Referer: "https://news.ycombinator.com/" });
  const e = only(posthog);
  expect(e.event).toBe(event);
  if (event === "$pageview") {
    expect(e.properties.$pathname).toBe(expected);
    expect(e.properties.$current_url).toBe(`https://www.plodo.io${expected}`);
  } else {
    expect(e.distinct_id).not.toBe("$posthog_cookieless");
    expect(own(e)).toEqual({ page: expected, country: "DK", device: "desktop", os: "macos", browser: "chrome", language: "da" });
  }
});

it.each(["/start/ABC-DEF/more", "/session/ABC-DEF/more", "/privacy/x"])("%s is no page", async (path) => {
  const posthog = fakePostHog();
  await page(path);
  expect(posthog.events()).toEqual([]);
});

it.each(["api.plodo.io", "api-qa.plodo.io"])("the API host has no page events: %s", async (host) => {
  const posthog = fakePostHog();
  const { ctx, settled } = fakeContext();
  for (const path of ["/", "/privacy", "/start/ABC-DEF"]) {
    const headers = { Accept: HTML, "CF-Connecting-IP": IP, "User-Agent": UA };
    expect((await worker.fetch(new Request(`https://${host}${path}`, { headers }), { ...vars, ASSETS }, ctx)).status).toBe(200);
  }
  await settled();
  expect(posthog.requests).toEqual([]);
});

it("a release that GitHub does not answer in time goes to the releases page", async () => {
  const timeout = AbortSignal.timeout.bind(AbortSignal);
  const asked = vi.spyOn(AbortSignal, "timeout").mockImplementation(() => timeout(50));
  // Never answers: only the signal ends it.
  vi.stubGlobal(
    "fetch",
    (_: string, init?: RequestInit) =>
      new Promise<Response>((_, fail) => init?.signal?.addEventListener("abort", () => fail(new DOMException("late", "TimeoutError")))),
  );
  vars.POSTHOG_TOKEN = "";
  const res = await send("/go/macos");
  expect(res.headers.get("location")).toBe(RELEASES);
  expect(asked).toHaveBeenCalledWith(3000);
});

it.each([
  `${RELEASES}/download/%2e%2e/%2e%2e/%2e%2e/%2e%2e/evil/repo/releases/download/v1/a.dmg`,
  `${RELEASES}/download/%2E%2E/a.dmg`,
])("a download that resolves out of the releases is refused: %s", async (path) => {
  release(JSON.stringify({ ...JSON.parse(downloadsJson), macOS: { path } }));
  fakePostHog();
  expect((await send("/go/macos")).headers.get("location")).toBe(RELEASES);
});

it("robots are told not to follow the download links", () => {
  expect(robots).toMatch(/^User-agent: \*\nDisallow: \/go\/\nSitemap: /);
});

it("random ids: two loads of the join page are not linked", async () => {
  const posthog = fakePostHog();
  await page("/start/ABC-DEF");
  await page("/start/ABC-DEF");
  const [a, b] = posthog.events();
  expect(a!.distinct_id).not.toBe(b!.distinct_id);
});

it("no batch for a join or session page holds the code", async () => {
  const posthog = fakePostHog();
  for (const path of [`/start/${CODE}`, `/session/${CODE}`]) {
    await page(`${path}?utm_source=${CODE}&code=${CODE}`, { Referer: `https://elsewhere.example/start/${CODE}` });
  }
  expect(posthog.events()).toHaveLength(2);
  expect(posthog.text()).not.toContain(CODE);
  expect(posthog.text()).not.toContain("elsewhere.example");
});

it("the_query_string_is_not_sent", async () => {
  const posthog = fakePostHog();
  await page(`/?utm_source=hn&utm_medium=social&utm_campaign=launch&utm_term=secret-term&code=${CODE}&email=a%40b.dk`, {
    Referer: `https://elsewhere.example/path/${CODE}?q=private`,
  });
  expect(only(posthog).properties).toMatchObject({ utm_source: "hn", utm_medium: "social", utm_campaign: "launch" });
  for (const secret of ["utm_term", "secret-term", CODE, "a%40b.dk", "a@b.dk", "q=private", "/path/"]) {
    expect(posthog.text()).not.toContain(secret);
  }
});

it.each(["CF-Connecting-IP", "User-Agent"])("a visitor without %s is not sent", async (header) => {
  const posthog = fakePostHog();
  await page("/", { [header]: "" });
  expect(posthog.requests).toEqual([]);
});

it("go_redirects_to_the_release", async () => {
  release(downloadsJson);
  const posthog = fakePostHog();
  for (const [path, file] of [
    ["/go/macos", "plodo-2.0.0.dmg"],
    ["/go/windows", "plodo-2.0.0-setup.exe"],
  ]) {
    const res = await send(path!, { headers: { Referer: "https://www.plodo.io/" } });
    expect(res.status).toBe(302);
    expect(res.headers.get("location")).toBe(`${RELEASES}/download/v2.0.0/${file}`);
    expect(res.headers.get("cache-control")).toBe("no-store");
  }
  const events = posthog.events();
  expect(events.map((e) => e.event)).toEqual(["download_click", "download_click"]);
  expect(events[0]!.distinct_id).toBe("$posthog_cookieless");
  expect(events[0]!.options).toMatchObject({ cookieless_mode: true });
  expect(own(events[0]!)).toEqual({ ...VISITOR, $current_url: "https://www.plodo.io/", $pathname: "/", target: "macos" });
  expect(events[1]!.properties.target).toBe("windows");
});

it.each([
  ["there is no release", null],
  ["downloads.json is junk", "junk"],
  ["the release has no file for the system", JSON.stringify({ ...JSON.parse(downloadsJson), macOS: undefined })],
])("go_falls_back_to_releases when %s", async (_, body) => {
  release(body);
  fakePostHog();
  const res = await send("/go/macos");
  expect(res.status).toBe(302);
  expect(res.headers.get("location")).toBe(RELEASES);
  expect(res.headers.get("cache-control")).toBe("no-store");
});

it("go_falls_back_to_releases when asking for the release throws", async () => {
  release(downloadsJson);
  fakePostHog();
  vi.spyOn((caches as unknown as { default: Cache }).default, "match").mockRejectedValue(new Error("cache down"));
  const res = await send("/go/windows");
  expect(res.headers.get("location")).toBe(RELEASES);
});

it("only the two targets exist under /go, and only GET records", async () => {
  release(downloadsJson);
  const posthog = fakePostHog();
  for (const path of ["/go", "/go/", "/go/linux", "/go/macos/x", "/go/latest"]) expect((await send(path)).status, path).toBe(404);
  expect((await send("/go/macos", { method: "POST" })).status).toBe(405);
  // The deploy's smoke test, and link checkers.
  expect((await send("/go/macos", { method: "HEAD" })).status).toBe(302);
  expect(posthog.events()).toEqual([]);
});

it("video_start_is_recorded_once_per_play", async () => {
  const posthog = fakePostHog();
  assetAnswer = video;
  const play = (range: string | null, path = "/media/explainer.mp4", method = "GET") =>
    send(path, { method, headers: range === null ? {} : { Range: range } });
  expect((await play("bytes=0-")).status).toBe(206);
  await play("bytes=100-");
  await play("bytes=2-5");
  await play("bytes=0-9");
  await play(null);
  await play("bytes=0-", "/media/explainer.en.vtt");
  await play("bytes=0-", "/media/explainer.mp4", "HEAD");
  const e = only(posthog);
  expect(e.event).toBe("video_played");
  expect(e.distinct_id).toBe("$posthog_cookieless");
  expect(own(e)).toEqual({ ...VISITOR, $current_url: "https://www.plodo.io/", $pathname: "/" });
  // Safari asks for two bytes first.
  await play("bytes=0-1");
  expect(posthog.events()).toHaveLength(2);
});

it("a video that is not there is not played", async () => {
  const posthog = fakePostHog();
  await send("/media/nothing.mp4", { headers: { Range: "bytes=0-" } });
  expect(posthog.events()).toEqual([]);
});

const join = (code: string, init: Init = {}) => send(`/v1/sessions/${code}/audience`, { ...init, method: "POST" });

it("join_failed_has_no_code", async () => {
  const posthog = fakePostHog();
  expect((await join("ZZZ-ZZZ")).status).toBe(404);
  expect((await join("not-a-code-at-all")).status).toBe(404);
  const events = posthog.events();
  expect(events.map((e) => e.event)).toEqual(["join_failed", "join_failed"]);
  expect(own(events[0]!)).toEqual({ country: "DK", device: "desktop" });
  expect(posthog.text()).not.toContain("ZZZ-ZZZ");
  expect(posthog.text()).not.toContain("not-a-code");
});

it("a join over a limit is not recorded", async () => {
  const posthog = fakePostHog();
  const no = { limit: async () => ({ success: false }) };
  expect((await join("ZZZ-ZZZ", { overrides: { RL_JOIN_MISS: no } })).status).toBe(404);
  expect((await join("ZZZ-ZZZ", { overrides: { RL_JOIN: no } })).status).toBe(429);
  expect(posthog.events()).toEqual([]);
});

it("a refused create is recorded", async () => {
  const posthog = fakePostHog();
  const res = await send("/v1/sessions", {
    method: "POST",
    headers: { "content-type": "application/json", "X-App-Version": "2.0.0" },
    body: JSON.stringify({ votingOptions: "Анна" }),
  });
  expect(res.status).toBe(400);
  const e = only(posthog);
  expect(e.event).toBe("session_create_refused");
  expect(own(e)).toEqual({ app_version: "2.0.0", country: "DK" });
});

it.each([
  ["site", { Origin: "https://www.plodo.io" }, { from: "site" }],
  ["site", { "Sec-Fetch-Mode": "cors" }, { from: "site" }],
  ["app", { "X-App-Version": "2.0.0" }, { from: "app", app_version: "2.0.0" }],
  ["other", {}, { from: "other" }],
  ["other", { "X-App-Version": "my name" }, { from: "other" }],
])("latest_from_app_site_and_other: %s %o", async (_, headers, expected) => {
  release(downloadsJson);
  const posthog = fakePostHog();
  // Twice: an answer from the cache counts too.
  for (let i = 0; i < 2; i++) expect((await send("/v1/app/latest", { headers: headers as Record<string, string> })).status).toBe(200);
  const events = posthog.events();
  expect(events.map((e) => e.event)).toEqual(["latest_requested", "latest_requested"]);
  expect(own(events[0]!)).toEqual({ ...expected, country: "DK" });
});

it("only_the_three_pages_and_downloads_carry_ip_and_agent", async () => {
  release(downloadsJson);
  const posthog = fakePostHog();
  vars.ANALYTICS_FLUSH_MS = 60_000;
  for (const path of ["/", "/privacy", "/terms", "/start/ABC-DEF", "/session", "/go/macos"]) await page(path);
  await join("ZZZ-ZZZ");
  await send("/v1/app/latest");
  const pageAnswer = assetAnswer;
  assetAnswer = video;
  expect((await send("/media/explainer.mp4", { headers: { Range: "bytes=0-" } })).status).toBe(206);
  assetAnswer = pageAnswer;
  const json = { "content-type": "application/json" };
  await send("/v1/sessions", { method: "POST", headers: json, body: "{}" });
  const created = await send("/v1/sessions", { method: "POST", headers: json, body: JSON.stringify({ votingOptions: ["👍"] }) });
  const host = (await created.json()) as { sessionId: string; accessToken: { token: string } };
  const stream = await send("/session-stream", { headers: { Authorization: `Bearer ${host.accessToken.token}` } });
  const joined = (await (await join(host.sessionId)).json()) as { accessToken: { token: string } };
  await send(`/v1/sessions/${host.sessionId}/votes`, {
    method: "POST",
    headers: { ...json, Authorization: `Bearer ${joined.accessToken.token}` },
    body: JSON.stringify({ vote: "👍" }),
  });
  await send(`/v1/sessions/${host.sessionId}`, { method: "DELETE", headers: { Authorization: `Bearer ${host.accessToken.token}` } });
  await stream.body!.cancel().catch(() => {});
  await vi.waitFor(() => expect(posthog.events().map((e) => e.event)).toContain("session_ended"), 5000);

  const events = posthog.events();
  for (const name of ["join_failed", "latest_requested", "session_create_refused", "session_created", "session_started", "join", "reaction", "page_load"]) {
    expect(events.map((e) => e.event)).toContain(name);
  }
  const identified = events.filter((e) => "$ip" in e.properties || "$raw_user_agent" in e.properties);
  expect(identified.map((e) => [e.event, e.properties.$pathname])).toEqual([
    ["$pageview", "/"],
    ["$pageview", "/privacy"],
    ["$pageview", "/terms"],
    ["download_click", "/"],
    ["video_played", "/"],
  ]);
  const rest = JSON.stringify(events.filter((e) => !identified.includes(e)));
  for (const secret of [IP, UA, CODE, host.sessionId]) expect(rest).not.toContain(secret);
  expect(posthog.text()).not.toContain(host.sessionId);
});

it("no_token_no_fetch", async () => {
  release(downloadsJson);
  vars.POSTHOG_TOKEN = "";
  const posthog = fakePostHog();
  const timers = vi.spyOn(globalThis, "setTimeout");
  await page("/");
  await page("/start/ABC-DEF");
  expect(timers).not.toHaveBeenCalled();
  expect((await send("/go/macos")).headers.get("location")).toContain("plodo-2.0.0.dmg");
  assetAnswer = video;
  expect((await send("/media/explainer.mp4", { headers: { Range: "bytes=0-" } })).status).toBe(206);
  await join("ZZZ-ZZZ");
  await send("/v1/app/latest");
  expect(posthog.requests).toEqual([]);
});

it.each<[string, number, RequestInit]>([
  ["/", 200, {}],
  ["/start/ABC-DEF", 200, {}],
  ["/go/macos", 302, {}],
  ["/v1/app/latest", 200, {}],
  ["/v1/sessions", 400, { method: "POST", headers: { "content-type": "application/json" }, body: "{}" }],
  // Not a code: a real one is looked up with the request's context, which the session's own events need.
  ["/v1/sessions/not-a-code/audience", 404, { method: "POST" }],
])("analytics that throws does not change an answer: %s", async (path, status, init) => {
  release(downloadsJson);
  fakePostHog();
  const headers = new Headers({ Accept: HTML, "CF-Connecting-IP": IP, "User-Agent": UA });
  new Headers(init.headers).forEach((value, name) => headers.set(name, value));
  const request = new Request(`https://www.example.test${path}`, { ...init, headers });
  let asked = 0;
  Object.defineProperty(request, "cf", {
    get: () => {
      asked++;
      throw new Error("no cf");
    },
  });
  const { ctx, settled } = fakeContext();
  expect((await worker.fetch(request, { ...vars, ASSETS }, ctx)).status).toBe(status);
  await settled();
  expect(asked).toBeGreaterThan(0);
});

it("the pages and /go go through the Worker", () => {
  const config = JSON.parse(wranglerConfig.replace(/^\s*\/\/.*$/gm, "")) as { assets: { run_worker_first: string[] } };
  expect(config.assets.run_worker_first).toEqual(
    expect.arrayContaining(["/", "/privacy", "/privacy/", "/terms", "/terms/", "/start", "/start/*", "/session", "/session/*", "/go/*", "/media/*"]),
  );
});
