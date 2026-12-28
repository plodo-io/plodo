// The events of one session, for usage analytics (docs/superpowers/specs/2026-12-28-usage-events.md). Owned by the session
// object, which calls it after the fact: nothing here throws, waits or changes what the session does.
import { createHash, randomUUID } from "node:crypto";
import type { PostHog } from "posthog-node";
import { createClient, emojiDim } from "./analytics";
import type { Env } from "./env";
import type { RequestContext } from "./request-context";

/** Reactions recorded per session; the rest are only counted. */
export const MAX_REACTIONS = 20_000;

interface Row {
  /** The session's distinct id in PostHog: random, not the session code. */
  id: string;
  /** Makes participant numbers; deleted with the session, so that they cannot be traced back to an audience id. */
  salt: string;
  createdAt: number;
  startedAt: number | null;
  /** The presenter's install ID, if they share usage data. Rows from before this column have none. */
  install?: string;
}

const secondsSince = (at: number) => Math.round((Date.now() - at) / 1000);

export class SessionAnalytics {
  private client: PostHog | undefined;
  /** null: a session from before this table existed. Nothing is recorded for it. */
  private row: Row | null | undefined;
  private isEnded = false;
  // In memory only (a vote writes nothing): they start again if the object is restarted during a session.
  private reactions = 0;
  private reactionsDropped = 0;
  private votesRefused = 0;

  constructor(
    private sql: SqlStorage,
    private env: Env,
    private waitUntil: (p: Promise<unknown>) => void,
  ) {}

  create(p: { options: string[]; appVersion?: string; country?: string; install?: string }): void {
    this.safely(() => {
      // The same object serves a code that is given out again.
      this.isEnded = false;
      this.row = undefined;
      this.reactions = this.reactionsDropped = this.votesRefused = 0;
      this.sql.exec("CREATE TABLE IF NOT EXISTS analytics (id TEXT, salt TEXT, created_at INTEGER, started_at INTEGER, install TEXT)");
      this.sql.exec(
        "INSERT INTO analytics (id, salt, created_at, install) VALUES (?, ?, ?, ?)",
        randomUUID(),
        randomUUID(),
        Date.now(),
        p.install ?? null,
      );
      this.capture("session_created", {
        option_count: p.options.length,
        emojis: [...new Set(p.options.map(emojiDim))],
        app_version: p.appVersion,
        country: p.country,
        install: p.install,
      });
    });
  }

  /** The presenter switched sharing off: no later event carries the ID. A failed write throws, so that nobody is told it is gone. */
  forgetInstall(): void {
    // Asked of storage and not of live(), which takes a failed read, or an end that got halfway, for "nothing there".
    const column = [...this.sql.exec("SELECT 1 FROM pragma_table_info('analytics') WHERE name = 'install'")];
    if (column.length) this.sql.exec("UPDATE analytics SET install = NULL");
    if (this.row) this.row.install = undefined;
  }

  /** The presenter's stream is open. */
  started(): void {
    this.safely(() => {
      const row = this.live();
      if (!row) return;
      if (row.startedAt !== null) return this.capture("session_reconnected");
      row.startedAt = Date.now();
      this.sql.exec("UPDATE analytics SET started_at = ?", row.startedAt);
      this.capture("session_started", { seconds_since_created: secondsSince(row.createdAt), install: row.install });
    });
  }

  /** The last open stream is gone, and the session is not over. */
  disconnected(): void {
    this.safely(() => this.capture("presenter_disconnected"));
  }

  join(audienceId: string, context: RequestContext): void {
    this.safely(() => {
      const { country, device, os, browser, language } = context;
      this.captureFor(audienceId, "join", { country, device, os, browser, language });
    });
  }

  /** A vote that was accepted. */
  reaction(audienceId: string, option: string): void {
    this.safely(() => {
      if (this.reactions >= MAX_REACTIONS) {
        this.reactionsDropped++;
        return;
      }
      this.reactions++;
      this.captureFor(audienceId, "reaction", { emoji: emojiDim(option) });
    });
  }

  /** A vote that was refused for coming too fast. */
  refused(): void {
    this.votesRefused++;
  }

  /** Sends what is left, without anyone waiting for it. From here on nothing is recorded for this session. */
  ended(reason: "host" | "expired"): void {
    if (this.isEnded) return;
    this.safely(() => {
      const row = this.live();
      if (row && row.startedAt !== null) {
        this.capture("session_ended", {
          reason,
          duration_seconds: secondsSince(row.startedAt),
          votes_refused: this.votesRefused,
          reactions_dropped: this.reactionsDropped,
          // Not on an expiry: the presenter's token is gone long before it, and with it the way to take the ID back.
          install: reason === "host" ? row.install : undefined,
        });
      }
    });
    this.isEnded = true;
    this.safely(() => {
      const client = this.client;
      this.client = undefined;
      // Not flush(): this also stops the client's timer and gives up after 30 seconds.
      if (client) this.waitUntil(client.shutdown().catch(() => {}));
    });
  }

  /** The stored row; null when there is none, or when the session is over. A read never creates the table. */
  private live(): Row | null {
    if (this.isEnded) return null;
    if (this.row === undefined) {
      try {
        // `*`: a table from before the install column must still be read.
        const r = [...this.sql.exec("SELECT * FROM analytics LIMIT 1")][0];
        this.row = r
          ? {
              id: r.id as string,
              salt: r.salt as string,
              createdAt: r.created_at as number,
              startedAt: r.started_at as number | null,
              install: (r.install as string | null | undefined) ?? undefined,
            }
          : null;
      } catch {
        this.row = null;
      }
    }
    return this.row;
  }

  private capture(event: string, properties: Record<string, unknown> = {}): void {
    const row = this.live();
    if (row) this.connect()?.capture({ distinctId: row.id, event, properties });
  }

  /** An event of one participant: the same number for the same person within this session, and nowhere else. */
  private captureFor(audienceId: string, event: string, properties: Record<string, unknown>): void {
    const row = this.live();
    if (!row || !this.connect()) return;
    const participant = createHash("sha256").update(`${row.salt}|${audienceId}`).digest("hex").slice(0, 16);
    this.capture(event, { participant, ...properties });
  }

  /**
   * One client for the session, made at its first event. The library batches, retries and drops the oldest when full. It gets
   * no `waitUntil`: with it, it sends 50 to 500 ms after each event, which is about one request per vote.
   */
  private connect(): PostHog | undefined {
    return (this.client ??= createClient(this.env, {
      flushAt: 200,
      flushInterval: this.env.ANALYTICS_FLUSH_MS ?? 10000,
      maxQueueSize: 1000,
    }));
  }

  private safely(fn: () => void): void {
    try {
      fn();
    } catch {
      // Analytics must not fail a session.
    }
  }
}
