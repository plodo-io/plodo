// plodo-collector: a Worker with a cron trigger and nothing else. Once a night it sends GitHub's download totals and
// Cloudflare's daily figures, both about no one, to PostHog. Config: collector/wrangler.json.
import { downloads } from "./downloads";
import { metrics } from "./metrics";

export interface CollectorEnv {
  POSTHOG_TOKEN?: string;
  /** Default https://eu.i.posthog.com. */
  POSTHOG_HOST?: string;
  RELEASE_REPO: string;
  /** How many completed days of Cloudflare figures a run sends: a whole number above 0 (default 3). */
  DAYS?: string;
  GITHUB_TOKEN?: string;
  ANALYTICS_SQL: { query<T>(q: { query: string; params?: Record<string, string> }): Promise<{ data: T[] }> };
}

/** One figure of one day. `dims` tell it apart from the day's other figures; the number itself is not among them. */
export interface Point {
  day: string;
  event: string;
  dims: string[];
  properties: Record<string, unknown>;
}

/** What a job could read, and what it could not: the points are sent either way. */
export interface Result {
  points: Point[];
  failures: Error[];
}

/** The same figure has the same id every time it is sent, so PostHog counts it once. */
async function uuid({ day, event, dims }: Point): Promise<string> {
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode([day, event, ...dims].join("|")));
  const hex = [...new Uint8Array(hash, 0, 16)].map((b) => b.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

// A plain fetch, not posthog-node: the library reports a refused send to an event listener, not to its caller.
async function send(env: CollectorEnv, points: Point[]): Promise<void> {
  if (points.length === 0) return;
  const batch = await Promise.all(
    points.map(async (p) => ({
      event: p.event,
      uuid: await uuid(p),
      distinct_id: "collector",
      timestamp: `${p.day}T12:00:00.000Z`,
      // No person profile, and no location of the Worker.
      properties: { ...p.properties, $process_person_profile: false, $geoip_disable: true },
    })),
  );
  const answer = await fetch(`${env.POSTHOG_HOST || "https://eu.i.posthog.com"}/batch/`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ api_key: env.POSTHOG_TOKEN, batch }),
  });
  if (!answer.ok) throw new Error(`PostHog answered ${answer.status}`);
  // Over the project's quota PostHog drops the events and still answers 200, with e.g. {"quota_limited": ["events"]}.
  const { quota_limited: limited } = ((await answer.json().catch(() => null)) ?? {}) as { quota_limited?: unknown };
  if (Array.isArray(limited) ? limited.length : limited) throw new Error(`PostHog dropped the events, over quota: ${String(limited)}`);
}

/** Sends what the job got, and returns everything that went wrong. */
async function run(env: CollectorEnv, job: Promise<Result>): Promise<Error[]> {
  try {
    const { points, failures } = await job;
    await send(env, points).catch((error: Error) => failures.push(error));
    return failures;
  } catch (error) {
    return [error as Error];
  }
}

export default {
  async scheduled(controller: Pick<ScheduledController, "scheduledTime">, env: CollectorEnv): Promise<void> {
    if (!env.POSTHOG_TOKEN) return;
    const now = controller.scheduledTime;
    const failures = (await Promise.all([run(env, downloads(env, now)), run(env, metrics(env, now))])).flat();
    for (const failure of failures) console.error(`collector: ${failure.message}`);
    // Rethrown so that the run shows as failed.
    if (failures.length === 1) throw failures[0];
    if (failures.length) throw new AggregateError(failures, failures.map((f) => f.message).join("; "));
  },
};
