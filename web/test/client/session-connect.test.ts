import { describe, it, expect, afterEach } from "vitest";
import { mount } from "@vue/test-utils";
import { vi } from "vitest";
import SessionConnect from "../../src/client/components/SessionConnect.vue";
import { formatCode } from "../../src/client/lib/code";
import { useSessionStore } from "../../src/client/stores/session";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => vi.unstubAllGlobals());

const JOINED = {
  votingOptions: ["👍", "👎"],
  userId: "u1",
  accessToken: { token: "tok", type: "Bearer", expires: "2030-01-01T00:00:00Z" },
};

describe("formatCode", () => {
  it("uppercases, drops disallowed characters and inserts the dash", () => {
    expect(formatCode("abcd")).toBe("ABCD");
    expect(formatCode("abcde")).toBe("ABCD-E");
    expect(formatCode("a0b-o1c!d e f g h j")).toBe("AB1C-DEFG"); // 0, O, '-', '!' and spaces are rejected; max 8 chars
    expect(formatCode("")).toBe("");
  });
});

describe("SessionConnect", () => {
  async function mountIt(props: { id?: string } = {}) {
    const { pinia, router } = setup();
    router.push("/start");
    await router.isReady();
    const w = mount(SessionConnect, { props, global: { plugins: [pinia, router] } });
    return { w, router };
  }

  it("formats typed input and gates Join on 9 characters", async () => {
    const { w } = await mountIt();
    const input = w.find("input");
    const join = w.find("button");
    expect(input.attributes("maxlength")).toBe("9");
    expect(input.attributes("autocapitalize")).toBe("characters");
    expect(input.attributes("inputmode")).toBe("text");
    expect(join.attributes("disabled")).toBeDefined();

    await input.setValue("abcdefg");
    expect((input.element as HTMLInputElement).value).toBe("ABCD-EFG");
    expect(join.attributes("disabled")).toBeDefined();

    await input.setValue("abcdefgh");
    expect((input.element as HTMLInputElement).value).toBe("ABCD-EFGH");
    expect(join.attributes("disabled")).toBeUndefined();
  });

  it("prefills from the id prop", async () => {
    const { w } = await mountIt({ id: "wxyz-abcd" });
    expect((w.find("input").element as HTMLInputElement).value).toBe("WXYZ-ABCD");
  });

  it("joins on click, keeps the userId and pushes the Session route", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { w, router } = await mountIt({ id: "abcdefgh" });
    await w.find("button").trigger("click");
    await flush();
    expect(calls[0]).toMatchObject({ url: "/v1/sessions/ABCD-EFGH/audience", method: "POST" });
    expect(calls[0].headers["X-App-Version"]).toBe("dev");
    const store = useSessionStore();
    expect(store.session).toEqual({ id: "ABCD-EFGH", options: ["👍", "👎"], userId: "u1" });
    expect(router.currentRoute.value.fullPath).toBe("/session/ABCD-EFGH");
  });

  it("joins on Enter, and not before 9 characters", async () => {
    const calls = mockFetch(() => ({ json: JOINED }));
    const { w, router } = await mountIt();
    const input = w.find("input");
    await input.setValue("abc");
    await input.trigger("keydown.enter");
    await flush();
    expect(calls).toHaveLength(0);
    await input.setValue("abcdefgh");
    await input.trigger("keydown.enter");
    await flush();
    expect(calls).toHaveLength(1);
    expect(router.currentRoute.value.name).toBe("Session");
  });
});
