#!/usr/bin/env python3
"""Makes the logos of the Microsoft Store package (Assets/) from the square logo.

    python3 packaging/msix/make-assets.py            (needs Pillow: pip install pillow)

The source is artwork/icon/square.png, never changed. The files are committed; run this only when the artwork changes.
"""
from pathlib import Path

from PIL import Image

here = Path(__file__).resolve().parent
logo = Image.open(here.parents[2] / "artwork" / "icon" / "square.png").convert("RGBA")


def save(name: str, width: int, height: int, scale: float) -> None:
    """The logo in the middle of a transparent canvas, `scale` of its shorter side high."""
    mark = logo.copy()
    side = round(min(width, height) * scale)
    mark.thumbnail((side, side), Image.LANCZOS)
    canvas = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    canvas.paste(mark, ((width - mark.width) // 2, (height - mark.height) // 2), mark)
    canvas.save(here / "Assets" / name, "PNG", optimize=True)


(here / "Assets").mkdir(exist_ok=True)
save("StoreLogo.png", 50, 50, 0.92)
save("Square44x44Logo.png", 44, 44, 0.92)
save("Square150x150Logo.png", 150, 150, 0.66)
save("Wide310x150Logo.png", 310, 150, 0.66)
# The taskbar and the Start list: without these Windows puts the small logo on a plate.
for px in (16, 24, 32, 48, 256):
    save(f"Square44x44Logo.targetsize-{px}_altform-unplated.png", px, px, 1.0)
print("wrote", ", ".join(sorted(p.name for p in (here / "Assets").iterdir())))
