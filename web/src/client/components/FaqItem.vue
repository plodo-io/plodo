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
import Icon from "./Icon.vue";

defineProps<{ title: string; text: string; open: boolean }>();
const emit = defineEmits<{ toggle: [] }>();
const uid = useId();

// In-page links use data-scroll instead of "#id", which would collide with the hash router.
function onLinkClick(e: MouseEvent) {
  const a = (e.target as HTMLElement).closest<HTMLAnchorElement>("a[data-scroll]");
  if (!a) return;
  e.preventDefault();
  document.getElementById(a.dataset.scroll!)?.scrollIntoView({ behavior: "smooth" });
}
</script>

<style scoped>
.chevron {
  width: 1.4rem;
  height: 1.4rem;
}
</style>
