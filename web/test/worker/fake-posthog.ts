// A stand-in for PostHog: a spy on `fetch` that keeps what posthog-node posts (gzip, to /i/v1/analytics/events) decompressed
// and parsed. Any other request to posthog.com is recorded and answered 404; everything else goes to the real fetch.
// The library posts later: await `settled()` or `client.shutdown()` before a test ends, or the real fetch is back and the
// fake misses the event (vitest.config.ts refuses posthog.com, so it still does not leave the machine).
// Call `vi.restoreAllMocks()` after each test.
import { vi } from "vitest";

/** ok: every event accepted. 503: unavailable. hang: never answers, until it is aborted. unreachable: the connection fails. */
export type Reply = "ok" | "503" | "hang" | "unreachable";

export interface SentEvent {
  event: string;
  uuid: string;
  distinct_id: string;
  timestamp: string;
  /** Capture options: `$process_person_profile` and `$cookieless_mode` arrive here, without the `$`. */
  options: Record<string, unknown>;
  properties: Record<string, unknown>;
}

export interface FakePostHog {
  /** The requests made, retries included. One that is not a capture has an empty body. */
  requests: { url: string; body: string }[];
  /** The events of all requests, in order (a retried event appears once per attempt). */
  events(): SentEvent[];
  /** Every body, decompressed: search this in a leak test, never the bytes on the wire. */
  text(): string;
}

async function decode(body: unknown, encoding: string | undefined): Promise<string> {
  if (encoding === undefined) return new Response(body as BodyInit).text();
  if (encoding !== "gzip") throw new Error(`fake PostHog cannot read Content-Encoding ${encoding}`);
  return new Response(new Response(body as BodyInit).body!.pipeThrough(new DecompressionStream("gzip"))).text();
}

/** With `hold`, a request is recorded at once and answered when that promise resolves. */
export function fakePostHog(reply: Reply = "ok", hold?: Promise<void>): FakePostHog {
  const realFetch = globalThis.fetch.bind(globalThis);
  const requests: FakePostHog["requests"] = [];
  vi.spyOn(globalThis, "fetch").mockImplementation(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = input instanceof Request ? input.url : String(input);
    if (!url.endsWith("/i/v1/analytics/events")) {
      if (!/(^|\.)posthog\.com$/.test(new URL(url, "http://local.test").hostname)) return realFetch(input, init);
      requests.push({ url, body: "" });
      return new Response("not faked", { status: 404 });
    }
    const headers = new Headers(init?.headers);
    const body = await decode(init?.body, headers.get("content-encoding") ?? undefined);
    requests.push({ url, body });
    await hold;
    if (reply === "unreachable") throw new TypeError("connection refused");
    if (reply === "hang") {
      return new Promise<Response>((_, fail) => {
        const abort = () => fail(new DOMException("aborted", "AbortError"));
        if (init?.signal?.aborted) abort();
        else init?.signal?.addEventListener("abort", abort);
      });
    }
    if (reply === "503") return new Response("unavailable", { status: 503 });
    const batch = (JSON.parse(body) as { batch: SentEvent[] }).batch;
    return Response.json({ results: Object.fromEntries(batch.map((e) => [e.uuid, { result: "ok" }])) });
  });
  return {
    requests,
    events: () => requests.flatMap((r) => (r.body ? (JSON.parse(r.body) as { batch: SentEvent[] }).batch : [])),
    text: () => requests.map((r) => r.body).join("\n"),
  };
}

/** An ExecutionContext that keeps what `waitUntil` is given; `settled()` rejects if any of it rejects. */
export function fakeContext() {
  const pending: Promise<unknown>[] = [];
  const ctx = {
    waitUntil: (p: Promise<unknown>) => void pending.push(p),
    passThroughOnException: () => {},
  } as unknown as ExecutionContext;
  return { ctx, pending, settled: () => Promise.all(pending) };
}
