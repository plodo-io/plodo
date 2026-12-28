<template>
  <div>
    <div v-if="store.latestDownload" class="buttons">
      <a
        v-for="(d, i) in downloads"
        :key="d.os"
        :href="d.href"
        class="button is-large"
        :class="i === 0 ? 'is-primary' : 'is-glass'"
      >
        <span class="icon"><Icon :name="d.icon" /></span>
        <span>
          {{ i === 0 ? `Download for ${d.os}` : d.os }}
          <span class="meta">v{{ store.latestDownload.version }}</span>
        </span>
      </a>
    </div>
    <div v-else-if="failed" class="download-status glass">
      Could not fetch the latest version. Get it from the
      <strong><a href="https://github.com/plodo-io/plodo/releases">releases page on GitHub</a></strong>.
    </div>
    <div v-else class="download-status glass">
      Finding the latest version on <strong><a href="https://github.com/plodo-io/plodo/releases">GitHub</a></strong>…
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Icon from "./Icon.vue";
import { useSessionStore } from "../stores/session";

const store = useSessionStore();
const failed = ref(false);

// The visitor's own system first.
const onWindows = typeof navigator !== "undefined" && /Windows/i.test(navigator.userAgent);
const downloads = computed(() => {
  if (!store.latestDownload) return [];
  // The Worker redirects to the release's file (and counts the click).
  const mac = { os: "macOS", icon: "apple" as const, href: "/go/macos" };
  const win = { os: "Windows", icon: "windows" as const, href: "/go/windows" };
  return onWindows ? [win, mac] : [mac, win];
});

onMounted(async () => {
  try {
    await store.fetchLatestDownload();
  } catch {
    failed.value = true;
  }
});
</script>
