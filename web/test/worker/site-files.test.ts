import { describe, it, expect } from "vitest";
import { env } from "cloudflare:workers";
import { createExecutionContext, waitOnExecutionContext } from "cloudflare:test";
import worker, { type Env } from "../../src/worker/index";

/** Stands in for the asset store: it has the page and nothing else. */
const ASSETS = {
  fetch: async (request: Request) =>
    new URL(request.url).pathname === "/"
      ? new Response("<!doctype html>", { headers: { "content-type": "text/html" } })
      : new Response(null, { status: 404 }),
} as unknown as Fetcher;

async function get(path: string): Promise<Response> {
  const ctx = createExecutionContext();
  const res = await worker.fetch(new Request(`https://www.example.test${path}`), { ...(env as unknown as Env), ASSETS }, ctx);
  await waitOnExecutionContext(ctx);
  return res;
}

describe("addresses that are no file of the site", () => {
  // A crawler or an agent asking for a file must not be handed the page with a 200.
  it.each(["/.well-known/ard.json", "/.well-known/security.txt", "/llms-full.txt", "/nothing.json", "/sitemap_index.xml"])(
    "answers %s with a 404",
    async (path) => {
      expect((await get(path)).status).toBe(404);
    },
  );

  it.each(["/", "/start", "/privacy", "/start/ABC-DEF", "/start/ABC-DEF.", "/nope"])("answers %s with the page", async (path) => {
    const res = await get(path);
    expect(res.status).toBe(200);
    expect(res.headers.get("content-type")).toBe("text/html");
  });
});
