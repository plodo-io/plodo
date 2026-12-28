import { env } from "cloudflare:workers";
import { fakeContext } from "./fake-posthog";
import type { Env } from "../../src/worker/env";
import worker from "../../src/worker/index";
/** Black-box contract of the REST API, as the presenter and the audience page see it. */
import { describe, expect, it, vi, afterEach, beforeEach } from "vitest";
import downloadsJson from "../fixtures/downloads.json?raw";
import {
  OTHER_SECRET,
  call,
  createSession,
  endSession,
  expiredToken,
  joinSession,
  jwtHeader,
  jwtPayload,
  postJson,
  problem,
  signToken,
  vote,
  TEST_SECRET,
} from "./helpers";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

describe("health", () => {
  it("answers 200 text/plain Healthy", async () => {
    const res = await call("/health");
    expect(res.status).toBe(200);
    expect(res.headers.get("content-type")).toContain("text/plain");
    expect(await res.text()).toBe("Healthy");
  });

  it("ignores trailing slashes on a path", async () => {
    const res = await call("/health//");
    expect(await res.text()).toBe("Healthy");
  });
});

describe("create session", () => {
  it("returns 200 with the session id, user id and a Host token", async () => {
    const { body, sessionId, userId, token } = await createSession(["👍", "❤️"]);
    expect(Object.keys(body).sort()).toEqual(["accessToken", "sessionId", "userId"]);
    expect(userId).toMatch(UUID);
    expect(body.accessToken.type).toBe("Bearer");
    expect(body.accessToken.expires).toBe(216000); // the lifetime in seconds
    const head = jwtHeader(token);
    expect(head.alg).toBe("HS256");
    const claims = jwtPayload(token);
    expect(claims.role).toBe("Host");
    expect(claims.session_id).toBe(sessionId);
    expect(claims.audience_id).toBe(userId);
    expect(claims.exp - claims.iat).toBe(216000);
    expect(claims.nbf).toBeLessThanOrEqual(claims.iat + 1);
    expect(typeof claims.epoch).toBe("string"); // I10
  });

  it("rejects an option with an ASCII character, as a validation problem", async () => {
    const res = await postJson("/v1/sessions", { votingOptions: ["👍", "x"] });
    expect(res.status).toBe(400);
    const p = await problem(res);
    expect(p.title).toBe("One or more validation errors occurred.");
    expect(p.status).toBe(400);
    expect(p.errors.votingOptions[0]).toBe("The field VotingOptions is invalid.");
    expect(typeof p.traceId).toBe("string");
  });

  it("rejects a keycap emoji (it contains an ASCII digit) and accepts a heart with its variation selector", async () => {
    expect((await postJson("/v1/sessions", { votingOptions: ["1️⃣"] })).status).toBe(400);
    expect((await postJson("/v1/sessions", { votingOptions: ["❤️"] })).status).toBe(200);
  });

  it.each([{}, { votingOptions: "👍" }, { votingOptions: [1] }, { votingOptions: null }])(
    "rejects a body without a list of strings: %j",
    async (body) => {
      const res = await postJson("/v1/sessions", body);
      expect(res.status).toBe(400);
      expect((await problem(res)).title).toBe("One or more validation errors occurred.");
    },
  );

  it("accepts an empty list of options", async () => {
    expect((await postJson("/v1/sessions", { votingOptions: [] })).status).toBe(200);
  });

  it("lowercases the options it stores (seen on join)", async () => {
    const { sessionId } = await createSession(["👍", "🅰️"]);
    const joined = await joinSession(sessionId);
    expect(joined.options).toEqual(["👍", "🅰️".toLowerCase()]);
  });

  it("answers 415 to a body that is not JSON, and accepts charset variants of JSON (2b)", async () => {
    const plain = await call("/v1/sessions", { method: "POST", headers: { "Content-Type": "text/plain" }, body: '{"votingOptions":["👍"]}' });
    expect(plain.status).toBe(415);
    for (const ct of ["application/json; charset=utf-8", "APPLICATION/JSON"]) {
      const ok = await call("/v1/sessions", { method: "POST", headers: { "Content-Type": ct }, body: '{"votingOptions":["👍"]}' });
      expect(ok.status, ct).toBe(200);
    }
  });
});

