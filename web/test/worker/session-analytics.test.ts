/** The events of a session, from the requests of a presenter and an audience to what PostHog is sent. */
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { env } from "cloudflare:workers";
import { evictDurableObject, runDurableObjectAlarm, runInDurableObject } from "cloudflare:test";
import { SseReader, call, createSession, endSession, joinSession, openStream, postJson, sessionStub, vote, type Created } from "./helpers";
import { MAX_REACTIONS } from "../../src/worker/session-analytics";
import type { Env } from "../../src/worker/env";
import { fakePostHog, type FakePostHog } from "./fake-posthog";

const vars = env as unknown as Env;
const IP = "203.0.113.77";
const UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
const sleep = (ms: number) => new Promise((ok) => setTimeout(ok, ms));

interface Internals {
  cached: unknown;
  analytics: { client?: unknown; reactions: number; reaction(audienceId: string, option: string): void };
}

beforeEach(() => {
  vars.POSTHOG_TOKEN = "phc_test";
  // Longer than any test: only the end of a session sends, unless a test says otherwise.
  vars.ANALYTICS_FLUSH_MS = 60_000;
});
afterEach(() => {
  vi.restoreAllMocks();
  vars.POSTHOG_TOKEN = "";
  delete vars.ANALYTICS_FLUSH_MS;
});

/** Runs inside the session object. */
const inside = <R>(sessionId: string, fn: (object: Internals, sql: SqlStorage) => R) =>
  runInDurableObject(sessionStub(sessionId), async (object: unknown, state: DurableObjectState) => fn(object as Internals, state.storage.sql));

const tables = (sessionId: string) =>
  inside(sessionId, (_, sql) => [...sql.exec("SELECT name FROM sqlite_master WHERE type = 'table'")].map((r) => r.name as string));

/** The session's id in PostHog. Tests filter by it: sessions of earlier tests may still be sending. */
const analyticsId = (sessionId: string) => inside(sessionId, (_, sql) => sql.exec("SELECT id FROM analytics").one().id as string);

const sent = (posthog: FakePostHog, id: string) => posthog.events().filter((e) => e.distinct_id === id);
const named = (posthog: FakePostHog, id: string, event: string) => sent(posthog, id).filter((e) => e.event === event);
const requests = (posthog: FakePostHog, id: string) => posthog.requests.filter((r) => r.body.includes(id)).length;

/** Waits for the session's last event, and a little longer for one that should not come. */
async function ended(posthog: FakePostHog, id: string) {
  await vi.waitFor(() => expect(named(posthog, id, "session_ended")).not.toHaveLength(0), 5000);
  await sleep(100);
  return sent(posthog, id);
}

/** The object goes and comes back with only what it stored. Its events are sent first: an eviction waits for the send timer. */
async function restart(sessionId: string) {
  await inside(sessionId, (o) => (o.analytics.client as { flush(): Promise<void> }).flush());
  await evictDurableObject(sessionStub(sessionId));
}

async function present(s: Created) {
  const res = await openStream(s.token);
  expect(res.status).toBe(200);
  const reader = new SseReader(res);
  expect(await reader.next()).toBe(": connected\n\n");
  return reader;
}

