import { describe, it, expect } from "vitest";
import { mount } from "@vue/test-utils";
import ReactionDemo from "../../src/client/components/ReactionDemo.vue";

describe("ReactionDemo", () => {
  it("sends the tapped emoji to the slide and is hidden from screen readers there", async () => {
    const w = mount(ReactionDemo, { attachTo: document.body });
    expect(w.findAll(".demo-emoji")).toHaveLength(0); // nothing moves by itself in a test (no IntersectionObserver)
    await w.get("button[aria-label='Heart']").trigger("click");
    const flying = w.findAll(".demo-layer .demo-emoji");
    expect(flying).toHaveLength(1);
    expect(flying[0].text()).toBe("❤️");
    expect(w.get(".demo-layer").attributes("aria-hidden")).toBe("true");
    w.unmount();
  });

  it("offers the app's four layouts, bottom right first", async () => {
    const w = mount(ReactionDemo);
    const chips = w.findAll(".demo-chip");
    expect(chips.map((c) => c.text())).toEqual(["Bottom right", "Bottom left", "Full width", "All sides"]);
    expect(chips.map((c) => c.attributes("aria-pressed"))).toEqual(["true", "false", "false", "false"]);
    await chips[3].trigger("click");
    expect(w.findAll(".demo-chip").map((c) => c.attributes("aria-pressed"))).toEqual(["false", "false", "false", "true"]);
  });
});
