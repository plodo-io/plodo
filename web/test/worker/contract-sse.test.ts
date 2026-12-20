/**
 * Black-box contract of the server-sent-event stream (plan section 7.1, mirror of contract_sse.rs). Frame bytes are the
 * ones of `plodo-mock`'s `StreamEvent::to_bytes` and of the .NET server: `event:` / `data:` lines, no `id:`, no `retry:`.
 */
import { runInDurableObject, runDurableObjectAlarm } from "cloudflare:test";
import { describe, expect, it } from "vitest";
import {
  SseReader,
  call,
  createSession,
  endSession,
  joinSession,
  openStream,
  sessionStub,
  vote,
} from "./helpers";
import fixture from "../fixtures/session-stream.sse?raw";

/** Opens a stream and reads the comment the server sends at once on connect. */
async function open(token: string, via: "header" | "query" = "header") {
  const res = await openStream(token, via);
  expect(res.status).toBe(200);
  const reader = new SseReader(res);
  expect(await reader.next(2000)).toBe(": connected\n\n");
  return reader;
}

describe("authentication of the stream", () => {
  it("accepts the host token in the Authorization header", async () => {
    const { token } = await createSession();
    const res = await openStream(token, "header");
    expect(res.status).toBe(200);
    expect(res.headers.get("content-type")).toContain("text/event-stream");
    await new SseReader(res).cancel();
  });

  it("accepts the token in the query string (I1: the Electron presenter sends it there)", async () => {
    const { token } = await createSession();
    const res = await openStream(token, "query");
    expect(res.status).toBe(200);
    await new SseReader(res).cancel();
  });

  it("answers 401 without a token, and with a bad one", async () => {
    expect((await call("/session-stream")).status).toBe(401);
    expect((await openStream("garbage")).status).toBe(401);
    expect((await openStream("garbage", "query")).status).toBe(401);
  });

  // I-hardening: the .NET API let any role in. Audience tokens are given to anyone who types a session code, and 100 streams
  // fill a session, so one of them could lock the presenter out. Only the Host opens the stream.
  it("refuses an Audience token with 403 (only the presenter reads the stream)", async () => {
    const { sessionId } = await createSession();
    const a = await joinSession(sessionId);
    const res = await openStream(a.token);
    expect(res.status).toBe(403);
    await res.body?.cancel();
  });
});

describe("votes", () => {
  it("arrive as `event: vote` / `data: <emoji>` on the host stream, variation selector intact", async () => {
    const { sessionId, token } = await createSession(["👍", "❤️"]);
    const a = await joinSession(sessionId);
    const host = await open(token);
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
    expect((await vote(sessionId, a.token, "❤️")).status).toBe(200);
    expect(await host.nextEvent()).toBe("event: vote\ndata: 👍\n\n");
    expect(await host.nextEvent()).toBe("event: vote\ndata: ❤️\n\n");
    await host.cancel();
  });

  it("arrive in order, ten of them", async () => {
    const { sessionId, token } = await createSession(["👍", "❤️"]);
    const a = await joinSession(sessionId);
    const host = await open(token);
    const sent: string[] = [];
    for (let i = 0; i < 10; i++) {
      const v = i % 3 === 0 ? "❤️" : "👍";
      sent.push(`event: vote\ndata: ${v}\n\n`);
      expect((await vote(sessionId, a.token, v)).status).toBe(200);
      if (i % 5 === 4) await new Promise((r) => setTimeout(r, 120)); // stay under the per-token vote limit
    }
    const got: string[] = [];
    for (let i = 0; i < 10; i++) got.push((await host.nextEvent())!);
    expect(got).toEqual(sent);
    await host.cancel();
  });

  it("have the framing of the recorded fixture (the Rust client's fixture file)", () => {
    const blocks = fixture.split("\n\n").filter((b) => b.trim() && !b.startsWith(":"));
    expect(blocks.length).toBeGreaterThan(0);
    for (const b of blocks) expect(b + "\n\n").toMatch(/^event: (vote|terminate)\ndata:.*\n\n$/s);
    expect(blocks.at(-1) + "\n\n").toBe("event: terminate\ndata:\n\n");
  });
});

