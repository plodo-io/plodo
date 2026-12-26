<template>
  <!--
    The reactions as the presenter app draws them, to try: a port of the app's motion model (presenter/crates/plodo-core/src/motion.rs
    and layout.rs, the same constants; if the app's motion changes, change `spawn` and `pose` here too). It is a port, not a
    recording. One thing differs on purpose: the "screen" is 560 by 350 points, about a third of a real one, so that the emoji can
    be seen on a picture this small. The edge glow is a soft bloom only (the app also draws a thin bright rim).
    Nothing moves by itself for someone who asked for reduced motion: a tapped emoji then shows in place and fades, as in the app.
  -->
  <div class="demo">
    <div ref="screen" class="demo-screen glass">
      <div class="demo-slide" aria-hidden="true">
        <i class="l1"></i><i class="l2"></i><i class="l3"></i><i class="l4"></i><i class="l5"></i>
        <div class="demo-chart"><b></b><b></b><b></b><b></b></div>
      </div>
      <div ref="layer" class="demo-layer" aria-hidden="true"></div>
    </div>
    <div class="demo-controls">
      <div class="demo-taps" role="group" aria-label="Send a reaction to the slide above">
        <button v-for="e in EMOJI" :key="e.id" type="button" class="demo-tap" :aria-label="e.name" @click="tap(e.id)">
          <Emoji :emoji="e.id" size="1em" />
        </button>
      </div>
      <div class="demo-layouts" role="group" aria-label="Where the reactions come from">
        <button
          v-for="l in LAYOUTS"
          :key="l.id"
          type="button"
          class="demo-chip"
          :aria-pressed="layout === l.id"
          @click="layout = l.id"
        >
          {{ l.label }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import Emoji from "./Emoji.vue";

type LayoutId = "bottom-right" | "bottom-left" | "full-width" | "all-sides";
// The app's four layouts and their names (plodo-core layout.rs).
const LAYOUTS: { id: LayoutId; label: string }[] = [
  { id: "bottom-right", label: "Bottom right" },
  { id: "bottom-left", label: "Bottom left" },
  { id: "full-width", label: "Full width" },
  { id: "all-sides", label: "All sides" },
];
// Three of the app's eight reactions, each with the colour its glow has (layout.rs, glow_rgb).
const EMOJI = [
  { id: "❤️", name: "Heart", glow: "240, 40, 70" },
  { id: "😂", name: "Laughing", glow: "255, 205, 40" },
  { id: "👏", name: "Clap", glow: "255, 160, 60" },
];

// motion.rs
const W = 560;
const H = 350;
const INSET = 24;
const SPRITE = 34;
const POP_S = 0.32;
const FADE_IN_S = 0.1;
const FADE_OUT_SHARE = 0.38;
const SHRINK_SHARE = 0.2;
const END_SCALE = 0.85;
const GLOW_LIFE_S = 1.1;
const GLOW_RISE_S = 0.18;
const REDUCED_LIFE_S = 1.6;
const MAX_IN_FLIGHT = 24;
const TAU = Math.PI * 2;

const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp = (x: number) => Math.min(1, Math.max(0, x));
const smoothstep = (x: number) => {
  x = clamp(x);
  return x * x * (3 - 2 * x);
};
const easeOutBack = (x: number) => {
  const c1 = 1.70158;
  const c3 = c1 + 1;
  x = clamp(x) - 1;
  return 1 + c3 * x * x * x + c1 * x * x;
};

interface Flight {
  el: HTMLElement;
  glowEl: HTMLElement | null;
  born: number;
  x0: number;
  y0: number;
  dir: [number, number];
  life: number;
  rise: number;
  drift: number;
  swayAmp: number;
  swayCycles: number;
  swayPhase: number;
  tilt: number;
  size: number;
  still: boolean;
}

const layout = ref<LayoutId>("bottom-right");
const screen = ref<HTMLElement | null>(null);
const layer = ref<HTMLElement | null>(null);

let flights: Flight[] = [];
let frame = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let observer: IntersectionObserver | undefined;
let visible = false;
let reduced = false;

function spawn(emoji: (typeof EMOJI)[number], now: number): void {
  const host = layer.value;
  if (!host || flights.length >= MAX_IN_FLIGHT) return;
  const r = Array.from({ length: 10 }, Math.random);
  let x0: number, y0: number, dir: [number, number], edge: [number, number], depth: number, drift: number;
  switch (layout.value) {
    case "bottom-right":
      x0 = W * lerp(0.74, 0.93, r[1]);
      [y0, dir, edge, depth, drift] = [H - INSET, [0, -1], [x0, H], H / 3, W * lerp(-0.03, 0.02, r[3])];
      break;
    case "bottom-left":
      x0 = W * lerp(0.07, 0.26, r[1]);
      [y0, dir, edge, depth, drift] = [H - INSET, [0, -1], [x0, H], H / 3, W * lerp(-0.02, 0.03, r[3])];
      break;
    case "full-width":
      x0 = W * lerp(0.06, 0.94, r[1]);
      [y0, dir, edge, depth, drift] = [H - INSET, [0, -1], [x0, H], H / 5, W * lerp(-0.02, 0.02, r[3])];
      break;
    default: {
      const side = Math.min(3, Math.floor(r[1] * 4));
      const along = clamp(r[1] * 4 - side);
      depth = Math.min(W, H) / 6;
      drift = lerp(-0.04, 0.04, r[3]) * Math.min(W, H);
      const x = W * lerp(0.04, 0.96, along);
      const y = H * lerp(0.06, 0.94, along);
      if (side === 0) [x0, y0, dir, edge] = [x, H - INSET, [0, -1], [x, H]];
      else if (side === 1) [x0, y0, dir, edge] = [x, INSET, [0, 1], [x, 0]];
      else if (side === 2) [x0, y0, dir, edge] = [INSET, y, [1, 0], [0, y]];
      else [x0, y0, dir, edge] = [W - INSET, y, [-1, 0], [W, y]];
    }
  }

  const el = document.createElement("span");
  el.className = "demo-emoji emoji";
  el.textContent = emoji.id;
  el.style.opacity = "0";
  host.appendChild(el);

  let glowEl: HTMLElement | null = null;
  if (!reduced) {
    glowEl = document.createElement("span");
    glowEl.className = "demo-glow";
    glowEl.style.left = `${(edge[0] / W) * 100}%`;
    glowEl.style.top = `${(edge[1] / H) * 100}%`;
    glowEl.style.setProperty("--rgb", emoji.glow);
    glowEl.style.opacity = "0";
    host.insertBefore(glowEl, host.firstChild);
  }

  flights.push({
    el,
    glowEl,
    born: now,
    x0,
    y0,
    dir,
    life: reduced ? REDUCED_LIFE_S : lerp(2.4, 3.6, r[0]),
    rise: Math.max(1, depth - INSET) * lerp(0.45, 0.85, r[2]),
    drift,
    swayAmp: lerp(8, 26, r[4]),
    swayCycles: lerp(1.1, 2.1, r[5]),
    swayPhase: TAU * r[6],
    tilt: lerp(0.1, 0.28, r[9]),
    size: lerp(0.8, 1.3, r[7]) * lerp(0.92, 1.08, r[8]),
    still: reduced,
  });
  if (!frame) frame = requestAnimationFrame(draw);
}

function draw(ms: number): void {
  frame = 0;
  const k = (screen.value?.clientWidth ?? W) / W; // points of the pretend screen to pixels of the picture
  const now = ms / 1000;
  flights = flights.filter((f) => {
    const age = now - f.born;
    if (age >= f.life) {
      f.el.remove();
      f.glowEl?.remove();
      return false;
    }
    if (age < 0) return true;
    const u = age / f.life;
    let x: number, y: number, scale: number, rotation: number, opacity: number;
    if (f.still) {
      // Reduced motion: in place, half way up its band, fading in and out.
      x = f.x0 + f.dir[0] * f.rise * 0.5;
      y = f.y0 + f.dir[1] * f.rise * 0.5;
      [scale, rotation, opacity] = [f.size, 0, Math.sin(Math.PI * u)];
    } else {
      const climb = 1 - (1 - u) * (1 - u);
      const ramp = Math.min(1, u / 0.25);
      const side = [-f.dir[1], f.dir[0]];
      const along = f.rise * climb;
      const wave = TAU * f.swayCycles * u + f.swayPhase;
      const across = f.drift * u + f.swayAmp * Math.sin(wave) * ramp;
      x = f.x0 + f.dir[0] * along + side[0] * across;
      y = f.y0 + f.dir[1] * along + side[1] * across;
      const pop = age < POP_S ? easeOutBack(age / POP_S) : 1;
      const shrink = lerp(1, END_SCALE, smoothstep((u - (1 - SHRINK_SHARE)) / SHRINK_SHARE));
      scale = f.size * pop * shrink;
      rotation = f.tilt * Math.cos(wave) * ramp;
      opacity = smoothstep(age / FADE_IN_S) * (1 - smoothstep((u - (1 - FADE_OUT_SHARE)) / FADE_OUT_SHARE));
    }
    f.el.style.transform = `translate(${x * k}px, ${y * k}px) translate(-50%, -50%) rotate(${rotation}rad) scale(${scale})`;
    f.el.style.fontSize = `${SPRITE * k}px`;
    f.el.style.opacity = String(opacity);
    if (f.glowEl) {
      const g = age < GLOW_LIFE_S ? smoothstep(age / GLOW_RISE_S) * (1 - smoothstep((age - GLOW_RISE_S) / (GLOW_LIFE_S - GLOW_RISE_S))) : 0;
      f.glowEl.style.opacity = String(g);
    }
    return true;
  });
  if (flights.length) frame = requestAnimationFrame(draw);
}

/** A person tapped: that emoji, now. */
function tap(id: string): void {
  const emoji = EMOJI.find((e) => e.id === id);
  if (emoji) spawn(emoji, performance.now() / 1000);
}

/** The audience of the demo: a reaction now and then, and sometimes a few of one kind together. */
function trickle(): void {
  if (!visible || reduced || document.hidden) return;
  const emoji = EMOJI[Math.floor(Math.random() * EMOJI.length)];
  const now = performance.now() / 1000;
  const n = Math.random() < 0.25 ? 3 : 1;
  for (let i = 0; i < n; i++) spawn(emoji, now + i * 0.18);
}

onMounted(() => {
  reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced || typeof IntersectionObserver === "undefined" || !screen.value) return;
  // Only while it is on the screen: a page that is not looked at must not draw.
  observer = new IntersectionObserver((entries) => (visible = entries.some((e) => e.isIntersecting)), { threshold: 0.25 });
  observer.observe(screen.value);
  timer = setInterval(trickle, 650);
});

