import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import narration from "../../design/explainer/narration.json";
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

  it("says in text what the video shows and what the narrator says", () => {
    const w = mount(ExplainerVideo);
    expect(w.get("video").attributes("aria-label")).toContain("narrator");
    const text = w.get("details").text().replace(/\s+/g, " ");
    for (const step of ["Start a session", "Share the code", "Keep talking"]) expect(text).toContain(step);
    for (const line of narration.lines) expect(text).toContain(line.text); // the words of the film's script, all of them
  });

  it("offers the narration as captions, which nobody has to download", () => {
    const track = mount(ExplainerVideo).get("video track");
    expect(track.attributes()).toMatchObject({ kind: "captions", srclang: "en", src: "/media/explainer.en.vtt" });
    expect(track.attributes("default")).toBeUndefined(); // the picture has its own text; a default track is fetched with the page
  });
});
