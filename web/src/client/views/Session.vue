<template>
  <section class="session-page">
    <div class="container">
      <div class="session-card glass">
        <h1 class="gradient-text">Send a reaction</h1>
        <p class="lede">Tap an emoji. The presenter sees it on their screen right away.</p>
        <FeedbackSession :sessionId="id" />
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import FeedbackSession from "../components/FeedbackSession.vue";
defineProps<{ id?: string }>();
</script>