describe("terminate", () => {
  it("DELETE writes `event: terminate` to the open stream before its own response resolves, and the stream ends", async () => {
    const { sessionId, token } = await createSession();
    const host = await open(token);
    const first = host.nextEvent(); // armed before the delete
    const deleting = endSession(sessionId, token);
    const frame = await first;
    expect(frame).toBe("event: terminate\ndata:\n\n");
    expect((await deleting).status).toBe(200);
    expect(await host.next(1500)).toBeNull();
    expect(host.closed).toBe(true);
  });

  it("a stream for an ended session answers 200, terminates at once and closes (I8)", async () => {
    const { sessionId, token } = await createSession();
    await endSession(sessionId, token);
    const res = await openStream(token);
    expect(res.status).toBe(200);
    const s = new SseReader(res);
    expect(await s.nextEvent()).toBe("event: terminate\ndata:\n\n");
    expect(await s.next(1500)).toBeNull();
    expect(s.closed).toBe(true);
  });
});

describe("keepalive", () => {
  it("sends a comment line within the interval (1 s in the test) and does not disturb the next vote", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const host = await open(token);
    const first = await host.next(2500);
    expect(first).toBe(": keep-alive\n\n");
    expect((await vote(sessionId, a.token, "👍")).status).toBe(200);
    expect(await host.nextEvent()).toBe("event: vote\ndata: 👍\n\n");
    await host.cancel();
  });
});

describe("framing and headers", () => {
  it("never sends `id:` or `retry:`, and sets the documented headers", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const a = await joinSession(sessionId);
    const res = await openStream(token);
    expect(res.headers.get("content-type")).toContain("text/event-stream");
    expect(res.headers.get("cache-control")).toBe("no-cache, no-transform");
    expect(res.headers.get("access-control-allow-origin")).toBe("*");
    expect(res.headers.get("access-control-allow-credentials")).toBeNull();
    const s = new SseReader(res);
    await vote(sessionId, a.token, "👍");
    let seen = "";
    for (let i = 0; i < 2; i++) seen += (await s.next(2500)) ?? "";
    expect(seen).not.toMatch(/^(id|retry):/m);
    await s.cancel();
  });
});

describe("limits", () => {
  it("answers 503 to the 101st stream of one session", async () => {
    const { sessionId, token } = await createSession();
    const open100: SseReader[] = [];
    for (let i = 0; i < 100; i++) open100.push(new SseReader(await openStream(token)));
    const extra = await openStream(token);
    expect(extra.status).toBe(503);
    await extra.body?.cancel();
    await Promise.all(open100.map((s) => s.cancel()));
  });
});

describe("expiry alarm (I5)", () => {
  it("at the hard limit: terminates open streams, empties storage and clears the alarm", async () => {
    const { sessionId, token } = await createSession();
    const host = await open(token);
    const stub = sessionStub(sessionId);
    const hadAlarm = await runInDurableObject(stub, async (_i: unknown, state: DurableObjectState) => (await state.storage.getAlarm()) !== null);
    expect(hadAlarm).toBe(true);
    // Move the end of the session into the past: the alarm that fires now finds it due.
    await runInDurableObject(stub, async (instance: unknown, state: DurableObjectState) => {
      state.storage.sql.exec("UPDATE session SET expires_at = ?", Date.now() - 1);
      (instance as { cached: unknown }).cached = undefined;
    });
    const first = host.nextEvent();
    expect(await runDurableObjectAlarm(stub)).toBe(true);
    expect(await first).toBe("event: terminate\ndata:\n\n");
    const after = await runInDurableObject(stub, async (_i: unknown, state: DurableObjectState) => ({
      alarm: await state.storage.getAlarm(),
      rows: [...state.storage.sql.exec("SELECT name FROM sqlite_master WHERE type='table' AND name='session'")].length
        ? [...state.storage.sql.exec("SELECT * FROM session")].length
        : 0,
    }));
    expect(after.alarm).toBeNull();
    expect(after.rows).toBe(0);
  });
});

describe("disconnects (8)", () => {
  it("drops a stream the client cancelled, and a later End does not hang", async () => {
    const { sessionId, token } = await createSession();
    const gone = await open(token);
    const stay = await open(token);
    await gone.cancel();
    await new Promise((r) => setTimeout(r, 2500)); // past the next keepalive write (1 s in the test)
    const stub = sessionStub(sessionId);
    const count = await runInDurableObject<DurableObject, number>(stub, (instance) => (instance as unknown as { streamCount(): number }).streamCount());
    expect(count).toBe(1);
    const t0 = Date.now();
    expect((await endSession(sessionId, token)).status).toBe(200);
    expect(Date.now() - t0).toBeLessThan(1500);
    expect(await stay.nextEvent()).toBe("event: terminate\ndata:\n\n");
  });
});
