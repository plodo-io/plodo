<template>
  <div class="join-stage">
    <div v-if="state === 'connecting'" role="status">
      <div class="join-loader" aria-hidden="true">
        <Emoji emoji="👍" size="1em" /><Emoji emoji="❤️" size="1em" /><Emoji emoji="🎉" size="1em" />
      </div>
      <h1 ref="heading" tabindex="-1">Joining…</h1>
      <p>Session <span class="join-code">{{ code }}</span></p>
      <template v-if="slow">
        <Say v-bind="WAITING.slow" />
        <button type="button" class="button is-glass" @click="connect">Try now</button>
      </template>
    </div>

    <div v-else class="join-card">
      <Emoji class="join-mark" :emoji="SCREENS[state].mark" size="3.5rem" />
      <h1 ref="heading" tabindex="-1">{{ SCREENS[state].title }}</h1>
      <p>{{ SCREENS[state].text }}</p>
      <SessionConnect v-if="state === 'code' || state === 'notFound'" :id="code" />
      <template v-else-if="state === 'ended'">
        <p>Have a new code?</p>
        <SessionConnect />
      </template>
      <button v-else type="button" class="button is-primary is-large" @click="connect">
        {{ state === "left" ? "Join again" : "Try now" }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useRouter } from "vue-router";
import Emoji from "./Emoji.vue";
import Say from "./Say.vue";
import SessionConnect from "./SessionConnect.vue";
import { ApiError, api } from "../api/client";
import { CODE_LENGTH, formatCode } from "../lib/code";
import { JOIN_WAITS, QUIET_TRIES, isPassing, waitMs, whenBack } from "../lib/retry";
import { SLOW_MS, WAITING, troubleOf } from "../lib/trouble";
import { useSessionStore } from "../stores/session";

const SCREENS = {
  code: { mark: "🔢", title: "Enter the session code", text: "This link's code is incomplete. Type the one your presenter shows." },
  notFound: { mark: "🔍", title: "We can't find that session", text: "Check the code with your presenter. The session may also have ended." },
  busy: { title: "Hang on a moment", ...WAITING.busy },
  ours: { title: "Give us a moment", ...WAITING.ours },
  unreachable: { title: "We couldn't connect", ...WAITING.unreachable },
  // The title says it already.
  offline: { ...WAITING.offline, title: "You're offline", text: "We'll get you in once you're back." },
  ended: { mark: "👏", title: "This session has ended", text: "Thanks for joining in." },
  left: { mark: "👋", title: "You've left the session", text: "You can jump back in whenever you like." },
} as const;

const props = defineProps<{ id: string }>();
const store = useSessionStore();
const router = useRouter();

const code = ref("");
const state = ref<keyof typeof SCREENS | "connecting">("connecting");
const heading = ref<HTMLElement | null>(null);

// Only the latest attempt may change the screen: the address can change, or the screen be left, while a join is on its way.
let attempt = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let retries = 0;
/** The join is taking long enough to say so. */
const slow = ref(false);
let slowTimer: ReturnType<typeof setTimeout> | undefined;
let stopWaiting = () => {};
/** Gives up the try on its way and the one that is waiting. */
function giveUp() {
  attempt++;
  clearTimeout(timer);
  stopWaiting();
}
onBeforeUnmount(() => {
  giveUp();
  clearTimeout(slowTimer);
});

async function show(next: typeof state.value) {
  state.value = next;
  await nextTick();
  heading.value?.focus({ preventScroll: true });
}

const enter = () => router.replace({ name: "Session", params: { id: code.value } });

/** The person asks, or a new code arrives: the retries start over. */
function connect() {
  retries = 0;
  slow.value = false;
  clearTimeout(slowTimer);
  slowTimer = setTimeout(() => (slow.value = true), SLOW_MS);
  return tryJoin();
}

/** One try. Anything but "no such session" is tried again by itself: soon at first, then at a calm pace. */
async function tryJoin(quietly = false) {
  giveUp();
  const mine = attempt;
  const id = code.value;
  store.clearNotice();
  // A retry leaves the busy screen as it is: no flicker, and the focus stays where the person put it.
  if (!quietly) void show("connecting");
  try {
    const res = await api.joinSession(id);
    if (mine !== attempt) return;
    store.adopt(id, res, true);
    await enter();
  } catch (e) {
    if (mine !== attempt) return;
    const status = e instanceof ApiError ? e.status : 0;
    const wait = isPassing(status) ? JOIN_WAITS[retries++] : undefined;
    // Once something is being said, coming back online or looking at the page cuts the wait short.
    if (wait && retries <= QUIET_TRIES) timer = setTimeout(() => void tryJoin(true), waitMs(wait));
    else if (status !== 404) stopWaiting = whenBack(() => void tryJoin(true), wait);
    if (wait && retries <= QUIET_TRIES) return;
    const next = status === 404 ? "notFound" : troubleOf(status);
    if (next !== state.value) void show(next);
  }
}

watch(
  () => props.id,
  (id) => {
    giveUp();
    code.value = formatCode(id);
    if (store.notice?.id === code.value) void show(store.notice.kind);
    else if (code.value.length !== CODE_LENGTH) void show("code");
    else if (store.isAuthenticated && store.session?.id === code.value) void enter();
    else void connect();
  },
  { immediate: true },
);
</script>
