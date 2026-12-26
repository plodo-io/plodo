// The music of the explainer, made here from sine waves and a little noise: nothing is sampled or borrowed, so it is plodo's
// own. 100 beats a minute (a beat is 0.6 s, a bar 2.4 s: the film's cuts and taps sit on that grid), four chords that go
// round, a soft pad, a plucked arpeggio, a light kick and shaker in the middle, and a last chord that rings out.
//   node design/explainer/music.mjs out.wav      (render.mjs calls `music()` itself)
import { writeFileSync } from "node:fs";

const RATE = 48000;
const BEAT = 0.6;
const BAR = 4 * BEAT;
const LEAD = BAR; // one bar under the title card, before the film (explainer.html has the same)
export const DURATION = 60 + LEAD;

const hz = (midi) => 440 * 2 ** ((midi - 69) / 12);
// C add9, A minor 7, F major 7, G sus: one bar each. Root (bass), the pad's notes, the notes the arpeggio walks over.
const CHORDS = [
  { bass: 36, pad: [60, 64, 67, 74], arp: [72, 76, 79, 74, 84, 79, 76, 74] },
  { bass: 33, pad: [57, 60, 64, 67], arp: [69, 72, 76, 79, 81, 76, 72, 79] },
  { bass: 41, pad: [53, 57, 60, 64], arp: [72, 77, 76, 81, 84, 81, 77, 76] },
  { bass: 43, pad: [55, 60, 62, 67], arp: [74, 79, 72, 74, 86, 79, 74, 72] },
];

