import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { ApiError, api, setTokenGetter, type JoinResponse, type LatestDownload } from "../api/client";
import { useToast } from "../composables/toast";
import { JOIN_WAITS, QUIET_TRIES, VOTE_WAITS, isPassing, sleep, waitMs, whenBack } from "../lib/retry";

const statusOf = (e: unknown) => (e instanceof ApiError ? e.status : 0);
/** Reactions on their way at once, at most (those waiting for another try too): the rest are dropped without a word. */
const MAX_VOTES_IN_FLIGHT = 6;
/** This many reactions lost in a row are no longer a hiccup: the person is told, and only one at a time is tried until one arrives. */
const LOST_BEFORE_TOLD = 3;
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
  userId: string;
}

/** Why the person is no longer in a session. */
export interface Notice {
  id: string;
  kind: "ended" | "left";
}

// Not persisted, as in the old client.
export const useSessionStore = defineStore("session", () => {
  const session = ref<Session | null>(null);
  const accessToken = ref<string | null>(null);
  const direct = ref(false);
  const notice = ref<Notice | null>(null);
  const latestDownload = ref<LatestDownload | null>(null);
  const isAuthenticated = computed(() => accessToken.value != null && session.value != null);
  const toast = useToast();

  setTokenGetter(() => accessToken.value);

  /** Takes over the answer of a join. `direct`: the person came by a link with the code in it. */
  function adopt(sessionId: string, res: JoinResponse, fromLink = false) {
    accessToken.value = res.accessToken.token;
    session.value = { id: sessionId, options: res.votingOptions, userId: res.userId };
    direct.value = fromLink;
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
    if (++lost % LOST_BEFORE_TOLD === 0) {
      const offline = navigator.onLine === false;
      toast.show(offline ? "You're offline, so reactions aren't getting through." : "Your reactions aren't getting through.", "📡");
    }
    return false;
  }

  /** Leaving is local only (no API call), as before. */
  function leave() {
    session.value = null;
    accessToken.value = null;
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

  return { session, accessToken, direct, notice, latestDownload, isAuthenticated, adopt, join, castVote, leave, end, clearNotice, fetchLatestDownload };
});
