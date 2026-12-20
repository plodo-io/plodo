<template>
  <span class="emoji" :style="{ fontSize: size }" aria-hidden="true">{{ emoji }}</span>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ emoji: string; size?: string }>(), { size: "30px" });
</script>

<style>
.emoji {
  font-family: "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", sans-serif;
  line-height: 1;
  font-style: normal;
  display: inline-block;
}
</style>
