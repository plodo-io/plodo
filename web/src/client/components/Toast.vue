<template>
  <div class="toast-host" aria-live="polite" role="status">
    <Say v-if="state.visible" class="toast" :mark="state.mark" :text="state.message" />
  </div>
</template>

<script setup lang="ts">
import Say from "./Say.vue";
import { useToast } from "../composables/toast";
const { state } = useToast();
</script>
