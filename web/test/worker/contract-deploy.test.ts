/** A deploy restarts session objects and leaves old builds of the site open (docs/web/ARCHITECTURE.md, "Deploying while sessions run"). */
import { env } from "cloudflare:workers";
import { abortAllDurableObjects, createExecutionContext, runDurableObjectAlarm, runInDurableObject, waitOnExecutionContext } from "cloudflare:test";
import { describe, expect, it } from "vitest";
import worker from "../../src/worker/index";
import type { Env } from "../../src/worker/env";
import type { SessionObject } from "../../src/worker/session-object";
import { SessionAnalytics } from "../../src/worker/session-analytics";
import config from "../../wrangler.jsonc?raw";
import { BASE, SseReader, createSession, joinSession, openStream, sessionStub, vote } from "./helpers";

const VOTE = (v: string) => `event: vote\ndata: ${v}\n\n`;

describe("a session when its object is restarted", () => {
  it("keeps its tokens, activation and alarm, and holds votes until the presenter is back", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const audience = await joinSession(sessionId);
    const before = new SseReader(await openStream(token));
    await before.next();
    const alarm = await runInDurableObject(sessionStub(sessionId), (_, state) => state.storage.getAlarm());

    await abortAllDurableObjects();

    // Before any stream: the new instance takes the vote with the old token and holds it.
    expect((await vote(sessionId, audience.token, "👍")).status).toBe(200);
    expect((await joinSession(sessionId)).options).toEqual(["👍"]);
    const after = new SseReader(await openStream(token));
    expect(await after.nextEvent()).toBe(VOTE("👍"));
    expect(await runInDurableObject(sessionStub(sessionId), (_, state) => state.storage.getAlarm())).toBe(alarm);
    expect(await runDurableObjectAlarm(sessionStub(sessionId))).toBe(true);
    // Activated, so the alarm of an unopened session leaves it.
    expect((await vote(sessionId, audience.token, "👍")).status).toBe(200);
    after.cancel();
  });
});

// The statements of the version deployed before this one, as they are there. A newer and an older version share one storage:
// during the deferred update, and after a rollback.
describe("rows of another version", () => {
  it("are read by this one, and this one's rows by the statements of the version before", async () => {
    const stub = sessionStub("OLD-ROW") as DurableObjectStub<SessionObject>;
    await runInDurableObject(stub, (_, state) => {
      state.storage.sql.exec(
        "CREATE TABLE session (id TEXT PRIMARY KEY, host_id TEXT NOT NULL, options_json TEXT NOT NULL, epoch TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, activated INTEGER NOT NULL DEFAULT 0)",
      );
      state.storage.sql.exec(
        "INSERT INTO session (id, host_id, options_json, epoch, created_at, expires_at, activated) VALUES ('OLD-ROW', 'h', '[\"👍\"]', 'e1', ?, ?, 1)",
        Date.now(),
        Date.now() + 60_000,
      );
    });
    await abortAllDurableObjects();
    expect(await (sessionStub("OLD-ROW") as DurableObjectStub<SessionObject>).vote("a", "e1", "👍")).toBe("ok");

    const { sessionId } = await createSession(["👍"]);
    await runInDurableObject(sessionStub(sessionId), (_, state) => {
      const sql = state.storage.sql;
      expect([...sql.exec("SELECT options_json, epoch, created_at, expires_at, activated FROM session LIMIT 1")]).toHaveLength(1);
      expect([...sql.exec("SELECT id, salt, created_at, started_at FROM analytics LIMIT 1")]).toHaveLength(1);
    });
  });
});

