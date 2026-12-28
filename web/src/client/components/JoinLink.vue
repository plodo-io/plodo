<template>
  <div class="join-stage">
    <div v-if="state === 'connecting'" role="status">
      <div class="join-loader" aria-hidden="true">
        <Emoji emoji="👍" size="1em" /><Emoji emoji="❤️" size="1em" /><Emoji emoji="🎉" size="1em" />
      </div>
      <h1 ref="heading" tabindex="-1">Joining…</h1>
      <p>Session <span class="join-code">{{ code }}</span></p>
    </div>

    <div v-else class="join-card glass">
      <Emoji class="join-mark" :emoji="SCREENS[state].mark" size="3.5rem" />
      <h1 ref="heading" tabindex="-1">{{ SCREENS[state].title }}</h1>
      <p>{{ state === "busy" && retrying ? "It's busy right now. We'll keep trying." : SCREENS[state].text }}</p>
      <SessionConnect v-if="state === 'code' || state === 'notFound'" :id="code" />
      <template v-else-if="state === 'ended'">
        <p>Have a new code?</p>
        <SessionConnect />
      </template>
      <button v-else type="button" class="button is-primary is-large" @click="connect">
        {{ state === "left" ? "Join again" : "Try again" }}
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useRouter } from "vue-router";
import Emoji from "./Emoji.vue";
import SessionConnect from "./SessionConnect.vue";
import { ApiError, api } from "../api/client";
import { CODE_LENGTH, formatCode } from "../lib/code";
import { useSessionStore } from "../stores/session";

const SCREENS = {
  code: { mark: "🔢", title: "Enter the session code", text: "This link's code is incomplete. Type the one your presenter shows." },
  notFound: { mark: "🔍", title: "We can't find that session", text: "Check the code with your presenter. The session may also have ended." },
  busy: { mark: "⏳", title: "Hang on a moment", text: "It's busy right now. Wait a minute, then try again." },
  offline: { mark: "📡", title: "We couldn't connect", text: "Check your internet connection and try again." },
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
const retrying = ref(false);
onBeforeUnmount(() => {
  attempt++;
  clearTimeout(timer);
});

// A whole hall behind one address can be more than the server takes in a minute (429). Those are tried again by themselves,
// spread out at random and further apart each time: [shortest, longest] wait in seconds, 95 to 150 s in all, so more than one of
// the server's one-minute windows. Few on purpose: a hall that opens a dead link gets 429 too, and every try costs a request.
const RETRY_WAITS: [number, number][] = [
  [5, 15],
  [15, 30],
  [30, 45],
  [45, 60],
];

async function show(next: typeof state.value) {
  state.value = next;
  await nextTick();
  heading.value?.focus({ preventScroll: true });
}

const enter = () => router.replace({ name: "Session", params: { id: code.value } });

/** The person asks, or a new code arrives: the retries start over. */
function connect() {
  retries = 0;
  retrying.value = false;
  return tryJoin();
}

/** One try. Only "busy" is tried again by itself; every other failure waits for the person. */
async function tryJoin(quietly = false) {
  clearTimeout(timer);
  const mine = ++attempt;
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
    const next = status === 404 ? "notFound" : status === 429 ? "busy" : "offline";
    if (next !== state.value) void show(next);
    const wait = next === "busy" ? RETRY_WAITS[retries++] : undefined;
    retrying.value = wait !== undefined;
    if (wait) timer = setTimeout(() => void tryJoin(true), (wait[0] + Math.random() * (wait[1] - wait[0])) * 1_000);
  }
}

watch(
  () => props.id,
  (id) => {
    attempt++;
    clearTimeout(timer);
    code.value = formatCode(id);
    if (store.notice?.id === code.value) void show(store.notice.kind);
    else if (code.value.length !== CODE_LENGTH) void show("code");
    else if (store.isAuthenticated && store.session?.id === code.value) void enter();
    else void connect();
  },
  { immediate: true },
);
</script>
