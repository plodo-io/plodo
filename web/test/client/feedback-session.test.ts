import { describe, it, expect, afterEach, vi } from "vitest";
import { mount } from "@vue/test-utils";
import FeedbackSession from "../../src/client/components/FeedbackSession.vue";
import Toast from "../../src/client/components/Toast.vue";
import { useSessionStore } from "../../src/client/stores/session";
import { useToast } from "../../src/client/composables/toast";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

async function mountIt() {
  const { pinia, router } = setup();
  const store = useSessionStore();
  store.session = { id: "ABC-DEF", options: ["👍", "thumbs-up", "🎉"], userId: "u1" };
  store.accessToken = "tok";
  router.push("/session/ABC-DEF");
  await router.isReady();
  const w = mount({ components: { FeedbackSession, Toast }, template: "<FeedbackSession sessionId='ABC-DEF'/><Toast/>" }, {
    global: { plugins: [pinia, router] },
  });
  return { w, router, store };
}

describe("FeedbackSession", () => {
  it("posts the exact option string with the bearer token and has accessible names", async () => {
    const calls = mockFetch(() => ({ status: 204 }));
    const { w } = await mountIt();
    const buttons = w.findAll("button.vote-button");
    expect(buttons.map((b) => b.attributes("aria-label"))).toEqual(["Thumbs up", "thumbs-up", "Celebrate"]);
    await buttons[1].trigger("click");
    await flush();
    expect(calls[0]).toMatchObject({ url: "/v1/sessions/ABC-DEF/votes", method: "POST", body: { vote: "thumbs-up" } });
    expect(calls[0].headers.Authorization).toBe("Bearer tok");
  });

  it("debounces repeated taps on one button by 300 ms but not other buttons", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const calls = mockFetch(() => ({ status: 204 }));
    const { w } = await mountIt();
    const [a, , c] = w.findAll("button.vote-button");
    await a.trigger("click");
    await a.trigger("click");
    await c.trigger("click");
    vi.setSystemTime(Date.now() + 301);
    await a.trigger("click");
    vi.useRealTimers();
    await flush();
    expect(calls.map((x) => (x.body as { vote: string }).vote)).toEqual(["👍", "🎉", "👍"]);
  });

  const TOLD = "Your reactions aren't getting through.";

  it("counts a tap as sent at once, before the answer", async () => {
    vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
    const { w } = await mountIt();
    await w.find("button.vote-button").trigger("click");
    expect(w.get(".react-sent").text()).toContain("1 reaction sent");
    expect(w.get("[role=status].visually-hidden").text()).toBe("Thumbs up sent (1)");
  });

  /** Taps the button of the store directly: the screen debounces, the store is what is looked at. */
  const tap = async (store: ReturnType<typeof useSessionStore>, ms = 0) => {
    void store.castVote("👍");
    await vi.advanceTimersByTimeAsync(ms);
  };
  const timers = () => vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });

  it("says nothing until reactions have been lost for a long while, and then only once", async () => {
    timers();
    let status = 400;
    mockFetch(() => ({ status, json: status === 204 ? undefined : { title: "Nope." } }));
    const { store } = await mountIt();
    await tap(store, 10);
    await tap(store, 10);
    expect(useToast().state.visible).toBe(false);
    status = 204; // one that arrives starts the count again
    await tap(store, 10);
    status = 400;
    await tap(store, 10);
    await tap(store, 10);
    await tap(store, 10);
    expect(useToast().state.visible).toBe(false); // three in a row, but only for a moment
    await vi.advanceTimersByTimeAsync(30_000);
    await tap(store, 10);
    expect(useToast().state.message).toBe(TOLD);
    expect(useToast().state.mark).toBe("📡");
    useToast().state.visible = false;
    await vi.advanceTimersByTimeAsync(60_000);
    await tap(store, 10);
    expect(useToast().state.visible).toBe(false);
  });

  it("tries a reaction again when the failure may pass, but not when busy", async () => {
    timers();
    let status = 503;
    const calls = mockFetch(() => ({ status }));
    const { store } = await mountIt();
    await tap(store, 100);
    status = 204;
    await vi.advanceTimersByTimeAsync(2_000);
    expect(calls).toHaveLength(2);

    status = 429;
    for (let i = 0; i < 4; i++) await tap(store, 6_000);
    expect(calls).toHaveLength(6);
    expect(useToast().state.visible).toBe(false);
  });

  it("drops reactions beyond those on their way, and sends one at a time once they keep failing", async () => {
    timers();
    const fetch = vi.fn((url: RequestInfo | URL) =>
      String(url) === "/cfg.json" ? Promise.resolve(new Response("{}")) : new Promise<Response>(() => {}),
    );
    vi.stubGlobal("fetch", fetch);
    const { store } = await mountIt();
    const votes = () => fetch.mock.calls.filter(([url]) => String(url).endsWith("/votes")).length;
    for (let i = 0; i < 20; i++) await tap(store);
    expect(votes()).toBe(6);
    await vi.advanceTimersByTimeAsync(6_000); // all six time out
    expect(useToast().state.visible).toBe(false);
    for (let i = 0; i < 20; i++) await tap(store);
    expect(votes()).toBe(7);
  });

  /** A vote answers `vote`; a join answers `join`. */
  function refusing(vote: () => number, join: () => number) {
    return mockFetch((c) =>
      c.url.endsWith("/votes")
        ? { status: c.headers.Authorization === "Bearer new" ? 204 : vote() }
        : { status: join(), json: { votingOptions: ["👍"], userId: "u2", accessToken: { token: "new", type: "Bearer", expires: "" } } },
    );
  }
  const paths = (calls: { url: string }[]) => calls.map((c) => c.url.split("/").pop());

  it("joins again without a word when a reaction is refused, and sends it with the new token", async () => {
    timers();
    const calls = refusing(() => 401, () => 200);
    const { store } = await mountIt();
    const session = store.session;
    void store.castVote("👍"); // two at once: one join for both
    await tap(store, 10);
    expect(paths(calls)).toEqual(["votes", "votes", "audience", "votes", "votes"]);
    expect(store.accessToken).toBe("new");
    expect(store.session).toBe(session);
    expect(store.notice).toBeNull();
    expect(useToast().state.visible).toBe(false);
  });

  it("keeps the session when joining again fails, and does not ask again for a while", async () => {
    timers();
    const calls = refusing(() => 403, () => 500);
    const { store } = await mountIt();
    await tap(store, 10);
    await tap(store, 10);
    expect(store.session?.id).toBe("ABC-DEF");
    expect(store.accessToken).toBe("tok");
    expect(paths(calls)).toEqual(["votes", "audience", "votes"]);
    await tap(store, 31_000);
    await tap(store, 10);
    expect(paths(calls).filter((p) => p === "audience")).toHaveLength(2);
  });

  it("ends the session only when joining again finds none", async () => {
    refusing(() => 401, () => 404);
    const { store } = await mountIt();
    await store.castVote("👍");
    expect(store.session).toBeNull();
    expect(store.notice).toEqual({ id: "ABC-DEF", kind: "ended" });
  });

  it("auto-hides the toast after 4 s", async () => {
    vi.useFakeTimers();
    useToast().show("x");
    expect(useToast().state.visible).toBe(true);
    vi.advanceTimersByTime(3999);
    expect(useToast().state.visible).toBe(true);
    vi.advanceTimersByTime(2);
    expect(useToast().state.visible).toBe(false);
  });

  it("Leave clears the store and goes to Start without an API call", async () => {
    const calls = mockFetch(() => ({ status: 204 }));
    const { w, router, store } = await mountIt();
    const buttons = w.findAll("button");
    await buttons[buttons.length - 1].trigger("click");
    await flush();
    expect(store.session).toBeNull();
    expect(store.accessToken).toBeNull();
    expect(router.currentRoute.value.name).toBe("Start");
    expect(calls).toHaveLength(0);
  });
});
