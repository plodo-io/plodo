<template>
  <div class="card glass">
    <span class="tile-icon"><Emoji :emoji="icon" size="1em" /></span>
    <h3>{{ title }}</h3>
    <p>{{ bodyText }}</p>
  </div>
</template>

<script setup lang="ts">
import Emoji from "./Emoji.vue";
defineProps<{ title: string; bodyText: string; icon: string }>();
</script>
