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

  it("has a name for screen readers and no text around the player", () => {
    const w = mount(ExplainerVideo);
    expect(w.get("video").attributes("aria-label")).toMatch(/^How plodo works/);
    expect(w.find("figcaption").exists()).toBe(false);
    expect(w.find("details").exists()).toBe(false);
    expect(w.get("figure").text()).toBe("Download the video (MP4)"); // only the fallback link of a browser without video
  });

  it("offers the narration as captions, which nobody has to download", () => {
    const track = mount(ExplainerVideo).get("video track");
    expect(track.attributes()).toMatchObject({ kind: "captions", srclang: "en", src: "/media/explainer.en.vtt" });
    expect(track.attributes("default")).toBeUndefined(); // the picture has its own text; a default track is fetched with the page
  });
});
