<template>
  <!-- A message as plodo says it: an emoji that pops in like a reaction, a few words, no box (docs/DESIGN.md). -->
  <p class="say">
    <Emoji :key="mark" class="pop" :emoji="mark" size="1.5rem" />
    <span>{{ text }}</span>
  </p>
</template>

<script setup lang="ts">
import Emoji from "./Emoji.vue";
defineProps<{ mark: string; text: string }>();
</script>
