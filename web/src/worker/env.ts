export interface RateLimit {
  limit(options: { key: string }): Promise<{ success: boolean }>;
}

export interface Env {
  SESSIONS: DurableObjectNamespace;
  ASSETS: Fetcher;
  RL_CREATE: RateLimit;
  RL_JOIN: RateLimit;
  /** Per audience member, before the session object is asked: a flood with one token stops here. */
  RL_VOTE: RateLimit;
  RL_JOIN_MISS: RateLimit;
  RL_STREAM: RateLimit;
  RL_EVENTS: RateLimit;
  WEB_ORIGIN: string;
  CORS_ORIGINS: string;
  RELEASE_REPO: string;
  TOKEN_LIFETIME_MIN: string;
  KEEPALIVE_SECONDS: string;
  /** Hard lifetime of a session, from its creation (default 30). */
  SESSION_TTL_DAYS?: string;
  /** A session whose presenter has not opened the stream within this many minutes is deleted (default 15). */
  UNACTIVATED_MINUTES?: string;
  /** Set in QA only: every response says not to index it, and robots.txt disallows everything. */
  NOINDEX?: string;
  /** The PostHog project token. Without it no usage analytics is sent. */
  POSTHOG_TOKEN?: string;
  /** Default https://eu.i.posthog.com. */
  POSTHOG_HOST?: string;
  /** Set in tests only: how long a session keeps its events before it sends them (default 10 seconds). */
  ANALYTICS_FLUSH_MS?: number;
  JWT_SECRET: string;
  JWT_SECRET_PREVIOUS?: string;
}
