import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import ExplainerVideo from "../../src/client/components/ExplainerVideo.vue";

describe("ExplainerVideo", () => {
  it("costs the page nothing until someone plays it, and plays in the page on a phone", () => {
    const video = mount(ExplainerVideo).get("video");
    expect(video.attributes("preload")).toBe("none");
    expect(video.attributes("autoplay")).toBeUndefined();
    expect(video.attributes("controls")).toBeDefined();
    expect(video.attributes("playsinline")).toBeDefined();
    expect(video.attributes("poster")).toMatch(/explainer-poster.*\.jpg$/);
    expect(video.get("source").attributes()).toMatchObject({ type: "video/mp4" });
    expect(video.get("source").attributes("src")).toBe("/media/explainer.mp4"); // where the Worker serves byte ranges
  });

  it("says in text what the video shows", () => {
    const w = mount(ExplainerVideo);
    expect(w.get("video").attributes("aria-label")).toContain("without sound");
    const text = w.get("details").text();
    for (const step of ["Start a session", "Share the code", "Keep talking"]) expect(text).toContain(step);
  });
});
