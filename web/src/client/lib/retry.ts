// What may pass by itself is tried again before the audience hears of it.

/** No answer (offline, timed out), "busy" (429) or a fault on our side (5xx). Anything else is an answer and is not retried. */
export const isPassing = (status: number) => status === 0 || status === 429 || status >= 500;

/**
 * Waits before each new try, as [shortest, longest] in seconds, random so that a whole hall does not come back at once.
 * Joining: 74 to 131 s in all, so more than one of the server's one-minute windows, and then the calm pace.
 */
export const JOIN_WAITS: [number, number][] = [
  [1, 3],
  [3, 8],
  [10, 20],
  [20, 40],
  [40, 60],
];
/** A reaction belongs to its moment: two quick tries, then it is let go. */
export const VOTE_WAITS: [number, number][] = [
  [0.5, 1.5],
  [2, 4],
];
/** The first tries of a join pass without a word: the person just sees "Joining…". */
export const QUIET_TRIES = 2;

export const waitMs = ([min, max]: [number, number]) => (min + Math.random() * (max - min)) * 1_000;
export const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** After those, a join goes on at this pace for as long as the page is looked at, so that it recovers by itself. */
export const CALM_WAIT: [number, number] = [60, 120];
const WAKE_SPACING_MS = 5_000;

/**
 * Calls `again` once: after `wait`, or sooner when the phone comes online or the page is looked at. Never while the page
 * is hidden. Returns what gives it up.
 */
export function whenBack(again: () => void, wait = CALM_WAIT): () => void {
  const armed = Date.now();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const hidden = () => document.visibilityState === "hidden";
  const stop = () => {
    clearTimeout(timer);
    window.removeEventListener("online", wake);
    document.removeEventListener("visibilitychange", wake);
  };
  const arm = (ms: number) => {
    clearTimeout(timer);
    // Hidden when the time is up: being looked at again wakes it.
    timer = setTimeout(() => {
      if (hidden()) return;
      stop();
      again();
    }, ms);
  };
  // Not at once, and not all phones in the same instant.
  const wake = () => {
    if (!hidden()) arm(Math.max(armed + WAKE_SPACING_MS - Date.now(), Math.random() * 1_000));
  };
  window.addEventListener("online", wake);
  document.addEventListener("visibilitychange", wake);
  arm(waitMs(wait));
  return stop;
}
