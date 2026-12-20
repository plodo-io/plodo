import { defineConfig } from "vitest/config";
import { cloudflareTest } from "@cloudflare/vitest-plugin";

// A 32-byte test secret, base64. Never used outside tests.
const TEST_SECRET = "dGVzdC1zZWNyZXQtMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NQ==";

export default defineConfig({
  plugins: [
    cloudflareTest({
      wrangler: { configPath: "./wrangler.jsonc" },
      miniflare: { bindings: { JWT_SECRET: TEST_SECRET, KEEPALIVE_SECONDS: "1" } },
    }),
  ],
  test: { include: ["test/worker/**/*.test.ts"] },
});
