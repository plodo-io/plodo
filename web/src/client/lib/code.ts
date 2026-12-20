const ALLOWED = /[1-9A-NP-Z]/; // no 0 and no O
/** `ABCD-EFGH`: eight characters and the dash. */
export const CODE_LENGTH = 9;

/** Session code formatter: uppercase, only [1-9A-NP-Z], '-' after the fourth character, at most ABCD-EFGH. */
export function formatCode(raw: string): string {
  const chars = [...raw.toUpperCase()].filter((c) => ALLOWED.test(c)).slice(0, 8);
  return chars.length > 4 ? `${chars.slice(0, 4).join("")}-${chars.slice(4).join("")}` : chars.join("");
}
