/**
 * Hardening (docs/web/SECURITY.md): things a client never meets, each closing a way to hurt the service from outside.
 */
import { afterEach, describe, expect, it, vi } from "vitest";
import { runInDurableObject } from "cloudflare:test";
import { call, createSession, joinSession, jwtPayload, sessionStub, TEST_SECRET } from "./helpers";
import { issueToken } from "../../src/worker/jwt";
import { parseDownloads } from "../../src/worker/app";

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

});

describe("paths", () => {
  it("a malformed percent-encoding is a 404, not a server error", async () => {
    for (const path of ["/v1/sessions/%E0%A4%A", "/v1/sessions/%/audience", "/v1/sessions/%zz/votes"]) {
      const res = await call(path, { method: "POST" });
      expect(res.status, path).toBe(404);
    }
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
    const epoch = jwtPayload(a.token).epoch as string;
    // 2,500 different members vote once each, straight at the session object (so that no member limit is in the way): the
    // session's own budget is a burst of 1,600 and 800 a second, so within the few milliseconds this takes it lets through
    // little more than the burst, and refuses the rest.
    const outcome = await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const session = raw as { vote(member: string, epoch: string, vote: string): Promise<string> };
      const started = Date.now();
      let ok = 0;
      let refused = 0;
      for (let i = 0; i < 2500; i++) {
        const r = await session.vote(`member-${i}`, epoch, "👍");
        if (r === "ok") ok++;
        else if (r === "tooFast") refused++;
      }
      return { ok, refused, seconds: (Date.now() - started) / 1000 };
    });
    expect(outcome.ok + outcome.refused).toBe(2500);
    expect(outcome.refused).toBeGreaterThan(0);
    expect(outcome.ok).toBeLessThanOrEqual(1600 + Math.ceil(outcome.seconds * 800) + 1);

  });
});

describe("the signing secret", () => {
  it("a secret under 32 bytes is refused", async () => {
    const short = btoa("too-short-secret");
    await expect(issueToken(short, { sessionId: "ABC-DEF", audienceId: "x", role: "Host", epoch: "e" }, 60)).rejects.toThrow(/at least 32/);
  });

});

describe("download links", () => {
  const repo = "plodo-io/plodo";
  const base = `https://github.com/${repo}/releases/download/v2.0.0`;
  const ok = { version: "2.0.0", releaseDate: "2026-12-21T10:00:00Z", windows: { path: `${base}/a.exe` }, macOS: { path: `${base}/a.dmg` } };

  it("accepts the shape the release workflow writes", () => {
    expect(parseDownloads(JSON.stringify(ok), repo)?.version).toBe("2.0.0");
    expect(parseDownloads(JSON.stringify({ ...ok, macOS: undefined }), repo)?.macOS).toBeUndefined();
  });

  it.each([
    ["a path on another host", { ...ok, windows: { path: "https://evil.example/a.exe" } }],
    ["a path in another repository", { ...ok, windows: { path: "https://github.com/someone/else/releases/download/v1/a.exe" } }],
    ["a path with ..", { ...ok, windows: { path: `${base}/../../../x.exe` } }],
    ["a javascript: path", { ...ok, windows: { path: "javascript:alert(1)" } }],
    ["no platform at all", { version: "2.0.0", releaseDate: "2026-12-21T10:00:00Z" }],
    ["a version that is not a version", { ...ok, version: "latest" }],
    ["a date that is not a date", { ...ok, releaseDate: "yesterday" }],
  ])("refuses %s", (_name, body) => {
    expect(parseDownloads(JSON.stringify(body), repo)).toBeNull();
  });

  it("refuses text that is not an object", () => {
    for (const t of ["", "nope", "[]", "null", "5"]) expect(parseDownloads(t, repo), t).toBeNull();
  });

  it("a missing release is remembered for a moment, so it cannot be used to make the Worker call GitHub every time", async () => {
    const calls: string[] = [];
    vi.stubGlobal("fetch", async (u: string | URL | Request) => {
      calls.push(String(u));
      return new Response("not found", { status: 404 });
    });
    // The cache is per test file run and `latest` may already be cached by an earlier test: clear it first.
    await (caches as unknown as { default: Cache }).default.delete(new Request("https://cache.plodo.internal/v1/app/latest"));
    expect((await call("/v1/app/latest")).status).toBe(404);
    const before = calls.length;
    expect((await call("/v1/app/latest")).status).toBe(404);
    expect(calls.length).toBe(before);
  });
});

describe("files of the old site", () => {
  it("a script of the old site is answered with the recovery script, never cached, and clears the browser's cache", async () => {
    const res = await call("/js/app.a326dfb1.js");
    expect(res.status).toBe(200);
    expect(res.headers.get("content-type")).toContain("javascript");
    expect(res.headers.get("cache-control")).toBe("no-store");
    expect(res.headers.get("clear-site-data")).toBe('"cache"');
    const text = await res.text();
    expect(text).toContain('fetch("/", { cache: "reload" })');
    expect(text, "it must not loop: it reloads once per tab").toContain("plodo-refreshed");
  });

  it("a stylesheet of the old site is an empty stylesheet, not the page's HTML", async () => {
    const res = await call("/css/app.87f29748.css");
    expect(res.status).toBe(200);
    expect(res.headers.get("content-type")).toContain("text/css");
    expect(res.headers.get("cache-control")).toBe("no-store");
  });
});
