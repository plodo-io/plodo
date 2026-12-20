/**
 * Session codes: `XXXX-XXXX`, 8 characters from 34 (no 0 and no O: they look alike),
 * 34^8 = 1.8e12 codes, 40.7 bits. Characters come from `crypto.getRandomValues` by rejection sampling, the method of nanoid's
 * `customAlphabet`: a byte is used only if it is below the largest multiple of the alphabet size, so every character is equally likely
 * (no modulo bias). A code is a join code, not a secret; its length is what makes guessing a live session impractical.
 */
export const ID_ALPHABET = "123456789ABCDEFGHIJKLMNPQRSTUVWXYZ";
export const CODE_LENGTH = 8;
export const ID_RE = /^[1-9A-NP-Z]{4}-[1-9A-NP-Z]{4}$/;

export type RandomBytes = (n: number) => Uint8Array;

const defaultRandom: RandomBytes = (n) => crypto.getRandomValues(new Uint8Array(n));

export function generateSessionId(random: RandomBytes = defaultRandom): string {
  const limit = 256 - (256 % ID_ALPHABET.length); // 238: bytes at or above this would bias the pick
  let id = "";
  while (id.length < CODE_LENGTH) {
    // 12 bytes for 8 characters: 238 of 256 bytes are kept, so one round almost always fills the code
    for (const b of random(12)) {
      if (b < limit && id.length < CODE_LENGTH) id += ID_ALPHABET[b % ID_ALPHABET.length];
    }
  }
  return `${id.slice(0, 4)}-${id.slice(4)}`;
}
