import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import App from "../../src/client/App.vue";
import { resetApiConfig } from "../../src/client/api/client";
import { createAppRouter } from "../../src/client/router";
import { followHashLinks, forwardHashLink } from "../../src/client/router/forward-hash-link";
import { useSessionStore } from "../../src/client/stores/session";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.innerHTML = "";
});

const JOINED = { votingOptions: ["👍", "🎉"], userId: "u1", accessToken: { token: "tok", type: "Bearer", expires: "" } };
const joins = (calls: { url: string }[]) => calls.filter((c) => c.url.endsWith("/audience")).map((c) => c.url);

async function settle() {
  for (let i = 0; i < 4; i++) {
    await flush();
    await flushPromises();
  }
}

async function open(path: string) {
  window.scrollTo = () => {};
  const { pinia, router } = setup();
  await router.push(path);
  const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body });
  await settle();
  return { wrapper, router, store: useSessionStore() };
}

/** Lets the pending requests and renders finish while `setTimeout` is faked. */
async function tick(ms = 0) {
  await vi.advanceTimersByTimeAsync(ms);
  await flushPromises();
}

async function openWithFakeTimers(path: string) {
  window.scrollTo = () => {};
  const { pinia, router } = setup();
  await router.push(path);
  const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body });
  for (let i = 0; i < 6; i++) await tick();
  return { wrapper, router, store: useSessionStore() };
}

const title = (w: Awaited<ReturnType<typeof open>>["wrapper"]) => w.get("h1").text();
const button = (w: Awaited<ReturnType<typeof open>>["wrapper"], text: string) =>
  w.findAll("button").find((b) => b.text() === text)!;

