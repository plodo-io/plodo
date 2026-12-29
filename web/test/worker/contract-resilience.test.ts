/** What still works when a part behind the Worker fails (docs/web/ARCHITECTURE.md, "When something fails"). */
import { env } from "cloudflare:workers";
import { createExecutionContext, runInDurableObject, waitOnExecutionContext } from "cloudflare:test";
import { afterEach, describe, expect, it, vi } from "vitest";
import worker from "../../src/worker/index";
import type { Env } from "../../src/worker/env";
import { BASE, SseReader, createSession, endSession, joinSession, openStream, problem, sessionStub, vote } from "./helpers";

afterEach(() => vi.restoreAllMocks());

const boom = () => {
  throw new Error("boom");
};
const brokenLimiter = { limit: async () => boom() };

/** The Worker with some of its bindings replaced. */
async function with_(overrides: Record<string, unknown>, path: string, init: RequestInit = {}) {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const ctx = createExecutionContext();
  const res = await worker.fetch(new Request(BASE + path, init), { ...(env as unknown as Env), ...overrides } as Env, ctx);
  await waitOnExecutionContext(ctx);
  return res;
}

const page = () => new Response("<!doctype html>the site", { headers: { "content-type": "text/html" } });
const SCAN = { headers: { Accept: "text/html" } };

describe("a page is served whatever breaks", () => {
  it("when the assets fail once", async () => {
    const fetch = vi.fn().mockRejectedValueOnce(new Error("boom")).mockResolvedValue(page());
    const res = await with_({ ASSETS: { fetch } }, "/start/ABC-DEF", SCAN);
    expect(res.status).toBe(200);
    expect(await res.text()).toContain("the site");
  });

  it("when the assets answer a fault", async () => {
    const fetch = vi.fn().mockResolvedValueOnce(new Response("oops", { status: 500 })).mockResolvedValue(page());
    const res = await with_({ ASSETS: { fetch } }, "/start/ABC-DEF", SCAN);
    expect(await res.text()).toContain("the site");
  });

  it("when something else in the Worker throws", async () => {
    // pageLoad reads the analytics token outside its own guard: it stands for any fault after the page was fetched.
    vi.spyOn(console, "error").mockImplementation(() => {});
    const broken = new Proxy({ ...(env as unknown as Env), ASSETS: { fetch: async () => page() } as unknown as Fetcher }, {
      get: (target, key) => (key === "POSTHOG_TOKEN" ? boom() : target[key as keyof Env]),
    });
    const res = await worker.fetch(new Request(BASE + "/start/ABC-DEF", SCAN), broken, createExecutionContext());
    expect(res.status).toBe(200);
    expect(await res.text()).toContain("the site");
  });

  it("and with no assets at all it is a small page that loads itself again, not a problem document", async () => {
    const res = await with_({ ASSETS: { fetch: async () => boom() } }, "/start/ABC-DEF", SCAN);
    expect(res.status).toBe(503);
    expect(res.headers.get("content-type")).toContain("text/html");
    expect(res.headers.get("cache-control")).toBe("no-store");
    const html = await res.text();
    expect(html).toContain('aria-label="Reload"');
    expect(html).toContain("Give us a moment. This page tries again by itself.");
    expect(Number(/http-equiv="refresh" content="(\d+)"/.exec(html)![1])).toBeGreaterThanOrEqual(45);
  });
});

describe("the API when a part is down", () => {
  it("answers a problem document when the session objects cannot be reached", async () => {
    const res = await with_({ SESSIONS: { idFromName: boom } }, "/v1/sessions/ABC-DEF/audience", { method: "POST" });
    expect(res.status).toBe(500);
    expect((await problem(res)).status).toBe(500);
  });

  it("still says a session does not exist when the miss limiter throws", async () => {
    const res = await with_({ RL_JOIN_MISS: brokenLimiter }, "/v1/sessions/ABC-DEF/audience", { method: "POST" });
    expect(res.status).toBe(404);
  });

  it("takes a vote when the vote limiter throws, and stays strict for joining and creating", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const headers = { Authorization: `Bearer ${a.token}`, "Content-Type": "application/json" };
    const res = await with_({ RL_VOTE: brokenLimiter }, `/v1/sessions/${sessionId}/votes`, { method: "POST", headers, body: '{"vote":"👍"}' });
    expect(res.status).toBe(200);
    expect((await with_({ RL_JOIN: brokenLimiter }, `/v1/sessions/${sessionId}/audience`, { method: "POST" })).status).toBe(500);
    expect((await with_({ RL_CREATE: brokenLimiter }, "/v1/sessions", { method: "POST" })).status).toBe(500);
  });
});

