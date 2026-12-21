import { describe, it, expect, afterEach, vi } from "vitest";
import { mount } from "@vue/test-utils";
import DownloadButtons from "../../src/client/components/DownloadButtons.vue";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => vi.unstubAllGlobals());

describe("DownloadButtons", () => {
  it("renders both links from /v1/app/latest", async () => {
    const calls = mockFetch(() => ({
      json: { version: "1.2.3", windows: { path: "https://x/win.exe" }, macOS: { path: "https://x/mac.dmg" } },
    }));
    const { pinia } = setup();
    const w = mount(DownloadButtons, { global: { plugins: [pinia] } });
    await flush();
    expect(calls[0]).toMatchObject({ url: "/v1/app/latest", method: "GET" });
    const links = w.findAll("a").map((a) => a.attributes("href"));
    expect(links).toEqual(["https://x/mac.dmg", "https://x/win.exe"]); // macOS first: not a Windows browser
    expect(w.text()).toContain("v1.2.3");
  });

  it("offers the Intel installer under the buttons when the release has one", async () => {
    mockFetch(() => ({
      json: {
        version: "2.0.0",
        windows: { path: "https://x/win.exe" },
        macOS: { path: "https://x/arm.dmg" },
        macOSIntel: { path: "https://x/intel.dmg" },
      },
    }));
    const { pinia } = setup();
    const w = mount(DownloadButtons, { global: { plugins: [pinia] } });
    await flush();
    const links = w.findAll("a").map((a) => a.attributes("href"));
    expect(links).toEqual(["https://x/arm.dmg", "https://x/win.exe", "https://x/intel.dmg"]);
    expect(w.text()).toContain("Intel");
  });

  it("links to the GitHub releases page when the request fails", async () => {
    mockFetch(() => ({ status: 404, json: { title: "Not found" } }));
    const { pinia } = setup();
    const w = mount(DownloadButtons, { global: { plugins: [pinia] } });
    await flush();
    const links = w.findAll("a").map((a) => a.attributes("href"));
    expect(links).toEqual(["https://github.com/plodo-io/plodo/releases"]);
    expect(w.text()).toContain("Could not fetch");
  });
});