it("a_session_from_start_to_end", async () => {
  const posthog = fakePostHog();
  const res = await postJson("/v1/sessions", { votingOptions: ["👍", "Анна"] }, { headers: { "X-App-Version": "2.0.0" } });
  const body = (await res.json()) as { sessionId: string; userId: string; accessToken: { token: string } };
  const s: Created = { sessionId: body.sessionId, userId: body.userId, token: body.accessToken.token, body };
  const id = await analyticsId(s.sessionId);
  await present(s);
  const a = await joinSession(s.sessionId);
  const joined = await call(`/v1/sessions/${s.sessionId}/audience?utm_source=mail`, {
    method: "POST",
    headers: { "User-Agent": UA, "Accept-Language": "da-DK", Referer: "https://news.ycombinator.com/" },
  });
  const b = ((await joined.json()) as { accessToken: { token: string } }).accessToken.token;
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  expect((await vote(s.sessionId, b, "Анна")).status).toBe(200);
  expect((await vote(s.sessionId, b, "👍")).status).toBe(200);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);

  const events = await ended(posthog, id);
  expect(events.map((e) => e.event)).toEqual([
    "session_created",
    "session_started",
    "join",
    "join",
    "reaction",
    "reaction",
    "reaction",
    "session_ended",
  ]);
  for (const e of events) expect(e.options).toEqual({ process_person_profile: false });
  // Without what the library adds to every event.
  const own = events.map((e) => Object.fromEntries(Object.entries(e.properties).filter(([k]) => !k.startsWith("$"))));
  const [created, started, joinA, joinB, one, two, three, end] = own;
  expect(created).toEqual({ option_count: 2, emojis: ["👍", "other"], app_version: "2.0.0" });
  expect(started).toEqual({ seconds_since_created: expect.any(Number) });
  expect(joinA).toEqual({ participant: expect.stringMatching(/^[0-9a-f]{16}$/) });
  // No referrer and no campaign: the page load has those.
  expect(joinB).toEqual({
    participant: expect.stringMatching(/^[0-9a-f]{16}$/),
    device: "mobile",
    os: "ios",
    browser: "safari",
    language: "da",
  });
  expect(joinA!.participant).not.toBe(joinB!.participant);
  expect([one, two, three]).toEqual([
    { participant: joinA!.participant, emoji: "👍" },
    { participant: joinB!.participant, emoji: "other" },
    { participant: joinB!.participant, emoji: "👍" },
  ]);
  expect(end).toEqual({ reason: "host", duration_seconds: expect.any(Number), votes_refused: 0, reactions_dropped: 0 });
  expect(posthog.text()).not.toMatch(/анна/i);
});

it("nothing_identifying_is_sent", async () => {
  const posthog = fakePostHog();
  const headers = { "CF-Connecting-IP": IP, "User-Agent": UA };
  const created = await postJson("/v1/sessions", { votingOptions: ["👍", "анна"] }, { headers });
  const s = (await created.json()) as { sessionId: string; userId: string; accessToken: { token: string } };
  const id = await analyticsId(s.sessionId);
  await call("/session-stream", { token: s.accessToken.token, headers });
  const joined = await call(`/v1/sessions/${s.sessionId}/audience`, {
    method: "POST",
    headers: { ...headers, Referer: `https://www.plodo.io/start/${s.sessionId}` },
  });
  const member = (await joined.json()) as { userId: string; accessToken: { token: string } };
  await postJson(`/v1/sessions/${s.sessionId}/votes`, { vote: "анна" }, { token: member.accessToken.token, headers });
  await call(`/v1/sessions/${s.sessionId}`, { method: "DELETE", token: s.accessToken.token, headers });

  const events = await ended(posthog, id);
  expect(events.map((e) => e.event)).toEqual(["session_created", "session_started", "join", "reaction", "session_ended"]);
  const text = posthog.text();
  for (const secret of [s.sessionId, s.userId, member.userId, IP, "iPhone OS 18_1", "анна"]) expect(text, secret).not.toContain(secret);
});

it("ending_twice_sends_one_ended", async () => {
  const posthog = fakePostHog();
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  // Not read, so `terminate` waits and both requests are inside the end at the same time.
  expect((await openStream(s.token)).status).toBe(200);
  const answers = await Promise.all([endSession(s.sessionId, s.token), endSession(s.sessionId, s.token), endSession(s.sessionId, s.token)]);
  expect(answers.map((r) => r.status)).toEqual([200, 200, 200]);
  const events = await ended(posthog, id);
  expect(events.filter((e) => e.event === "session_ended")).toHaveLength(1);
  expect(events.filter((e) => e.event === "presenter_disconnected")).toHaveLength(0);
});

it("a_session_from_before_this_deploy", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await inside(s.sessionId, (_, sql) => void sql.exec("DROP TABLE analytics"));
  await restart(s.sessionId); // the deploy: nothing is left in memory
  const before = sent(posthog, id).length;

  const reader = await present(s);
  const a = await joinSession(s.sessionId);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  expect(await reader.nextEvent()).toBe("event: vote\ndata: 👍\n\n");
  expect(await tables(s.sessionId)).not.toContain("analytics");
  expect(await inside(s.sessionId, (o) => o.analytics.client === undefined)).toBe(true);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);
  expect(await reader.nextEvent()).toBe("event: terminate\ndata:\n\n");
  await sleep(200);
  expect(sent(posthog, id)).toHaveLength(before);
});

