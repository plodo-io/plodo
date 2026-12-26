"""Speaks the lines of narration.json with Kokoro (run locally; nothing is sent anywhere) into assets/narration/<id>.flac.

The model and the voices are Apache-2.0 (https://huggingface.co/hexgrad/Kokoro-82M); kokoro-onnx, which runs them, is MIT.
They are not in the repository. Once, in a folder of your own:

    python3 -m venv venv && venv/bin/pip install kokoro-onnx==0.7.0 soundfile
    curl -LO https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/kokoro-v1.0.onnx
    curl -LO https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1/voices-v1.0.bin

and then:  venv/bin/python <repo>/web/design/explainer/narrate.py <that folder>

A line's "say" is what the voice is given when it differs from the "text" of the captions ("plodo dot I O" for "plodo.io").
The voice says "plodo" as PLOH-doh; the script prints the phonemes of every line so that this can be checked.
"""

import json
import sys
from pathlib import Path

import soundfile as sf
from kokoro_onnx import Kokoro
from kokoro_onnx.tokenizer import Tokenizer

here = Path(__file__).parent
models = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
script = json.loads((here / "narration.json").read_text(encoding="utf-8"))
out = here / "assets" / "narration"
out.mkdir(parents=True, exist_ok=True)

kokoro = Kokoro(str(models / "kokoro-v1.0.onnx"), str(models / "voices-v1.0.bin"))
tokenizer = Tokenizer()
for line in script["lines"]:
    say = line.get("say", line["text"])
    samples, rate = kokoro.create(say, voice=script["voice"], speed=script["speed"], lang="en-us")
    sf.write(out / f"{line['id']}.flac", samples, rate, subtype="PCM_16")
    print(f"{line['id']}  {len(samples) / rate:5.2f} s  peak {abs(samples).max():.2f}  {tokenizer.phonemize(say)}")
