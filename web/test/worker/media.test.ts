import { describe, it, expect } from "vitest";
import { media, parseRange, withRange } from "../../src/worker/media";

// The file the asset store would answer with: 100 bytes, 0 to 99.
const FILE = Uint8Array.from({ length: 100 }, (_, i) => i);
const asset = (init: ResponseInit = {}) =>
  new Response(FILE, { status: 200, headers: { "Content-Type": "video/mp4", ETag: '"abc"', "Cache-Control": "public, max-age=86400" }, ...init });
const get = (headers: Record<string, string> = {}, method = "GET") => new Request("https://www.example.test/media/explainer.mp4", { method, headers });
const bytes = async (res: Response) => [...new Uint8Array(await res.arrayBuffer())];

describe("byte ranges for /media (Safari plays a video only with them)", () => {
  it("parses one range, and tells a range outside the file from something that is not a range", () => {
    expect(parseRange("bytes=0-1", 100)).toEqual({ start: 0, end: 1 });
    expect(parseRange("bytes=90-", 100)).toEqual({ start: 90, end: 99 });
    expect(parseRange("bytes=-10", 100)).toEqual({ start: 90, end: 99 });
    expect(parseRange("bytes=-500", 100)).toEqual({ start: 0, end: 99 });
    expect(parseRange("bytes=50-5000", 100)).toEqual({ start: 50, end: 99 });
    expect(parseRange("bytes=100-", 100)).toBe("none");
    expect(parseRange("bytes=9-3", 100)).toBe("none");
    expect(parseRange("bytes=-0", 100)).toBe("none");
    expect(parseRange("bytes=0-1,5-6", 100)).toBeNull();
    expect(parseRange("items=0-1", 100)).toBeNull();
    expect(parseRange("bytes=-", 100)).toBeNull();
  });

  it("answers a range with 206, the bytes asked for and where they lie in the file", async () => {
    const res = await withRange(get({ Range: "bytes=0-1" }), asset());
    expect(res.status).toBe(206);
    expect(res.headers.get("Content-Range")).toBe("bytes 0-1/100");
    expect(res.headers.get("Content-Length")).toBe("2");
    expect(res.headers.get("Accept-Ranges")).toBe("bytes");
    expect(res.headers.get("Content-Type")).toBe("video/mp4");
    expect(res.headers.get("ETag")).toBe('"abc"');
    expect(await bytes(res)).toEqual([0, 1]);

    const tail = await withRange(get({ Range: "bytes=97-" }), asset());
    expect(tail.headers.get("Content-Range")).toBe("bytes 97-99/100");
    expect(await bytes(tail)).toEqual([97, 98, 99]);
  });

  it("answers without a range with the whole file, and says that ranges are accepted", async () => {
    const res = await withRange(get(), asset());
    expect(res.status).toBe(200);
    expect(res.headers.get("Accept-Ranges")).toBe("bytes");
    expect(await bytes(res)).toHaveLength(100);
  });

  it("answers a range outside the file with 416 and the size", async () => {
    const res = await withRange(get({ Range: "bytes=100-200" }), asset());
    expect(res.status).toBe(416);
    expect(res.headers.get("Content-Range")).toBe("bytes */100");
  });

  it("sends the whole file when the range was meant for another version of it, or is several ranges", async () => {
    const stale = await withRange(get({ Range: "bytes=0-1", "If-Range": '"old"' }), asset());
    expect(stale.status).toBe(200);
    expect(await bytes(stale)).toHaveLength(100);
    const same = await withRange(get({ Range: "bytes=0-1", "If-Range": '"abc"' }), asset());
    expect(same.status).toBe(206);
    const several = await withRange(get({ Range: "bytes=0-1,5-6" }), asset());
    expect(several.status).toBe(200);
    expect(await bytes(several)).toHaveLength(100);
  });

  it("leaves alone what is not a file: a 304, and the page the site gives for an unknown path", async () => {
    const notModified = new Response(null, { status: 304 });
    expect(await withRange(get({ Range: "bytes=0-1" }), notModified)).toBe(notModified);
    const page = new Response("<!doctype html>", { headers: { "Content-Type": "text/html; charset=utf-8" } });
    expect(await withRange(get({ Range: "bytes=0-1" }), page)).toBe(page);
  });

  it("asks the asset store for the whole file, and takes only GET and HEAD", async () => {
    const seen: Request[] = [];
    const assets = { fetch: async (r: Request) => (seen.push(r), asset()) } as unknown as Fetcher;
    const res = await media(get({ Range: "bytes=10-19", "If-None-Match": '"abc"' }), assets);
    expect(res.status).toBe(206);
    expect(await bytes(res)).toEqual([10, 11, 12, 13, 14, 15, 16, 17, 18, 19]);
    expect(seen[0].headers.has("Range")).toBe(false);
    expect(seen[0].headers.has("If-None-Match")).toBe(false);

    const post = await media(get({}, "POST"), assets);
    expect(post.status).toBe(405);
    expect(seen).toHaveLength(1);
  });
});
