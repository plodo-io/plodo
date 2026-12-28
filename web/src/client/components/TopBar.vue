<template>
  <div class="nav-wrap">
    <nav class="nav glass" aria-label="Main">
      <a class="nav-brand" href="/start" @click.prevent="scrollTo('home')">
        <Logo />
      </a>
      <div id="plodo-menu" class="nav-links" :class="{ 'is-active': menuOpen }">
        <a href="/start" class="nav-link" @click.prevent="scrollTo('reactions')">The reactions</a>
        <a href="/start" class="nav-link" @click.prevent="scrollTo('where')">Live and remote</a>
        <a href="/start" class="nav-link" @click.prevent="scrollTo('how')">How it works</a>
        <a href="/start" class="nav-link" @click.prevent="scrollTo('faq')">FAQ</a>
        <a href="https://github.com/plodo-io/plodo" class="nav-link">GitHub</a>
      </div>
      <!-- Outside the menu: someone in an audience who typed plodo.io on a phone must find this at once. -->
      <a href="/start" class="button is-success nav-join" @click.prevent="scrollTo('join')">
        <span class="icon"><Icon name="play" /></span>
        <span>Join a session</span>
      </a>
      <button
        type="button"
        class="nav-burger"
        :class="{ 'is-active': menuOpen }"
        aria-label="Menu"
        :aria-expanded="menuOpen"
        aria-controls="plodo-menu"
        @click="menuOpen = !menuOpen"
      >
        <span aria-hidden="true"></span>
        <span aria-hidden="true"></span>
        <span aria-hidden="true"></span>
      </button>
    </nav>
  </div>
</template>

<script setup lang="ts">
import { ref, nextTick } from "vue";
import { useRoute, useRouter } from "vue-router";
import Icon from "./Icon.vue";
import Logo from "./Logo.vue";

const menuOpen = ref(false);
const route = useRoute();
const router = useRouter();

// The sections are on the start page only, so the links go there first and then scroll, without a fragment in the address.
async function scrollTo(id: string) {
  menuOpen.value = false;
  // The join card of a direct link (/start/<code>) has none of the other sections.
  if (route.name !== "Start" || (route.params.id && id !== "join")) {
    await router.push({ name: "Start", params: { id: "" } });
    await nextTick();
  }
  if (id === "home") window.scrollTo({ top: 0, behavior: "smooth" });
  else document.getElementById(id)?.scrollIntoView({ behavior: "smooth" });
}
</script>
