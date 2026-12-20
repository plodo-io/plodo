<template>
  <div class="reactions" aria-hidden="true">
    <span
      v-for="(r, i) in reactions"
      :key="i"
      class="reaction emoji"
      :style="{ '--x': r.x, '--s': r.s, '--delay': r.delay, '--dur': r.dur, '--sway': r.sway, '--tilt': r.tilt, '--rise': r.rise }"
      >{{ r.e }}</span
    >
  </div>
</template>

<script setup lang="ts">
// A fixed list, not random: the page must render the same on the server of a crawler and in a screenshot.
// Same motion as the desktop overlay: pop in with an overshoot, rise and slow down, sway, tilt, fade out.
const reactions = [
  { e: "❤️", x: "8%", s: 1.2, delay: "0s", dur: "5.2s", sway: "-34px", tilt: "-10deg", rise: "380px" },
  { e: "👍", x: "72%", s: 1.0, delay: "0.9s", dur: "4.8s", sway: "28px", tilt: "12deg", rise: "340px" },
  { e: "🎉", x: "40%", s: 1.35, delay: "1.7s", dur: "5.6s", sway: "-22px", tilt: "8deg", rise: "420px" },
  { e: "😍", x: "88%", s: 0.9, delay: "2.4s", dur: "4.6s", sway: "-30px", tilt: "-14deg", rise: "320px" },
  { e: "👏", x: "22%", s: 1.1, delay: "3.1s", dur: "5s", sway: "36px", tilt: "10deg", rise: "360px" },
  { e: "🔥", x: "58%", s: 1.0, delay: "3.9s", dur: "5.4s", sway: "-26px", tilt: "-8deg", rise: "400px" },
  { e: "❤️", x: "92%", s: 0.8, delay: "4.6s", dur: "4.4s", sway: "-20px", tilt: "14deg", rise: "300px" },
  { e: "🙌", x: "4%", s: 1.0, delay: "5.3s", dur: "5.1s", sway: "30px", tilt: "-12deg", rise: "350px" },
  { e: "👍", x: "48%", s: 0.85, delay: "6s", dur: "4.7s", sway: "24px", tilt: "9deg", rise: "330px" },
];
</script>
