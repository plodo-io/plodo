/// <reference path="../../node_modules/@cloudflare/vitest-plugin/types/cloudflare-test.d.ts" />
// The Worker's bindings for `cloudflare:workers` in tests.
declare namespace Cloudflare {
  interface Env extends import("../../src/worker/env").Env {}
  interface GlobalProps {
    mainModule: typeof import("../../src/worker/index");
  }
}
