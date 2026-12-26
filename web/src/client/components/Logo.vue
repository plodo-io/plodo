<template>
  <picture>
    <!-- On a dark page the word is white and the ".io" white at 60 %; the drawing is the same. -->
    <source srcset="../assets/logo-dark.svg" media="(prefers-color-scheme: dark)" />
    <img src="../assets/logo.svg" alt="plodo" :height="height" />
  </picture>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ height?: number }>(), { height: 26 });
</script>
