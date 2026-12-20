/**
 * Hardening beyond the .NET contract (docs/web/SECURITY.md): things the old API did not do and a client never meets, each
 * closing a way to hurt the service from outside.
 */
import { afterEach, describe, expect, it, vi } from "vitest";
import { runInDurableObject } from "cloudflare:test";
import { call, createSession, joinSession, postJson, problem, sessionStub, vote, TEST_SECRET } from "./helpers";
import { issueToken } from "../../src/worker/jwt";

afterEach(() => vi.unstubAllGlobals());

const ip = () => `198.51.100.${Math.floor(Math.random() * 250) + 1}`;

describe("request bodies are bounded", () => {
  it("a declared length over 16 KB is refused before it is read (400)", async () => {
    const big = JSON.stringify({ votingOptions: ["👍"], padding: "x".repeat(20_000) });
    const res = await call("/v1/sessions", { method: "POST", headers: { "Content-Type": "application/json" }, body: big });
    expect(res.status).toBe(400);
  });

  it("a body without a length is abandoned at 16 KB (400)", async () => {
    const chunk = new TextEncoder().encode("x".repeat(4096));
    let sent = 0;
    const body = new ReadableStream<Uint8Array>({
      pull(controller) {
        // 64 KB in all, if anyone read it
        if (sent++ < 16) controller.enqueue(chunk);
        else controller.close();
      },
    });
    const res = await call("/v1/sessions", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body,
      // @ts-expect-error duplex is required for a streamed request body and is not in the DOM typings
      duplex: "half",
    });
    expect(res.status).toBe(400);
  });

  it("a normal body still works", async () => {
    const res = await postJson("/v1/sessions", { votingOptions: ["👍", "❤️", "🎉"] });
    expect(res.status).toBe(200);
  });
});

describe("paths", () => {
  it("a malformed percent-encoding is a 404, not a server error", async () => {
    for (const path of ["/v1/sessions/%E0%A4%A", "/v1/sessions/%/audience", "/v1/sessions/%zz/votes", "/v1/app/%"]) {
      const res = await call(path, { method: path.includes("/app/") ? "GET" : "POST" });
      expect(res.status, path).toBe(404);
    }
  });

  it("a version with .. or a leading dot never reaches GitHub (404)", async () => {
    for (const v of ["1.0..1", "v1..", ".hidden", "-x"]) {
      const res = await call(`/v1/app/${encodeURIComponent(v)}`);
      expect(res.status, v).toBe(404);
    }
  });

  it("unknown app versions from one address are limited like failed joins", async () => {
    vi.stubGlobal("fetch", async () => new Response("not found", { status: 404 }));
    const addr = ip();
    let last = 0;
    for (let i = 0; i < 40; i++) last = (await call(`/v1/app/nope-${i}`, { headers: { "CF-Connecting-IP": addr } })).status;
    expect(last).toBe(429);
  });
});

describe("headers", () => {
  it("API responses carry nosniff and are not cached", async () => {
    const res = await call("/health");
    expect(res.headers.get("x-content-type-options")).toBe("nosniff");
    expect(res.headers.get("cache-control")).toBe("no-store");
  });
});

describe("a guessed session id leaves nothing behind", () => {
  it("joining and voting for an id that does not exist creates no table", async () => {
    const id = "ZZZ-AAA";
    expect((await call(`/v1/sessions/${id}/audience`, { method: "POST" })).status).toBe(404);
    const tables = await runInDurableObject(sessionStub(id), async (_i: unknown, state: DurableObjectState) =>
      [...state.storage.sql.exec("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE '\\_cf\\_%' ESCAPE '\\'")].map((r) => r.name),
    );
    expect(tables).toEqual([]);
  });
});

describe("the whole session has a vote budget", () => {
  it("votes above it are refused with 429 until it refills", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    // An empty budget that is half a second in debt: refused now, and back to normal a little after that.
    await runInDurableObject(sessionStub(sessionId), async (instance: unknown) => {
      const bucket = (instance as { sessionBucket: { tokens: number; at: number } }).sessionBucket;
      bucket.tokens = 0;
      bucket.at = Date.now() + 500;
    });
    const refused = await vote(sessionId, a.token, "👍");
    expect(refused.status).toBe(429);
    expect((await problem(refused)).title).toContain("Too many votes");
    await new Promise((r) => setTimeout(r, 800));
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
  });
});

describe("the signing secret", () => {
  it("a secret under 32 bytes is refused", async () => {
    const short = btoa("too-short-secret");
    await expect(issueToken(short, { sessionId: "ABC-DEF", audienceId: "x", role: "Host", epoch: "e" }, 60)).rejects.toThrow(/at least 32/);
  });

  it("the test secret works", async () => {
    const t = await issueToken(TEST_SECRET, { sessionId: "ABC-DEF", audienceId: "x", role: "Host", epoch: "e" }, 60);
    expect(t.split(".")).toHaveLength(3);
  });
});
