<template>
  <div>
    <div v-if="store.latestDownload" class="buttons">
      <a
        v-for="(d, i) in downloads"
        :key="d.os"
        :href="d.path"
        class="button is-large"
        :class="i === 0 ? 'is-primary' : 'is-glass'"
      >
        <span class="icon"><Icon :name="d.icon" /></span>
        <span>
          {{ i === 0 ? `Download for ${d.os}` : d.os }}
          <span class="meta">v{{ store.latestDownload.version }}</span>
        </span>
      </a>
      <p v-if="store.latestDownload.macOSIntel" class="fine-print intel-note">
        Mac with an Intel chip? <a :href="store.latestDownload.macOSIntel.path">Download for Intel</a>.
      </p>
    </div>
    <div v-else-if="failed" class="download-status glass">
      Could not fetch the latest version. Get it from the
      <strong><a href="https://github.com/plodo-io/plodo/releases">releases page on GitHub</a></strong>.
    </div>
    <div v-else class="download-status glass">
      Fetching the latest downloads from <strong><a href="https://github.com/plodo-io/plodo/releases">GitHub</a></strong>...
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
  const d = store.latestDownload;
  if (!d) return [];
  const mac = { os: "macOS", icon: "apple" as const, path: d.macOS.path };
  const win = { os: "Windows", icon: "windows" as const, path: d.windows.path };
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
