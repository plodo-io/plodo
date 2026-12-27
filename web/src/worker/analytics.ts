// Server-side usage analytics, sent to PostHog. Sending never delays, changes or fails a response, and without a
// POSTHOG_TOKEN nothing is sent at all.
import { CaptureError, PostHog, type BeforeSendFn, type PostHogOptions } from "posthog-node";
import type { Env } from "./env";

const EU_HOST = "https://eu.i.posthog.com";

/** No person profile, for any event: set as a capture option, which wins over a `$process_person_profile` property. */
const anonymous: BeforeSendFn = (event) => event && { ...event, options: { ...event.options, process_person_profile: false } };

/** undefined without a token. */
export function createClient(env: { POSTHOG_TOKEN?: string; POSTHOG_HOST?: string }, options: Partial<PostHogOptions> = {}): PostHog | undefined {
  if (!env.POSTHOG_TOKEN) return undefined;
  const hooks = [options.beforeSend ?? []].flat();
  const client = new PostHog(env.POSTHOG_TOKEN, {
    captureMaxRetries: 2,
    requestTimeout: 10000,
    ...options,
    // `||`: the library's own default for an empty host is in the US.
    host: env.POSTHOG_HOST || EU_HOST,
    disableGeoip: true,
    preloadFeatureFlags: false,
    sendFeatureFlagEvent: false,
    enableExceptionAutocapture: false,
    beforeSend: [...hooks, anonymous],
  });
  // Only the count: an error's message and cause can carry what was sent or what the server answered.
  client.on("error", (error: unknown) => {
    const lost = error instanceof CaptureError ? error.drops.length + error.retryExhausted.length : 1;
    console.error(`analytics: ${lost} event(s) lost`);
  });
  return client;
}

/** One event from a Worker request, sent after the response. Never throws, never rejects. */
export function sendNow(
  env: Env,
  ctx: ExecutionContext,
  event: { distinctId: string; event: string; properties: Record<string, unknown>; uuid?: string; timestamp?: Date },
): void {
  try {
    const client = createClient(env, { flushAt: 1, flushInterval: 0 });
    if (!client) return;
    client.capture(event);
    ctx.waitUntil(client.shutdown().catch(() => {}));
  } catch {
    // Analytics must not fail a request.
  }
}

const REACTIONS = ["👍", "❤️", "👏", "🎉", "😂", "🤯", "🤔", "👎"];
const bare = (s: string) => s.replaceAll("\uFE0F", "");

/** The reaction as listed, else "other": a custom option can be anything, a name included. */
export function emojiDim(option: string): string {
  return REACTIONS.find((r) => bare(r) === bare(option)) ?? "other";
}
