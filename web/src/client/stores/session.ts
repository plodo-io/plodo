import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { ApiError, api, setTokenGetter, type JoinResponse, type LatestDownload } from "../api/client";
import { useToast } from "../composables/toast";
import { JOIN_WAITS, VOTE_WAITS, isPassing, sleep, waitMs } from "../lib/retry";

const statusOf = (e: unknown) => (e instanceof ApiError ? e.status : 0);
/** Reactions waiting for another try at once, at most: offline, they are dropped rather than piled up. */
const MAX_WAITING_VOTES = 4;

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
  }

  /** Joins a session, trying again while the failure may pass; shows a toast and returns false when it did not work. */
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
        const wait = isPassing(status) ? JOIN_WAITS[tries] : undefined;
        if (!wait) {
          if (status === 429) toast.show("It's busy right now. Wait a minute, then try again.");
          else if (status === 0) toast.show("We couldn't connect. Check your internet connection and try again.");
          else toast.showError(e);
          return false;
        }
        watch.retrying?.(status, tries);
        await sleep(waitMs(wait));
        if (watch.cancelled?.()) return false;
      }
    }
  }

  let waitingVotes = 0;

  /**
   * Sends one vote; true when it was accepted. A lost connection or a fault is tried twice more without a word. A 401 or 403
   * means the session is over for this token (the audience has no event stream, so this is how it finds out). A 429 is silent:
   * the person is tapping fast, or everyone is at once.
   */
  async function castVote(vote: string): Promise<boolean> {
    const current = session.value;
    if (!current) return false;
    for (let tries = 0; ; tries++) {
      try {
        await api.submitVote(current.id, vote);
        return true;
      } catch (e) {
        if (session.value !== current) return false;
        const status = statusOf(e);
        if (status === 401 || status === 403) {
          end("ended");
          return false;
        }
        // Sent again only when the server cannot have counted it, or said it failed. Not after a timeout (it may have been counted,
        // and the moment is over), and not when the server is busy (that would add to it).
        const timedOut = e instanceof DOMException && e.name === "TimeoutError";
        const wait = !timedOut && status !== 429 && isPassing(status) ? VOTE_WAITS[tries] : undefined;
        if (!wait || waitingVotes >= MAX_WAITING_VOTES) {
          if (status === 0 || status >= 500) toast.show("Your reaction didn't get through.");
          else if (status !== 429) toast.showError(e);
          return false;
        }
        waitingVotes++;
        await sleep(waitMs(wait));
        waitingVotes--;
        if (session.value !== current) return false;
      }
    }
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
