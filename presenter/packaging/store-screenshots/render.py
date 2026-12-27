#!/usr/bin/env python3
"""Renders the store screenshots: mac/ (2880x1800, Mac App Store) and windows/ (1920x1080, Microsoft Store).

The app draws its own window and celebration overlay headlessly, from the store variant (--no-default-features);
stage.html puts them in front of made-up slideshows that run from one shot into the next, in headless Chrome. Needs macOS, cargo, Google Chrome and Pillow.
Run it from anywhere: python3 presenter/packaging/store-screenshots/render.py
"""
import json
import os
import subprocess
import tempfile
from pathlib import Path
from urllib.parse import urlencode

from PIL import Image

HERE = Path(__file__).resolve().parent
PRESENTER = HERE.parents[1]
CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
NAMES = ["1-reactions", "2-start", "3-live", "4-layouts", "5-recap"]
# (set, emoji, stage size in points, device scale factor, pixels)
SETS = [
    ("mac", "native", (1440, 900), 2, (2880, 1800)),
    # Twemoji: Apple's emoji do not belong in a Windows listing.
    ("windows", "twemoji", (1440, 810), 4 / 3, (1920, 1080)),
]
WINDOWS = [("session-waiting", "light"), ("session-live", "light"), ("recap", "light"), ("settings-all-sides", "light")]
# (layout, size in points, render scale): the sizes of the overlay scenes in scenes.rs.
OVERLAYS = [("full-width", "896x504", "3"), ("bottom-right", "1344x756", "2"), ("all-sides", "1344x756", "2")]
# A debug build would show the QA site on the join line and in the QR code. Nothing is called: the renders are offline.
PRODUCTION = {"PLODO_API": "https://api.plodo.io", "PLODO_STREAM": "https://api.plodo.io/session-stream"}


def run(*args, **env):
    subprocess.run([str(a) for a in args], check=True, env={**os.environ, **PRODUCTION, **env},
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def main():
    subprocess.run(["cargo", "build", "-p", "plodo-app", "--no-default-features"], cwd=PRESENTER, check=True)
    app = Path(os.environ.get("CARGO_TARGET_DIR", PRESENTER / "target")) / "debug" / "plodo"
    with tempfile.TemporaryDirectory() as tmp:
        raw = Path(tmp)
        # A copy of the stage that knows where the renders are; <base> keeps its relative paths to the assets working.
        page = (HERE / "stage.html").read_text()
        for old, new in [("<head>", f'<head>\n<base href="{HERE.as_uri()}/" />'),
                         ("const RAW = '';", f"const RAW = {json.dumps(raw.as_uri())};")]:
            assert page.count(old) == 1, old
            page = page.replace(old, new)
        stage = raw / "stage.html"
        stage.write_text(page)
        for name, emoji, (width, height), dpr, pixels in SETS:
            (raw / name).mkdir()
            for scene, look in WINDOWS:
                run(app, "--snap", raw / name / f"{scene}-{look}.png", "--scene", scene, "--scale", "2",
                    "--size", "382x674", PLODO_APPEARANCE=look, PLODO_EMOJI=emoji)
            for layout, size, scale in OVERLAYS:
                run(app, "--window", "plodo-celebration", "--scene", f"overlay-store-{layout}", "--size", size,
                    "--scale", scale, "--at", "0.35", "--snap", raw / name / f"overlay-{layout}.png", PLODO_EMOJI=emoji)
            (HERE / name).mkdir(exist_ok=True)
            for shot, file in enumerate(NAMES, 1):
                out = HERE / name / f"{file}.png"
                query = urlencode({"set": name, "shot": shot})
                run(CHROME, "--headless=new", "--hide-scrollbars", "--allow-file-access-from-files",
                    f"--window-size={width},{height}", f"--force-device-scale-factor={dpr}",
                    "--virtual-time-budget=3000", f"--screenshot={out}", f"{stage.as_uri()}?{query}")
                # The stores take no alpha channel.
                image = Image.open(out).convert("RGB")
                assert image.size == pixels, f"{out}: {image.size}"
                image.save(out, optimize=True)
                print(out, image.size, f"{out.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
