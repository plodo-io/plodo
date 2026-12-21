/**
 * Session codes: `XXX-XXX`, 6 characters from 34 (no 0 and no O: they look alike),
 * 34^6 = 1.5e9 codes, 30.5 bits. Six is a choice for people: a code is read out and typed in a hall, and a longer one is a worse product. Characters come from `crypto.getRandomValues` by rejection sampling, the method of nanoid's
 * `customAlphabet`: a byte is used only if it is below the largest multiple of the alphabet size, so every character is equally likely
 * (no modulo bias). A code is a join code, not a secret: it only lets someone vote, and guessing one is slowed by the miss limits, not by its length.
 */
export const ID_ALPHABET = "123456789ABCDEFGHIJKLMNPQRSTUVWXYZ";
export const CODE_LENGTH = 6;
export const ID_RE = /^[1-9A-NP-Z]{3}-[1-9A-NP-Z]{3}$/;

export type RandomBytes = (n: number) => Uint8Array;

const defaultRandom: RandomBytes = (n) => crypto.getRandomValues(new Uint8Array(n));

export function generateSessionId(random: RandomBytes = defaultRandom): string {
  const limit = 256 - (256 % ID_ALPHABET.length); // 238: bytes at or above this would bias the pick
  let id = "";
  while (id.length < CODE_LENGTH) {
    // 12 bytes for 6 characters: 238 of 256 bytes are kept, so one round fills the code
    for (const b of random(12)) {
      if (b < limit && id.length < CODE_LENGTH) id += ID_ALPHABET[b % ID_ALPHABET.length];
    }
  }
  return `${id.slice(0, 3)}-${id.slice(3)}`;
}