it("a_restart_keeps_the_participant_and_the_start", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await (await present(s)).cancel();
  const a = await joinSession(s.sessionId);
  await vote(s.sessionId, a.token, "👍");
  await restart(s.sessionId);

  await present(s);
  await vote(s.sessionId, a.token, "👍");
  await endSession(s.sessionId, s.token);
  const events = await ended(posthog, id);
  expect(events.filter((e) => e.event === "session_started")).toHaveLength(1);
  expect(events.filter((e) => e.event === "session_reconnected")).toHaveLength(1);
  const [before, after] = events.filter((e) => e.event === "reaction");
  expect(after!.properties.participant).toBe(before!.properties.participant);
});

it("votes_spread_over_a_second_do_not_fetch_before_the_interval", async () => {
  vars.ANALYTICS_FLUSH_MS = 3000;
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  const a = await joinSession(s.sessionId);
  for (let i = 0; i < 10; i++) {
    expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
    await sleep(100);
  }
  expect(requests(posthog, id)).toBe(0);
  await vi.waitFor(() => expect(named(posthog, id, "reaction")).toHaveLength(10), 5000);
  expect(requests(posthog, id)).toBe(1);
});

it("a_fast_503_does_not_fetch_per_vote", async () => {
  vars.ANALYTICS_FLUSH_MS = 500;
  const posthog = fakePostHog("503");
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  const members = await Promise.all([1, 2, 3, 4].map(() => joinSession(s.sessionId)));
  const from = Date.now();
  for (let i = 0; i < 60; i++) {
    expect((await vote(s.sessionId, members[i % 4]!.token, "👍")).status).toBe(200);
    await sleep(20);
  }
  const seconds = (Date.now() - from) / 1000;
  await vi.waitFor(() => expect(requests(posthog, id)).toBeGreaterThan(0), 5000);
  // One batch per half second, each tried three times.
  expect(requests(posthog, id)).toBeLessThanOrEqual(3 * (Math.ceil(seconds / 0.5) + 1));
  expect(requests(posthog, id)).toBeLessThan(60);
  await vi.waitFor(() => expect(log).toHaveBeenCalled(), 5000);
  for (const [line, ...rest] of log.mock.calls) {
    expect(line).toMatch(/^analytics: at least \d+ event\(s\) lost$/);
    expect(rest).toEqual([]);
  }
  await endSession(s.sessionId, s.token);
});

it("reactions_are_capped", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await present(s);
  const a = await joinSession(s.sessionId);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  // As if all but two had been recorded.
  await inside(s.sessionId, (o) => {
    expect(o.analytics.reactions).toBe(1);
    o.analytics.reactions = MAX_REACTIONS - 2;
  });
  for (let i = 0; i < 5; i++) expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  await endSession(s.sessionId, s.token);
  const events = await ended(posthog, id);
  expect(MAX_REACTIONS).toBe(20_000);
  expect(events.filter((e) => e.event === "reaction")).toHaveLength(3);
  expect(events.at(-1)!.properties).toMatchObject({ reactions_dropped: 3, votes_refused: 0 });
});

it("refused_votes_are_counted", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await present(s);
  const a = await joinSession(s.sessionId);
  const statuses = (await Promise.all(Array.from({ length: 40 }, () => vote(s.sessionId, a.token, "👍")))).map((r) => r.status);
  expect((await vote(s.sessionId, a.token, "👎")).status).toBe(400); // not an option: neither recorded nor counted
  const refused = statuses.filter((x) => x === 429).length;
  expect(refused).toBeGreaterThan(0);
  await endSession(s.sessionId, s.token);
  const events = await ended(posthog, id);
  expect(events.filter((e) => e.event === "reaction")).toHaveLength(40 - refused);
  expect(events.at(-1)!.properties).toMatchObject({ votes_refused: refused, reactions_dropped: 0 });
});

