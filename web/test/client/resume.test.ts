import { describe, it, expect, afterEach, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { RouterView } from "vue-router";
import { useSessionStore } from "../../src/client/stores/session";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => vi.restoreAllMocks());
afterEach(() => vi.unstubAllGlobals());

const KEY = "plodo-session";
const joined = (token = "tok", expires = 3600) => ({
  votingOptions: ["👍"],
  userId: "u1",
  accessToken: { token, type: "Bearer", expires },
});

/** The same tab after a reload: a new app over the same session storage. */
async function reload(path: string) {
  const { pinia, router } = setup();
  router.push(path);
  await router.isReady();
  const w = mount(RouterView, { global: { plugins: [pinia, router] } });
  await flush();
  return { w, router, store: useSessionStore() };
}

async function joinByLink(handler = () => ({ json: joined() as unknown }) as { status?: number; json?: unknown }) {
  const calls = mockFetch(handler);
  const tab = await reload("/start/ABC-DEF");
  await vi.waitFor(() => expect(tab.router.currentRoute.value.name).toBe("Session"));
  return { ...tab, calls };
}

describe("a reload of the audience's tab", () => {
  it("is back in the session at once, with the count, and without joining again", async () => {
    const first = await joinByLink();
    await first.w.find(".vote-button").trigger("click");
    await flush();
    first.w.unmount();

    for (const path of ["/session/ABC-DEF", "/start/ABC-DEF"]) {
      const calls = mockFetch(() => ({ status: 204 }));
      const { w, router, store } = await reload(path);
      expect(router.currentRoute.value.name).toBe("Session");
      expect(w.find(".react-sent").text()).toBe("1 reaction sent 🙌");
      expect(store.direct).toBe(true);
      expect(store.accessToken).toBe("tok");
      expect(calls).toHaveLength(0);
      w.unmount();
    }
    expect(Object.keys(JSON.parse(sessionStorage.getItem(KEY)!)).sort()).toEqual(["direct", "expiresAt", "id", "options", "sent", "token"]);
  });

  it("finds out at the first reaction that the session has ended, and forgets it", async () => {
    (await joinByLink()).w.unmount();
    mockFetch((c) => (c.url.endsWith("/votes") ? { status: 403 } : { status: 404 }));
    const { w, router } = await reload("/session/ABC-DEF");
    await w.find(".vote-button").trigger("click");
    await vi.waitFor(() => expect(router.currentRoute.value.name).toBe("Start"));
    expect(sessionStorage.getItem(KEY)).toBeNull();
    expect(w.text()).toContain("This session has ended");
  });

  it("keeps the new token when a refused reaction joined again", async () => {
    (await joinByLink()).w.unmount();
    mockFetch((c) => (c.url.endsWith("/votes") ? { status: c.headers.Authorization === "Bearer new" ? 204 : 401 } : { json: joined("new") }));
    const { w } = await reload("/session/ABC-DEF");
    await w.find(".vote-button").trigger("click");
    await vi.waitFor(() => expect(JSON.parse(sessionStorage.getItem(KEY)!).token).toBe("new"));
  });

  it("forgets the session when the person leaves", async () => {
    const { store } = await joinByLink();
    store.end("left");
    expect(sessionStorage.getItem(KEY)).toBeNull();
  });

  it("joins the other session when the address names one", async () => {
    (await joinByLink()).w.unmount();
    const calls = mockFetch(() => ({ json: joined("other") }));
    const { router, store } = await reload("/start/GHJ-KLM");
    await vi.waitFor(() => expect(router.currentRoute.value.name).toBe("Session"));
    expect(calls[0].url).toContain("GHJ-KLM");
    expect(store.sent).toBe(0);
  });

  it("drops what has run out, is corrupt or is not a session", async () => {
    const good = { id: "ABC-DEF", options: ["👍"], token: "t", expiresAt: 0, direct: false, sent: 0 };
    for (const stored of ["{", "null", '"x"', JSON.stringify({ ...good, options: "👍" }), JSON.stringify({ ...good, expiresAt: Date.now() - 1 })]) {
      sessionStorage.setItem(KEY, stored);
      setup();
      expect(useSessionStore().isAuthenticated, stored).toBe(false);
      expect(sessionStorage.getItem(KEY)).toBeNull();
    }
  });

  it("works with storage blocked", async () => {
    const blocked = () => {
      throw new DOMException("no", "SecurityError");
    };
    for (const m of ["getItem", "setItem", "removeItem"] as const) vi.spyOn(Storage.prototype, m).mockImplementation(blocked);
    const { store } = await joinByLink();
    store.countTap();
    store.leave();
    expect(store.session).toBeNull();
  });

  it("leaves the reload markers alone", async () => {
    sessionStorage.setItem("plodo-recovered", "1");
    const { store } = await joinByLink();
    store.leave();
    expect(sessionStorage.getItem("plodo-recovered")).toBe("1");
  });
});
