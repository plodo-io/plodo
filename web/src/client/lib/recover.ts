// What the page does when its own code fails: reload, once per tab, and only when the site answers. Never a loop.
import { ApiError, fetchWithin } from "../api/client";

const KEY = "plodo-recovered";

/**
 * Vue hands its error handler rejected promises too. A request or a browser call that was refused leaves the page whole.
 */
// By name, not every DOMException: a page changed under Vue's feet (a translator) throws NotFoundError, and that is a crash.
const harmless = (error: unknown) =>
  error instanceof ApiError || ["TimeoutError", "AbortError", "NotAllowedError"].includes((error as Error | null)?.name ?? "");

/**
 * For Vue's error handler. `placeholder` is what index.html showed while the script loaded: a page left empty, with the reload
 * spent or not possible, gets it back, with its reload arrow.
 */
export function createRecovery(root: Element, placeholder: string, reload = () => window.location.reload()) {
  let busy = false;
  return async function recover(error: unknown): Promise<void> {
    console.error(error);
    if (busy || harmless(error)) return;
    busy = true;
    try {
      // Throws where storage is closed: with nothing to remember a reload by, there is none.
      if (!window.sessionStorage.getItem(KEY)) {
        // Offline, a reload would swap this page for the browser's error page.
        const up = await fetchWithin(window.location.pathname, { method: "HEAD", cache: "no-store" }, 5_000, async (res) => res.ok);
        if (up) {
          window.sessionStorage.setItem(KEY, "1");
          reload();
          return;
        }
      }
    } catch {
      /* no reload */
    } finally {
      busy = false;
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    if (root.querySelector("main")?.firstElementChild) return;
    root.innerHTML = placeholder;
    // Not slow but broken: say so, and show the way at once.
    root.querySelector(".boot")?.classList.add("is-broken");
    const words = root.querySelector(".boot-words");
    if (words) words.textContent = "Something tripped. Give it another go.";
  };
}