describe("join link /start/<code>", () => {
  it("joins by itself and shows the reactions without the site menu", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { wrapper, router } = await open("/start/abc-def");
    expect(joins(calls)).toEqual(["/v1/sessions/ABC-DEF/audience"]);
    expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
    expect(wrapper.findAll("button.vote-button")).toHaveLength(2);
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
    expect(wrapper.find(".site-footer").exists()).toBe(false);
  });

  it("keeps the call to action and the legal links, in new tabs so the session is not lost", async () => {
    mockFetch(() => ({ json: JOINED }));
    const { wrapper } = await open("/start/ABC-DEF");
    const links = wrapper.findAll(".join-foot a");
    expect(links.map((a) => a.attributes("href"))).toEqual(["/start", "/privacy", "/terms"]);
    expect(links.every((a) => a.attributes("target") === "_blank")).toBe(true);
  });

  it("shows that it is joining while the answer is on its way", async () => {
    vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
    const { wrapper } = await open("/start/ABC-DEF");
    expect(wrapper.get("[role=status] h1").text()).toBe("Joining…");
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
  });

  it("explains a 404 and does not retry by itself", async () => {
    const calls = mockFetch(() => ({ status: 404 }));
    const { wrapper } = await open("/start/ABC-DEF");
    expect(title(wrapper)).toBe("We can't find that session");
    expect(joins(calls)).toHaveLength(1);
  });

  it("gets in without a word when a fault passes", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      let fail = true;
      mockFetch(() => (fail ? { status: 500 } : { json: JOINED }));
      const { wrapper, router } = await openWithFakeTimers("/start/ABC-DEF");
      expect(title(wrapper)).toBe("Joining…");
      fail = false;
      await tick(5_000);
      for (let i = 0; i < 6; i++) await tick();
      expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
      wrapper.unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it("keeps trying by itself when the server is busy, at a calm pace after a while", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    try {
      let status = 429;
      const calls = mockFetch(() => ({ status }));
      const { wrapper } = await openWithFakeTimers("/start/ABC-DEF");
      // The first tries are quiet.
      expect(title(wrapper)).toBe("Joining…");
      expect(joins(calls)).toHaveLength(1);
      await tick(12_000);
      expect(title(wrapper)).toBe("Hang on a moment");
      for (let i = 0; i < 20; i++) await tick(15_000);
      const soon = joins(calls).length;
      expect(soon).toBeGreaterThanOrEqual(7);
      expect(wrapper.text()).toContain("We'll keep trying.");
      for (let i = 0; i < 40; i++) await tick(15_000); // ten minutes more: one try every one to two minutes
      expect(joins(calls).length - soon).toBeGreaterThanOrEqual(5);
      expect(joins(calls).length - soon).toBeLessThanOrEqual(10);

      // Asking again starts over, and "no such session" ends the retries.
      status = 404;
      const asked = joins(calls).length + 1;
      await button(wrapper, "Try now").trigger("click");
      await tick(600_000);
      expect(title(wrapper)).toBe("We can't find that session");
      expect(joins(calls)).toHaveLength(asked);
      wrapper.unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it("says a slow join is still being tried, and tries again when asked", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    try {
      const fetch = vi.fn((url: RequestInfo | URL) =>
        String(url) === "/cfg.json" ? Promise.resolve(new Response("{}")) : new Promise<Response>(() => {}),
      );
      vi.stubGlobal("fetch", fetch);
      const { wrapper } = await openWithFakeTimers("/start/ABC-DEF");
      await tick(4_000);
      expect(wrapper.text()).not.toContain("Still trying.");
      await tick(1_500);
      expect(wrapper.text()).toContain("This is taking a moment. Still trying.");
      const before = fetch.mock.calls.length;
      await button(wrapper, "Try now").trigger("click");
      await tick();
      expect(fetch.mock.calls.length).toBe(before + 1);
      wrapper.unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["Give us a moment", "Something's up on our end.", 503, true],
    ["We couldn't connect", "We can't get through just now.", 403, true],
    ["You're offline", "We'll get you in once you're back.", 0, false],
  ])("says %s, and does not blame the person", async (heading, text, status, onLine) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(onLine);
    try {
      mockFetch(() => (status ? { status } : ({ status: 500 } as const)));
      if (!status) vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
      const { wrapper } = await openWithFakeTimers("/start/ABC-DEF");
      await tick(12_000);
      expect(title(wrapper)).toBe(heading);
      if (onLine) expect(wrapper.text()).toContain(text);
      else expect(wrapper.get(".join-card p").text()).toBe(text);
      wrapper.unmount();
    } finally {
      vi.restoreAllMocks();
      vi.useRealTimers();
    }
  });

  it("gets in soon after the phone comes back online, in the middle of the quick tries", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    const onLine = vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    vi.spyOn(Math, "random").mockReturnValue(0.999); // the longest waits
    try {
      vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
      const { wrapper, router } = await openWithFakeTimers("/start/ABC-DEF");
      for (const ms of [3_000, 8_000, 20_000]) await tick(ms); // now 40 s to the next try
      expect(title(wrapper)).toBe("You're offline");
      onLine.mockReturnValue(true);
      mockFetch(() => ({ json: JOINED }));
      window.dispatchEvent(new Event("online"));
      await tick(6_000);
      for (let i = 0; i < 6; i++) await tick();
      expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
      wrapper.unmount();
    } finally {
      vi.restoreAllMocks();
      vi.useRealTimers();
    }
  });

  it.each([
    ["the phone comes back online", window, "online"],
    ["the page is looked at", document, "visibilitychange"],
  ])("gets in by itself when %s, after the quick tries ran out", async (_when, target, event) => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    vi.spyOn(Math, "random").mockReturnValue(0.999); // the longest waits
    try {
      let status = 500;
      mockFetch(() => (status === 200 ? { json: JOINED } : { status }));
      const { wrapper, router } = await openWithFakeTimers("/start/ABC-DEF");
      for (const ms of [3_000, 8_000, 20_000, 40_000, 60_000]) await tick(ms); // the last quick try
      status = 200;
      target.dispatchEvent(new Event(event));
      await tick(6_000); // far sooner than the calm pace
      for (let i = 0; i < 6; i++) await tick();
      expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
      wrapper.unmount();
    } finally {
      vi.restoreAllMocks();
      vi.useRealTimers();
    }
  });

  it("asks nothing while the page is hidden", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "Date"] });
    const state = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    try {
      const calls = mockFetch(() => ({ status: 500 }));
      const { wrapper } = await openWithFakeTimers("/start/ABC-DEF");
      for (let i = 0; i < 60; i++) await tick(15_000);
      expect(joins(calls)).toHaveLength(3);
      state.mockReturnValue("visible");
      document.dispatchEvent(new Event("visibilitychange"));
      await tick(2_000);
      expect(joins(calls)).toHaveLength(4);
      wrapper.unmount();
    } finally {
      state.mockRestore();
      vi.useRealTimers();
    }
  });

  it("tries again when asked, and after no network at all", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
    const { wrapper, router } = await openWithFakeTimers("/start/ABC-DEF");
    await tick(12_000);
    expect(title(wrapper)).toBe("We couldn't connect");
    expect(wrapper.text()).toContain("We'll keep trying.");
    vi.useRealTimers();
    mockFetch(() => ({ json: JOINED }));
    await button(wrapper, "Try now").trigger("click");
    await settle();
    expect(router.currentRoute.value.name).toBe("Session");
  });

  it("asks for the code, without a request, when the link's code is incomplete", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { wrapper } = await open("/start/AB");
    expect(title(wrapper)).toBe("Enter the session code");
    expect((wrapper.get(".code-input").element as HTMLInputElement).value).toBe("AB");
    expect(calls).toHaveLength(0);
  });

  it("says the session has ended when a vote is refused and joining again finds none", async () => {
    let gone = false;
    mockFetch((c) => (c.url.endsWith("/votes") ? { status: 401 } : gone ? { status: 404 } : { json: JOINED }));
    const { wrapper, router, store } = await open("/start/ABC-DEF");
    gone = true;
    await wrapper.get("button.vote-button").trigger("click");
    await settle();
    expect(router.currentRoute.value.fullPath).toBe("/start/ABC-DEF");
    expect(title(wrapper)).toBe("This session has ended");
    expect(store.session).toBeNull();
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
  });

  it("counts reactions, and stays quiet about tapping too fast", async () => {
    let status = 200;
    mockFetch((c) => (c.url.endsWith("/votes") ? { status, json: { title: "Too many votes. Slow down." } } : { json: JOINED }));
    const { wrapper } = await open("/start/ABC-DEF");
    const [a, b] = wrapper.findAll("button.vote-button");
    await a.trigger("click");
    await settle();
    status = 429;
    await b.trigger("click");
    await settle();
    expect(wrapper.get(".react-sent").text()).toContain("2 reactions sent");
    expect(wrapper.find(".notification").exists()).toBe(false);
  });

  it("Leave stays off the site and offers to join again", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { wrapper, router } = await open("/start/ABC-DEF");
    await button(wrapper, "Leave").trigger("click");
    await settle();
    expect(title(wrapper)).toBe("You've left the session");
    expect(joins(calls)).toHaveLength(1);
    expect(wrapper.find("#how").exists()).toBe(false);
    await button(wrapper, "Join again").trigger("click");
    await settle();
    expect(router.currentRoute.value.name).toBe("Session");
    expect(joins(calls)).toHaveLength(2);
  });

  it("joins the other session when the address changes to another code", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { router, store } = await open("/start/ABC-DEF");
    await router.push("/session/GHJ-KLM");
    await settle();
    expect(joins(calls)).toEqual(["/v1/sessions/ABC-DEF/audience", "/v1/sessions/GHJ-KLM/audience"]);
    expect(store.session?.id).toBe("GHJ-KLM");
    expect(router.currentRoute.value.fullPath).toBe("/session/GHJ-KLM");
  });
});

