/**
 * Who may do what: tokens that are almost right, a session code that is reused, and the signing secret that rotates. Each case is
 * one a real client or an attacker can produce; the answer is always 401 (not authenticated) or 403 (wrong role) and never a 500.
 */
import { describe, expect, it } from "vitest";
import { runInDurableObject } from "cloudflare:test";
import {
  OTHER_SECRET,
  SseReader,
  TEST_SECRET,
  call,
  createSession,
  endSession,
  expiredToken,
  joinSession,
  jwtPayload,
  openStream,
  postJson,
  sessionStub,
  signToken,
  vote,
} from "./helpers";

const nowSeconds = () => Math.floor(Date.now() / 1000);

describe("a reused session code does not honour the tokens of the session before it", () => {
  it("old Host and Audience tokens are refused everywhere once the code belongs to another session", async () => {
    const { sessionId, token: oldHost } = await createSession(["👍"]);
    const oldAudience = await joinSession(sessionId);
    // The same code, now another session: what is stored is replaced the way a re-created session would be (only the epoch differs).
    await runInDurableObject(sessionStub(sessionId), async (instance: unknown, state: DurableObjectState) => {
      state.storage.sql.exec("UPDATE session SET epoch = ?", crypto.randomUUID());
      (instance as { cached: unknown }).cached = undefined;
    });
    expect((await vote(sessionId, oldAudience.token, "👍")).status).toBe(401);
    expect((await endSession(sessionId, oldHost)).status).toBe(401);
    // The stream opened with the old host token is told the session is gone, not fed the new session's votes.
    const res = await openStream(oldHost);
    expect(res.status).toBe(200);
    expect(await new SseReader(res).nextEvent()).toBe("event: terminate\ndata:\n\n");
    // A person who joins now gets a token that works.
    const fresh = await joinSession(sessionId);
    expect((await vote(sessionId, fresh.token, "👍")).status).toBe(200);
  });
});

describe("tokens that are almost right are refused", () => {
  const claims = async (role: "Host" | "Audience") => {
    const { sessionId, token } = await createSession(["👍"]);
    const base = jwtPayload(role === "Host" ? token : (await joinSession(sessionId)).token);
    return { sessionId, base };
  };

  it.each([
    ["an algorithm other than HS256 (alg none)", { alg: "none" }],
    ["an algorithm other than HS256 (HS512 label on an HS256 signature)", { alg: "HS512" }],
  ])("%s on the vote route is a 401", async (_name, { alg }) => {
    const { sessionId, base } = await claims("Audience");
    const token = await signToken(base, TEST_SECRET, alg);
    expect((await vote(sessionId, token, "👍")).status).toBe(401);
  });

  it("a token signed with another secret is a 401", async () => {
    const { sessionId, base } = await claims("Audience");
    expect((await vote(sessionId, await signToken(base, OTHER_SECRET), "👍")).status).toBe(401);
  });

  it("a token that is not yet valid (nbf in the future) is a 401", async () => {
    const { sessionId, base } = await claims("Audience");
    const token = await signToken({ ...base, nbf: nowSeconds() + 3600 }, TEST_SECRET);
    expect((await vote(sessionId, token, "👍")).status).toBe(401);
  });

  it("an expired Audience token is a 401", async () => {
    const { sessionId } = await createSession(["👍"]);
    expect((await vote(sessionId, await expiredToken(sessionId, "Audience"), "👍")).status).toBe(401);
  });

  it("a role that is neither Host nor Audience is a 401", async () => {
    const { sessionId, base } = await claims("Audience");
    const token = await signToken({ ...base, role: "Admin" }, TEST_SECRET);
    expect((await vote(sessionId, token, "👍")).status).toBe(401);
    expect((await endSession(sessionId, token)).status).toBe(401);
  });

  it("a token over 4 KB is refused without being parsed", async () => {
    const { sessionId, base } = await claims("Audience");
    const token = await signToken({ ...base, padding: "x".repeat(5000) }, TEST_SECRET);
    expect(token.length).toBeGreaterThan(4096);
    expect((await vote(sessionId, token, "👍")).status).toBe(401);
  });

  it("an Audience token cannot end a session or open its stream (403)", async () => {
    const { sessionId } = await createSession(["👍"]);
    const audience = await joinSession(sessionId);
    expect((await endSession(sessionId, audience.token)).status).toBe(403);
    expect((await openStream(audience.token)).status).toBe(403);
  });

  it("a Host token cannot vote (403)", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    expect((await vote(sessionId, token, "👍")).status).toBe(403);
  });

  it("a token for one session does nothing in another", async () => {
    const a = await createSession(["👍"]);
    const b = await createSession(["👍"]);
    const audienceOfA = await joinSession(a.sessionId);
    expect((await vote(b.sessionId, audienceOfA.token, "👍")).status).toBe(401);
    expect((await endSession(b.sessionId, a.token)).status).toBe(401);
  });

  it("a token in the URL of the stream is not read", async () => {
    const { token } = await createSession(["👍"]);
    const res = await call(`/session-stream?access_token=${encodeURIComponent(token)}`, { headers: { Accept: "text/event-stream" } });
    expect(res.status).toBe(401);
    expect(res.headers.get("www-authenticate")).toBe("Bearer");
  });
});

describe("a slow reader of the stream is cut, and does not take the others with it", () => {
  it("a stream that is never read is aborted once 500 writes are waiting, and the session carries on", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    // Open the stream and never read it: the response body is left alone.
    const stalled = await openStream(token);
    expect(stalled.status).toBe(200);
    const epoch = jwtPayload((await joinSession(sessionId)).token).epoch as string;
    const result = await runInDurableObject(sessionStub(sessionId), async (raw: unknown) => {
      const session = raw as { vote(member: string, epoch: string, vote: string): Promise<string>; streamCount(): number };
      // Votes from many members (so that no limit refuses them) until the unread stream has been dropped, at most a few thousand.
      for (let i = 0; i < 3000 && session.streamCount() > 0; i++) {
        await session.vote(`member-${i}`, epoch, "👍");
        if (i % 200 === 199) await new Promise((r) => setTimeout(r, 5)); // let the writes that can complete complete
      }
      return session.streamCount();
    });
    expect(result, "the unread stream was dropped").toBe(0);
    // A new stream still works and gets its votes.
    const second = new SseReader(await openStream(token));
    expect(await second.next(1000)).toBe(": connected\n\n");
    const a = await joinSession(sessionId);
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
    expect(await second.nextEvent()).toBe("event: vote\ndata: 👍\n\n");
    await second.cancel();
    await stalled.body?.cancel();
  });
});

describe("limits per client", () => {
  const addr = () => `198.18.${Math.floor(Math.random() * 250)}.${Math.floor(Math.random() * 250) + 1}`;

  it("creating sessions is limited to 20 a minute per address (the 21st is 429)", async () => {
    const ip = addr();
    const statuses: number[] = [];
    for (let i = 0; i < 22; i++) statuses.push((await postJson("/v1/sessions", { votingOptions: ["👍"] }, { headers: { "CF-Connecting-IP": ip } })).status);
    expect(statuses.slice(0, 20)).toEqual(Array(20).fill(200));
    expect(statuses.slice(20)).toContain(429);
  });

  it("another address is not affected by that limit", async () => {
    const busy = addr();
    for (let i = 0; i < 22; i++) await postJson("/v1/sessions", { votingOptions: ["👍"] }, { headers: { "CF-Connecting-IP": busy } });
    expect((await postJson("/v1/sessions", { votingOptions: ["👍"] }, { headers: { "CF-Connecting-IP": addr() } })).status).toBe(200);
  });
});
