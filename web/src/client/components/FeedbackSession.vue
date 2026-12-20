<template>
  <div v-if="store.session != null">
    <div class="vote-grid">
      <button
        v-for="opt in store.session.options"
        :key="opt"
        class="vote-button"
        :class="{ 'is-pressed': pressed === opt }"
        :title="formatOption(opt)"
        :aria-label="labelFor(opt)"
        @click="vote(opt)"
      >
        <Emoji :emoji="opt" size="1em" />
        <span v-for="b in bursts.filter((x) => x.opt === opt)" :key="b.id" class="burst emoji" :style="{ '--drift': b.drift, '--tilt': b.tilt }">{{ opt }}</span>
      </button>
    </div>
    <div class="session-foot">
      <p style="margin: 0">You are playing in session <code>{{ sessionId }}</code></p>
      <button class="button is-glass" @click="leaveSession">
        <span class="icon"><Icon name="sign-out" /></span>
        <span>Leave session</span>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { useRouter } from "vue-router";
import Emoji from "./Emoji.vue";
import Icon from "./Icon.vue";
import { useSessionStore } from "../stores/session";

defineProps<{ sessionId?: string }>();

const store = useSessionStore();
const router = useRouter();
const DEBOUNCE_MS = 300;
const PRESS_MS = 150;

// Accessible names for the common set; anything else is read as the emoji itself.
const NAMES: Record<string, string> = {
  "👍": "Thumbs up",
  "👎": "Thumbs down",
  "👏": "Clap",
  "❤️": "Heart",
  "😂": "Laughing",
  "😮": "Surprised",
  "🎉": "Celebrate",
  "🙌": "Hooray",
  "🤔": "Thinking",
  "😍": "Love it",
  "🔥": "Fire",
  "😢": "Sad",
  "🥳": "Party",
  "🤯": "Mind blown",
};

const pressed = ref<string | null>(null);

// A little reaction that floats up from the button you tapped (the desktop overlay does the real celebration).
let burstId = 0;
const bursts = ref<{ id: number; opt: string; drift: string; tilt: string }[]>([]);
function burst(opt: string) {
  const id = burstId++;
  bursts.value.push({ id, opt, drift: `${Math.round((Math.random() - 0.5) * 70)}px`, tilt: `${Math.round((Math.random() - 0.5) * 40)}deg` });
  setTimeout(() => (bursts.value = bursts.value.filter((b) => b.id !== id)), 950);
}
const lastVote = new Map<string, number>();
let pressTimer: ReturnType<typeof setTimeout> | undefined;
onBeforeUnmount(() => clearTimeout(pressTimer));

const labelFor = (opt: string) => NAMES[opt] ?? opt;
const formatOption = (opt: string) => opt.replace("-", " ");

function vote(opt: string) {
  const now = Date.now();
  const last = lastVote.get(opt);
  if (last !== undefined && now - last < DEBOUNCE_MS) return; // per-button debounce
  lastVote.set(opt, now);
  pressed.value = opt;
  burst(opt);
  clearTimeout(pressTimer);
  pressTimer = setTimeout(() => (pressed.value = null), PRESS_MS);
  void store.castVote(opt);
}

function leaveSession() {
  store.leave();
  void router.push({ name: "Start" });
}
</script>
