/** Session ids: `XXX-XXX` from the alphabet of the .NET API (no 0 and no O), by rejection sampling. */
export const ID_ALPHABET = "123456789ABCDEFGHIJKLMNPQRSTUVWXYZ";
export const ID_RE = /^[1-9A-NP-Z]{3}-[1-9A-NP-Z]{3}$/;

export type RandomBytes = (n: number) => Uint8Array;

const defaultRandom: RandomBytes = (n) => crypto.getRandomValues(new Uint8Array(n));

export function generateSessionId(random: RandomBytes = defaultRandom): string {
  const limit = 256 - (256 % ID_ALPHABET.length); // bytes at or above this would bias the pick
  let id = "";
  while (id.length < 6) {
    for (const b of random(12)) {
      if (b < limit && id.length < 6) id += ID_ALPHABET[b % ID_ALPHABET.length];
    }
  }
  return `${id.slice(0, 3)}-${id.slice(3)}`;
}
