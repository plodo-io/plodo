<template>
  <div id="app" :class="{ 'is-focused': focused }">
    <a v-if="site" class="skip-link button is-glass" href="#main" @click.prevent="focusMain">Skip to content</a>
    <TopBar v-if="site" />
    <header v-if="focused" class="join-top"><Logo /></header>
    <main id="main" ref="main" class="main" tabindex="-1">
      <router-view />
    </main>
    <footer v-if="focused" class="join-foot">
      <!-- New tabs: following a link must not take anyone out of the talk they are reacting to. -->
      <a href="/start" target="_blank" rel="noopener">Giving a talk? Use plodo in your own presentations<span class="visually-hidden"> (opens in a new tab)</span></a>
      <nav aria-label="Legal">
        <a href="/privacy" target="_blank" rel="noopener">Privacy<span class="visually-hidden"> (opens in a new tab)</span></a>
        <a href="/terms" target="_blank" rel="noopener">Terms<span class="visually-hidden"> (opens in a new tab)</span></a>
      </nav>
    </footer>
    <footer v-if="site" class="site-footer">
      <div class="container">
        <Logo :height="24" />
        <nav aria-label="Footer">
          <RouterLink to="/privacy">Privacy</RouterLink>
          <RouterLink to="/terms">Terms</RouterLink>
          <a href="https://github.com/plodo-io/plodo">Source on GitHub</a>
          <a href="https://github.com/plodo-io/plodo/issues">Send feedback</a>
          <a href="mailto:hello@thinkability.dk">Contact</a>
        </nav>
        <p class="colophon">
          Built in
          <svg class="flag" viewBox="0 0 37 28" role="img" aria-label="Denmark">
            <rect width="37" height="28" fill="#c8102e" />
            <path d="M12 0h4v12h21v4H16v12h-4V16H0v-4h12z" fill="#fff" />
          </svg>
          by Lars Baunwall · © 2019–2026 thinkability ApS
        </p>
      </div>
    </footer>
    <Toast />
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useRoute } from "vue-router";
import TopBar from "./components/TopBar.vue";
import Toast from "./components/Toast.vue";
import Logo from "./components/Logo.vue";

const route = useRoute();
// The audience (a join link, or a session they are in) gets one screen with no site menu.
const focused = computed(() => route.name === "Session" || (route.name === "Start" && !!route.params.id));
// Until the first route is known neither is shown, so the menu does not flash on a join link.
const site = computed(() => route.matched.length > 0 && !focused.value);

const main = ref<HTMLElement | null>(null);
// Move the focus rather than follow "#main", which would leave the fragment in the address.
const focusMain = () => main.value?.focus();
</script>
