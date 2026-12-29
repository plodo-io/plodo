// What a reloaded or discarded tab needs to stay in its session, and no more: without it the person is joined again as a new
// participant, or lands on the front page. Session storage, so it is the tab's own and goes with it. Strictly necessary for
// the thing they asked for, being in this session (PrivacyPolicy.vue names it).

const KEY = "plodo-session";

export interface Kept {
  id: string;
  options: string[];
  token: string;
  /** When the token stops working (ms since 1970); 0 when the server did not say. */
  expiresAt: number;
  direct: boolean;
  sent: number;
}

const isKept = (k: Partial<Kept> | null): k is Kept =>
  !!k &&
  typeof k.id === "string" &&
  typeof k.token === "string" &&
  k.token !== "" &&
  Array.isArray(k.options) &&
  k.options.every((o) => typeof o === "string") &&
  typeof k.expiresAt === "number" &&
  typeof k.direct === "boolean" &&
  Number.isInteger(k.sent);

/** The session this tab was in; null when there is none, it has run out, or storage is closed or holds something else. */
export function readKept(): Kept | null {
  let k: Partial<Kept> | null = null;
  try {
    k = JSON.parse(window.sessionStorage.getItem(KEY) ?? "null") as Partial<Kept> | null;
  } catch {
    /* blocked or corrupt: as if never there */
  }
  if (isKept(k) && (!k.expiresAt || k.expiresAt > Date.now())) return k;
  dropKept();
  return null;
}

export function writeKept(kept: Kept): void {
  try {
    window.sessionStorage.setItem(KEY, JSON.stringify(kept));
  } catch {
    /* blocked or full: a reload joins anew */
  }
}

export function dropKept(): void {
  try {
    window.sessionStorage.removeItem(KEY);
  } catch {
    /* blocked */
  }
}