describe("the rest of the site", () => {
  it.each(["/start", "/privacy", "/terms"])("keeps the menu and footer on %s", async (path) => {
    mockFetch(() => ({ status: 404 }));
    const { wrapper } = await open(path);
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(true);
    expect(wrapper.find(".site-footer").exists()).toBe(true);
  });

  it("joins a typed code from the home page, and Leave returns there", async () => {
    mockFetch((c) => (c.url.endsWith("/app/latest") ? { status: 404 } : { json: JOINED }));
    const { wrapper, router } = await open("/start");
    await wrapper.get(".code-input").setValue("abcdef");
    await wrapper.get("#join button").trigger("click");
    await settle();
    expect(router.currentRoute.value.name).toBe("Session");
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
    await button(wrapper, "Leave").trigger("click");
    await settle();
    expect(router.currentRoute.value.fullPath).toBe("/start");
    expect(wrapper.find("#how").exists()).toBe(true);
  });
});

// The real address bar: what main.ts does, with the browser's history instead of the memory history of the other tests.
describe("old #/ links", () => {
  let close = () => {};
  afterEach(() => {
    close();
    close = () => {};
    window.history.replaceState(null, "", "/");
  });

  async function openAddress(url: string) {
    window.history.replaceState(null, "", url);
    resetApiConfig();
    const pinia = createPinia();
    setActivePinia(pinia);
    forwardHashLink();
    const router = createAppRouter();
    const stop = followHashLinks(router);
    const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body });
    close = () => {
      stop();
      wrapper.unmount();
      router.options.history.destroy();
    };
    await settle();
    return { wrapper, router };
  }

  it("an_old_hash_link_is_forwarded", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { router } = await openAddress("/#/start/ABC-DEF");
    expect(joins(calls)).toEqual(["/v1/sessions/ABC-DEF/audience"]);
    expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
    expect(window.location.pathname + window.location.hash).toBe("/session/ABC-DEF");
  });

  it("an_old_hash_link_without_the_slash_is_forwarded", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    await openAddress("/#start/ABC-DEF");
    expect(joins(calls)).toEqual(["/v1/sessions/ABC-DEF/audience"]);
    expect(window.location.pathname + window.location.hash).toBe("/session/ABC-DEF");
  });

  it.each([
    ["/start", "/start/ABC-DEF"],
    ["/privacy", "/start/ABC-DEF"],
    ["/start", "start/ABC-DEF"],
  ])("an_old_link_typed_into_an_open_tab_is_forwarded from %s: #%s", async (from, hash) => {
    const calls = mockFetch((c) => (c.url.endsWith("/app/latest") ? { status: 404 } : { json: JOINED }));
    const { router } = await openAddress(from);
    window.location.hash = hash;
    await settle();
    expect(joins(calls)).toEqual(["/v1/sessions/ABC-DEF/audience"]);
    expect(router.currentRoute.value.fullPath).toBe("/session/ABC-DEF");
    expect(window.location.pathname + window.location.hash).toBe("/session/ABC-DEF");
  });
});

