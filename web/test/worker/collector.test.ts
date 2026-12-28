import { afterEach, describe, expect, it, vi } from "vitest";
import collector from "../../src/collector/index";
import config from "../../collector/wrangler.json";
import releasing from "../../../docs/presenter/RELEASING.md?raw";

interface Sent {
  event: string;
  uuid: string;
  distinct_id: string;
  timestamp: string;
  properties: Record<string, unknown>;
}
interface Query {
  query: string;
  params?: Record<string, string>;
}

const NOW = Date.parse("2026-12-28T00:10:00Z");
const DAY = "2026-12-27 00:00:00";
const assetNames = ["latest.json", "plodo-macos-aarch64.app.zip", "plodo-windows-x86_64.zip", "plodo-macos-aarch64.dmg", "plodo-windows-x86_64-setup.exe", "downloads.json"];
const release = (names = assetNames, count = 3, tag = "v2.1.0", extra: object = {}) => ({
  tag_name: tag,
  ...extra,
  assets: names.map((name) => ({ name, download_count: count })),
});

/** Every query answers with the rows its metric would get. */
function rowsFor(query: string): unknown[] {
  if (query.includes("events.workersInvocations")) return [{ day: DAY, status: "success", requests: "12" }];
  if (query.includes("events.durableObjectsInvocations")) return [{ day: DAY, requests: 7 }];
  if (query.includes("clientRequestPath")) {
    return [
      { day: DAY, host: "www.plodo.io", status: 200, requests: 5 },
      { day: DAY, host: "www.plodo.io", status: "304", requests: "2" },
      { day: DAY, host: "www.plodo.io", status: 404, requests: 100 },
      { day: DAY, host: "evil.example", status: 200, requests: 100 },
    ];
  }
  return [
    { day: DAY, host: "api.plodo.io", status: 200, requests: 4 },
    { day: DAY, host: "api.plodo.io", status: 204, requests: 6 },
    { day: DAY, host: "api.plodo.io", status: 404, requests: 1 },
    { day: DAY, host: "api.plodo.io", status: 0, requests: 100 },
    { day: DAY, host: "other.plodo.io", status: 500, requests: 100 },
  ];
}

function setup(options: { releases?: unknown; github?: number; posthog?: (batch: Sent[]) => number; answer?: string; query?: (q: Query) => unknown[]; env?: object } = {}) {
  const github: { url: string; headers: Headers }[] = [];
  const posts: { url: string; body: { api_key: string; batch: Sent[] } }[] = [];
  const queries: Query[] = [];
  vi.spyOn(globalThis, "fetch").mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    if (url.startsWith("https://api.github.com/")) {
      github.push({ url, headers: new Headers(init?.headers) });
      return Response.json(options.releases ?? [release()], { status: options.github ?? 200 });
    }
    if (url.endsWith("/batch/")) {
      const body = JSON.parse(String(init?.body)) as { api_key: string; batch: Sent[] };
      posts.push({ url, body });
      return new Response(options.answer ?? '{"status":"Ok"}', { status: options.posthog?.(body.batch) ?? 200 });
    }
    throw new Error(`unexpected fetch ${url}`);
  });
  const env = {
    POSTHOG_TOKEN: "phc_test",
    RELEASE_REPO: "plodo-io/plodo",
    ANALYTICS_SQL: {
      async query<T>(q: Query) {
        queries.push(q);
        return { data: (options.query ?? ((x: Query) => rowsFor(x.query)))(q) as T[] };
      },
    },
    ...options.env,
  };
  const run = (scheduledTime = NOW) =>
    collector.scheduled({ scheduledTime }, env);
  const events = () => posts.flatMap((p) => p.body.batch);
  const of = (name: string) => events().filter((e) => e.event === name);
  return { run, github, posts, queries, events, of };
}

const quiet = () => vi.spyOn(console, "error").mockImplementation(() => {});

afterEach(() => vi.restoreAllMocks());

