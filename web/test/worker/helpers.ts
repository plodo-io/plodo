import { env, exports } from "cloudflare:workers";
import { expect } from "vitest";

export const BASE = "https://api.example.test";
const ID_RE = /^[1-9A-NP-Z]{3}-[1-9A-NP-Z]{3}$/;

const rand = () => Math.floor(Math.random() * 255);

export type Json = Record<string, any>;

/** One request to the Worker, over HTTP, as a client would send it. */
export function call(path: string, init: RequestInit & { token?: string } = {}): Promise<Response> {
  const { token, ...rest } = init;
  const headers = new Headers(rest.headers);
  // Every request comes from its own address, so the per-address rate limits only meet the tests that ask for them.
  if (!headers.has("CF-Connecting-IP")) headers.set("CF-Connecting-IP", `10.${rand()}.${rand()}.${rand()}`);
  if (token !== undefined) headers.set("Authorization", `Bearer ${token}`);
  return exports.default.fetch(new Request(BASE + path, { ...rest, headers }));
}

export function postJson(path: string, body: unknown, init: RequestInit & { token?: string } = {}) {
  const headers = new Headers(init.headers);
  headers.set("Content-Type", "application/json");
  return call(path, { ...init, method: "POST", headers, body: JSON.stringify(body) });
}

export interface Created {
  sessionId: string;
  userId: string;
  token: string;
  body: Json;
}

export async function createSession(options: string[] = ["👍", "❤️"]): Promise<Created> {
  const res = await postJson("/v1/sessions", { votingOptions: options });
  expect(res.status).toBe(200);
  const body = (await res.json()) as Json;
  expect(body.sessionId).toMatch(ID_RE);
  return { sessionId: body.sessionId, userId: body.userId, token: body.accessToken.token, body };
}

export interface Joined {
  userId: string;
  token: string;
  options: string[];
  body: Json;
}

export async function joinSession(sessionId: string): Promise<Joined> {
  const res = await call(`/v1/sessions/${sessionId}/audience`, { method: "POST" });
  expect(res.status).toBe(200);
  const body = (await res.json()) as Json;
  return { userId: body.userId, token: body.accessToken.token, options: body.votingOptions, body };
}

export function vote(sessionId: string, token: string, v: string) {
  return postJson(`/v1/sessions/${sessionId}/votes`, { vote: v }, { token });
}

export function endSession(sessionId: string, token: string) {
  return call(`/v1/sessions/${sessionId}`, { method: "DELETE", token });
}

/** The payload of a JWT, decoded without checking the signature. */
export function jwtPayload(token: string): Json {
  const b64 = token.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
  return JSON.parse(atob(b64 + "=".repeat((4 - (b64.length % 4)) % 4)));
}

export function jwtHeader(token: string): Json {
  const b64 = token.split(".")[0].replace(/-/g, "+").replace(/_/g, "/");
  return JSON.parse(atob(b64 + "=".repeat((4 - (b64.length % 4)) % 4)));
}

function b64url(bytes: ArrayBuffer | string): string {
  const raw = typeof bytes === "string" ? new TextEncoder().encode(bytes) : new Uint8Array(bytes);
  let s = "";
  for (const b of raw) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** A token signed by the test, for tokens the server would not issue (expired, other key, other claims). */
export async function signToken(claims: Json, secretB64: string, alg = "HS256"): Promise<string> {
  const key = await crypto.subtle.importKey(
    "raw",
    Uint8Array.from(atob(secretB64), (c) => c.charCodeAt(0)),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const head = b64url(JSON.stringify({ alg, typ: "JWT" }));
  const body = b64url(JSON.stringify(claims));
  const sig = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${head}.${body}`));
  return `${head}.${body}.${b64url(sig)}`;
}

/** The secret of vitest.config.ts. */
export const TEST_SECRET = "dGVzdC1zZWNyZXQtMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NQ==";
export const OTHER_SECRET = "b3RoZXItc2VjcmV0LTAxMjM0NTY3ODlhYmNkZWYwMTIzNDU=";

export function expiredToken(sessionId: string, role: "Host" | "Audience", secret = TEST_SECRET) {
  const now = Math.floor(Date.now() / 1000);
  return signToken(
    { session_id: sessionId, audience_id: crypto.randomUUID(), role, iat: now - 7200, nbf: now - 7200, exp: now - 3600 },
    secret,
  );
}

export async function problem(res: Response): Promise<Json> {
  expect(res.headers.get("content-type")).toContain("application/problem+json");
  return (await res.json()) as Json;
}

/** Reads server-sent events from a response body: frames as raw text blocks, comments included. */
export class SseReader {
  private reader: ReadableStreamDefaultReader<Uint8Array>;
  private buf = "";
  private dec = new TextDecoder();
  closed = false;

  constructor(public res: Response) {
    this.reader = res.body!.getReader();
  }

  /** The next block (up to a blank line), or null when the stream ends or `ms` pass. */
  async next(ms = 3000): Promise<string | null> {
    const deadline = Date.now() + ms;
    for (;;) {
      const i = this.buf.indexOf("\n\n");
      if (i >= 0) {
        const block = this.buf.slice(0, i + 2);
        this.buf = this.buf.slice(i + 2);
        return block;
      }
      const left = deadline - Date.now();
      if (left <= 0) return null;
      const r = await Promise.race([
        this.reader.read(),
        new Promise<"timeout">((ok) => setTimeout(() => ok("timeout"), left)),
      ]);
      if (r === "timeout") return null;
      if (r.done) {
        this.closed = true;
        return null;
      }
      this.buf += this.dec.decode(r.value, { stream: true });
    }
  }

  /** The next block that is not a comment. */
  async nextEvent(ms = 3000): Promise<string | null> {
    const deadline = Date.now() + ms;
    for (;;) {
      const b = await this.next(Math.max(1, deadline - Date.now()));
      if (b === null) return null;
      if (!b.startsWith(":")) return b;
    }
  }

  cancel() {
    return this.reader.cancel().catch(() => {});
  }
}

export function openStream(token: string, via: "header" | "query" = "header") {
  return via === "header"
    ? call("/session-stream", { token, headers: { Accept: "text/event-stream" } })
    : call(`/session-stream?access_token=${encodeURIComponent(token)}`, { headers: { Accept: "text/event-stream" } });
}

/** The Durable Object stub of a session, for the tests that look inside (storage, alarm, stream count). */
export function sessionStub(sessionId: string): DurableObjectStub {
  const ns = (env as unknown as { SESSIONS: DurableObjectNamespace }).SESSIONS;
  return ns.get(ns.idFromName(sessionId)) as DurableObjectStub;
}
