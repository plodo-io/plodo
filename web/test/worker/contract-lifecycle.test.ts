/**
 * Session lifetime, the audience that is not stored, session codes, token parsing and the rate-limit key
 * (docs/web/SECURITY.md): these close ways to fill or exhaust the service.
 */
import { describe, expect, it } from "vitest";
import { runDurableObjectAlarm, runInDurableObject } from "cloudflare:test";
import { SseReader, TEST_SECRET, call, createSession, jwtPayload, joinSession, openStream, sessionStub, signToken, vote } from "./helpers";
import { CODE_LENGTH, ID_ALPHABET, ID_RE, generateSessionId } from "../../src/worker/ids";
import { clientKey } from "../../src/worker/index";

const DAY = 24 * 3600 * 1000;
const b64url = (s: string) => btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

type Internals = { cached: unknown; buckets: Map<string, unknown>; sessionBucket: { tokens: number; at: number } };

/** The stored session row(s); none once the session is deleted (the table is gone with it). */
const rows = (sessionId: string) =>
  runInDurableObject(sessionStub(sessionId), async (_i: unknown, state: DurableObjectState) => {
    try {
      return [...state.storage.sql.exec("SELECT created_at, expires_at, activated FROM session")].map((r) => ({ ...r }));
    } catch {
      return [];
    }
  });

describe("session lifetime", () => {
  it("a session lives 30 days from its creation at most", async () => {
    const { sessionId } = await createSession();
    const [r] = await rows(sessionId);
    // created_at is set in the Durable Object a few milliseconds after the Worker computed expires_at
    expect(Math.abs((r.expires_at as number) - (r.created_at as number) - 30 * DAY)).toBeLessThan(5000);
  });

  it("a token never outlives its session", async () => {
    const { sessionId } = await createSession();
    // Leave a day of the session.
    await runInDurableObject(sessionStub(sessionId), async (instance: unknown, state: DurableObjectState) => {
      state.storage.sql.exec("UPDATE session SET expires_at = ?", Date.now() + DAY);
      (instance as Internals).cached = undefined;
    });
    const a = await joinSession(sessionId);
    const p = jwtPayload(a.token);
    expect(p.exp - p.iat).toBeLessThanOrEqual(24 * 3600);
  });

  it("a session whose presenter never opens the stream is deleted after 15 minutes", async () => {
    const { sessionId } = await createSession();
    expect((await rows(sessionId))[0].activated).toBe(0);
    // 16 minutes later, nobody has connected: the alarm deletes it.
    await runInDurableObject(sessionStub(sessionId), async (instance: unknown, state: DurableObjectState) => {
      state.storage.sql.exec("UPDATE session SET created_at = ?", Date.now() - 16 * 60_000);
      (instance as Internals).cached = undefined;
    });
    expect(await runDurableObjectAlarm(sessionStub(sessionId))).toBe(true);
    expect(await rows(sessionId)).toEqual([]);
    expect((await call(`/v1/sessions/${sessionId}/audience`, { method: "POST" })).status).toBe(404);
  });

  it("a session is kept before 15 minutes are over", async () => {
    const { sessionId } = await createSession();
    await runDurableObjectAlarm(sessionStub(sessionId)); // early: nothing is due, the alarm is set again
    expect(await rows(sessionId)).toHaveLength(1);
    const alarm = await runInDurableObject(sessionStub(sessionId), async (_i: unknown, state: DurableObjectState) => await state.storage.getAlarm());
    expect(alarm).not.toBeNull();
  });

  it("once the presenter's stream has been opened only the hard limit ends the session", async () => {
    const { sessionId, token } = await createSession();
    const res = await openStream(token);
    expect(res.status).toBe(200);
    await res.body?.cancel();
    expect((await rows(sessionId))[0].activated).toBe(1);
    // An hour later (long past the 15 minutes) the alarm leaves it alone.
    await runInDurableObject(sessionStub(sessionId), async (instance: unknown, state: DurableObjectState) => {
      state.storage.sql.exec("UPDATE session SET created_at = ?", Date.now() - 3600_000);
      (instance as Internals).cached = undefined;
    });
    await runDurableObjectAlarm(sessionStub(sessionId));
    expect(await rows(sessionId)).toHaveLength(1);
    const alarm = await runInDurableObject(sessionStub(sessionId), async (_i: unknown, state: DurableObjectState) => await state.storage.getAlarm());
    expect(alarm as number).toBeGreaterThan(Date.now() + 29 * DAY);
  });
});

describe("the audience is not stored", () => {
  it("no number of joins can fill a session", async () => {
    const { sessionId } = await createSession();
    const outcomes = await runInDurableObject(sessionStub(sessionId), async (instance: unknown) => {
      const joiner = instance as { join(): Promise<{ status: string }> };
      let ok = 0;
      for (let i = 0; i < 6000; i++) if ((await joiner.join()).status === "ok") ok++;
      return ok;
    });
    expect(outcomes).toBe(6000);
    // And a person can still join afterwards.
    expect((await call(`/v1/sessions/${sessionId}/audience`, { method: "POST" })).status).toBe(200);
  });

  it("a token of the session votes without any record of the member", async () => {
    const { sessionId } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const tables = await runInDurableObject(sessionStub(sessionId), async (_i: unknown, state: DurableObjectState) =>
      [...state.storage.sql.exec("SELECT name FROM sqlite_master WHERE type='table' AND name='audience'")].length,
    );
    expect(tables).toBe(0);
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
  });

  it("the per-member buckets are bounded, and the session budget still holds when ids are rotated", async () => {
    const { sessionId } = await createSession(["👍"]);
    const result = await runInDurableObject(
      sessionStub(sessionId),
      async (raw: unknown) => {
        const instance = raw as Internals & { vote(id: string, epoch: string, v: string): Promise<string> };
        const epoch = (instance.cached as { epoch: string }).epoch;
        instance.sessionBucket.tokens = 1e9; // lift the session budget for this part: only the bucket map is looked at
        instance.sessionBucket.at = Date.now();
        for (let i = 0; i < 10_500; i++) await instance.vote(`member-${i}`, epoch, "👍");
        const size = instance.buckets.size;
        instance.sessionBucket.tokens = 0; // and now an empty budget
        instance.sessionBucket.at = Date.now() + 500;
        return { size, refused: await instance.vote("someone-new", epoch, "👍") };
      },
    );
    expect(result.size).toBeLessThanOrEqual(10_000);
    expect(result.refused).toBe("tooFast");
  });
});

