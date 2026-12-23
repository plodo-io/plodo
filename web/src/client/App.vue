<template>
  <div id="app">
    <a class="skip-link button is-glass" href="#main" @click.prevent="focusMain">Skip to content</a>
    <TopBar />
    <div id="main" ref="main" class="main" tabindex="-1">
      <router-view />
    </div>
    <footer class="site-footer">
      <div class="container">
        <Logo :height="24" />
        <nav aria-label="Footer">
          <a href="#/privacy">Privacy</a>
          <a href="#/terms">Terms</a>
          <a href="https://github.com/plodo-io/plodo">Source on GitHub</a>
          <a href="https://github.com/plodo-io/plodo/issues">Send feedback</a>
        </nav>
        <p style="margin-top: 1rem">Made in Denmark. Free and open source.</p>
      </div>
    </footer>
    <Toast />
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import TopBar from "./components/TopBar.vue";
import Toast from "./components/Toast.vue";
import Logo from "./components/Logo.vue";

const main = ref<HTMLElement | null>(null);
// A plain "#main" link would collide with the hash router.
const focusMain = () => main.value?.focus();
</script>
