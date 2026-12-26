import { describe, it, expect } from "vitest";
import { env } from "cloudflare:workers";
import { createExecutionContext, waitOnExecutionContext } from "cloudflare:test";
import worker, { type Env } from "../../src/worker/index";

/** Stands in for the asset store: the public robots.txt and pages that allow indexing. */
const ASSETS = { fetch: async () => new Response("User-agent: *\nDisallow:\n") } as unknown as Fetcher;

async function get(path: string, vars: Partial<Env>, init?: RequestInit): Promise<Response> {
  const ctx = createExecutionContext();
  const res = await worker.fetch(new Request(`https://qa.example.test${path}`, init), { ...(env as unknown as Env), ASSETS, ...vars }, ctx);
  await waitOnExecutionContext(ctx);
  return res;
}

const QA = { NOINDEX: "true" };
const PATHS = ["/", "/banner.png", "/media/explainer.mp4", "/health", "/v1/nothing", "/js/app.js", "/robots.txt"];

describe("a QA deployment (NOINDEX)", () => {
  it.each(PATHS)("marks %s as not to be indexed", async (path) => {
    expect((await get(path, QA)).headers.get("X-Robots-Tag")).toBe("noindex, nofollow");
  });

  it("marks a CORS preflight too", async () => {
    expect((await get("/v1/sessions", QA, { method: "OPTIONS" })).headers.get("X-Robots-Tag")).toBe("noindex, nofollow");
  });

  it("disallows all robots and names no sitemap", async () => {
    expect(await (await get("/robots.txt", QA)).text()).toBe("User-agent: *\nDisallow: /\n");
  });
});

describe("production", () => {
  it.each(PATHS)("leaves %s indexable", async (path) => {
    expect((await get(path, {})).headers.get("X-Robots-Tag")).toBeNull();
  });

  it("serves the public robots.txt", async () => {
    expect(await (await get("/robots.txt", {})).text()).toBe("User-agent: *\nDisallow:\n");
  });
});