/** A repeatable random source (mulberry32). */
function rng(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

/** The whole piece as two Float32Arrays (left, right), peak at about -3 dBFS. */
export function music() {
  const n = DURATION * RATE;
  const L = new Float32Array(n);
  const R = new Float32Array(n);
  const wet = new Float32Array(n); // what goes into the echo
  const add = (at, len, pan, send, fn) => {
    const i0 = Math.max(0, Math.round(at * RATE));
    const i1 = Math.min(n, Math.round((at + len) * RATE));
    const l = Math.cos((pan + 1) * (Math.PI / 4));
    const r = Math.sin((pan + 1) * (Math.PI / 4));
    for (let i = i0; i < i1; i++) {
      const v = fn((i - i0) / RATE);
      L[i] += v * l;
      R[i] += v * r;
      wet[i] += v * send;
    }
  };
  const TAU = Math.PI * 2;

  // How full the arrangement is, by time: the film's own shape (quiet opening, the reactions in the middle, the end).
  const section = (t) => (t < 7.2 ? "intro" : t < 26.4 ? "steps" : t < 40.8 ? "reactions" : t < 50.4 ? "numbers" : "end");

  const bars = Math.ceil(DURATION / BAR);
  const noise = rng(11);
  for (let bar = 0; bar < bars; bar++) {
    const t0 = bar * BAR;
    const last = t0 - LEAD >= 57.6; // the closing chord: C, held
    const chord = last ? CHORDS[0] : CHORDS[(bar + 3) % 4]; // the bar under the title is the G that leads into the first C
    const part = section(t0 - LEAD);

    // Pad: each note a sine with a little second harmonic, slow in, slow out, slightly spread.
    const padLen = last ? DURATION - t0 : BAR + 0.5;
    chord.pad.forEach((note, k) => {
      const f = hz(note);
      const level = (part === "intro" ? 0.05 : 0.042) * (k === 3 ? 0.7 : 1);
      add(t0, padLen, k % 2 ? 0.35 : -0.35, 0.3, (t) => {
        const env = Math.min(1, t / 0.5) * Math.min(1, (padLen - t) / (last ? 2.2 : 0.5));
        return level * env * (Math.sin(TAU * f * t) + 0.25 * Math.sin(TAU * 2 * f * t + 0.3) + 0.5 * Math.sin(TAU * f * 1.003 * t));
      });
    });
    if (last) continue;

    // Arpeggio: eighth notes, a soft mallet (a sine with a quick bright start). Sparse in the opening, an octave sparkle with the reactions.
    for (let step = 0; step < 8; step++) {
      if (part === "intro" && step % 2 === 1) continue;
      if (part === "numbers" && step % 4 === 3) continue;
      const note = chord.arp[step];
      const f = hz(note);
      const at = t0 + step * (BEAT / 2);
      const level = (part === "reactions" ? 0.085 : part === "intro" ? 0.06 : 0.072) * (step % 2 === 0 ? 1 : 0.75);
      add(at, 0.9, step % 2 ? 0.45 : -0.45, 0.55, (t) => {
        const env = Math.min(1, t / 0.004) * Math.exp(-t * 6.5);
        return level * env * (Math.sin(TAU * f * t) + 0.35 * Math.exp(-t * 30) * Math.sin(TAU * 4 * f * t) + 0.2 * Math.sin(TAU * 2 * f * t));
      });
      if (part === "reactions" && step % 4 === 2) {
        const f2 = hz(note + 12);
        add(at + BEAT / 4, 0.7, 0.6, 0.7, (t) => 0.03 * Math.min(1, t / 0.004) * Math.exp(-t * 8) * Math.sin(TAU * f2 * t));
      }
    }

    if (part === "intro") continue;
    // Bass: the root on the first beat and before the third, a round sine.
    for (const [beat, len] of [[0, 1.0], [1.5, 0.5], [2, 0.9]]) {
      const f = hz(chord.bass);
      add(t0 + beat * BEAT, len * BEAT + 0.15, 0, 0, (t) => {
        const env = Math.min(1, t / 0.01) * Math.min(1, (len * BEAT + 0.15 - t) / 0.12);
        return 0.085 * env * (Math.sin(TAU * f * t) + 0.3 * Math.sin(TAU * 2 * f * t));
      });
    }
    if (part === "numbers") continue;
    // Kick on one and three (a sine that falls), and a whisper of a shaker on the off-beats.
    const kick = part === "reactions" ? 0.16 : 0.12;
    for (const beat of [0, 2]) {
      add(t0 + beat * BEAT, 0.22, 0, 0, (t) => kick * Math.exp(-t * 16) * Math.sin(TAU * (48 * t + (52 / 28) * (1 - Math.exp(-t * 28)))));
    }
    for (let step = 1; step < 8; step += 2) {
      let prev = 0;
      add(t0 + step * (BEAT / 2), 0.07, step % 4 === 1 ? 0.3 : -0.3, 0.1, (t) => {
        const white = noise() * 2 - 1;
        const high = white - prev; // a crude high-pass: only the hiss
        prev = white;
        return 0.022 * Math.exp(-t * 60) * high;
      });
    }
  }

  // The echo: a dotted eighth, each repeat darker and quieter, crossing from side to side.
  const delay = Math.round(0.45 * RATE);
  const echo = new Float32Array(n);
  let low = 0;
  for (let i = 0; i < n; i++) {
    const fed = wet[i] + (i >= delay ? echo[i - delay] * 0.38 : 0);
    low += 0.25 * (fed - low);
    echo[i] = low;
    if (i >= delay) {
      const side = Math.floor(i / delay) % 2 ? 0.7 : 0.3;
      L[i] += echo[i - delay] * 0.5 * side;
      R[i] += echo[i - delay] * 0.5 * (1 - side);
    }
  }

  // In over the first half second, out over the last three; then to a peak of -3 dBFS.
  let peak = 0;
  for (let i = 0; i < n; i++) {
    const t = i / RATE;
    const fade = Math.min(1, t / 0.5) * Math.min(1, (DURATION - t) / 3);
    L[i] *= fade;
    R[i] *= fade;
    peak = Math.max(peak, Math.abs(L[i]), Math.abs(R[i]));
  }
  const gain = 10 ** (-3 / 20) / peak;
  for (let i = 0; i < n; i++) {
    L[i] *= gain;
    R[i] *= gain;
  }
  return { left: L, right: R, rate: RATE };
}

/** A 16-bit stereo WAV file of `left` and `right`. */
export function wav({ left, right, rate }) {
  const data = Buffer.alloc(left.length * 4);
  for (let i = 0; i < left.length; i++) {
    data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, left[i])) * 32767), i * 4);
    data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, right[i])) * 32767), i * 4 + 2);
  }
  const head = Buffer.alloc(44);
  head.write("RIFF", 0);
  head.writeUInt32LE(36 + data.length, 4);
  head.write("WAVEfmt ", 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20);
  head.writeUInt16LE(2, 22);
  head.writeUInt32LE(rate, 24);
  head.writeUInt32LE(rate * 4, 28);
  head.writeUInt16LE(4, 32);
  head.writeUInt16LE(16, 34);
  head.write("data", 36);
  head.writeUInt32LE(data.length, 40);
  return Buffer.concat([head, data]);
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split("/").pop()) && process.argv[2]) {
  writeFileSync(process.argv[2], wav(music()));
  console.log(process.argv[2]);
}
