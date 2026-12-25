import { describe, it, expect, afterEach, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import App from "../../src/client/App.vue";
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
    expect(links.map((a) => a.attributes("href"))).toEqual(["#/start", "#/privacy", "#/terms"]);
    expect(links.every((a) => a.attributes("target") === "_blank")).toBe(true);
  });

  it("shows that it is joining while the answer is on its way", async () => {
    vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
    const { wrapper } = await open("/start/ABC-DEF");
    expect(wrapper.get("[role=status] h1").text()).toBe("Joining…");
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
  });

  it.each([
    [404, "We can't find that session"],
    [429, "Hang on a moment"],
    [500, "We couldn't connect"],
  ])("explains a %i and does not retry by itself", async (status, expected) => {
    const calls = mockFetch(() => ({ status }));
    const { wrapper } = await open("/start/ABC-DEF");
    expect(title(wrapper)).toBe(expected);
    expect(joins(calls)).toHaveLength(1);
  });

  it("tries again when asked, and after no network at all", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new TypeError("offline"))));
    const { wrapper, router } = await open("/start/ABC-DEF");
    expect(title(wrapper)).toBe("We couldn't connect");
    mockFetch(() => ({ json: JOINED }));
    await button(wrapper, "Try again").trigger("click");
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

  it("says the session has ended when a vote is refused", async () => {
    mockFetch((c) => (c.url.endsWith("/votes") ? { status: 401 } : { json: JOINED }));
    const { wrapper, router, store } = await open("/start/ABC-DEF");
    await wrapper.get("button.vote-button").trigger("click");
    await settle();
    expect(router.currentRoute.value.fullPath).toBe("/start/ABC-DEF");
    expect(title(wrapper)).toBe("This session has ended");
    expect(store.session).toBeNull();
    expect(wrapper.find("nav[aria-label='Main']").exists()).toBe(false);
  });

  it("counts accepted reactions, and stays quiet about tapping too fast", async () => {
    let status = 200;
    mockFetch((c) => (c.url.endsWith("/votes") ? { status, json: { title: "Too many votes. Slow down." } } : { json: JOINED }));
    const { wrapper } = await open("/start/ABC-DEF");
    const [a, b] = wrapper.findAll("button.vote-button");
    await a.trigger("click");
    await settle();
    status = 429;
    await b.trigger("click");
    await settle();
    expect(wrapper.get(".react-sent").text()).toContain("1 reaction sent");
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
