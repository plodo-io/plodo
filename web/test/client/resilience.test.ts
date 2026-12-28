import { describe, it, expect, afterEach, vi } from "vitest";
import { createApp, defineComponent, h, ref, nextTick } from "vue";
import { ApiError, api, getBaseURL, resetApiConfig } from "../../src/client/api/client";
import { createRecovery } from "../../src/client/lib/recover";
import html from "../../index.html?raw";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.sessionStorage.clear();
});

/** A fetch that answers only what `answers` answers; the rest hangs and pays no attention to a signal. */
function hanging(answers: (url: string) => Response | undefined = () => undefined) {
  const fn = vi.fn((input: RequestInfo | URL, _init?: RequestInit) => {
    const res = answers(String(input));
    return res ? Promise.resolve(res) : new Promise<Response>(() => {});
  });
  vi.stubGlobal("fetch", fn);
  return fn;
}

describe("a request that hangs", () => {
  it("does not let /cfg.json hold anything up: /v1 after 3 seconds", async () => {
    vi.useFakeTimers();
    resetApiConfig();
    hanging();
    let base = "";
    void getBaseURL().then((b) => (base = b));
    await vi.advanceTimersByTimeAsync(2_900);
    expect(base).toBe("");
    await vi.advanceTimersByTimeAsync(200);
    expect(base).toBe("/v1");
  });

  it("is given up where AbortSignal.timeout is missing", async () => {
    vi.useFakeTimers();
    resetApiConfig();
    vi.spyOn(AbortSignal, "timeout").mockImplementation(undefined as never);
    delete (AbortSignal as { timeout?: unknown }).timeout;
    const fetch = hanging((url) => (url === "/cfg.json" ? new Response("{}") : undefined));
    let failed = "";
    void api.joinSession("ABC-DEF").catch((e: Error) => (failed = e.name));
    await vi.advanceTimersByTimeAsync(10_100);
    expect(failed).toBe("TimeoutError");
    expect(fetch.mock.calls[1][1]?.signal?.aborted).toBe(true);
  });
});

describe("an error in the page's own code", () => {
  const PLACEHOLDER = '<div class="boot"></div>';

  /** An app whose screen throws while rendering, with the recovery as its error handler. */
  async function broken(reload: () => void, error: Error = new Error("render")) {
    vi.spyOn(console, "error").mockImplementation(() => {});
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const root = document.createElement("div");
    root.innerHTML = PLACEHOLDER;
    const recover = createRecovery(root, root.innerHTML, reload);
    const fail = ref(false);
    const Screen = defineComponent(() => () => {
      if (fail.value) throw error;
      return h("p", "fine");
    });
    const app = createApp({ render: () => h("main", [h(Screen)]) });
    app.config.errorHandler = (e) => void recover(e);
    app.mount(root);
    fail.value = true;
    await nextTick();
    await new Promise((r) => setTimeout(r, 10));
    return root;
  }

  const site = (ok: boolean) => vi.stubGlobal("fetch", vi.fn(async () => new Response(null, { status: ok ? 200 : 503 })));

  it("reloads the page once, and never again in this tab: the placeholder returns instead", async () => {
    site(true);
    const reload = vi.fn();
    await broken(reload);
    expect(reload).toHaveBeenCalledTimes(1);
    const root = await broken(reload);
    expect(reload).toHaveBeenCalledTimes(1);
    expect(root.querySelector(".boot.is-broken")).not.toBeNull();
  });

  it.each([new ApiError(500, null), new DOMException("no", "NotAllowedError"), Object.assign(new Error(), { name: "TimeoutError" })])(
    "leaves the page alone for a refused request or browser call: %s",
    async (error) => {
      site(true);
      const reload = vi.fn();
      await broken(reload, error);
      expect(reload).not.toHaveBeenCalled();
    },
  );

  it("reloads for a page changed under Vue's feet", async () => {
    site(true);
    const reload = vi.fn();
    await broken(reload, new DOMException("gone", "NotFoundError"));
    expect(reload).toHaveBeenCalledTimes(1);
  });

  it("does not reload when the site does not answer", async () => {
    site(false);
    const reload = vi.fn();
    const root = await broken(reload);
    expect(reload).not.toHaveBeenCalled();
    expect(root.querySelector(".boot.is-broken")).not.toBeNull();
  });

  it("does not reload when it could not remember that it did", async () => {
    site(true);
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("closed");
    });
    const reload = vi.fn();
    await broken(reload);
    expect(reload).not.toHaveBeenCalled();
  });

  it("is what main.ts hands Vue", async () => {
    const main = (await import("../../src/client/main.ts?raw")).default;
    expect(main).toContain("app.config.errorHandler = (error) => void recover(error);");
  });
});

describe("before the script has started", () => {
  const page = new DOMParser().parseFromString(html, "text/html");
  const boot = page.querySelector("#app .boot")!;
  const css = page.querySelector("head style")!.textContent!;

  it("shows the logo, and its words only later", () => {
    expect(boot.querySelector("img")?.getAttribute("src")).toBe("/src/client/assets/logo.svg");
    expect(boot.querySelector("source")?.getAttribute("media")).toBe("(prefers-color-scheme: dark)");
    expect(boot.querySelector(".boot-way .boot-words")?.textContent).toBe("This is taking a while.");
    expect(boot.querySelector(".boot-way")?.getAttribute("role")).toBe("status");
  });

  it("offers a way to load again, later, with no script", () => {
    const link = boot.querySelector("a")!;
    expect(link.getAttribute("href")).toBe("");
    expect(link.getAttribute("aria-label")).toBe("Reload");
    expect(css).toMatch(/\.boot-way \{[^}]*visibility: hidden; animation: boot-reveal 0s 10s forwards/);
    expect([...page.querySelectorAll("script")].every((s) => s.getAttribute("src") && !s.textContent)).toBe(true);
  });

  it("respects reduced motion", () => {
    expect(css).toMatch(/prefers-reduced-motion: reduce\) \{ \.boot img, \.boot-mark \{ animation: none/);
  });
});