describe("anonymous routes ignore the Authorization header (1b)", () => {
  it("create, join, app and health answer 200 whatever bearer is sent", async () => {
    const live = await createSession();
    const audience = await joinSession(live.sessionId);
    const bearers = {
      expired: await expiredToken(live.sessionId, "Host"),
      garbage: "garbage",
      otherKey: await signToken(
        { session_id: live.sessionId, audience_id: crypto.randomUUID(), role: "Host", exp: Math.floor(Date.now() / 1000) + 3600 },
        OTHER_SECRET,
      ),
      audience: audience.token,
    };
    vi.stubGlobal("fetch", async () => new Response(downloadsJson));
    try {
      for (const [name, token] of Object.entries(bearers)) {
        expect((await postJson("/v1/sessions", { votingOptions: ["👍"] }, { token })).status, `create ${name}`).toBe(200);
        expect((await call(`/v1/sessions/${live.sessionId}/audience`, { method: "POST", token })).status, `join ${name}`).toBe(200);
        expect((await call("/v1/app/latest", { token })).status, `app ${name}`).toBe(200);
        expect((await call("/health", { token })).status, `health ${name}`).toBe(200);
      }
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe("join session", () => {
  it("returns the options, a new user id and an Audience token", async () => {
    const { sessionId } = await createSession(["👍", "❤️"]);
    const a = await joinSession(sessionId);
    const b = await joinSession(sessionId);
    expect(Object.keys(a.body).sort()).toEqual(["accessToken", "userId", "votingOptions"]);
    expect(a.options).toEqual(["👍", "❤️"]);
    expect(a.userId).not.toBe(b.userId);
    expect(jwtPayload(a.token).role).toBe("Audience");
    expect(jwtPayload(a.token).session_id).toBe(sessionId);
    expect(jwtPayload(a.token).audience_id).toBe(a.userId);
  });

  it.each(["ABC-DEF", "garbage", "abc-def", "A".repeat(500)])("answers 404 for the unknown session %s", async (id) => {
    const res = await call(`/v1/sessions/${encodeURIComponent(id)}/audience`, { method: "POST" });
    expect(res.status).toBe(404);
    const p = await problem(res);
    expect(p.title).toBe("Session could not be found.");
    expect(p.status).toBe(404);
    expect(p.detail).toBe(`The session '${id}' does not exist.`);
    expect(p.type).toBeNull();
  });

  it("never answers 415 (it has no body): no Content-Type, or text/plain with a body (2b)", async () => {
    const { sessionId } = await createSession();
    expect((await call(`/v1/sessions/${sessionId}/audience`, { method: "POST" })).status).toBe(200);
    const withBody = await call(`/v1/sessions/${sessionId}/audience`, {
      method: "POST",
      headers: { "Content-Type": "text/plain" },
      body: "hello",
    });
    expect(withBody.status).toBe(200);
  });
});

describe("cast vote", () => {
  it("answers 200 with an empty body", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const res = await vote(sessionId, a.token, "👍");
    expect(res.status).toBe(200);
    expect(await res.text()).toBe("");
  });

  it("answers 403 to a Host token and 401 without a token", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    expect((await vote(sessionId, token, "👍")).status).toBe(403);
    const none = await postJson(`/v1/sessions/${sessionId}/votes`, { vote: "👍" });
    expect(none.status).toBe(401);
    expect(none.headers.get("www-authenticate")).toBe("Bearer");
    expect(await none.text()).toBe("");
  });

  it("answers 401 with a problem to an Audience token of another session", async () => {
    const a = await createSession(["👍"]);
    const b = await createSession(["👍"]);
    const audB = await joinSession(b.sessionId);
    const res = await vote(a.sessionId, audB.token, "👍");
    expect(res.status).toBe(401);
    expect((await problem(res)).title).toBe("You do not have permission for this session.");
  });

  it("answers 400 to a vote with an ASCII character, and to a vote that is not one of the options", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const ascii = await vote(sessionId, a.token, "x");
    expect(ascii.status).toBe(400);
    expect((await problem(ascii)).errors.vote[0]).toBe("The field Vote is invalid.");
    expect((await vote(sessionId, a.token, "🎉")).status).toBe(400);
  });

  it("answers 401 with a problem once the session has ended", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    expect((await endSession(sessionId, token)).status).toBe(200);
    const res = await vote(sessionId, a.token, "👍");
    expect(res.status).toBe(401);
    expect((await problem(res)).title).toBe("You do not have permission for this session.");
  });

  it("answers 415 to a vote that is not JSON (2b)", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const res = await call(`/v1/sessions/${sessionId}/votes`, {
      method: "POST",
      token: a.token,
      headers: { "Content-Type": "text/plain" },
      body: '{"vote":"👍"}',
    });
    expect(res.status).toBe(415);
  });
});

