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
      <p>{{ SCREENS[state].text }}</p>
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
  code: { mark: "🔢", title: "Enter the session code", text: "The link has no complete code. Type the one your presenter shows." },
  notFound: { mark: "🔍", title: "We can't find that session", text: "Check the code with your presenter. The session may also have ended." },
  busy: { mark: "⏳", title: "Hang on a moment", text: "Too many requests right now. Wait a minute, then try again." },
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
onBeforeUnmount(() => attempt++);

async function show(next: typeof state.value) {
  state.value = next;
  await nextTick();
  heading.value?.focus({ preventScroll: true });
}

const enter = () => router.replace({ name: "Session", params: { id: code.value } });

/** One try per call: a failure waits for the person, it is never retried by itself. */
async function connect() {
  const mine = ++attempt;
  const id = code.value;
  store.clearNotice();
  void show("connecting");
  try {
    const res = await api.joinSession(id);
    if (mine !== attempt) return;
    store.adopt(id, res, true);
    await enter();
  } catch (e) {
    if (mine !== attempt) return;
    const status = e instanceof ApiError ? e.status : 0;
    void show(status === 404 ? "notFound" : status === 429 ? "busy" : "offline");
  }
}

watch(
  () => props.id,
  (id) => {
    attempt++;
    code.value = formatCode(id);
    if (store.notice?.id === code.value) void show(store.notice.kind);
    else if (code.value.length !== CODE_LENGTH) void show("code");
    else if (store.isAuthenticated && store.session?.id === code.value) void enter();
    else void connect();
  },
  { immediate: true },
);
</script>
