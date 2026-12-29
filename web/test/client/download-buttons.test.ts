import { describe, it, expect, afterEach, vi } from "vitest";
import { mount } from "@vue/test-utils";
import DownloadButtons from "../../src/client/components/DownloadButtons.vue";
import { mockFetch, setup, flush } from "./helpers";

afterEach(() => vi.unstubAllGlobals());

const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15";
const BREW = "brew install plodo-io/tap/plodo";

async function mountAs(userAgent: string, navigator: Record<string, unknown> = {}) {
  vi.stubGlobal("navigator", { userAgent, maxTouchPoints: 0, ...navigator });
  mockFetch(() => ({ json: { version: "1.2.3" } }));
  const { pinia } = setup();
  const w = mount(DownloadButtons, { global: { plugins: [pinia] } });
  await flush();
  return w;
}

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
    // Through the site, which counts the click and redirects to the release. macOS first: not a Windows browser.
    expect(links).toEqual(["/go/macos", "/go/windows"]);
    expect(w.findAll("a").map((a) => a.text().replace(/\s+/g, " "))).toEqual(["Download for macOS v1.2.3", "Windows v1.2.3"]);
    expect(w.text()).toContain("v1.2.3");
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

  it("offers Homebrew under the buttons on a Mac", async () => {
    const w = await mountAs(MAC);
    expect(w.get(".brew code").text()).toBe(BREW);
  });

  it.each([
    ["Windows", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", 0],
    ["Linux", "Mozilla/5.0 (X11; Linux x86_64)", 0],
    ["an iPhone", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)", 5],
    // An iPad's Safari calls itself a Macintosh; only the touch screen tells.
    ["an iPad", MAC, 5],
  ])("does not offer Homebrew on %s", async (_, userAgent, maxTouchPoints) => {
    const w = await mountAs(userAgent, { maxTouchPoints });
    expect(w.text()).not.toContain("brew");
  });

  it("copies the Homebrew command and says so", async () => {
    const writeText = vi.fn(() => Promise.resolve());
    const w = await mountAs(MAC, { clipboard: { writeText } });
    await w.get(".brew button").trigger("click");
    await flush();
    expect(writeText).toHaveBeenCalledWith(BREW);
    expect(w.get(".brew button").text()).toBe("Copied");
  });

  it("keeps saying Copy when the clipboard refuses", async () => {
    const w = await mountAs(MAC, { clipboard: { writeText: () => Promise.reject(new Error("denied")) } });
    await w.get(".brew button").trigger("click");
    await flush();
    expect(w.get(".brew button").text()).toBe("Copy");
  });
});
