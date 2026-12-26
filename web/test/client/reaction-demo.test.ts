import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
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

// The motion itself, on a clock the test turns: animation frames, the timer of the pretend audience and what is on screen.
describe("ReactionDemo, moving", () => {
  let now = 0;
  let frames: FrameRequestCallback[] = [];
  let seen: ((entries: { isIntersecting: boolean }[]) => void) | undefined;
  let reducedMotion = false;

  beforeEach(() => {
    now = 0;
    frames = [];
    seen = undefined;
    reducedMotion = false;
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.spyOn(performance, "now").mockImplementation(() => now);
    vi.spyOn(Math, "random").mockReturnValue(0.5);
    vi.stubGlobal("requestAnimationFrame", (f: FrameRequestCallback) => frames.push(f));
    vi.stubGlobal("cancelAnimationFrame", () => (frames = []));
    vi.stubGlobal("matchMedia", () => ({ matches: reducedMotion }));
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(callback: typeof seen) {
          seen = callback;
        }
        observe() {}
        disconnect() {}
      },
    );
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  /** Draws the pending frame at `seconds`. */
  const drawAt = (seconds: number) => {
    now = seconds * 1000;
    frames.splice(0).forEach((f) => f(now));
  };
  const emoji = (w: ReturnType<typeof mount>) => w.findAll(".demo-emoji").map((e) => e.element as HTMLElement);

  it("moves a tapped emoji with its glow, then removes both and stops drawing", async () => {
    const w = mount(ReactionDemo);
    await w.get("button[aria-label='Clap']").trigger("click");
    drawAt(0.5);
    const [first] = emoji(w);
    const start = first.style.transform;
    expect(Number(first.style.opacity)).toBeGreaterThan(0);
    expect(w.find(".demo-glow").exists()).toBe(true);
    drawAt(1.5);
    expect(first.style.transform).not.toBe(start);
    drawAt(10);
    expect(emoji(w)).toHaveLength(0);
    expect(w.find(".demo-glow").exists()).toBe(false);
    expect(frames).toHaveLength(0);
  });

  it("starts from the edge of the chosen layout", async () => {
    const w = mount(ReactionDemo);
    const glowAt = async (chip: number, random: number) => {
      vi.mocked(Math.random).mockReturnValue(random);
      await w.findAll(".demo-chip")[chip].trigger("click");
      await w.get("button[aria-label='Heart']").trigger("click");
      const style = (w.get(".demo-glow").element as HTMLElement).style; // the newest glow is the first child
      return [parseFloat(style.left), parseFloat(style.top)];
    };
    expect((await glowAt(0, 0.5))[0]).toBeGreaterThan(70); // bottom right
    expect((await glowAt(1, 0.5))[0]).toBeLessThan(30); // bottom left
    expect((await glowAt(2, 0.5))[1]).toBe(100); // full width: along the bottom
    expect((await glowAt(3, 0.1))[1]).toBe(100); // all sides: bottom,
    expect((await glowAt(3, 0.35))[1]).toBe(0); // top,
    expect((await glowAt(3, 0.6))[0]).toBe(0); // left,
    expect((await glowAt(3, 0.9))[0]).toBe(100); // right
  });

  it("has an audience only while it is on the screen", () => {
    const w = mount(ReactionDemo);
    vi.advanceTimersByTime(650);
    expect(emoji(w)).toHaveLength(0);
    seen?.([{ isIntersecting: true }]);
    vi.advanceTimersByTime(650);
    expect(emoji(w)).toHaveLength(1);
    vi.mocked(Math.random).mockReturnValue(0.1); // a few of one kind together
    vi.advanceTimersByTime(650);
    expect(emoji(w)).toHaveLength(4);
    drawAt(0.1); // the ones still to come wait for their turn
    w.unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

  it("shows a tapped emoji in place, without glow or audience, for someone who asked for reduced motion", async () => {
    reducedMotion = true;
    const w = mount(ReactionDemo);
    expect(vi.getTimerCount()).toBe(0);
    await w.get("button[aria-label='Laughing']").trigger("click");
    drawAt(0.4);
    const [still] = emoji(w);
    const place = still.style.transform;
    drawAt(1.2);
    expect(still.style.transform).toBe(place);
    expect(w.find(".demo-glow").exists()).toBe(false);
  });
});
