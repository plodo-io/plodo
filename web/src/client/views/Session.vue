<template>
  <div class="join-stage react">
    <h1 ref="heading" class="gradient-text" tabindex="-1">Tap to react</h1>
    <p class="lede">Your emoji pops up on the presenter's screen.</p>
    <FeedbackSession :sessionId="id" />
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import FeedbackSession from "../components/FeedbackSession.vue";
defineProps<{ id?: string }>();

const heading = ref<HTMLElement | null>(null);
onMounted(() => heading.value?.focus({ preventScroll: true }));
</script>
