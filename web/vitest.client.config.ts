import { defineConfig } from "vitest/config";
import vue from "@vitejs/plugin-vue";

// Component tests for src/client (jsdom). Separate from vitest.config.ts, which runs the Worker suite.
export default defineConfig({
  plugins: [vue()],
  test: { environment: "jsdom", include: ["test/client/**/*.test.ts"], css: false, setupFiles: ["test/client/setup.ts"] },
});
