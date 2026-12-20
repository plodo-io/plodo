<template>
  <div class="toast-host" aria-live="polite" role="status">
    <div v-if="state.visible" class="notification is-danger toast">
      <button class="delete" aria-label="Dismiss" @click="hide"></button>
      {{ state.message }}
    </div>
  </div>
</template>

<script setup lang="ts">
import { useToast } from "../composables/toast";
const { state, hide } = useToast();
</script>