describe("links", () => {
  it("has no #/ link on the site, and the footer links stay in the tab", async () => {
    mockFetch(() => ({ status: 404 }));
    const { wrapper, router } = await open("/start");
    expect(wrapper.findAll("a").filter((a) => a.attributes("href")?.startsWith("#/"))).toHaveLength(0);
    await wrapper.get(".site-footer a[href='/terms']").trigger("click");
    await settle();
    expect(router.currentRoute.value.path).toBe("/terms");
    await wrapper.get("main a[href='/privacy']").trigger("click");
    await settle();
    expect(router.currentRoute.value.path).toBe("/privacy");
  });

  it("follows a link in an FAQ answer within the app, but leaves a modified click to the browser", async () => {
    mockFetch(() => ({ status: 404 }));
    const { wrapper, router } = await open("/start");
    const link = wrapper.get(".faq a[href='/privacy']").element;
    const click = (init: MouseEventInit) => {
      const e = new MouseEvent("click", { bubbles: true, cancelable: true, ...init });
      // Read what the page did, then keep jsdom from navigating by itself.
      let prevented = false;
      const after = (ev: Event) => ((prevented = ev.defaultPrevented), ev.preventDefault());
      document.addEventListener("click", after, { once: true });
      link.dispatchEvent(e);
      return prevented;
    };
    expect(click({ metaKey: true })).toBe(false);
    expect(click({ button: 1 })).toBe(false);
    await settle();
    expect(router.currentRoute.value.path).toBe("/start");
    expect(click({})).toBe(true);
    await settle();
    expect(router.currentRoute.value.path).toBe("/privacy");
  });
});
