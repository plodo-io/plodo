import { describe, it, expect, afterEach } from "vitest";
import { createMemoryHistory } from "vue-router";
import { createAppRouter } from "../../src/client/router";
import { forwardHashLink } from "../../src/client/router/forward-hash-link";
import { useSessionStore } from "../../src/client/stores/session";
import { setup } from "./helpers";

describe("router", () => {
  it("redirects /session/X to /start/X without a token", async () => {
    setup();
    const router = createAppRouter(createMemoryHistory());
    await router.push("/session/ABC-DEF");
    expect(router.currentRoute.value.fullPath).toBe("/start/ABC-DEF");
  });

  it("lets an authenticated user into /session/X", async () => {
    setup();
    const store = useSessionStore();
    store.accessToken = "t";
    store.session = { id: "ABC-DEF", options: [], userId: "u" };
    const router = createAppRouter(createMemoryHistory());
    await router.push("/session/ABC-DEF");
    expect(router.currentRoute.value.name).toBe("Session");
  });

  it("sends unknown paths to Start and keeps /privacy", async () => {
    setup();
    const router = createAppRouter(createMemoryHistory());
    await router.push("/nope/nothing");
    expect(router.currentRoute.value.name).toBe("Start");
    await router.push("/privacy");
    expect(router.currentRoute.value.name).toBe("Privacy");
  });
});

describe("the home page", () => {
  // The canonical link names "/", so a visit to "/" has to stay there.
  it("stays at / and shows Start", async () => {
    setup();
    const router = createAppRouter(createMemoryHistory());
    await router.push("/");
    expect(router.currentRoute.value.fullPath).toBe("/");
    expect(router.currentRoute.value.name).toBe("Start");
  });
});

describe("old #/ addresses", () => {
  const at = (url: string) => {
    window.history.replaceState(null, "", url);
    forwardHashLink();
    return window.location.pathname + window.location.search + window.location.hash;
  };
  afterEach(() => void window.history.replaceState(null, "", "/"));

  it("every_old_address_is_forwarded", () => {
    expect(at("/#/start")).toBe("/start");
    expect(at("/#/start/ABC-DEF")).toBe("/start/ABC-DEF");
    expect(at("/#/session/ABC-DEF")).toBe("/session/ABC-DEF");
    expect(at("/#/privacy")).toBe("/privacy");
    expect(at("/#/terms")).toBe("/terms");
    expect(at("/#/")).toBe("/");
  });

  it("an_old_address_without_the_slash_is_forwarded", () => {
    expect(at("/#start")).toBe("/start");
    expect(at("/#start/ABC-DEF")).toBe("/start/ABC-DEF");
    expect(at("/#session/ABC-DEF")).toBe("/session/ABC-DEF");
    expect(at("/#Privacy")).toBe("/Privacy");
    expect(at("/#terms")).toBe("/terms");
    expect(at("/?a=1#start?b=2")).toBe("/start?b=2");
  });

  it("leaves other anchors alone", () => {
    for (const anchor of ["/#join", "/#main", "/#started", "/#terms-of-art", "/start#how"]) expect(at(anchor)).toBe(anchor);
  });

  it("a_query_before_the_hash_is_kept", () => {
    expect(at("/?utm_source=slide#/start/ABC-DEF")).toBe("/start/ABC-DEF?utm_source=slide");
    expect(at("/?a=1#/start/ABC-DEF?b=2")).toBe("/start/ABC-DEF?b=2");
  });

  it("a_malformed_hash_is_ignored", () => {
    expect(at("/#//x")).toBe("/#//x");
    expect(() => at("/#/\\evil.example")).not.toThrow();
    expect(window.location.host).toBe("localhost:3000");
  });

  it("leaves a plain address and an in-page fragment alone", () => {
    expect(at("/privacy")).toBe("/privacy");
    expect(at("/start#join")).toBe("/start#join");
  });
});

describe("canonical link", () => {
  afterEach(() => void (document.head.innerHTML = ""));

  it("names /privacy and /terms, and the home page everywhere else", async () => {
    setup();
    document.head.innerHTML = '<link rel="canonical" href="https://www.plodo.io/">';
    const router = createAppRouter(createMemoryHistory());
    const canonical = () => document.querySelector("link[rel=canonical]")!.getAttribute("href");
    for (const [path, expected] of [
      ["/privacy", "https://www.plodo.io/privacy"],
      ["/start/ABC-DEF", "https://www.plodo.io/"],
      ["/terms", "https://www.plodo.io/terms"],
      ["/Privacy/", "https://www.plodo.io/privacy"],
      ["/TERMS", "https://www.plodo.io/terms"],
      ["/session/ABC-DEF", "https://www.plodo.io/"],
    ]) {
      await router.push(path);
      expect(canonical(), path).toBe(expected);
    }
  });
});
