/** Old links and QR codes used real paths (/start/ABC-DEF, /session/ABC-DEF, /privacy); the app now uses hash routes. */
export function legacyPathToHash(pathname: string, hash: string): string | null {
  if (hash.startsWith("#/")) return null;
  const m = /^\/(?:(start|session)(?:\/([A-Za-z0-9-]*))?|(privacy))\/?$/.exec(pathname);
  if (!m) return null;
  return m[3] ? "/#/privacy" : `/#/${m[1]}${m[2] ? `/${m[2]}` : ""}`;
}

export function redirectLegacyPath(loc: Pick<Location, "pathname" | "hash"> = location, hist: Pick<History, "replaceState"> = history): void {
  const target = legacyPathToHash(loc.pathname, loc.hash);
  if (target) hist.replaceState(null, "", target);
}