describe("end session", () => {
  it("answers 200 empty to the host, and again on a repeat", async () => {
    const { sessionId, token } = await createSession();
    const first = await endSession(sessionId, token);
    expect(first.status).toBe(200);
    expect(await first.text()).toBe("");
    expect((await endSession(sessionId, token)).status).toBe(200);
  });

  it("answers 401 with a problem to the host of another session", async () => {
    const a = await createSession();
    const b = await createSession();
    const res = await endSession(a.sessionId, b.token);
    expect(res.status).toBe(401);
    expect((await problem(res)).title).toBe("You do not have permission for this session.");
  });

  it("answers 403 empty to an Audience token", async () => {
    const { sessionId } = await createSession();
    const a = await joinSession(sessionId);
    const res = await endSession(sessionId, a.token);
    expect(res.status).toBe(403);
    expect(await res.text()).toBe("");
  });

  it("answers 401 empty with WWW-Authenticate: Bearer to no token, a bad token and an expired token", async () => {
    const { sessionId } = await createSession();
    const expired = await expiredToken(sessionId, "Host");
    for (const token of [undefined, "not.a.jwt", expired]) {
      const res = await call(`/v1/sessions/${sessionId}`, { method: "DELETE", token });
      expect(res.status, String(token)).toBe(401);
      expect(res.headers.get("www-authenticate")).toBe("Bearer");
      expect(await res.text()).toBe("");
    }
  });

  it("rejects a token of alg none", async () => {
    const { sessionId } = await createSession();
    const none = await signToken(
      { session_id: sessionId, audience_id: crypto.randomUUID(), role: "Host", exp: Math.floor(Date.now() / 1000) + 3600 },
      TEST_SECRET,
      "none",
    );
    expect((await endSession(sessionId, none)).status).toBe(401);
  });
});

describe("evaluation order (5b): authentication, role, validation, then the session check", () => {
  it("a Host token with an ASCII vote is 403 (role before validation)", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    expect((await vote(sessionId, token, "x")).status).toBe(403);
  });

  it("an Audience token of another session with an ASCII vote is 400 (validation before the session check)", async () => {
    const a = await createSession(["👍"]);
    const b = await createSession(["👍"]);
    const audB = await joinSession(b.sessionId);
    expect((await vote(a.sessionId, audB.token, "x")).status).toBe(400);
  });

});

describe("rate limits (5c)", () => {
  const ip = () => `203.0.113.${Math.floor(Math.random() * 250) + 1}`;

  it("a miss stays a 404 past the miss limit, so a dead link never looks busy", async () => {
    const RL_JOIN_MISS = { limit: async () => ({ success: false }) };
    const request = new Request("https://api.plodo.io/v1/sessions/ZZZ-ZZZ/audience", { method: "POST" });
    const res = await worker.fetch(request, { ...(env as unknown as Env), RL_JOIN_MISS }, fakeContext().ctx);
    expect(res.status).toBe(404);
  });

  it("past the join limit even a valid code is refused (guessing cannot continue past a 429)", async () => {
    const { sessionId } = await createSession();
    const keys: string[] = [];
    const RL_JOIN = {
      limit: async ({ key }: { key: string }) => {
        keys.push(key);
        return { success: false };
      },
    };
    const request = new Request(`https://api.plodo.io/v1/sessions/${sessionId}/audience`, { method: "POST", headers: { "CF-Connecting-IP": "198.51.100.77" } });
    const res = await worker.fetch(request, { ...(env as unknown as Env), RL_JOIN }, fakeContext().ctx);
    expect(res.status).toBe(429);
    expect(keys).toEqual(["198.51.100.77"]);
  });

  it("500 successful joins from one address in a minute are all 200", async () => {
    const { sessionId } = await createSession();
    const addr = ip();
    const statuses = new Set<number>();
    for (let i = 0; i < 500; i++) {
      statuses.add((await call(`/v1/sessions/${sessionId}/audience`, { method: "POST", headers: { "CF-Connecting-IP": addr } })).status);
    }
    expect([...statuses]).toEqual([200]);
    // 500 requests one after the other: over five seconds on a CI runner.
  }, 30_000);

  it("one token has a burst of 20 votes and is then limited to 429; it is accepted again once the bucket has refilled", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const responses: Response[] = [];
    for (let i = 0; i < 25; i++) responses.push(await vote(sessionId, a.token, "👍"));
    const statuses = responses.map((r) => r.status);
    // The first 20 are the burst; the bucket refills at 10 a second, so a slow machine may let one or two more through.
    expect(statuses.slice(0, 20)).toEqual(Array(20).fill(200));
    expect(statuses.slice(20)).toContain(429);
    const refused = responses.find((r) => r.status === 429)!;
    expect((await problem(refused)).title).toContain("Too many votes"); // a message a client can show
    await new Promise((r) => setTimeout(r, 300)); // 3 tokens at 10 a second
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
  });
});