it("ending_during_a_send_still_sends_ended", async () => {
  vars.ANALYTICS_FLUSH_MS = 50;
  let release!: () => void;
  const posthog = fakePostHog("ok", new Promise<void>((ok) => (release = ok)));
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  await present(s);
  await vi.waitFor(() => expect(requests(posthog, id)).toBe(1), 5000);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);
  expect(requests(posthog, id)).toBe(1); // answered while that request was still open
  expect(named(posthog, id, "session_ended")).toHaveLength(0);
  release();
  const events = await ended(posthog, id);
  expect(events.filter((e) => e.event === "session_ended")).toHaveLength(1);
});

it("a_reconnect_is_one_start", async () => {
  const posthog = fakePostHog();
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  const first = await present(s);
  const second = await present(s);
  await first.cancel();
  await sleep(100);
  await second.cancel();
  // The server sees a closed stream when it next writes to it (a keep-alive each second in tests).
  const open = () => runInDurableObject(sessionStub(s.sessionId), async (o: unknown) => (o as { streamCount(): number }).streamCount());
  await vi.waitFor(async () => expect(await open()).toBe(0), 5000);
  await present(s);
  await endSession(s.sessionId, s.token);
  expect((await ended(posthog, id)).map((e) => e.event)).toEqual([
    "session_created",
    "session_started",
    "session_reconnected", // a second stream beside the first
    "presenter_disconnected", // once: when the last one goes
    "session_reconnected",
    "session_ended",
  ]);
});

it("never_presented_has_no_ended", async () => {
  const posthog = fakePostHog();
  const byHost = await createSession();
  const byAlarm = await createSession();
  const ids = [await analyticsId(byHost.sessionId), await analyticsId(byAlarm.sessionId)];
  await endSession(byHost.sessionId, byHost.token);
  await inside(byAlarm.sessionId, (o, sql) => {
    sql.exec("UPDATE session SET created_at = ?", Date.now() - 1441 * 60_000);
    o.cached = undefined;
  });
  expect(await runDurableObjectAlarm(sessionStub(byAlarm.sessionId))).toBe(true);
  for (const id of ids) await vi.waitFor(() => expect(sent(posthog, id)).not.toHaveLength(0), 5000);
  await sleep(100);
  for (const id of ids) expect(sent(posthog, id).map((e) => e.event)).toEqual(["session_created"]);
});

it("the_hard_limit_ends_as_expired", async () => {
  const posthog = fakePostHog();
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  await present(s);
  await inside(s.sessionId, (o, sql) => {
    sql.exec("UPDATE analytics SET started_at = started_at - 90000");
    sql.exec("UPDATE session SET expires_at = ?", Date.now() + 900);
    o.cached = undefined;
    (o.analytics as { row?: unknown }).row = undefined;
  });
  // Less than a second left: the answer is 404, so nobody joined.
  expect((await call(`/v1/sessions/${s.sessionId}/audience`, { method: "POST" })).status).toBe(404);
  await sleep(1000);
  await runDurableObjectAlarm(sessionStub(s.sessionId));
  const events = await ended(posthog, id);
  expect(events.map((e) => e.event)).toEqual(["session_created", "session_started", "session_ended"]);
  expect(events[2]!.properties.reason).toBe("expired");
  expect(events[2]!.properties.duration_seconds).toBeGreaterThanOrEqual(90);
  expect(events[2]!.properties.duration_seconds).toBeLessThan(100);
});

it("posthog_down_changes_nothing", async () => {
  vars.ANALYTICS_FLUSH_MS = 50;
  const posthog = fakePostHog("hang");
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  const reader = await present(s);
  const a = await joinSession(s.sessionId);
  await vi.waitFor(() => expect(requests(posthog, id)).toBe(1), 5000);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  expect(await reader.nextEvent()).toBe("event: vote\ndata: 👍\n\n");
  const from = Date.now();
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);
  expect(Date.now() - from).toBeLessThan(2000);
  expect(await reader.nextEvent()).toBe("event: terminate\ndata:\n\n");
});

it("unreachable_with_a_full_batch_does_not_fetch_per_vote", async () => {
  const posthog = fakePostHog("unreachable");
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  const a = await joinSession(s.sessionId);
  // More than one batch, at once: straight at the recorder, past the vote limits.
  await inside(s.sessionId, (o) => {
    for (let i = 0; i < 250; i++) o.analytics.reaction(`member-${i}`, "👍");
  });
  for (let i = 0; i < 20; i++) {
    expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
    await sleep(110);
  }
  // Three batches (200, the rest, and the votes that came meanwhile), each tried three times. Later votes wait for the interval.
  expect(requests(posthog, id)).toBeGreaterThan(0);
  expect(requests(posthog, id)).toBeLessThanOrEqual(9);
  expect(log).toHaveBeenCalled();
  await endSession(s.sessionId, s.token);
}, 15_000);

