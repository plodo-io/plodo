<template>
  <div class="faq-item">
    <h3 style="margin: 0">
      <button
        type="button"
        class="faq-trigger"
        :id="`${uid}-trigger`"
        :aria-expanded="open"
        :aria-controls="`${uid}-panel`"
        @click="emit('toggle')"
      >
        <span>{{ title }}</span>
        <Icon name="chevron" class="chevron" />
      </button>
    </h3>
    <div v-show="open" :id="`${uid}-panel`" role="region" :aria-labelledby="`${uid}-trigger`" class="faq-panel">
      <!-- eslint-disable-next-line vue/no-v-html -- hard-coded copy, never user input -->
      <p v-html="text" @click="onLinkClick"></p>
    </div>
  </div>
</template>

<script setup lang="ts">
import { useId } from "vue";
import { useRouter } from "vue-router";
import Icon from "./Icon.vue";

defineProps<{ title: string; text: string; open: boolean }>();
const emit = defineEmits<{ toggle: [] }>();
const uid = useId();

const router = useRouter();

// The answers are HTML strings, so their links cannot be RouterLinks or carry handlers of their own.
function onLinkClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest("a");
  if (!a) return;
  // A section of this page: scroll to it, without a fragment in the address.
  if (a.dataset.scroll) {
    e.preventDefault();
    document.getElementById(a.dataset.scroll)?.scrollIntoView({ behavior: "smooth" });
    return;
  }
  // Another page of the site: stay in the app. A modified click (new tab or window) is the browser's.
  const href = a.getAttribute("href");
  if (!href?.startsWith("/") || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  e.preventDefault();
  void router.push(href);
}
</script>

<style scoped>
.chevron {
  width: 1.4rem;
  height: 1.4rem;
}
</style>
