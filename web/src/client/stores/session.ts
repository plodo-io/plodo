import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { ApiError, api, setTokenGetter, type JoinResponse, type LatestDownload } from "../api/client";
import { useToast } from "../composables/toast";
import { dropKept, readKept, writeKept } from "../lib/resume";
import { JOIN_WAITS, QUIET_TRIES, VOTE_WAITS, isPassing, sleep, waitMs, whenBack } from "../lib/retry";

const statusOf = (e: unknown) => (e instanceof ApiError ? e.status : 0);
/** Reactions on their way at once, at most (those waiting for another try too): the rest are dropped without a word. */
const MAX_VOTES_IN_FLIGHT = 6;
/** This many reactions lost in a row are no longer a hiccup: only one at a time is tried until one arrives. */
const LOST_BEFORE_TOLD = 3;
/** The person hears of it only when it is serious: nothing has arrived for this long either. Said once for each such spell. */
const LOST_FOR_MS = 30_000;
/** Between two silent joins after a refused reaction. */
const REJOIN_SPACING_MS = 30_000;

/** The caller of a join can follow it and give it up. */
export interface JoinWatch {
  retrying?: (status: number, tries: number) => void;
  cancelled?: () => boolean;
}

export interface Session {
  id: string;
  options: string[];
  /** Not there after a reload: nothing reads it, so it is not kept. */
  userId?: string;
}

/** Why the person is no longer in a session. */
export interface Notice {
  id: string;
  kind: "ended" | "left";
}

