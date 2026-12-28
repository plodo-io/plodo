import { describe, it, expect } from "vitest";
import html from "../../index.html?raw";
import headers from "../../public/_headers?raw";

describe("the site loads everything from itself", () => {
  it("has no stylesheet, font or script from another host", () => {
    const loaded = [...html.matchAll(/<(?:script[^>]*\ssrc|link[^>]*rel="(?:stylesheet|preconnect|preload)"[^>]*\shref)="([^"]+)"/g)].map((m) => m[1]);
    expect(loaded.filter((url) => /^(https?:)?\/\//.test(url))).toEqual([]);
  });

  it("has a content security policy that allows no other host", () => {
    const policy = /Content-Security-Policy: (.*)/.exec(headers)![1];
    expect(policy).toContain("font-src 'self'");
    expect(policy).not.toMatch(/https?:/);
  });
});
