// Byte ranges for the files under /media (the explainer video). Static assets answer a Range request with the whole file
// and a 200, and Safari (every browser on an iPhone) does not play a video from a server that does so. These paths
// therefore come to the Worker first (run_worker_first in wrangler.jsonc), which cuts the range out of the asset.

/** `bytes=a-b`, `bytes=a-` or `bytes=-n` for a file of `size` bytes: the first and last byte, "none" when it lies outside the file, null when it is not one such range. */
export function parseRange(header: string, size: number): { start: number; end: number } | "none" | null {
  const m = /^bytes=(\d*)-(\d*)$/.exec(header.trim());
  if (!m || (m[1] === "" && m[2] === "")) return null;
  if (m[1] === "") {
    const n = Number(m[2]);
    if (n === 0 || size === 0) return "none";
    return { start: Math.max(0, size - n), end: size - 1 };
  }
  const start = Number(m[1]);
  const end = m[2] === "" ? size - 1 : Math.min(Number(m[2]), size - 1);
  if (!Number.isSafeInteger(start) || start >= size || end < start) return "none";
  return { start, end };
}

/** The answer to `request` given the asset's own answer `full` (fetched without the Range header): 206 with the bytes asked for, else `full` with Accept-Ranges. */
export async function withRange(request: Request, full: Response): Promise<Response> {
  const type = full.headers.get("Content-Type") ?? "";
  // Not a file of ours: a 304, a miss, or the page the site answers unknown paths with.
  if (full.status !== 200 || type.startsWith("text/html")) return full;
  const headers = new Headers(full.headers);
  headers.set("Accept-Ranges", "bytes");
  const range = request.headers.get("Range");
  const ifRange = request.headers.get("If-Range");
  const stale = ifRange !== null && ifRange !== full.headers.get("ETag");
  if (request.method !== "GET" || range === null || stale) return new Response(full.body, { status: 200, headers });

  const bytes = await full.arrayBuffer();
  const wanted = parseRange(range, bytes.byteLength);
  if (wanted === null) {
    headers.set("Content-Length", String(bytes.byteLength));
    return new Response(bytes, { status: 200, headers }); // several ranges, or another unit: the whole file is a valid answer
  }
  if (wanted === "none") {
    return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${bytes.byteLength}`, "Accept-Ranges": "bytes" } });
  }
  headers.set("Content-Range", `bytes ${wanted.start}-${wanted.end}/${bytes.byteLength}`);
  headers.set("Content-Length", String(wanted.end - wanted.start + 1));
  return new Response(bytes.slice(wanted.start, wanted.end + 1), { status: 206, headers });
}

/** A file under /media, with byte ranges. */
export async function media(request: Request, assets: Fetcher): Promise<Response> {
  if (request.method !== "GET" && request.method !== "HEAD") return new Response(null, { status: 405, headers: { Allow: "GET, HEAD" } });
  const headers = new Headers(request.headers);
  headers.delete("Range");
  headers.delete("If-Range");
  if (request.headers.has("Range")) headers.delete("If-None-Match"); // a range is cut from the file itself, never from a 304
  return withRange(request, await assets.fetch(new Request(request.url, { method: request.method, headers })));
}
