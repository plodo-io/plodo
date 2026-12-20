/** Input rules (plan section 5.2): the .NET rule exactly, plus limits no client reaches. */

/** Every UTF-16 code unit above 0x7F, at least one. Without the `u` flag: code-unit semantics, as .NET's regex. */
const NON_ASCII = /^[^\u0000-\u007F]+$/;

export const MAX_OPTIONS = 64;
export const MAX_OPTION_UNITS = 64;
export const MAX_BODY_BYTES = 16 * 1024;

export function isValidEmojiText(s: unknown): s is string {
  return typeof s === "string" && s.length <= MAX_OPTION_UNITS && NON_ASCII.test(s);
}

export type Parsed<T> = { ok: true; value: T } | { ok: false };

export function parseOptions(body: unknown): Parsed<string[]> {
  if (typeof body !== "object" || body === null) return { ok: false };
  const list = (body as { votingOptions?: unknown }).votingOptions;
  if (!Array.isArray(list) || list.length > MAX_OPTIONS) return { ok: false };
  if (!list.every(isValidEmojiText)) return { ok: false };
  return { ok: true, value: list.map((o) => o.toLowerCase()) };
}

export function parseVote(body: unknown): Parsed<string> {
  if (typeof body !== "object" || body === null) return { ok: false };
  const v = (body as { vote?: unknown }).vote;
  return isValidEmojiText(v) ? { ok: true, value: v.toLowerCase() } : { ok: false };
}

/** `application/json` with any parameters, `text/json`, and `application/*+json`, case-insensitive. */
export function isJsonContentType(value: string | null): boolean {
  if (!value) return false;
  const type = value.split(";")[0].trim().toLowerCase();
  return type === "application/json" || type === "text/json" || /^application\/.+\+json$/.test(type);
}

/**
 * The JSON body, or `undefined` when it is empty, too large, or not JSON. A declared length over the limit is refused before
 * a byte is read, and a body without one is read chunk by chunk and abandoned at the limit, so a large upload never sits in memory.
 */
export async function readJson(request: Request): Promise<unknown | undefined> {
  const declared = Number(request.headers.get("Content-Length"));
  if (Number.isFinite(declared) && declared > MAX_BODY_BYTES) return undefined;
  const reader = request.body?.getReader();
  if (!reader) return undefined;
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > MAX_BODY_BYTES) {
      await reader.cancel().catch(() => {});
      return undefined;
    }
    chunks.push(value);
  }
  if (total === 0) return undefined;
  const all = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    all.set(c, at);
    at += c.byteLength;
  }
  try {
    return JSON.parse(new TextDecoder().decode(all));
  } catch {
    return undefined;
  }
}

/** `latest` or a release tag: it goes into a GitHub URL, so it starts with a letter or digit and has no `..`. */
export const APP_VERSION_RE = /^(latest|[A-Za-z0-9](?!.*\.\.)[A-Za-z0-9._-]{0,39})$/;