describe("downloads", () => {
  it("maps the asset names of RELEASING.md and skips the rest", async () => {
    const documented = [...releasing.matchAll(/`((?:latest\.json|plodo-(?:macos|windows)-[^`]+))`/g)]
      .map((m) => m[1]!.replaceAll("*", "aarch64"))
      .filter((n) => /\.(json|zip|dmg|exe)$/.test(n));
    const kind: Record<string, string> = {};
    for (const name of new Set([...documented, "downloads.json"])) {
      const t = setup({ releases: [release([name])] });
      quiet();
      await t.run().catch(() => {});
      kind[name] = String(t.of("download_total")[0]?.properties.asset ?? "skipped");
      vi.restoreAllMocks();
    }
    expect(kind).toEqual({
      "latest.json": "update_check",
      "plodo-macos-aarch64.app.zip": "macos_update",
      "plodo-windows-x86_64.zip": "windows_zip",
      "plodo-macos-aarch64.dmg": "macos_dmg",
      "plodo-windows-aarch64-setup.exe": "windows_setup",
      "downloads.json": "skipped",
    });
  });

  it("sends one total per asset and release, as of yesterday", async () => {
    const t = setup({ releases: [release(["a.dmg", "b.dmg"], 3), release(["a.dmg"], 8, "v2.0.0"), release(["a.dmg"], 9, "v3", { draft: true })] });
    await t.run();
    expect(t.of("download_total").map((e) => e.properties)).toEqual([
      { asset: "macos_dmg", version: "2.1.0", total: 6, $process_person_profile: false, $geoip_disable: true },
      { asset: "macos_dmg", version: "2.0.0", total: 8, $process_person_profile: false, $geoip_disable: true },
    ]);
    expect(t.of("download_total").every((e) => e.timestamp === "2026-12-27T12:00:00.000Z" && e.distinct_id === "collector")).toBe(true);
  });

  it("asks GitHub as plodo-web, with the token only when set", async () => {
    const anonymous = setup();
    await anonymous.run();
    expect(anonymous.github[0]!.url).toBe("https://api.github.com/repos/plodo-io/plodo/releases?per_page=100");
    expect(anonymous.github[0]!.headers.get("user-agent")).toBe("plodo-web");
    expect(anonymous.github[0]!.headers.get("accept")).toBe("application/vnd.github+json");
    expect(anonymous.github[0]!.headers.has("authorization")).toBe(false);
    vi.restoreAllMocks();
    const keyed = setup({ env: { GITHUB_TOKEN: "ght" } });
    await keyed.run();
    expect(keyed.github[0]!.headers.get("authorization")).toBe("Bearer ght");
  });

  it("fails when no asset is recognised", async () => {
    quiet();
    const t = setup({ releases: [release(["notes.txt"])] });
    await expect(t.run()).rejects.toThrow(/no recognised/);
    expect(t.of("cloudflare_day").length).toBeGreaterThan(0);
  });
});

describe("metrics", () => {
  it("sums rows per metric, host and status and skips what is not listed", async () => {
    const t = setup();
    await t.run();
    const got = t.of("cloudflare_day").map((e) => [e.properties.metric, e.properties.host, e.properties.status, e.properties.count]);
    expect(got).toEqual([
      ["front", "www.plodo.io", undefined, 7],
      ["requests", "api.plodo.io", "2xx", 10],
      ["requests", "api.plodo.io", "4xx", 1],
      ["errors", "api.plodo.io", "404", 1],
      ["worker", undefined, "success", 12],
      ["object_calls", undefined, undefined, 7],
    ]);
    expect(t.of("cloudflare_day").every((e) => e.timestamp === "2026-12-27T12:00:00.000Z")).toBe(true);
    const ids = t.events().map((e) => e.uuid);
    expect(new Set(ids).size).toBe(ids.length);
    for (const id of ids) expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
  });

  it("asks for the last DAYS completed UTC days", async () => {
    const t = setup();
    await t.run();
    expect(t.queries).toHaveLength(5);
    for (const q of t.queries) expect(q.params).toEqual({ start: "2026-12-25T00:00:00.000Z", end: "2026-12-28T00:00:00.000Z" });
    vi.restoreAllMocks();
    const backfill = setup({ env: { DAYS: "29" } });
    await backfill.run();
    expect(backfill.queries[0]!.params!.start).toBe("2026-11-29T00:00:00.000Z");
  });

  it.each(["0", "-1", "2.5", "week", "1e3"])("refuses DAYS=%s, and still sends the downloads", async (DAYS) => {
    quiet();
    const t = setup({ env: { DAYS } });
    await expect(t.run()).rejects.toThrow(/DAYS/);
    expect(t.queries).toHaveLength(0);
    expect(t.of("download_total").length).toBeGreaterThan(0);
  });

  it.each([
    ["requests", "clientRequestHttpHost IN ('plodo.io', 'www.plodo.io', 'api.plodo.io') GROUP"],
    ["worker", "workersInvocations"],
  ])("fails when %s comes back empty, and sends the rest", async (metric, part) => {
    quiet();
    const t = setup({ query: (q) => (q.query.includes(part) ? [] : rowsFor(q.query)) });
    await expect(t.run()).rejects.toThrow(`query ${metric}: no figures`);
    const sent = new Set(t.of("cloudflare_day").map((e) => e.properties.metric));
    expect(sent.has(metric)).toBe(false);
    expect(sent.size).toBe(4);
  });

  it("takes a day without errors, front page views or object calls as it is", async () => {
    const t = setup({ query: (q) => (/>= 400|clientRequestPath|durableObjects/.test(q.query) ? [] : rowsFor(q.query)) });
    await t.run();
    expect(new Set(t.of("cloudflare_day").map((e) => e.properties.metric))).toEqual(new Set(["requests", "worker"]));
  });

  it.each([
    ["day", { day: "27/12/2026", requests: 1 }],
    ["day", { day: 1798329600000, requests: 1 }],
    ["day", { requests: 1 }],
    ["count", { day: DAY }],
    ["count", { day: DAY, requests: null }],
    ["count", { day: DAY, requests: "" }],
    ["count", { day: DAY, requests: "many" }],
  ])("sends nothing of a metric with a bad %s: %j", async (what, bad) => {
    quiet();
    const t = setup({ query: (q) => (q.query.includes("durableObjects") ? [{ day: DAY, requests: 7 }, bad] : rowsFor(q.query)) });
    await expect(t.run()).rejects.toThrow(`query object_calls: not a ${what}`);
    const sent = t.of("cloudflare_day");
    expect(sent.some((e) => e.properties.metric === "object_calls")).toBe(false);
    expect(sent.length).toBeGreaterThan(0);
  });

  it("queries only what the rules allow", async () => {
    const t = setup();
    await t.run();
    const bucket = "toStartOfInterval(timestamp, INTERVAL '1' DAY)";
    for (const { query } of t.queries) {
      expect(query).not.toMatch(/clientIP|userAgent|referer|country|logs\.|rum|ORDER BY|account/i);
      expect(query).toContain(`${bucket} AS day`);
      const group = query.slice(query.indexOf("GROUP BY"));
      expect(group).toContain(bucket);
      expect(group).not.toMatch(/path/i);
      if (query.includes("events.httpRequests")) expect(query).toContain("requestSource = 'eyeball'");
      else expect(query).toContain("scriptName = 'plodo-web'");
      if (query.includes("durableObjects")) expect(query).not.toContain("status");
    }
  });
});

describe("a run", () => {
  it("repeated gives the same uuids and timestamps, even when a count moved", async () => {
    const first = setup();
    await first.run();
    const ids = first.events().map((e) => [e.uuid, e.timestamp]);
    vi.restoreAllMocks();
    const second = setup({ releases: [release(assetNames, 99)] });
    await second.run(NOW + 30 * 60_000);
    expect(second.events().map((e) => [e.uuid, e.timestamp])).toEqual(ids);
  });

  it("sends to the EU host with the token by default", async () => {
    const t = setup();
    await t.run();
    expect(t.posts).toHaveLength(2);
    expect(t.posts.every((p) => p.url === "https://eu.i.posthog.com/batch/" && p.body.api_key === "phc_test")).toBe(true);
  });

  it("still sends the metrics when GitHub refuses, and rejects", async () => {
    const error = quiet();
    const t = setup({ github: 403 });
    await expect(t.run()).rejects.toThrow("GitHub answered 403");
    expect(t.of("cloudflare_day").length).toBeGreaterThan(0);
    expect(t.of("download_total")).toHaveLength(0);
    expect(error).toHaveBeenCalled();
  });

  it("still sends the rest when a query is refused, and rejects", async () => {
    const error = quiet();
    const t = setup({
      query: (q) => {
        if (q.query.includes("workersInvocations")) throw new Error("query refused");
        return rowsFor(q.query);
      },
    });
    await expect(t.run()).rejects.toThrow("query refused");
    expect(new Set(t.of("cloudflare_day").map((e) => e.properties.metric))).toEqual(new Set(["front", "requests", "errors", "object_calls"]));
    expect(t.of("download_total").length).toBeGreaterThan(0);
    expect(error).toHaveBeenCalled();
  });

  it("tries both sends when one is refused, and rejects", async () => {
    quiet();
    const t = setup({ posthog: (batch) => (batch[0]!.event === "download_total" ? 500 : 200) });
    await expect(t.run()).rejects.toThrow("PostHog answered 500");
    expect(t.posts).toHaveLength(2);
  });

  it("fails when PostHog answers 200 but is over quota", async () => {
    quiet();
    const t = setup({ answer: '{"status":1,"quota_limited":["events"]}' });
    await expect(t.run()).rejects.toThrow("over quota: events");
    expect(t.posts).toHaveLength(2);
  });

  it.each(['{"status":1,"quota_limited":[]}', '{"quota_limited":null}', "null", "", "ok"])("takes the answer %j as sent", async (answer) => {
    const t = setup({ answer });
    await t.run();
    expect(t.posts).toHaveLength(2);
  });

  it("does nothing without a token", async () => {
    const t = setup({ env: { POSTHOG_TOKEN: "" } });
    await t.run();
    expect([t.github.length, t.queries.length, t.posts.length]).toEqual([0, 0, 0]);
  });
});

it("the_config_exposes_nothing", () => {
  const c = config as Record<string, unknown>;
  expect(c.workers_dev).toBe(false);
  expect(c.preview_urls).toBe(false);
  expect(c).not.toHaveProperty("routes");
  expect(c).not.toHaveProperty("route");
  expect(c).not.toHaveProperty("assets");
  expect(c).not.toHaveProperty("env");
  expect(c).toMatchObject({
    name: "plodo-collector",
    main: "../src/collector/index.ts",
    compatibility_date: "2026-12-01",
    compatibility_flags: ["nodejs_compat"],
    triggers: { crons: ["10 0 * * *", "40 0 * * *"] },
    vars: { RELEASE_REPO: "plodo-io/plodo" },
    analytics: { binding: "ANALYTICS_SQL" },
    observability: { enabled: true, issues: { enabled: true } },
  });
});
