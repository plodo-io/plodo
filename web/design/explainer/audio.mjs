// The sound of the explainer: the narration (assets/narration/*.flac, spoken by narrate.py at the times in narration.json)
// over the music (music.mjs), which is turned down while someone speaks; the whole brought to -16 LUFS. Also writes the
// captions of the narration (WebVTT) from the same script and times. Needs ffmpeg and ffprobe.
//   node design/explainer/audio.mjs OUT.wav [STEMS_DIR]     (render.mjs calls `soundtrack()` and `captions()` itself)
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { DURATION, music, wav } from "./music.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const script = JSON.parse(readFileSync(join(here, "narration.json"), "utf8"));
const flac = (line) => join(here, "assets", "narration", `${line.id}.flac`);

const VOICE_MEAN_DB = -23; // every line is brought to this mean level first: the voice is not equally loud in all of them
const MUSIC_DB = -13; // the music against the voice, before it is turned down further (about 6 dB) while someone speaks
const TARGET = { I: -16, TP: -1.5, LRA: 11 }; // loudness of the whole (LUFS), its highest true peak (dBTP)

function ffmpeg(args) {
  const r = spawnSync("ffmpeg", ["-hide_banner", "-nostats", ...args], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (r.status !== 0) throw new Error(`ffmpeg failed:\n${r.stderr}`);
  return r.stderr;
}

/** Seconds of each narration line, by its id. */
export function lineDurations() {
  return Object.fromEntries(
    script.lines.map((line) => {
      const r = spawnSync("ffprobe", ["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", flac(line)], { encoding: "utf8" });
      if (r.status !== 0) throw new Error(`${flac(line)} is missing: run narrate.py (see README.md)`);
      return [line.id, Number(r.stdout)];
    }),
  );
}

/** Mixes the sound into `out` (48 kHz stereo WAV) and returns what was measured. */
export function soundtrack(out, stemsDir) {
  const tmp = mkdtempSync(join(tmpdir(), "plodo-sound-"));
  try {
    const musicFile = join(tmp, "music.wav");
    writeFileSync(musicFile, wav(music()));

    const inputs = ["-i", musicFile];
    const chains = [];
    script.lines.forEach((line, i) => {
      const mean = Number(/mean_volume: (-?[\d.]+) dB/.exec(ffmpeg(["-i", flac(line), "-af", "volumedetect", "-f", "null", "-"]))[1]);
      inputs.push("-i", flac(line));
      const ms = Math.round(line.at * 1000);
      chains.push(`[${i + 1}:a]aresample=48000,highpass=f=70,volume=${(VOICE_MEAN_DB - mean).toFixed(2)}dB,aformat=channel_layouts=stereo,adelay=${ms}|${ms}[v${i}]`);
    });
    const n = script.lines.length;
    const graph = [
      ...chains,
      `${script.lines.map((_, i) => `[v${i}]`).join("")}amix=inputs=${n}:normalize=0:duration=longest,apad=whole_dur=${DURATION},atrim=0:${DURATION},` +
        // The voice is evened out and its few high peaks are held, so that the whole can be made louder without clipping.
        `acompressor=threshold=-24dB:ratio=3:attack=5:release=120:makeup=1.6,alimiter=limit=-9dB:level=false:attack=3:release=60,asplit=3[voice][key][voiceOnly]`,
      // The music gives way to the voice: quickly down when a line starts, slowly back up after it.
      `[0:a]volume=${MUSIC_DB}dB[bed];[bed][key]sidechaincompress=threshold=0.04:ratio=3:attack=60:release=700,asplit=2[ducked][musicOnly]`,
      `[voice][ducked]amix=inputs=2:normalize=0:duration=first[mix]`,
    ].join(";");

    // Loudness in two passes: measure, then set (linear: no pumping).
    const stems = ["-map", "[voiceOnly]", "-f", "null", "-", "-map", "[musicOnly]", "-f", "null", "-"]; // the two parts must go somewhere
    const log = ffmpeg([...inputs, "-filter_complex", `${graph};[mix]loudnorm=I=${TARGET.I}:TP=${TARGET.TP}:LRA=${TARGET.LRA}:print_format=json[out]`, "-map", "[out]", "-f", "null", "-", ...stems]);
    const measured = JSON.parse(log.slice(log.lastIndexOf("{"), log.lastIndexOf("}") + 1));
    const set =
      `loudnorm=I=${TARGET.I}:TP=${TARGET.TP}:LRA=${TARGET.LRA}:measured_I=${measured.input_i}:measured_TP=${measured.input_tp}:measured_LRA=${measured.input_lra}` +
      `:measured_thresh=${measured.input_thresh}:offset=${measured.target_offset}:linear=true`;
    // With a second argument the voice and the music (as turned down under it) are also written on their own, to look at the balance.
    const parts = stemsDir
      ? ["-map", "[voiceOnly]", "-c:a", "pcm_s16le", join(stemsDir, "voice.wav"), "-map", "[musicOnly]", "-c:a", "pcm_s16le", join(stemsDir, "music-ducked.wav")]
      : stems;
    ffmpeg(["-y", ...inputs, "-filter_complex", `${graph};[mix]${set},aresample=48000[out]`, "-map", "[out]", "-c:a", "pcm_s16le", "-ar", "48000", out, ...parts]);

    const check = ffmpeg(["-i", out, "-af", "ebur128=peak=true", "-f", "null", "-"]);
    const summary = check.slice(check.lastIndexOf("Summary:"));
    return {
      lufs: Number(/I:\s+(-?[\d.]+) LUFS/.exec(summary)[1]),
      truePeak: Number(/Peak:\s+(-?[\d.]+) dBFS/.exec(summary)[1]),
      before: { lufs: Number(measured.input_i), truePeak: Number(measured.input_tp) },
    };
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

const stamp = (s) => {
  const ms = Math.round(s * 1000);
  const p = (n, w = 2) => String(n).padStart(w, "0");
  return `${p(Math.floor(ms / 60000))}:${p(Math.floor(ms / 1000) % 60)}.${p(ms % 1000, 3)}`;
};

/** The narration as WebVTT: each line from when it starts to shortly after it ends. */
export function captions() {
  const durations = lineDurations();
  const cues = script.lines.map((line, i) => {
    const next = script.lines[i + 1]?.at ?? DURATION;
    const end = Math.min(line.at + durations[line.id] + 0.3, next - 0.05);
    return `${i + 1}\n${stamp(line.at)} --> ${stamp(end)}\n${line.text}\n`;
  });
  return `WEBVTT\n\n${cues.join("\n")}`;
}

if (process.argv[2] && import.meta.url.endsWith("/audio.mjs") && process.argv[1].endsWith("audio.mjs")) {
  console.log(soundtrack(process.argv[2], process.argv[3]));
}
