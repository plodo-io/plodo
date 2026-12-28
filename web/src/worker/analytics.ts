// Server-side usage analytics, sent to PostHog. Sending never delays, changes or fails a response, and without a
// POSTHOG_TOKEN nothing is sent at all.
import { CaptureError, PostHog, type BeforeSendFn, type PostHogOptions } from "posthog-node";
import type { Env } from "./env";

const EU_HOST = "https://eu.i.posthog.com";

/** No person profile, for any event: set as a capture option, which wins over a `$process_person_profile` property. */
const anonymous: BeforeSendFn = (event) => event && { ...event, options: { ...event.options, process_person_profile: false } };

/**
 * `fetch`, but a connection that fails or takes longer than `timeoutMs` (the answer's body included) counts as a 503. The library
 * tries a 503 three times and drops the events. Events that met a failed connection it would keep: it sends them again on its timer
 * for ever, and with a full batch waiting at every new event.
 */
const finalFetch =
  (timeoutMs: number): NonNullable<PostHogOptions["fetch"]> =>
  async (url, options) => {
    const late = new AbortController();
    const timer = setTimeout(() => late.abort(), timeoutMs);
    try {
      const signal = options.signal ? AbortSignal.any([options.signal, late.signal]) : late.signal;
      const answer = await globalThis.fetch(url, { ...options, signal } as RequestInit);
      return new Response((await answer.text()) || null, answer);
    } catch {
      return new Response(null, { status: 503 });
    } finally {
      clearTimeout(timer);
    }
  };

/** undefined without a token. */
export function createClient(env: { POSTHOG_TOKEN?: string; POSTHOG_HOST?: string }, options: Partial<PostHogOptions> = {}): PostHog | undefined {
  if (!env.POSTHOG_TOKEN) return undefined;
  const hooks = [options.beforeSend ?? []].flat();
  const requestTimeout = options.requestTimeout ?? 10000;
  const client = new PostHog(env.POSTHOG_TOKEN, {
    captureMaxRetries: 2,
    ...options,
    requestTimeout,
    // Shorter than the library's own timeout, after which it would keep the events.
    fetch: finalFetch(requestTimeout * 0.9),
    // `||`: the library's own default for an empty host is in the US.
    host: env.POSTHOG_HOST || EU_HOST,
    disableGeoip: true,
    preloadFeatureFlags: false,
    sendFeatureFlagEvent: false,
    enableExceptionAutocapture: false,
    beforeSend: [...hooks, anonymous],
  });
  // Only the count: an error's message and cause can carry what was sent or what the server answered. "At least": the library
  // lists no more than 100 of the events it drops itself.
  client.on("error", (error: unknown) => {
    const lost = error instanceof CaptureError ? error.drops.length + error.retryExhausted.length : 1;
    console.error(`analytics: at least ${lost} event(s) lost`);
  });
  return client;
}

type Event = { distinctId: string; event: string; properties: Record<string, unknown>; uuid?: string; timestamp?: Date };

/** The events of a Worker request, sent together after the response. Never throws, never rejects. */
export function sendBatch(env: Env, ctx: ExecutionContext, events: Event[]): void {
  try {
    if (!events.length) return;
    // One request: the batch is full, and so sent, at the last event.
    const client = createClient(env, { flushAt: events.length, flushInterval: 0 });
    if (!client) return;
    for (const event of events) client.capture(event);
    ctx.waitUntil(client.shutdown().catch(() => {}));
  } catch {
    // Analytics must not fail a request.
  }
}

/** One event from a Worker request. */
export function sendNow(env: Env, ctx: ExecutionContext, event: Event): void {
  sendBatch(env, ctx, [event]);
}

const REACTIONS = ["👍", "❤️", "👏", "🎉", "😂", "🤯", "🤔", "👎"];
const bare = (s: string) => s.replaceAll("\uFE0F", "");

/** The reaction as listed, else "other": a custom option can be anything, a name included. */
export function emojiDim(option: string): string {
  return REACTIONS.find((r) => bare(r) === bare(option)) ?? "other";
}
