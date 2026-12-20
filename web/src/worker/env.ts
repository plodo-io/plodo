export interface RateLimit {
  limit(options: { key: string }): Promise<{ success: boolean }>;
}

export interface Env {
  SESSIONS: DurableObjectNamespace;
  ASSETS: Fetcher;
  RL_CREATE: RateLimit;
  RL_JOIN_MISS: RateLimit;
  RL_STREAM: RateLimit;
  WEB_ORIGIN: string;
  CORS_ORIGINS: string;
  RELEASE_REPO: string;
  TOKEN_LIFETIME_MIN: string;
  KEEPALIVE_SECONDS: string;
  JWT_SECRET: string;
  JWT_SECRET_PREVIOUS?: string;
}