// The session survives a reload of the tab (lib/resume.ts); everything else starts over.
export const useSessionStore = defineStore("session", () => {
  // At once, so that the router and the join screen already see it. Whether the session still is one is learnt from the first
  // reaction: a refused one joins again, and "no such session" ends it.
  const kept = readKept();
  const session = ref<Session | null>(kept ? { id: kept.id, options: kept.options } : null);
  const accessToken = ref<string | null>(kept?.token ?? null);
  const direct = ref(kept?.direct ?? false);
  /** Reactions tapped in this session. */
  const sent = ref(kept?.sent ?? 0);
  let expiresAt = kept?.expiresAt ?? 0;
  const notice = ref<Notice | null>(null);
  const latestDownload = ref<LatestDownload | null>(null);
  const isAuthenticated = computed(() => accessToken.value != null && session.value != null);
  const toast = useToast();

  setTokenGetter(() => accessToken.value);

  function keep() {
    const s = session.value;
    const token = accessToken.value;
    if (s && token) writeKept({ id: s.id, options: s.options, token, expiresAt, direct: direct.value, sent: sent.value });
  }

  /** `expires` is the token's lifetime in seconds. */
  const until = (res: JoinResponse) => (Number(res.accessToken.expires) > 0 ? Date.now() + Number(res.accessToken.expires) * 1000 : 0);

  /** Counts a tap, sent or not. */
  function countTap() {
    sent.value++;
    keep();
  }

  /** Takes over the answer of a join. `direct`: the person came by a link with the code in it. */
  function adopt(sessionId: string, res: JoinResponse, fromLink = false) {
    if (session.value?.id !== sessionId) sent.value = 0;
    accessToken.value = res.accessToken.token;
    session.value = { id: sessionId, options: res.votingOptions, userId: res.userId };
    direct.value = fromLink;
    expiresAt = until(res);
    keep();
    notice.value = null;
    lost = 0;
    rejoinedAt = -Infinity;
  }

  /**
   * Joins a session, trying again for as long as the failure may pass and the caller has not given up. An answer that is no
   * makes a toast and returns false.
   */
  async function join(sessionId: string, fromLink = false, watch: JoinWatch = {}): Promise<boolean> {
    for (let tries = 0; ; tries++) {
      try {
        const res = await api.joinSession(sessionId);
        if (watch.cancelled?.()) return false;
        adopt(sessionId, res, fromLink);
        return true;
      } catch (e) {
        if (watch.cancelled?.()) return false;
        const status = statusOf(e);
        if (!isPassing(status)) {
          if (status === 404) toast.show("We can't find that session. Check the code with your presenter.", "🔍");
          else toast.showError(e);
          return false;
        }
        watch.retrying?.(status, tries);
        const wait = JOIN_WAITS[tries];
        // Once something is being said, coming back online or looking at the page cuts the wait short.
        if (wait && tries < QUIET_TRIES) await sleep(waitMs(wait));
        else await new Promise<void>((resolve) => whenBack(resolve, wait));
        if (watch.cancelled?.()) return false;
      }
    }
  }

  let votesInFlight = 0;
  let lost = 0;
  let lostSince = 0;
  let told = false;
  let rejoining: Promise<boolean> | null = null;
  let rejoinedAt = -Infinity;

  /**
   * A new token for the session we are in, without a word: a venue's proxy or sign-in page can refuse a reaction too. Only
   * "no such session" ends it. One at a time, and spaced; true when there is a new token.
   */
  function rejoin(current: Session): Promise<boolean> {
    if (rejoining) return rejoining;
    if (Date.now() - rejoinedAt < REJOIN_SPACING_MS) return Promise.resolve(false);
    rejoinedAt = Date.now();
    rejoining = api
      .joinSession(current.id)
      .then(
        (res) => {
          if (session.value !== current) return false;
          accessToken.value = res.accessToken.token;
          // The same object: reactions on their way still belong to it.
          current.userId = res.userId;
          current.options = res.votingOptions;
          expiresAt = until(res);
          keep();
          return true;
        },
        (e) => {
          if (statusOf(e) === 404 && session.value === current) end("ended");
          return false;
        },
      )
      .finally(() => (rejoining = null));
    return rejoining;
  }

  /**
   * Sends one vote in the background; true when it was accepted. The screen does not wait for this. A lost connection or a
   * fault is tried twice more, a refused token once with a new one, and one lost reaction is never mentioned.
   */
  async function castVote(vote: string): Promise<boolean> {
    const current = session.value;
    if (!current) return false;
    if (votesInFlight >= (lost < LOST_BEFORE_TOLD ? MAX_VOTES_IN_FLIGHT : 1)) return false;
    votesInFlight++;
    try {
      return await deliver(current, vote);
    } finally {
      votesInFlight--;
    }
  }

  async function deliver(current: Session, vote: string): Promise<boolean> {
    let resent = false;
    for (let tries = 0; ; ) {
      const used = accessToken.value;
      try {
        await api.submitVote(current.id, vote);
        lost = 0;
        return true;
      } catch (e) {
        if (session.value !== current) return false;
        const status = statusOf(e);
        // The person is tapping fast, or everyone is at once: not a loss to report, and sending again would add to it.
        if (status === 429) return false;
        if (status === 401 || status === 403) {
          const fresh = !resent && (accessToken.value !== used || (await rejoin(current)));
          if (session.value !== current) return false;
          if (!fresh) break;
          resent = true;
          continue;
        }
        // Sent again only when the server cannot have counted it, or said it failed. Not after a timeout (it may have been
        // counted, and the moment is over).
        const timedOut = (e as Error).name === "TimeoutError";
        const wait = !timedOut && isPassing(status) && lost < LOST_BEFORE_TOLD ? VOTE_WAITS[tries++] : undefined;
        if (!wait) break;
        await sleep(waitMs(wait));
        if (session.value !== current) return false;
      }
    }
    if (++lost === 1) {
      lostSince = Date.now();
      told = false;
    }
    if (!told && lost >= LOST_BEFORE_TOLD && Date.now() - lostSince >= LOST_FOR_MS) {
      told = true;
      const offline = navigator.onLine === false;
      toast.show(offline ? "You're offline, so reactions aren't getting through." : "Your reactions aren't getting through.", "📡");
    }
    return false;
  }

  /** Leaving is local only (no API call), as before. */
  function leave() {
    session.value = null;
    accessToken.value = null;
    sent.value = 0;
    dropKept();
  }

  /** Leaves and remembers why, so that the join screen of this code says so instead of joining again. */
  function end(kind: Notice["kind"]) {
    if (!session.value) return;
    notice.value = { id: session.value.id, kind };
    leave();
  }

  function clearNotice() {
    notice.value = null;
  }

  /** Throws on failure; the caller decides how to show it. */
  async function fetchLatestDownload() {
    latestDownload.value = await api.getLatestDownload();
  }

  return { session, accessToken, sent, countTap, direct, notice, latestDownload, isAuthenticated, adopt, join, castVote, leave, end, clearNotice, fetchLatestDownload };
});