async function stream(token: string) {
  const reader = new SseReader(await openStream(token));
  expect(await reader.next(2000)).toBe(": connected\n\n");
  return reader;
}

type Internals = { held: Array<{ at: number }>; cached: unknown; sql(): unknown };
const inside = <R>(sessionId: string, fn: (object: Internals) => R) =>
  runInDurableObject(sessionStub(sessionId), async (object: unknown) => fn(object as Internals));

describe("votes while no presenter is listening", () => {
  const VOTE = "event: vote\ndata: 👍\n\n";

  async function listeningGap(votes: number) {
    const { sessionId, token } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    await (await stream(token)).cancel();
    await vi.waitFor(async () => expect(await inside(sessionId, (o) => (o as unknown as { streamCount(): number }).streamCount())).toBe(0), 5000);
    for (let i = 0; i < votes; i++) expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
    return { sessionId, token };
  }

  it("reach the next stream that attaches, once", async () => {
    const { token } = await listeningGap(2);
    const host = await stream(token);
    expect(await host.nextEvent()).toBe(VOTE);
    expect(await host.nextEvent()).toBe(VOTE);
    const second = await stream(token);
    expect(await second.nextEvent(300)).toBeNull();
    await host.cancel();
    await second.cancel();
  });

  it("are dropped after 10 seconds, and are at most 200", async () => {
    const { sessionId, token } = await listeningGap(3);
    await inside(sessionId, (o) => o.held.slice(0, 2).forEach((v) => (v.at -= 11_000)));
    const host = await stream(token);
    expect(await host.nextEvent()).toBe(VOTE);
    expect(await host.nextEvent(300)).toBeNull();
    await host.cancel();

    const size = await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const o = raw as Internals & { hold(bytes: Uint8Array): void };
      for (let i = 0; i < 500; i++) o.hold(new Uint8Array(1));
      return o.held.length;
    });
    expect(size).toBe(200);
  });

  it("are gone with the session", async () => {
    const { sessionId, token } = await listeningGap(1);
    expect((await endSession(sessionId, token)).status).toBe(200);
    expect(await inside(sessionId, (o) => o.held.length)).toBe(0);
    const host = new SseReader(await openStream(token));
    expect(await host.nextEvent()).toBe("event: terminate\ndata:\n\n");
    expect(await host.nextEvent(300)).toBeNull();
  });
});

describe("a storage fault", () => {
  it("is not taken for a missing session: nothing is remembered and nothing deleted", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const o = raw as Internals & { end(epoch: string): Promise<string> };
      const real = o.sql;
      o.sql = () => ({ exec: () => { throw new Error("disk I/O error"); } });
      o.cached = undefined;
      await expect(o.end("any")).rejects.toThrow("disk I/O error");
      expect(o.cached).toBeUndefined();
      o.sql = real;
    });
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
    expect((await endSession(sessionId, token)).status).toBe(200);
  });
});

type Session = Internals & { activate(s: unknown): Promise<void>; ctx: DurableObjectState; streamCount(): number; end(epoch: string): Promise<string> };

describe("a presenter's stream that meets a fault or an end", () => {
  const request = (epoch: string) => new Request("https://session.plodo.internal/stream", { headers: { "x-plodo-epoch": epoch } });

  it("is not counted as activated when the write failed: the next stream does it", async () => {
    const { sessionId } = await createSession(["👍"]);
    await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const o = raw as Session & { fetch(r: Request): Promise<Response> };
      const live = o.cached as { epoch: string; activated: boolean };
      const set = vi.spyOn(o.ctx.storage, "setAlarm").mockRejectedValueOnce(new Error("disk I/O error"));
      await expect(o.fetch(request(live.epoch))).rejects.toThrow("disk I/O error");
      expect(live.activated).toBe(false);
      const res = await o.fetch(request(live.epoch));
      expect(live.activated).toBe(true);
      await res.body?.cancel();
      set.mockRestore();
    });
  });

  it("gets `terminate` when the session ended while it was being attached", async () => {
    const { sessionId } = await createSession(["👍"]);
    const [text, streams] = await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const o = raw as Session & { fetch(r: Request): Promise<Response> };
      const { epoch } = o.cached as { epoch: string };
      let release = () => {};
      const set = vi.spyOn(o.ctx.storage, "setAlarm").mockReturnValueOnce(new Promise<void>((ok) => (release = ok)));
      const attaching = o.fetch(request(epoch));
      await o.end(epoch);
      release();
      const res = await attaching;
      set.mockRestore();
      return [await res.text(), o.streamCount()] as const;
    });
    expect(text).toBe("event: terminate\ndata:\n\n");
    expect(streams).toBe(0);
  });
});
