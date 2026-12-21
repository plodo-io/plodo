const ALLOWED = /[1-9A-NP-Z]/; // no 0 and no O
/** `ABC-DEF`: six characters and the dash. */
export const CODE_LENGTH = 7;

/** Session code formatter: uppercase, only [1-9A-NP-Z], '-' after the third character, at most ABC-DEF. */
export function formatCode(raw: string): string {
  const chars = [...raw.toUpperCase()].filter((c) => ALLOWED.test(c)).slice(0, 6);
  return chars.length > 3 ? `${chars.slice(0, 3).join("")}-${chars.slice(3).join("")}` : chars.join("");
}
