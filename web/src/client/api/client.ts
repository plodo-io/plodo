// Same-origin fetch client for the plodo API. Errors are RFC 7807 problem+json documents with a `title`.

export interface AccessToken {
  token: string;
  type: string;
  expires: string;
}
export interface JoinResponse {
  votingOptions: string[];
  userId: string;
  accessToken: AccessToken;
}
export interface Asset {
  path: string;
  releaseDate?: string;
}
export interface LatestDownload {
  version: string;
  windows: Asset;
  /** Apple silicon. */
  macOS: Asset;
}

export class ApiError extends Error {
  readonly status: number;
  /** The problem document's `title`, when the server sent one. */
  readonly title: string | null;
  constructor(status: number, title: string | null) {
    super(title ?? `Request failed with status ${status}`);
    this.name = "ApiError";
    this.status = status;
    this.title = title;
  }
}

/** Without trailing slashes (a loop, not a regular expression: `/\/+$/` backtracks on long runs of slashes). */
function trimSlashes(text: string): string {
  let end = text.length;
  while (end > 0 && text[end - 1] === "/") end--;
  return text.slice(0, end);
}

const APP_VERSION = import.meta.env.VITE_APP_VERSION || "dev";
const DEFAULT_BASE = "/v1";
const REQUEST_TIMEOUT_MS = 10_000;
/** /cfg.json only confirms the default: it must never hold a join up. */
const CONFIG_TIMEOUT_MS = 3_000;
/** A reaction belongs to its moment. */
const VOTE_TIMEOUT_MS = 5_000;

let tokenGetter: () => string | null = () => null;
export function setTokenGetter(fn: () => string | null): void {
  tokenGetter = fn;
}

/**
 * `fetch` and the reading of its answer, given up after `ms` as a "TimeoutError". With a timer of its own: older phones lack
 * `AbortSignal.timeout`, and the race holds where there is no `AbortController` either.
 */
export async function fetchWithin<T>(url: string, init: RequestInit, ms: number, read: (res: Response) => Promise<T>): Promise<T> {
  const controller = typeof AbortController === "function" ? new AbortController() : null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => {
      const error = new Error("The request took too long.");
      error.name = "TimeoutError";
      reject(error);
      controller?.abort();
    }, ms);
  });
  try {
    return await Promise.race([fetch(url, { ...init, signal: controller?.signal }).then(read), late]);
  } finally {
    clearTimeout(timer);
  }
}

let basePromise: Promise<string> | null = null;
/** Base URL from /cfg.json ({"baseURL":"/v1"}), falling back to /v1. Loaded once. */
export function getBaseURL(): Promise<string> {
  basePromise ??= (async () => {
    try {
      const cfg = await fetchWithin("/cfg.json", { headers: { Accept: "application/json" } }, CONFIG_TIMEOUT_MS, async (res) =>
        res.ok ? ((await res.json()) as { baseURL?: unknown }) : {},
      );
      return typeof cfg.baseURL === "string" && cfg.baseURL ? trimSlashes(cfg.baseURL) : DEFAULT_BASE;
    } catch {
      return DEFAULT_BASE;
    }
  })();
  return basePromise;
}
/** For tests. */
export function resetApiConfig(): void {
  basePromise = null;
}

async function request<T>(method: "GET" | "POST", path: string, body?: unknown, timeoutMs = REQUEST_TIMEOUT_MS): Promise<T> {
  const base = await getBaseURL();
  const headers: Record<string, string> = { "X-App-Version": APP_VERSION, Accept: "application/json" };
  const token = tokenGetter();
  if (token) headers.Authorization = `Bearer ${token}`;
  if (body !== undefined) headers["Content-Type"] = "application/json";

  // A request that hangs counts as no answer, so that it can be tried again.
  const init = { method, headers, body: body === undefined ? undefined : JSON.stringify(body) };
  return fetchWithin(`${base}/${path}`, init, timeoutMs, async (res) => {
    if (!res.ok) {
      let title: string | null = null;
      try {
        const problem = (await res.json()) as { title?: unknown };
        if (typeof problem.title === "string" && problem.title) title = problem.title;
      } catch {
        /* not a problem document */
      }
      throw new ApiError(res.status, title);
    }
    const text = await res.text();
    return (text ? JSON.parse(text) : undefined) as T;
  });
}

export const api = {
  joinSession: (sessionId: string) =>
    request<JoinResponse>("POST", `sessions/${encodeURIComponent(sessionId)}/audience`),
  submitVote: (sessionId: string, vote: string) =>
    request<void>("POST", `sessions/${encodeURIComponent(sessionId)}/votes`, { vote }, VOTE_TIMEOUT_MS),
  getLatestDownload: () => request<LatestDownload>("GET", "app/latest"),
};
