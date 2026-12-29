import { DurableObject } from "cloudflare:workers";
import type { Env } from "./env";
import type { RequestContext } from "./request-context";
import { SessionAnalytics } from "./session-analytics";

/**
 * One instance per session id: the options, the session's lifetime, the open event streams.
 *
 * The audience is not stored. A token is valid for a vote if it is signed, names this session and carries this session's epoch, so
 * joining costs no storage and no memory, and nobody can fill the session with joins.
 *
 * Lifetime: a session is deleted at its hard limit (SESSION_TTL_DAYS from creation, 30 by default) and, much earlier, if its presenter
 * never opens the stream (UNACTIVATED_MINUTES, 24 hours by default, so a session can be made well before the talk). A presenter does that within seconds of creating the session, so the
 * second rule only removes sessions made by something that never meant to use them.
 */

export type CreateResult = "created" | "exists";
export type JoinResult = { status: "ok"; options: string[]; epoch: string; expiresAt: number } | { status: "notFound" };
export type VoteResult = "ok" | "notMember" | "badOption" | "tooFast";
export type EndResult = "ok" | "wrongEpoch";

const MAX_STREAMS = 100;
// Per-member vote buckets kept at once; the oldest are dropped first. Members that rotate ids to get fresh bursts are still held to
// the session budget below.
const MAX_BUCKETS = 10_000;
const VOTE_BURST = 20;
const VOTE_PER_SECOND = 10;
// One Durable Object has a soft limit of about 1,000 requests a second. Votes above this rate for the whole session are
// refused with 429 (the clients ignore it) so that a very busy session slows down instead of failing.
const SESSION_VOTE_BURST = 1600;
const SESSION_VOTES_PER_SECOND = 800;
// A stream that has this many writes waiting is not being read (a stalled or very slow client): it is cut, so that its queue
// cannot grow without bound. The presenter reconnects and shows "votes may be missing".
const MAX_PENDING_WRITES = 500;
// A stream is cut when the token it was opened with expires. An open stream keeps this object (and its billing) alive, so a presenter
// left running on a forgotten laptop would otherwise cost for as long as the session lives (30 days), not for the token's 60 hours.
// The presenter reconnects, is refused (401) and ends the session on its side.
const MAX_TIMER_MS = 2 ** 31 - 1;
const WRITE_WAIT_MS = 250;
// Votes taken while no presenter stream is attached wait, in memory only, for the next one. A stream that is dead but not yet
// noticed still counts as attached: votes written into it are lost.
// Below MAX_PENDING_WRITES, and a reaction older than this has missed its moment.
const MAX_HELD_VOTES = 200;
const HELD_VOTE_MS = 10_000;

interface Live {
  options: string[];
  epoch: string;
  createdAt: number;
  expiresAt: number;
  activated: boolean;
}

interface Stream {
  writer: WritableStreamDefaultWriter<Uint8Array>;
  pending: number;
  expiry?: ReturnType<typeof setTimeout>;
}

const enc = new TextEncoder();
const VOTE = (text: string) => enc.encode(`event: vote\ndata: ${text}\n\n`);
const TERMINATE = enc.encode("event: terminate\ndata:\n\n");
const KEEPALIVE = enc.encode(": keep-alive\n\n");
// Sent at once on connect: a streaming response may not reach the client (through a dev proxy, or any buffering hop) until
// its first byte, and the client reads "connected" from the response head. Comments are ignored by every SSE parser.
const CONNECTED = enc.encode(": connected\n\n");

const missing = (e: unknown) => /no such (table|column)/i.test(String(e));

