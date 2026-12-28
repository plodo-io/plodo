import { describe, it, expect, vi, afterEach } from "vitest";
import { createClient, emojiDim, sendNow } from "../../src/worker/analytics";
import { appVersion, requestContext } from "../../src/worker/request-context";
import type { Env } from "../../src/worker/env";
import { fakeContext, fakePostHog } from "./fake-posthog";

const ENV = { POSTHOG_TOKEN: "phc_test" } as Env;
const EVENT = { distinctId: "install-1", event: "session_created", properties: { country: "DK" } };

afterEach(() => vi.restoreAllMocks());

/** The library's waits (backoff, request timeout, shutdown) a hundred times shorter, in the same order. */
function fastTimers() {
  const real = globalThis.setTimeout.bind(globalThis);
  vi.spyOn(globalThis, "setTimeout").mockImplementation(((fn: () => void, ms?: number) => real(fn, (ms ?? 0) / 100)) as typeof setTimeout);
}

// vitest.config.ts: a test that forgets the fake must not reach PostHog.
it("refuses PostHog outside the fake", async () => {
  for (const host of ["posthog.com", "eu.i.posthog.com"]) {
    const res = await fetch(`https://${host}/`);
    expect([res.status, await res.text()], host).toEqual([403, "refused in tests"]);
  }
});

describe("sendNow", () => {
  it("no_token_sends_nothing", async () => {
    const posthog = fakePostHog();
    // First show that the fake sees what is sent.
    const seen = fakeContext();
    sendNow(ENV, seen.ctx, EVENT);
    await seen.settled();
    expect(posthog.text()).toContain("install-1");

    const { ctx, pending } = fakeContext();
    const timer = vi.spyOn(globalThis, "setTimeout");
    expect(createClient({})).toBeUndefined();
    expect(createClient({ POSTHOG_TOKEN: "" })).toBeUndefined();
    sendNow({} as Env, ctx, EVENT);
    expect(timer).not.toHaveBeenCalled();
    expect(pending).toHaveLength(0);
    expect(posthog.requests).toHaveLength(1);
  });

  it("sends_one_event_after_the_response", async () => {
    const posthog = fakePostHog();
    const { ctx, pending, settled } = fakeContext();
    const uuid = "0192f0c1-7b7e-7c3a-9b1e-2f3a4b5c6d7e";
    const timestamp = new Date("2026-12-28T10:00:00.000Z");
    sendNow(ENV, ctx, { ...EVENT, uuid, timestamp });
    expect(posthog.requests).toHaveLength(0);
    expect(pending).toHaveLength(1);
    await settled();
    expect(posthog.requests.map((r) => r.url)).toEqual(["https://eu.i.posthog.com/i/v1/analytics/events"]);
    expect(posthog.events()).toMatchObject([
      { event: "session_created", distinct_id: "install-1", uuid, timestamp: timestamp.toISOString(), properties: { country: "DK" } },
    ]);
  });

  it("uses POSTHOG_HOST, and the EU host when it is empty", async () => {
    const posthog = fakePostHog();
    const { ctx, settled } = fakeContext();
    sendNow({ ...ENV, POSTHOG_HOST: "https://ph.example.test" }, ctx, EVENT);
    sendNow({ ...ENV, POSTHOG_HOST: "" }, ctx, EVENT);
    await settled();
    expect(posthog.requests.map((r) => new URL(r.url).host).sort()).toEqual(["eu.i.posthog.com", "ph.example.test"]);
  });

  it("a_503_or_a_hanging_host_never_rejects", async () => {
    for (const reply of ["503", "hang"] as const) {
      vi.restoreAllMocks();
      const posthog = fakePostHog(reply);
      fastTimers();
      const log = vi.spyOn(console, "error").mockImplementation(() => {});
      const { ctx, settled } = fakeContext();
      expect(() => sendNow(ENV, ctx, EVENT)).not.toThrow();
      await expect(settled()).resolves.toBeDefined();
      expect(posthog.requests, reply).toHaveLength(3);
      // Only the count: no URL, no event, no response text.
      expect(log.mock.calls, reply).toEqual([["analytics: at least 1 event(s) lost"]]);
    }
  });

  it("does not throw when waitUntil does", async () => {
    const posthog = fakePostHog();
    let sending: Promise<unknown> | undefined;
    const waitUntil = (p: Promise<unknown>) => {
      sending = p;
      throw new Error("too late");
    };
    expect(() => sendNow(ENV, { waitUntil } as unknown as ExecutionContext, EVENT)).not.toThrow();
    await sending;
    expect(posthog.requests).toHaveLength(1);
  });
});

