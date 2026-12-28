import { describe, it, expect, afterEach, vi } from "vitest";
import { mount } from "@vue/test-utils";
import FeedbackSession from "../../src/client/components/FeedbackSession.vue";
import Toast from "../../src/client/components/Toast.vue";
import { useSessionStore } from "../../src/client/stores/session";
import { useToast, DEFAULT_ERROR } from "../../src/client/composables/toast";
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

  it("shows the problem title in a toast", async () => {
    mockFetch(() => ({ status: 404, json: { type: "about:blank", title: "Session could not be found.", status: 404 } }));
    const { w } = await mountIt();
    await w.find("button.vote-button").trigger("click");
    await flush();
    expect(w.find(".notification.is-danger").text()).toContain("Session could not be found.");
  });

  it("falls back to the generic message when there is no problem title", async () => {
    mockFetch(() => ({ status: 400 }));
    const { w } = await mountIt();
    await w.find("button.vote-button").trigger("click");
    await flush();
    expect(useToast().state.message).toBe(DEFAULT_ERROR);
    expect(w.find(".notification.is-danger").text()).toContain(DEFAULT_ERROR);
  });

  it("tries a reaction again when the failure may pass, and says so only when it stays", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      let status = 503;
      const calls = mockFetch(() => ({ status }));
      const { w } = await mountIt();
      await w.find("button.vote-button").trigger("click");
      await vi.advanceTimersByTimeAsync(100);
      status = 204;
      await vi.advanceTimersByTimeAsync(2_000);
      expect(calls).toHaveLength(2);
      expect(useToast().state.visible).toBe(false);

      status = 500;
      await w.findAll("button.vote-button")[1].trigger("click");
      await vi.advanceTimersByTimeAsync(6_000);
      expect(calls).toHaveLength(5);
      expect(useToast().state.message).toBe("Your reaction didn't get through.");

      // Busy is not sent again: it would add to it.
      status = 429;
      await w.findAll("button.vote-button")[2].trigger("click");
      await vi.advanceTimersByTimeAsync(6_000);
      expect(calls).toHaveLength(6);
    } finally {
      vi.useRealTimers();
    }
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
