import type { Router } from "vue-router";

// The site used to have its addresses behind a hash (/#/start/CODE). Printed QR codes, slides, bookmarks and released
// apps still carry them, so they are forwarded to the plain address (docs/web/ARCHITECTURE.md, "Old #/ addresses").

// `#/...`, and the same without the slash (`#start/CODE`), which the old router added by itself. Any other fragment is an
// anchor (`#join`, `#main`) and stays; `#//host` names another origin.
const OLD = /^#(\/(?!\/)|(?=(start|session|privacy|terms)([/?]|$)))/i;

/** The plain address an old hash address stands for, or null. A query before the `#` is kept if the hash has none. */
function plainAddress(): string | null {
  const { hash, search } = window.location;
  if (!OLD.test(hash)) return null;
  const path = hash.replace(/^#\/?/, "/");
  return path.includes("?") ? path : path + search;
}

/** At start, before the router is created: it reads the address when it is. */
export function forwardHashLink(): void {
  const to = plainAddress();
  if (to === null) return;
  try {
    window.history.replaceState(null, "", to);
  } catch {
    // An address the browser will not take (`#/\host` names another origin): better the home page than a blank one.
  }
}

/** An old link typed into a tab that is already on the same path loads nothing: it only changes the hash. */
export function followHashLinks(router: Router): () => void {
  const onHashChange = () => {
    const to = plainAddress();
    if (to !== null) void router.replace(to);
  };
  window.addEventListener("hashchange", onHashChange);
  return () => window.removeEventListener("hashchange", onHashChange);
}