onBeforeUnmount(() => {
  clearInterval(timer);
  observer?.disconnect();
  cancelAnimationFrame(frame);
  flights = [];
});
</script>

<style scoped>
.demo {
  max-width: 44rem;
  margin: 0 auto;
}
.demo-screen {
  padding: 8px;
  border-radius: 22px;
}
.demo-slide,
.demo-layer {
  position: absolute;
  inset: 8px;
  border-radius: 15px;
  overflow: hidden;
}
.demo-slide {
  position: relative;
  inset: auto;
  aspect-ratio: 16 / 10;
  /* a slide, not the page: the same blues as the slide of the marketing picture, in light and dark alike */
  background: radial-gradient(60% 70% at 90% 5%, rgba(65, 105, 225, 0.55), transparent 60%), linear-gradient(135deg, #0f2a6e, #1d4ed8 50%, #0f2a6e);
}
.demo-slide i {
  position: absolute;
  left: 8%;
  height: 5.2%;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.92);
}
.demo-slide .l1 {
  top: 14%;
  width: 16%;
  height: 2.4%;
  background: #b9c8ff;
}
.demo-slide .l2 {
  top: 21%;
  width: 46%;
}
.demo-slide .l3 {
  top: 30%;
  width: 34%;
  background: linear-gradient(90deg, #6b9dff, #4fd8f5);
}
.demo-slide .l4,
.demo-slide .l5 {
  top: 48%;
  width: 30%;
  height: 2.6%;
  background: rgba(228, 234, 255, 0.6);
}
.demo-slide .l5 {
  top: 55%;
  width: 24%;
}
.demo-chart {
  position: absolute;
  right: 8%;
  top: 18%;
  width: 26%;
  height: 40%;
  display: flex;
  align-items: flex-end;
  gap: 7%;
  padding: 6% 7% 0;
  box-sizing: border-box;
  border-radius: 9% / 8%;
  background: rgba(255, 255, 255, 0.07);
  border: 1px solid rgba(255, 255, 255, 0.16);
}
.demo-chart b {
  flex: 1;
  height: 42%;
  border-radius: 4px 4px 0 0;
  background: linear-gradient(180deg, #5aa0ff, #1d4ed8);
}
.demo-chart b:nth-child(2) {
  height: 58%;
}
.demo-chart b:nth-child(3) {
  height: 74%;
}
.demo-chart b:nth-child(4) {
  height: 100%;
  background: linear-gradient(180deg, #6fd4ff, #3a8dff);
}
.demo-layer {
  pointer-events: none;
}
.demo-layer :deep(.demo-emoji) {
  position: absolute;
  left: 0;
  top: 0;
  line-height: 1;
  will-change: transform, opacity;
  filter: drop-shadow(0 4px 6px rgba(0, 0, 0, 0.3));
}
.demo-layer :deep(.demo-glow) {
  position: absolute;
  width: 34%;
  aspect-ratio: 1;
  transform: translate(-50%, -50%);
  border-radius: 50%;
  background: radial-gradient(closest-side, rgba(var(--rgb), 0.62), rgba(var(--rgb), 0.24) 45%, transparent 100%);
}
.demo-controls {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.9rem 1.5rem;
  margin-top: 1rem;
}
.demo-taps,
.demo-layouts {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
}
.demo-tap {
  display: grid;
  place-items: center;
  width: 3.5rem;
  height: 3.5rem;
  border: 1px solid var(--glass-border);
  border-radius: var(--radius-sm);
  background: var(--glass-strong);
  box-shadow: var(--glass-shadow), inset 0 1px 0 var(--glass-edge);
  font-size: 1.8rem;
  cursor: pointer;
  touch-action: manipulation;
  -webkit-tap-highlight-color: transparent;
  transition: transform 140ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
.demo-tap:hover {
  transform: translateY(-2px);
}
.demo-tap:active {
  transform: scale(0.93);
}
.demo-chip {
  min-height: 2.75rem;
  padding: 0 0.95rem;
  border: 1px solid var(--hairline);
  border-radius: 999px;
  background: transparent;
  color: var(--ink-soft);
  font: 600 0.9rem var(--font-body);
  cursor: pointer;
}
.demo-chip:hover {
  background: color-mix(in srgb, var(--accent) 8%, transparent);
}
.demo-chip[aria-pressed="true"] {
  border-color: transparent;
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent);
}
@media (prefers-reduced-motion: reduce) {
  .demo-tap,
  .demo-tap:hover,
  .demo-tap:active {
    transform: none;
    transition: none;
  }
}
</style>
