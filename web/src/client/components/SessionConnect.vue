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
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import Icon from "./Icon.vue";
import { CODE_LENGTH, formatCode } from "../lib/code";
import { useSessionStore } from "../stores/session";

const props = defineProps<{ id?: string }>();
const code = ref(formatCode(props.id ?? ""));
const busy = ref(false);
const retrying = ref(false);
// Leaving the screen or typing another code gives up the join that is on its way.
let gone = false;
onBeforeUnmount(() => (gone = true));
const ready = computed(() => code.value.length === CODE_LENGTH);
const store = useSessionStore();
const router = useRouter();
const route = useRoute();

watch(() => props.id, (id) => (code.value = formatCode(id ?? "")));

function onInput(e: Event) {
  const el = e.target as HTMLInputElement;
  code.value = formatCode(el.value);
  el.value = code.value; // the browser value can differ from the model when characters were rejected
}

async function joinSession() {
  if (!ready.value || busy.value) return;
  busy.value = true;
  retrying.value = false;
  const id = code.value;
  try {
    // On the screen of a join link the code replaces the link's, so Back does not return to the dead one.
    const fromLink = route.name === "Start" && !!route.params.id;
    const watching = { retrying: () => (retrying.value = true), cancelled: () => gone || code.value !== id };
    if (await store.join(id, fromLink, watching)) {
      await router[fromLink ? "replace" : "push"]({ name: "Session", params: { id } });
    }
  } finally {
    busy.value = false;
  }
}
</script>