it("an_end_beside_the_alarm_sends_one_ended", async () => {
  const posthog = fakePostHog();
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  // Not read, so whichever comes first is still ending the session when the other arrives.
  expect((await openStream(s.token)).status).toBe(200);
  await inside(s.sessionId, (o, sql) => {
    sql.exec("UPDATE session SET expires_at = ?", Date.now() - 1000);
    o.cached = undefined;
  });
  const [ran, answer] = await Promise.all([runDurableObjectAlarm(sessionStub(s.sessionId)), endSession(s.sessionId, s.token)]);
  expect(ran).toBe(true);
  expect(answer.status).toBe(200);
  expect((await ended(posthog, id)).filter((e) => e.event === "session_ended")).toHaveLength(1);
});

// The library would keep events it could not deliver for want of a connection, and its timer with them.
it("an_ended_session_gives_up_when_posthog_is_unreachable", async () => {
  vars.ANALYTICS_FLUSH_MS = 100;
  const posthog = fakePostHog("unreachable");
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const s = await createSession();
  const id = await analyticsId(s.sessionId);
  await present(s);
  expect((await endSession(s.sessionId, s.token)).status).toBe(200);
  const lost = () => log.mock.calls.reduce((n, [line]) => n + Number(/^analytics: at least (\d+) /.exec(line as string)?.[1] ?? 0), 0);
  await vi.waitFor(() => expect(lost()).toBeGreaterThanOrEqual(3), 10_000);
  const tried = requests(posthog, id);
  expect(tried).toBeGreaterThan(0);
  await sleep(1000);
  expect(requests(posthog, id)).toBe(tried);
}, 20_000);

it("no_token_makes_no_client", async () => {
  vars.POSTHOG_TOKEN = "";
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId); // the row is there, for a token that is set later
  await present(s);
  const a = await joinSession(s.sessionId);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  expect(await inside(s.sessionId, (o) => o.analytics.client === undefined)).toBe(true);
  // A token from here on: the session's later events are recorded.
  vars.POSTHOG_TOKEN = "phc_test";
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(200);
  await endSession(s.sessionId, s.token);
  expect((await ended(posthog, id)).map((e) => e.event)).toEqual(["reaction", "session_ended"]);
});

it("no_row_is_recreated_after_the_end", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await present(s);
  const a = await joinSession(s.sessionId);
  await endSession(s.sessionId, s.token);
  const last = await ended(posthog, id);
  expect(last.at(-1)!.event).toBe("session_ended");

  expect((await call(`/v1/sessions/${s.sessionId}/audience`, { method: "POST" })).status).toBe(404);
  expect((await vote(s.sessionId, a.token, "👍")).status).toBe(401);
  await (await openStream(s.token)).body?.cancel();
  await endSession(s.sessionId, s.token);
  await sleep(200);
  expect(sent(posthog, id)).toHaveLength(last.length);
  const left = await tables(s.sessionId);
  expect(left).not.toContain("analytics");
  expect(left).not.toContain("session");
  expect(await inside(s.sessionId, (o) => o.analytics.client === undefined)).toBe(true);
});

it("a_reused_code_is_a_new_session", async () => {
  const posthog = fakePostHog();
  const s = await createSession(["👍"]);
  const id = await analyticsId(s.sessionId);
  await present(s);
  await endSession(s.sessionId, s.token);
  await ended(posthog, id);
  const args = { sessionId: s.sessionId, hostId: "h", options: ["🎉"], epoch: "e", expiresAt: Date.now() + 60_000 };
  const again = sessionStub(s.sessionId) as unknown as { create(a: typeof args): Promise<string>; end(epoch: string): Promise<string> };
  expect(await again.create(args)).toBe("created");
  const next = await analyticsId(s.sessionId);
  expect(next).not.toBe(id);
  await again.end("e");
  await vi.waitFor(() => expect(sent(posthog, next).map((e) => e.event)).toEqual(["session_created"]), 5000);
});