describe("app download links", () => {
  afterEach(() => vi.unstubAllGlobals());
  // The edge cache outlives a test: start each one without the answer of the one before.
  beforeEach(async () => {
    await (caches as unknown as { default: Cache }).default.delete(new Request("https://cache.plodo.internal/v1/app/latest"));
  });

  const upstream = (calls: string[], body: string | null) => async (url: string | URL | Request) => {
    calls.push(String(url instanceof Request ? url.url : url));
    return body === null ? new Response("not found", { status: 404 }) : new Response(body, { status: 200 });
  };

  it("is built from downloads.json of the latest release, with a 60 s cache", async () => {
    const calls: string[] = [];
    vi.stubGlobal("fetch", upstream(calls, downloadsJson));
    const res = await call("/v1/app/latest");
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("public, max-age=60");
    expect(await res.json()).toEqual({
      version: "2.0.0",
      windows: {
        path: "https://github.com/plodo-io/plodo/releases/download/v2.0.0/plodo-2.0.0-setup.exe",
        releaseDate: "2026-12-21T10:00:00.000Z",
      },
      macOS: {
        path: "https://github.com/plodo-io/plodo/releases/download/v2.0.0/plodo-2.0.0.dmg",
        releaseDate: "2026-12-21T10:00:00.000Z",
      },
    });
    expect(calls).toEqual(["https://github.com/plodo-io/plodo/releases/latest/download/downloads.json"]);
  });

  it("serves a second call from the cache (one upstream round)", async () => {
    const calls: string[] = [];
    vi.stubGlobal("fetch", upstream(calls, downloadsJson));
    await call("/v1/app/latest");
    const before = calls.length;
    expect((await call("/v1/app/latest")).status).toBe(200);
    expect(calls.length).toBe(before);
  });

  it("only `latest` exists: no other version is looked up", async () => {
    const calls: string[] = [];
    vi.stubGlobal("fetch", upstream(calls, downloadsJson));
    for (const v of ["v1.0.0", "2.0.0", "..%2F..%2Fevil", "%", ""]) expect((await call(`/v1/app/${v}`)).status, v).toBe(404);
    expect(calls).toEqual([]);
  });
});

describe("CORS (8)", () => {
  it("answers a preflight from an allowed origin with 204 and the credentialed headers", async () => {
    const res = await call("/v1/sessions", {
      method: "OPTIONS",
      headers: { Origin: "https://www.plodo.io", "Access-Control-Request-Method": "POST", "Access-Control-Request-Headers": "authorization,content-type" },
    });
    expect(res.status).toBe(204);
    expect(res.headers.get("access-control-allow-origin")).toBe("https://www.plodo.io");
    expect(res.headers.get("access-control-allow-credentials")).toBe("true");
    expect(res.headers.get("vary")).toContain("Origin");
    expect(res.headers.get("access-control-allow-headers")?.toLowerCase()).toContain("authorization");
    expect(res.headers.get("access-control-allow-methods")).toContain("DELETE");
  });

  it("gives no allow-origin to another origin", async () => {
    const res = await call("/v1/sessions", {
      method: "OPTIONS",
      headers: { Origin: "https://evil.example", "Access-Control-Request-Method": "POST" },
    });
    expect(res.headers.get("access-control-allow-origin")).toBeNull();
  });

  it("echoes an allowed origin on a normal response too", async () => {
    const res = await postJson("/v1/sessions", { votingOptions: ["👍"] }, { headers: { Origin: "https://www.plodo.io" } });
    expect(res.headers.get("access-control-allow-origin")).toBe("https://www.plodo.io");
  });
});


it("a flood with one token is refused before the session object is asked", async () => {
  const { sessionId } = await createSession(["👍"]);
  const a = await joinSession(sessionId);
  const keys: string[] = [];
  const RL_VOTE = {
    limit: async ({ key }: { key: string }) => {
      keys.push(key);
      return { success: false };
    },
  };
  const request = new Request(`https://api.plodo.io/v1/sessions/${sessionId}/votes`, {
    method: "POST",
    headers: { Authorization: `Bearer ${a.token}`, "content-type": "application/json" },
    body: JSON.stringify({ vote: "👍" }),
  });
  const SESSIONS = { idFromName: () => { throw new Error("the session object was asked"); } };
  const res = await worker.fetch(request, { ...(env as unknown as Env), RL_VOTE, SESSIONS } as unknown as Env, fakeContext().ctx);
  expect(res.status).toBe(429);
  expect(keys).toHaveLength(1);
});
