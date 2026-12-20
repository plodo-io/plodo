import type { Env } from "./env";

/** CORS for the REST routes: an allow-list, credentials, the headers the clients send (plan section 2.6). */
export function corsHeaders(request: Request, env: Env): Headers {
  const h = new Headers();
  const origin = request.headers.get("Origin");
  if (!origin) return h;
  h.append("Vary", "Origin");
  const allowed = env.CORS_ORIGINS.split(",").map((s) => s.trim());
  if (!allowed.includes(origin)) return h;
  h.set("Access-Control-Allow-Origin", origin);
  h.set("Access-Control-Allow-Credentials", "true");
  h.set("Access-Control-Expose-Headers", "Location");
  return h;
}

export function preflight(request: Request, env: Env): Response {
  const h = corsHeaders(request, env);
  if (h.has("Access-Control-Allow-Origin")) {
    h.set("Access-Control-Allow-Headers", request.headers.get("Access-Control-Request-Headers") ?? "Authorization, Content-Type, X-App-Version");
    h.set("Access-Control-Allow-Methods", "GET, POST, DELETE, OPTIONS");
    h.set("Access-Control-Max-Age", "600");
  }
  return new Response(null, { status: 204, headers: h });
}

export function withCors(res: Response, request: Request, env: Env): Response {
  const extra = corsHeaders(request, env);
  if ([...extra].length === 0) return res;
  const out = new Response(res.body, res);
  for (const [k, v] of extra) out.headers.append(k, v);
  return out;
}
