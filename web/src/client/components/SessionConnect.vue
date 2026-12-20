<template>
  <div>
    <input
      :value="code"
      class="code-input"
      type="text"
      inputmode="text"
      maxlength="9"
      autocorrect="off"
      autocapitalize="characters"
      autocomplete="off"
      spellcheck="false"
      placeholder="ABCD-1234"
      aria-label="Session code"
      @input="onInput"
      @keydown.enter="joinSession"
    />
    <button class="button is-primary is-large" :disabled="!ready || busy" @click="joinSession">
      <span class="icon"><Icon name="play" /></span>
      <span>Join</span>
    </button>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRouter } from "vue-router";
import Icon from "./Icon.vue";
import { CODE_LENGTH, formatCode } from "../lib/code";
import { useSessionStore } from "../stores/session";

const props = defineProps<{ id?: string }>();
const code = ref(formatCode(props.id ?? ""));
const busy = ref(false);
const ready = computed(() => code.value.length === CODE_LENGTH);
const store = useSessionStore();
const router = useRouter();

watch(() => props.id, (id) => (code.value = formatCode(id ?? "")));

function onInput(e: Event) {
  const el = e.target as HTMLInputElement;
  code.value = formatCode(el.value);
  el.value = code.value; // the browser value can differ from the model when characters were rejected
}

async function joinSession() {
  if (!ready.value || busy.value) return;
  busy.value = true;
  try {
    if (await store.join(code.value)) await router.push({ name: "Session", params: { id: code.value } });
  } finally {
    busy.value = false;
  }
}
</script>
