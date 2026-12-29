<template>
  <div>
    <input
      :value="code"
      class="code-input"
      type="text"
      inputmode="text"
      maxlength="7"
      autocorrect="off"
      autocapitalize="characters"
      autocomplete="off"
      spellcheck="false"
      placeholder="ABC-123"
      aria-label="Session code"
      @input="onInput"
      @keydown.enter="joinSession"
    />
    <button class="button is-primary is-large" :disabled="!ready || busy" @click="joinSession">
      <span class="icon"><Icon name="play" /></span>
      <span aria-live="polite">{{ !busy ? "Join" : retrying ? "Still trying…" : "Joining…" }}</span>
    </button>
    <div role="status">
      <template v-if="waiting">
        <Say v-bind="WAITING[waiting]" />
        <button type="button" class="quiet-button try-now" @click="tryNow">Try now</button>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import Icon from "./Icon.vue";
import Say from "./Say.vue";
import { CODE_LENGTH, formatCode } from "../lib/code";
import { QUIET_TRIES } from "../lib/retry";
import { SLOW_MS, WAITING, troubleOf, type Trouble } from "../lib/trouble";
import { useSessionStore } from "../stores/session";

const props = defineProps<{ id?: string }>();
const code = ref(formatCode(props.id ?? ""));
const busy = ref(false);
const retrying = ref(false);
/** What is said once a join is slow, or the quiet tries are over. */
const waiting = ref<keyof typeof WAITING | "">("");
let slowTimer: ReturnType<typeof setTimeout> | undefined;
// Only the latest attempt counts. Leaving the screen or changing the code gives up the one on its way, at once.
let attempt = 0;
onBeforeUnmount(() => {
  attempt++;
  clearTimeout(slowTimer);
});
const ready = computed(() => code.value.length === CODE_LENGTH);
const store = useSessionStore();
const router = useRouter();
const route = useRoute();

watch(() => props.id, (id) => (code.value = formatCode(id ?? "")));
watch(code, () => {
  attempt++;
  busy.value = retrying.value = false;
  waiting.value = "";
  clearTimeout(slowTimer);
});

function onInput(e: Event) {
  const el = e.target as HTMLInputElement;
  code.value = formatCode(el.value);
  el.value = code.value; // the browser value can differ from the model when characters were rejected
}

async function joinSession() {
  if (!ready.value || busy.value) return;
  busy.value = true;
  retrying.value = false;
  waiting.value = "";
  let trouble: Trouble | undefined;
  clearTimeout(slowTimer);
  slowTimer = setTimeout(() => (waiting.value = trouble ?? "slow"), SLOW_MS);
  const id = code.value;
  const mine = ++attempt;
  try {
    // On the screen of a join link the code replaces the link's, so Back does not return to the dead one.
    const fromLink = route.name === "Start" && !!route.params.id;
    const watching = {
      retrying: (status: number, tries: number) => {
        retrying.value = true;
        trouble = troubleOf(status);
        if (tries >= QUIET_TRIES || waiting.value) waiting.value = trouble;
      },
      cancelled: () => mine !== attempt,
    };
    if (await store.join(id, fromLink, watching)) {
      await router[fromLink ? "replace" : "push"]({ name: "Session", params: { id } });
    }
  } finally {
    if (mine === attempt) {
      busy.value = false;
      waiting.value = "";
      clearTimeout(slowTimer);
    }
  }
}

/** Gives up the try that is waiting and starts over. */
function tryNow() {
  attempt++;
  busy.value = false;
  void joinSession();
}
</script>
