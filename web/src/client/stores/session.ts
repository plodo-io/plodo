import { defineStore } from "pinia";
import { ref, computed } from "vue";
import { api, setTokenGetter, type LatestDownload } from "../api/client";
import { useToast } from "../composables/toast";

export interface Session {
  id: string;
  options: string[];
  userId: string;
}

// Not persisted, as in the old client.
export const useSessionStore = defineStore("session", () => {
  const session = ref<Session | null>(null);
  const accessToken = ref<string | null>(null);
  const latestDownload = ref<LatestDownload | null>(null);
  const isAuthenticated = computed(() => accessToken.value != null && session.value != null);
  const toast = useToast();

  setTokenGetter(() => accessToken.value);

  /** Joins a session; shows a toast and returns false on failure. */
  async function join(sessionId: string): Promise<boolean> {
    try {
      const res = await api.joinSession(sessionId);
      accessToken.value = res.accessToken.token;
      session.value = { id: sessionId, options: res.votingOptions, userId: res.userId };
      return true;
    } catch (e) {
      toast.showError(e);
      return false;
    }
  }

  async function castVote(vote: string): Promise<boolean> {
    if (!session.value) return false;
    try {
      await api.submitVote(session.value.id, vote);
      return true;
    } catch (e) {
      toast.showError(e);
      return false;
    }
  }

  /** Leaving is local only (no API call), as before. */
  function leave() {
    session.value = null;
    accessToken.value = null;
  }

  /** Throws on failure; the caller decides how to show it. */
  async function fetchLatestDownload() {
    latestDownload.value = await api.getLatestDownload();
  }

  return { session, accessToken, latestDownload, isAuthenticated, join, castVote, leave, fetchLatestDownload };
});
