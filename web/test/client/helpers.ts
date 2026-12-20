import { vi } from "vitest";
import { createMemoryHistory } from "vue-router";
import { createPinia, setActivePinia } from "pinia";
import { createAppRouter } from "../../src/client/router";
import { resetApiConfig } from "../../src/client/api/client";
import { useToast } from "../../src/client/composables/toast";

export interface Call {
  url: string;
  method: string;
  headers: Record<string, string>;
  body: unknown;
}

type Handler = (call: Call) => { status?: number; json?: unknown };

/** Replaces global fetch. /cfg.json answers {"baseURL":"/v1"} unless the handler overrides it. */
export function mockFetch(handler: Handler) {
  const calls: Call[] = [];
  const fn = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const call: Call = {
      url: String(input),
      method: init?.method ?? "GET",
      headers: (init?.headers ?? {}) as Record<string, string>,
      body: init?.body ? JSON.parse(String(init.body)) : undefined,
    };
    if (call.url === "/cfg.json") return new Response(JSON.stringify({ baseURL: "/v1" }), { status: 200 });
    calls.push(call);
    const r = handler(call);
    const status = r.status ?? 200;
    return new Response(r.json === undefined ? null : JSON.stringify(r.json), {
      status,
      headers: { "content-type": status >= 400 ? "application/problem+json" : "application/json" },
    });
  });
  vi.stubGlobal("fetch", fn);
  return calls;
}

export function setup() {
  resetApiConfig();
  const pinia = createPinia();
  setActivePinia(pinia);
  const router = createAppRouter(createMemoryHistory());
  useToast().hide();
  return { pinia, router };
}

export const flush = () => new Promise((r) => setTimeout(r, 0));