describe("createClient", () => {
  // The library itself would keep the events of a failed connection and send them again on its timer, for ever.
  it.each(["hang", "unreachable"] as const)("gives up after three tries when PostHog is down (%s)", async (reply) => {
    const posthog = fakePostHog(reply);
    fastTimers();
    const log = vi.spyOn(console, "error").mockImplementation(() => {});
    const client = createClient(ENV, { flushAt: 200, flushInterval: 1000 })!;
    client.capture(EVENT);
    await vi.waitFor(() => expect(log.mock.calls).toEqual([["analytics: at least 1 event(s) lost"]]), 5000);
    await new Promise((ok) => setTimeout(ok, 50_000)); // half a second: fifty intervals
    expect(posthog.requests).toHaveLength(3);
    await client.shutdown();
  });

  it("adds_nothing_but_lib_properties", async () => {
    const posthog = fakePostHog();
    const { ctx, settled } = fakeContext();
    sendNow(ENV, ctx, EVENT);
    await settled();
    const [sent] = posthog.events();
    expect(Object.keys(sent!.properties).sort()).toEqual(["$geoip_disable", "$is_server", "$lib", "$lib_version", "country"]);
    expect(sent!.properties.$geoip_disable).toBe(true);
    expect(sent!.options).toEqual({ process_person_profile: false });
  });

  it("makes no person profile for a direct capture, whatever the caller asks", async () => {
    const posthog = fakePostHog();
    const client = createClient(ENV, {
      disableGeoip: false,
      beforeSend: (e) => e && { ...e, properties: { ...e.properties, hooked: true } },
    })!;
    client.capture({ distinctId: "a", event: "joined", properties: { $process_person_profile: true } });
    await client.shutdown();
    const [sent] = posthog.events();
    expect(sent!.properties).toMatchObject({ hooked: true, $geoip_disable: true });
    expect(sent!.properties).not.toHaveProperty("$process_person_profile");
    expect(sent!.options.process_person_profile).toBe(false);
  });
});

it("emojiDim names only the eight reactions", () => {
  for (const emoji of ["👍", "❤️", "👏", "🎉", "😂", "🤯", "🤔", "👎"]) expect(emojiDim(emoji)).toBe(emoji);
  expect(emojiDim("\u2764")).toBe("\u2764\uFE0F");
  expect(emojiDim("👍\uFE0F")).toBe("👍");
  expect(emojiDim("Anna")).toBe("other");
  expect(emojiDim("👍👍")).toBe("other");
  expect(emojiDim("")).toBe("other");
});

function context(headers: Record<string, string> = {}, url = "https://www.plodo.io/", country?: string) {
  return requestContext(new Request(url, { headers, cf: country === undefined ? undefined : { country } } as RequestInit));
}

