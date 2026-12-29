<template>
  <template v-if="store.session != null">
    <div v-if="store.session.options.length > 0" class="vote-grid" :class="{ 'is-many': store.session.options.length > 4 }">
      <button
        v-for="(opt, i) in store.session.options"
        :key="opt"
        type="button"
        class="vote-button"
        :class="{ 'is-pressed': pressed === opt }"
        :style="{ '--i': Math.min(i, 8) }"
        :title="formatOption(opt)"
        :aria-label="labelFor(opt)"
        @click="vote(opt)"
      >
        <Emoji :emoji="opt" size="1em" />
        <span
          v-for="b in bursts.filter((x) => x.opt === opt)"
          :key="b.id"
          class="burst emoji"
          aria-hidden="true"
          :style="{ '--from': b.from, '--drift': b.drift, '--tilt': b.tilt, '--lift': b.lift, '--size': b.size, '--delay': b.delay }"
          >{{ opt }}</span
        >
      </button>
    </div>
    <p v-if="store.session.options.length === 0">There are no emoji to send in this session.</p>
    <p class="react-sent" aria-hidden="true">{{ store.sent === 0 ? "" : store.sent === 1 ? "1 reaction sent 🙌" : `${store.sent} reactions sent 🙌` }}</p>
    <p class="visually-hidden" role="status">{{ announcement }}</p>
    <div class="react-foot">
      <span>Session <span class="join-code">{{ sessionId }}</span></span>
      <button type="button" class="quiet-button" @click="leaveSession">
        <Icon name="sign-out" />
        <span>Leave</span>
      </button>
    </div>
  </template>
</template>

<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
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

// Little copies that fly up from the button you tapped (the desktop overlay does the real celebration).
let burstId = 0;
const bursts = ref<{ id: number; opt: string; from: string; drift: string; tilt: string; lift: string; size: string; delay: string }[]>([]);
const spread = (range: number) => Math.round((Math.random() - 0.5) * range);
function burst(opt: string) {
  const made = [0, 1, 2].map((n) => ({
    id: burstId++,
    opt,
    from: `${50 + spread(40)}%`,
    drift: `${spread(120)}px`,
    tilt: `${spread(50)}deg`,
    lift: `-${140 + Math.round(Math.random() * 160)}px`,
    size: `${n === 0 ? 2.8 : 1.7}rem`,
    delay: `${n * 60}ms`,
  }));
  bursts.value.push(...made);
  const ids = new Set(made.map((b) => b.id));
  setTimeout(() => (bursts.value = bursts.value.filter((b) => !ids.has(b.id))), 1050);
}

const announcement = ref("");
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
  // Counted as sent at once; sending, and trying again, happen behind the screen.
  store.countTap();
  // The number keeps a repeat of the same emoji from being silent to a screen reader.
  announcement.value = `${labelFor(opt)} sent (${store.sent})`;
  void store.castVote(opt);
}

// The session is over for this person: the screen of the code says why.
watch(
  () => store.notice,
  (notice) => {
    if (notice) void router.replace({ name: "Start", params: { id: notice.id } });
  },
);

/** Someone who came by a link stays off the site; someone who typed the code goes back to where they typed it. */
function leaveSession() {
  if (store.direct) {
    store.end("left");
  } else {
    store.leave();
    void router.push({ name: "Start", params: { id: "" } });
  }
}
</script>
