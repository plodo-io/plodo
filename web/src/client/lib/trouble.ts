// What the audience is told while a join takes its time: never the person's fault, and never their internet unless it is.

/** How long a join may take before anything is said. */
export const SLOW_MS = 5_000;

export const WAITING = {
  slow: { mark: "⏳", text: "This is taking a moment. Still trying." },
  busy: { mark: "⏳", text: "It's busy right now. We'll keep trying." },
  ours: { mark: "🙈", text: "Something's up on our end. We'll keep trying." },
  unreachable: { mark: "📡", text: "We can't get through just now. We'll keep trying." },
  offline: { mark: "📡", text: "You're offline. We'll get you in once you're back." },
} as const;

export type Trouble = Exclude<keyof typeof WAITING, "slow">;

/** The status of a failed join (0: no answer). `onLine` is only believed when it says no. */
export function troubleOf(status: number): Trouble {
  if (navigator.onLine === false) return "offline";
  if (status === 429) return "busy";
  return status >= 500 ? "ours" : "unreachable";
}
