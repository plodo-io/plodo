import { describe, it, expect } from "vitest";
import { createMemoryHistory } from "vue-router";
import { createAppRouter } from "../../src/client/router";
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
