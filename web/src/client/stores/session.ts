import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { ApiError, api, setTokenGetter, type JoinResponse, type LatestDownload } from "../api/client";
import { useToast } from "../composables/toast";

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

  /** Joins a session; shows a toast and returns false on failure. */
  async function join(sessionId: string, fromLink = false): Promise<boolean> {
    try {
      adopt(sessionId, await api.joinSession(sessionId), fromLink);
      return true;
    } catch (e) {
      toast.showError(e);
      return false;
    }
  }

  /**
   * Sends one vote; true when it was accepted. A 401 or 403 means the session is over for this token (the audience has no event
   * stream, so this is how it finds out). A 429 is silent: the person is only tapping fast.
   */
  async function castVote(vote: string): Promise<boolean> {
    const current = session.value;
    if (!current) return false;
    try {
      await api.submitVote(current.id, vote);
      return true;
    } catch (e) {
      const status = e instanceof ApiError ? e.status : 0;
      if (status === 401 || status === 403) {
        if (session.value === current) end("ended");
      } else if (status !== 429) {
        toast.showError(e);
      }
      return false;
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