describe("the counts for analytics", () => {
  const counts = (sessionId: string) =>
    runInDurableObject(sessionStub(sessionId), (_, state) => [...state.storage.sql.exec("SELECT reactions, dropped, refused FROM analytics_counts")]);

  it("are saved by the keep-alive, not by a vote, and counted on from there after a restart", async () => {
    const { sessionId, token } = await createSession(["👍"]);
    const audience = await joinSession(sessionId);
    const stream = new SseReader(await openStream(token));
    await vote(sessionId, audience.token, "👍");
    await runInDurableObject(sessionStub(sessionId), (_, state) =>
      expect([...state.storage.sql.exec("SELECT name FROM sqlite_master WHERE name = 'analytics_counts'")]).toHaveLength(0),
    );
    // The test keep-alive is one second.
    await new Promise((r) => setTimeout(r, 1500));
    expect(await counts(sessionId)).toEqual([{ reactions: 1, dropped: 0, refused: 0 }]);

    await abortAllDurableObjects();
    await runInDurableObject(sessionStub(sessionId), (_, state) => {
      const again = new SessionAnalytics(state.storage.sql, env as unknown as Env, () => {});
      again.reaction("a", "👍");
      again.saveCounts(true);
    });
    expect(await counts(sessionId)).toEqual([{ reactions: 2, dropped: 0, refused: 0 }]);
    stream.cancel();
  });
});

describe("a file of a build that is not there", () => {
  /** The assets as they are with "not_found_handling": "none". */
  const files: Record<string, string> = { "/": "<!doctype html>the site", "/assets/index-new.js": "js" };
  const ASSETS = {
    fetch: async (r: Request) => {
      const body = files[new URL(r.url).pathname];
      return body === undefined ? new Response(null, { status: 404 }) : new Response(body);
    },
  };
  async function get(path: string) {
    const ctx = createExecutionContext();
    const res = await worker.fetch(new Request(BASE + path), { ...(env as unknown as Env), ASSETS } as unknown as Env, ctx);
    await waitOnExecutionContext(ctx);
    return res;
  }

  it("is a 404 that is not kept, never the page", async () => {
    const res = await get("/assets/index-old.js");
    expect(res.status).toBe(404);
    expect(res.headers.get("cache-control")).toBe("no-store");
    expect(res.headers.get("content-type")).toContain("text/plain");
  });

  it("while a file that is there is served, and an address that is no file is the page", async () => {
    expect(await (await get("/assets/index-new.js")).text()).toBe("js");
    for (const path of ["/start/ABC-DEF", "/no/such/page"]) expect(await (await get(path)).text()).toContain("the site");
  });

  it("and a request with a body to such an address is not an error", async () => {
    const consuming = {
      fetch: async (r: Request) => {
        await r.text();
        return new Response(null, { status: 404 });
      },
    };
    const ctx = createExecutionContext();
    const request = new Request(BASE + "/no/such/page", { method: "POST", body: "x" });
    const res = await worker.fetch(request, { ...(env as unknown as Env), ASSETS: consuming } as unknown as Env, ctx);
    await waitOnExecutionContext(ctx);
    expect(res.status).toBe(404);
  });

  it("and a deploy is deferred for a session that is running", () => {
    expect((config.match(/"code_update_strategy": \{ "mode": "deferred", "max_delay": 43200 \}/g) ?? []).length).toBe(2);
  });

  // Comments are whole lines or follow a value; no string in the file holds "//" after a space.
  const parsed = JSON.parse(config.replace(/(^|\s)\/\/ .*$/gm, "$1")) as Record<string, any>;
  const environments = [parsed, parsed.env.staging];

  // The platform's own fallback would serve the page without asking the Worker.
  it("and the configuration leaves it to the Worker", () => {
    for (const e of environments) expect(e.assets.not_found_handling).toBe("none");
  });

  it("and a deploy is deferred for a session that is running", () => {
    for (const e of environments) {
      expect(e.durable_objects.code_update_strategy).toEqual({ mode: "deferred", max_delay: 43200 });
      // In a binding the field is ignored, with only a warning.
      for (const binding of e.durable_objects.bindings) expect(binding.code_update_strategy).toBeUndefined();
    }
  });
});
