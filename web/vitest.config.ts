import { defineConfig } from "vitest/config";
import { cloudflareTest } from "@cloudflare/vitest-plugin";
import { fetch, Response, type Request } from "miniflare";

/** Tests never reach the real PostHog, whether or not they use the fake; every other request goes out as usual. */
function outboundService(request: Request) {
  if (/(^|\.)posthog\.com\.?$/.test(new URL(request.url).hostname)) return new Response("refused in tests", { status: 403 });
  return fetch(request);
}

// A 32-byte test secret, base64. Never used outside tests.
const TEST_SECRET = "dGVzdC1zZWNyZXQtMDEyMzQ1Njc4OWFiY2RlZjAxMjM0NQ==";

export default defineConfig({
  plugins: [
    cloudflareTest({
      wrangler: { configPath: "./wrangler.jsonc" },
      // POSTHOG_TOKEN: empty, so that a token in a developer's .dev.vars is not used.
      miniflare: { bindings: { JWT_SECRET: TEST_SECRET, KEEPALIVE_SECONDS: "1", POSTHOG_TOKEN: "" }, outboundService },
    }),
  ],
  test: { include: ["test/worker/**/*.test.ts"] },
});
