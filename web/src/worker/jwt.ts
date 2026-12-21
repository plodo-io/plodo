/** HS256 tokens with Web Crypto (plan section 5.1). Claims are the .NET API's: session_id, audience_id, role, + epoch. */

export type Role = "Host" | "Audience";

export interface Claims {
  session_id: string;
  audience_id: string;
  role: Role;
  epoch: string;
  iat: number;
  nbf: number;
  exp: number;
}

const ROLE_URI = "http://schemas.microsoft.com/ws/2008/06/identity/claims/role";
const MAX_TOKEN_BYTES = 4096;
const MIN_SECRET_BYTES = 32;

function b64urlEncode(bytes: Uint8Array): string {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function b64urlDecode(text: string): Uint8Array<ArrayBuffer> {
  const b64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const bin = atob(b64 + "=".repeat((4 - (b64.length % 4)) % 4));
  const out = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

async function importKey(secretB64: string, usage: "sign" | "verify"): Promise<CryptoKey> {
  const bin = atob(secretB64);
  // A key shorter than the hash output is weaker than the algorithm: refuse to sign or verify with one.
  if (bin.length < MIN_SECRET_BYTES) throw new Error(`JWT secret must be at least ${MIN_SECRET_BYTES} random bytes (base64)`);
  const raw = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) raw[i] = bin.charCodeAt(i);
  return crypto.subtle.importKey("raw", raw, { name: "HMAC", hash: "SHA-256" }, false, [usage]);
}

const enc = new TextEncoder();

function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

export async function issueToken(
  secretB64: string,
  claims: { sessionId: string; audienceId: string; role: Role; epoch: string },
  lifetimeSeconds: number,
  now = Math.floor(Date.now() / 1000),
): Promise<string> {
  const head = b64urlEncode(enc.encode(JSON.stringify({ alg: "HS256", typ: "JWT" })));
  const payload: Claims = {
    session_id: claims.sessionId,
    audience_id: claims.audienceId,
    role: claims.role,
    epoch: claims.epoch,
    iat: now,
    nbf: now,
    exp: now + lifetimeSeconds,
  };
  const body = b64urlEncode(enc.encode(JSON.stringify(payload)));
  const sig = await crypto.subtle.sign("HMAC", await importKey(secretB64, "sign"), enc.encode(`${head}.${body}`));
  return `${head}.${body}.${b64urlEncode(new Uint8Array(sig))}`;
}

/** The claims of a token signed by one of `secrets` that is neither expired nor early, else null. */
export async function verifyToken(
  token: string,
  secrets: string[],
  now = Math.floor(Date.now() / 1000),
): Promise<Claims | null> {
  if (token.length > MAX_TOKEN_BYTES) return null;
  const parts = token.split(".");
  if (parts.length !== 3) return null;
  let header: unknown;
  let payload: unknown;
  let sig: Uint8Array<ArrayBuffer>;
  try {
    header = JSON.parse(new TextDecoder().decode(b64urlDecode(parts[0])));
    payload = JSON.parse(new TextDecoder().decode(b64urlDecode(parts[1])));
    sig = b64urlDecode(parts[2]);
  } catch {
    return null;
  }
  // `null`, a number or an array is valid JSON and would throw on the property reads below: only objects are tokens.
  if (!isObject(header) || !isObject(payload)) return null;
  if (header.alg !== "HS256") return null;
  const signed = enc.encode(`${parts[0]}.${parts[1]}`);
  let valid = false;
  for (const secret of secrets) {
    if (secret && (await crypto.subtle.verify("HMAC", await importKey(secret, "verify"), sig, signed))) valid = true;
  }
  if (!valid) return null;
  const role = payload.role ?? payload[ROLE_URI];
  const { session_id, audience_id, epoch, iat, nbf, exp } = payload;
  if (typeof session_id !== "string" || typeof audience_id !== "string") return null;
  if (role !== "Host" && role !== "Audience") return null;
  if (typeof exp !== "number" || exp <= now) return null;
  if (typeof nbf === "number" && nbf > now + 5) return null;
  return {
    session_id,
    audience_id,
    role,
    epoch: typeof epoch === "string" ? epoch : "",
    iat: typeof iat === "number" ? iat : 0,
    nbf: typeof nbf === "number" ? nbf : 0,
    exp,
  };
}
