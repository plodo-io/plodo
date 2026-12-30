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
    <!-- Our own tap (github.com/plodo-io/homebrew-tap): it needs nothing from the request above. -->
    <p v-if="onMac" class="fine-print brew">
      or <code>{{ brew }}</code>
      <button type="button" aria-live="polite" @click="copy">{{ copied ? "Copied" : "Copy" }}</button>
    </p>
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
// An iPad's Safari calls itself a Macintosh; a Mac has no touch screen.
const onMac = typeof navigator !== "undefined" && /Macintosh/.test(navigator.userAgent) && !(navigator.maxTouchPoints > 1);

const brew = "brew install plodo-io/tap/plodo";
const copied = ref(false);

async function copy() {
  try {
    await navigator.clipboard.writeText(brew);
  } catch {
    return; // Refused or not there: the command is on the screen to select.
  }
  copied.value = true;
  setTimeout(() => (copied.value = false), 1600);
}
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

<style scoped>
.brew code {
  padding: 0;
  background: none;
  font-family: var(--font-mono);
  color: var(--ink);
  user-select: all;
}
.brew button {
  margin-left: 0.35rem;
  padding: 0;
  border: 0;
  background: none;
  font: inherit;
  font-weight: 600;
  color: var(--accent);
  cursor: pointer;
}
</style>