describe("session codes", () => {
  it("look like XXX-XXX from the alphabet without 0 and O", () => {
    expect(ID_ALPHABET).toHaveLength(34);
    expect(ID_ALPHABET).not.toMatch(/[0O]/);
    expect(CODE_LENGTH).toBe(6);
    for (let i = 0; i < 200; i++) expect(generateSessionId()).toMatch(ID_RE);
  });

  it("every character is equally likely (no modulo bias) and codes do not repeat", () => {
    const n = 20_000;
    const counts = new Map<string, number>();
    const seen = new Set<string>();
    let collisions = 0;
    for (let i = 0; i < n; i++) {
      const id = generateSessionId();
      if (seen.has(id)) collisions++;
      seen.add(id);
      for (const c of id.replace("-", "")) counts.set(c, (counts.get(c) ?? 0) + 1);
    }
    // 20,000 of 1.5e9 codes: about 0.13 repeats are expected (birthday bound), so a handful would mean a broken generator
    expect(collisions).toBeLessThanOrEqual(3);
    const expected = (n * 6) / 34;
    const sigma = Math.sqrt(expected * (1 - 1 / 34));
    for (const c of ID_ALPHABET) expect(Math.abs((counts.get(c) ?? 0) - expected), c).toBeLessThan(5.5 * sigma);
  });

  it("bytes that would bias the pick are thrown away", () => {
    // 238 = 7 * 34 is the first byte refused. A source of refused bytes then good ones: the code uses only the good ones.
    const feed = [255, 254, 238, 239, 0, 1, 2, 3, 4, 5, 6, 7];
    let first = true;
    const code = generateSessionId((n) => {
      if (first) {
        first = false;
        return Uint8Array.from(feed.slice(0, n));
      }
      return Uint8Array.from({ length: n }, (_, i) => i);
    });
    expect(code).toBe("123-456"); // bytes 0..5 -> '1'..'6', after the four refused ones
    expect(code).toMatch(ID_RE);
  });
});

describe("tokens that are valid JSON but not objects", () => {
  it.each(["null", "123", "[]", '"x"', "true"])("a header of `%s` is a 401, not a server error", async (json) => {
    const { sessionId } = await createSession();
    const token = `${b64url(json)}.${b64url(json)}.AAAA`;
    const res = await vote(sessionId, token, "👍");
    expect(res.status).toBe(401);
  });
});

describe("the rate-limit key", () => {
  const key = (ip: string) => clientKey(new Request("https://x.test/", { headers: { "CF-Connecting-IP": ip } }));

  it("is the address for IPv4", () => {
    expect(key("203.0.113.7")).toBe("203.0.113.7");
    expect(key("::ffff:203.0.113.7")).toBe("203.0.113.7");
  });

  it("is the /64 for IPv6, however the address is written", () => {
    const a = key("2001:db8:1:2:aaaa:bbbb:cccc:dddd");
    expect(a).toBe(key("2001:0db8:0001:0002::1"));
    expect(a).toBe(key("2001:DB8:1:2:ffff:ffff:ffff:ffff"));
    expect(a).not.toBe(key("2001:db8:1:3::1"));
    expect(key("::1")).toBe("v6:0:0:0:0");
    expect(key("2001:db8::1")).toBe("v6:2001:db8:0:0");
  });

  it("limits a /64 as one client: failed joins from many of its addresses add up", async () => {
    const prefix = `2001:db8:${Math.floor(Math.random() * 0xffff).toString(16)}:${Math.floor(Math.random() * 0xffff).toString(16)}`;
    let last = 0;
    for (let i = 0; i < 31; i++) {
      last = (await call("/v1/sessions/ZZZ-ZZZ/audience", { method: "POST", headers: { "CF-Connecting-IP": `${prefix}::${i + 1}` } })).status;
    }
    expect(last).toBe(429);
  });
});

describe("a stream does not outlive its token", () => {
  it("is cut when the token it was opened with expires", async () => {
    const { sessionId, token } = await createSession();
    // The same host token, shortened to two seconds: the stream must end by itself.
    const p = jwtPayload(token);
    const short = await signToken({ ...p, exp: Math.floor(Date.now() / 1000) + 2 }, TEST_SECRET);
    const res = await openStream(short);
    expect(res.status).toBe(200);
    const reader = new SseReader(res);
    expect(await reader.next(1000)).toBe(": connected\n\n");
    const ended = await Promise.race([reader.next(5000).then((chunk) => `${chunk}`), new Promise((r) => setTimeout(() => r("open"), 5500))]);
    expect(ended).not.toBe("open"); // a keepalive may arrive first; the stream must close within a few seconds
    expect(await runInDurableObject(sessionStub(sessionId), async (instance: unknown) => (instance as { streamCount(): number }).streamCount())).toBeLessThanOrEqual(1);
  });
});