describe("requestContext", () => {
  const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
  const EDGE = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0";
  const GOOGLEBOT = "Mozilla/5.0 (Linux; Android 6.0.1; Nexus 5X Build/MMB29P) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

  it.each([
    ["an iPhone Safari", IPHONE, { device: "mobile", os: "ios", browser: "safari" }],
    ["a Windows Edge", EDGE, { device: "desktop", os: "windows", browser: "edge" }],
    ["a Googlebot", GOOGLEBOT, { device: "bot" }],
    ["curl", "curl/8.7.1", { device: "bot" }],
    ["a headless Chrome", "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/131.0.0.0 Safari/537.36", { device: "bot" }],
    ["Lighthouse", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Chrome-Lighthouse", { device: "bot" }],
    ["python-requests", "python-requests/2.32.3", { device: "bot" }],
    ["Wget", "Wget/1.25.0", { device: "bot" }],
    ["BingPreview", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 BingPreview/1.0b", { device: "bot" }],
    ["a Mac Chrome", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36", { device: "desktop", os: "macos", browser: "chrome" }],
    ["a Linux Firefox", "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0", { device: "desktop", os: "linux", browser: "firefox" }],
    ["an Android tablet", "Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36", { device: "tablet", os: "android", browser: "chrome" }],
    ["an iPad", "Mozilla/5.0 (iPad; CPU OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.0.0 Mobile/15E148 Safari/604.1", { device: "tablet", os: "ios", browser: "chrome" }],
  ])("reads %s", (_, ua, expected) => {
    expect(context({ "user-agent": ua })).toMatchObject(expected);
  });

  it("takes country, language, referrer host and utm from their places", () => {
    expect(
      context(
        { "accept-language": "da-DK,da;q=0.9,en;q=0.8", referer: "https://news.ycombinator.com/item?id=1" },
        "https://www.plodo.io/?utm_source=hn&utm_medium=social&utm_campaign=launch_1.0",
        "DK",
      ),
    ).toEqual({ country: "DK", language: "da", referrer_host: "news.ycombinator.com", utm_source: "hn", utm_medium: "social", utm_campaign: "launch_1.0" });
    expect(context({}, undefined, "T1").country).toBe("T1");
    expect(context({ referer: "https://notplodo.io/" }).referrer_host).toBe("notplodo.io");
  });

  it("says nothing about a request that says nothing", () => {
    expect(context()).toEqual({});
  });

  it("hostile_values_are_dropped", () => {
    const markup = "<script>alert(1)</script>";
    const hostile = context(
      { "user-agent": markup, "accept-language": markup, referer: markup },
      `https://www.plodo.io/?utm_source=${encodeURIComponent(markup)}&utm_medium=${encodeURIComponent(markup)}&utm_campaign=${encodeURIComponent(markup)}`,
      markup,
    );
    // A user agent only ever picks from the fixed sets.
    expect(hostile).toEqual({ device: "desktop", os: "other", browser: "other" });
    for (const referer of [
      "https://www.plodo.io/#/start/ABC-DEF",
      "https://www.plodo.io/start/ABC-DEF",
      "https://plodo.io/",
      "http://192.168.1.5/",
      "http://3232235781/",
      "http://[::1]/",
      "http://localhost/",
      `https://${"a".repeat(101)}.com/`,
    ]) {
      expect(context({ referer }).referrer_host, referer).toBeUndefined();
    }
    for (const source of ["my campaign", "a".repeat(41), "ABC-DEF", "abc-def", ""]) {
      expect(context({}, `https://www.plodo.io/?utm_source=${encodeURIComponent(source)}`).utm_source, source).toBeUndefined();
    }
    for (const language of ["*", "a", "abcd", "en_US", '"da"']) {
      expect(context({ "accept-language": language }).language, language).toBeUndefined();
    }
  });
});

it("appVersion takes a version and nothing else", () => {
  const read = (v?: string) => appVersion(new Request("https://x.test/", { headers: v === undefined ? {} : { "X-App-Version": v } }));
  expect(read("2.0.0")).toBe("2.0.0");
  for (const good of ["2.1.3-rc.1", "2.1.3-alpha", "2.1.3-beta.2.1", "2.1.3-dev", "2.1.3-nightly.20261228"]) expect(read(good)).toBe(good);
  for (const bad of [undefined, "", "2.0", "v2.0.0", "2.0.0 Anna", "2.0.0-<b>", "2.0.0-Anna", "2.0.0-rc.Anna", "2.0.0-rcAnna", "2.0.0-rc.", "123456.0.0", "2.0.123456", "2.0.0-rc.123456789", "2.0.0-rc.1.2.3.4", `2.0.0-${"a".repeat(21)}`, "2.0.0, 2.0.0"]) {
    expect(read(bad), bad).toBeUndefined();
  }
});