export class SessionObject extends DurableObject<Env> {
  private streams = new Map<number, Stream>();
  private nextStream = 0;
  private held: Array<{ at: number; bytes: Uint8Array }> = [];
  private keepalive: ReturnType<typeof setInterval> | null = null;
  private buckets = new Map<string, { tokens: number; at: number }>();
  private sessionBucket = { tokens: SESSION_VOTE_BURST, at: Date.now() };
  private cached: Live | null | undefined;
  private analytics: SessionAnalytics;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.analytics = new SessionAnalytics(ctx.storage.sql, env, (p) => ctx.waitUntil(p));
  }

  private sql() {
    return this.ctx.storage.sql;
  }

  private ensure() {
    this.sql().exec(
      "CREATE TABLE IF NOT EXISTS session (id TEXT PRIMARY KEY, host_id TEXT NOT NULL, options_json TEXT NOT NULL, epoch TEXT NOT NULL, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, activated INTEGER NOT NULL DEFAULT 0)",
    );
    // Sessions made before `activated` existed: add it (they count as not activated only until their own alarm looks at them).
    try {
      this.sql().exec("ALTER TABLE session ADD COLUMN activated INTEGER NOT NULL DEFAULT 1");
    } catch {
      /* the column is there */
    }
  }

  private live(): Live | null {
    if (this.cached !== undefined) return this.cached;
    // A read never creates the tables: a guessed session id would otherwise leave a stored database behind for ever.
    let rows: Array<Record<string, unknown>> = [];
    try {
      rows = [...this.sql().exec("SELECT options_json, epoch, created_at, expires_at, activated FROM session LIMIT 1")];
    } catch (e) {
      // Only a missing table or column says anything about the session. Any other fault is thrown and nothing is remembered: taken
      // for "no session" it would have the next end or alarm delete a live one.
      if (!missing(e)) throw e;
      try {
        // A session stored before `activated` existed.
        rows = [...this.sql().exec("SELECT options_json, epoch, created_at, expires_at, 1 AS activated FROM session LIMIT 1")];
      } catch (again) {
        if (!missing(again)) throw again;
        rows = []; // no table yet: no session
      }
    }
    const r = rows[0];
    this.cached = r
      ? {
          options: JSON.parse(r.options_json as string),
          epoch: r.epoch as string,
          createdAt: r.created_at as number,
          expiresAt: r.expires_at as number,
          activated: Number(r.activated) !== 0,
        }
      : null;
    return this.cached;
  }

  // ---- RPC from the Worker ----

  async create(args: {
    sessionId: string;
    hostId: string;
    options: string[];
    epoch: string;
    expiresAt: number;
    appVersion?: string;
    country?: string;
    install?: string;
  }): Promise<CreateResult> {
    if (this.live()) return "exists";
    this.ensure();
    const now = Date.now();
    this.ctx.storage.transactionSync(() => {
      this.sql().exec(
        "INSERT INTO session (id, host_id, options_json, epoch, created_at, expires_at, activated) VALUES (?, ?, ?, ?, ?, ?, 0)",
        args.sessionId,
        args.hostId,
        JSON.stringify(args.options),
        args.epoch,
        now,
        args.expiresAt,
      );
    });
    await this.ctx.storage.setAlarm(Math.min(now + this.unactivatedMs(), args.expiresAt));
    this.cached = { options: args.options, epoch: args.epoch, createdAt: now, expiresAt: args.expiresAt, activated: false };
    const { options, appVersion, country, install } = args;
    this.analytics.create({ options, appVersion, country, install });
    return "created";
  }

  /** Whether the session exists, with what a new token needs. Nothing is stored. */
  async join(audienceId: string, context: RequestContext): Promise<JoinResult> {
    const s = this.live();
    const left = s ? s.expiresAt - Date.now() : 0;
    if (!s || left <= 0) return { status: "notFound" };
    // With less than a second left the Worker answers 404: nobody joined.
    if (left >= 1000) this.analytics.join(audienceId, context);
    return { status: "ok", options: s.options, epoch: s.epoch, expiresAt: s.expiresAt };
  }

  async vote(audienceId: string, epoch: string, vote: string): Promise<VoteResult> {
    const s = this.live();
    if (!s || s.epoch !== epoch || Date.now() >= s.expiresAt) return "notMember";
    if (!s.options.includes(vote)) return "badOption";
    if (!this.takeVoteToken(audienceId) || !this.takeSessionToken()) {
      this.analytics.refused();
      return "tooFast";
    }
    if (this.streams.size > 0) this.broadcast(VOTE(vote));
    else this.hold(VOTE(vote));
    this.analytics.reaction(audienceId, vote);
    return "ok";
  }

  /** Ends the session: `terminate` is on every open stream before this resolves. */
  async end(epoch: string): Promise<EndResult> {
    const s = this.live();
    if (s && s.epoch !== epoch) return "wrongEpoch";
    await this.terminateAll("host");
    return "ok";
  }

  /** The alarm is set for the first moment something may be due; it deletes what is due and sets the next one. */
  async alarm(): Promise<void> {
    const s = this.live();
    const now = Date.now();
    if (!s) {
      await this.terminateAll("expired");
      return;
    }
    const due = s.activated ? s.expiresAt : Math.min(s.createdAt + this.unactivatedMs(), s.expiresAt);
    if (now >= due) await this.terminateAll("expired");
    else await this.ctx.storage.setAlarm(due);
  }

  private unactivatedMs(): number {
    return Math.max(1, Number(this.env.UNACTIVATED_MINUTES) || 1440) * 60_000;
  }

  /** The presenter's stream is open: from now on only the hard limit ends the session. */
  private async activate(s: Live) {
    if (s.activated) return;
    this.sql().exec("UPDATE session SET activated = 1");
    await this.ctx.storage.setAlarm(s.expiresAt);
    // Only now: a write that failed is tried again by the next stream.
    s.activated = true;
  }

  streamCount(): number {
    return this.streams.size;
  }

  // ---- the stream, by fetch (it returns a streaming Response) ----

  async fetch(request: Request): Promise<Response> {
    const epoch = request.headers.get("x-plodo-epoch") ?? "";
    const headers = {
      "content-type": "text/event-stream; charset=utf-8",
      "cache-control": "no-cache, no-transform",
      "access-control-allow-origin": "*",
    };
    const s = this.live();
    const { readable, writable } = new TransformStream<Uint8Array, Uint8Array>();
    const writer = writable.getWriter();
    // A stream for a session that is gone gets `terminate` and ends, not silence for ever.
    const gone = () => {
      writer.write(TERMINATE).then(() => writer.close()).catch(() => {});
      return new Response(readable, { headers });
    };
    if (!s || s.epoch !== epoch) return gone();
    if (this.streams.size >= MAX_STREAMS) {
      writer.abort().catch(() => {});
      return new Response(null, { status: 503 });
    }
    await this.activate(s);
    if (this.live() !== s) return gone(); // ended while we waited
    const id = this.nextStream++;
    const stream: Stream = { writer, pending: 0 };
    const exp = Number(request.headers.get("x-plodo-exp"));
    if (Number.isFinite(exp) && exp > 0) {
      stream.expiry = setTimeout(() => this.dropStream(id), Math.min(MAX_TIMER_MS, Math.max(0, exp * 1000 - Date.now())));
    }
    this.streams.set(id, stream);
    this.analytics.started();
    this.send(id, stream, CONNECTED);
    this.deliverHeld(id, stream);
    this.startKeepalive();
    const drop = () => this.dropStream(id);
    writer.closed.catch(drop);
    request.signal?.addEventListener("abort", drop);
    return new Response(readable, { headers });
  }

  // ---- internals ----

  private broadcast(bytes: Uint8Array) {
    for (const [id, st] of this.streams) this.send(id, st, bytes);
  }

  private hold(bytes: Uint8Array) {
    this.prune();
    if (this.held.length >= MAX_HELD_VOTES) this.held.shift();
    this.held.push({ at: Date.now(), bytes });
  }

  private prune() {
    const since = Date.now() - HELD_VOTE_MS;
    while (this.held.length > 0 && this.held[0].at < since) this.held.shift();
  }

  /** As one write, so that they do not count against the stream as writes it has not read. */
  private deliverHeld(id: number, st: Stream) {
    this.prune();
    if (this.held.length === 0) return;
    const all = new Uint8Array(this.held.reduce((sum, v) => sum + v.bytes.length, 0));
    let at = 0;
    for (const v of this.held) {
      all.set(v.bytes, at);
      at += v.bytes.length;
    }
    this.held = [];
    this.send(id, st, all);
  }

  /** Writes without waiting, and counts the writes still waiting: a stream that is not read is cut, not buffered for ever. */
  private send(id: number, st: Stream, bytes: Uint8Array) {
    st.pending++;
    st.writer.write(bytes).then(
      () => {
        st.pending--;
      },
      () => this.dropStream(id),
    );
    if (st.pending > MAX_PENDING_WRITES) this.dropStream(id, true);
  }

  private dropStream(id: number, abort = false) {
    const st = this.streams.get(id);
    if (!st) return;
    this.streams.delete(id);
    if (st.expiry) clearTimeout(st.expiry);
    // A close would queue behind the writes that are stuck; an abort ends the stream now.
    (abort ? st.writer.abort() : st.writer.close()).catch(() => {});
    if (this.streams.size === 0) {
      this.stopKeepalive();
      this.analytics.saveCounts(true);
      this.analytics.disconnected();
    }
  }

  private startKeepalive() {
    if (this.keepalive) return;
    const seconds = Math.max(1, Number(this.env.KEEPALIVE_SECONDS) || 20);
    this.keepalive = setInterval(() => {
      this.broadcast(KEEPALIVE);
      this.analytics.saveCounts();
    }, seconds * 1000);
  }

  private stopKeepalive() {
    if (this.keepalive) clearInterval(this.keepalive);
    this.keepalive = null;
  }

  private async terminateAll(reason: "host" | "expired") {
    // Before the first await: a second end or the alarm can get here while this one waits. Nothing here waits for PostHog.
    this.analytics.ended(reason);
    // Also before the first await: from here there is no session, so no vote is taken or held and no stream attached.
    this.cached = null;
    this.held = [];
    const open = [...this.streams.values()];
    for (const st of open) if (st.expiry) clearTimeout(st.expiry);
    this.streams.clear();
    this.stopKeepalive();
    await Promise.all(
      open.map(async (st) => {
        const done = (async () => {
          await st.writer.write(TERMINATE);
          await st.writer.close();
        })().catch(() => {});
        await Promise.race([done, new Promise((r) => setTimeout(r, WRITE_WAIT_MS))]);
      }),
    );
    try {
      await this.ctx.storage.deleteAlarm();
      await this.ctx.storage.deleteAll();
    } catch (e) {
      this.cached = undefined; // still stored: read it again
      throw e;
    }
    this.buckets.clear();
    this.sessionBucket = { tokens: SESSION_VOTE_BURST, at: Date.now() };
  }

  /** Token bucket for the whole session: see SESSION_VOTES_PER_SECOND. */
  private takeSessionToken(): boolean {
    const now = Date.now();
    const b = this.sessionBucket;
    b.tokens = Math.min(SESSION_VOTE_BURST, b.tokens + ((now - b.at) / 1000) * SESSION_VOTES_PER_SECOND);
    b.at = now;
    if (b.tokens < 1) return false;
    b.tokens -= 1;
    return true;
  }

  /** Token bucket per audience member: 10 votes a second, bursts of 20. */
  private takeVoteToken(audienceId: string): boolean {
    const now = Date.now();
    const b = this.buckets.get(audienceId) ?? { tokens: VOTE_BURST, at: now };
    b.tokens = Math.min(VOTE_BURST, b.tokens + ((now - b.at) / 1000) * VOTE_PER_SECOND);
    b.at = now;
    const ok = b.tokens >= 1;
    if (ok) b.tokens -= 1;
    // Re-insert so that the map stays in order of last use; past the limit the member idle longest is forgotten.
    this.buckets.delete(audienceId);
    this.buckets.set(audienceId, b);
    if (this.buckets.size > MAX_BUCKETS) this.buckets.delete(this.buckets.keys().next().value as string);
    return ok;
  }
}
