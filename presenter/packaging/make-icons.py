#!/usr/bin/env python3
"""Makes the app icons from the square logo: packaging/plodo.icns (macOS), packaging/plodo.ico (Windows) and plodo-1024.png.

    python3 packaging/make-icons.py            (needs Pillow: pip install pillow)

The source is artwork/icon/square.png. It is scaled into a 1024 px canvas with a margin of 8 % on every side, so that it sits in the
Dock and in a Finder window like the other icons, and the transparent background is kept. The icon files are committed; run this
only when the artwork changes.
"""
import io
import struct
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parent
src = root.parent.parent / "artwork" / "icon" / "square.png"
margin = 0.08

logo = Image.open(src).convert("RGBA")
canvas = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
inner = round(1024 * (1 - 2 * margin))
logo.thumbnail((inner, inner), Image.LANCZOS)
canvas.paste(logo, ((1024 - logo.width) // 2, (1024 - logo.height) // 2), logo)
canvas.save(root / "plodo-1024.png")


def png(size: int) -> bytes:
    buf = io.BytesIO()
    canvas.resize((size, size), Image.LANCZOS).save(buf, "PNG", optimize=True)
    return buf.getvalue()


# ICNS: 'icns', total length, then entries (type, length including the 8 byte header, PNG data).
entries = [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024), (b"ic11", 32), (b"ic12", 64), (b"ic13", 256), (b"ic14", 512)]
body = b"".join(t + struct.pack(">I", 8 + len(d)) + d for t, d in ((t, png(s)) for t, s in entries))
(root / "plodo.icns").write_bytes(b"icns" + struct.pack(">I", 8 + len(body)) + body)

# ICO with PNG images (Windows Vista and later): 16, 24, 32, 48, 64, 128, 256.
sizes = [16, 24, 32, 48, 64, 128, 256]
images = [png(s) for s in sizes]
head = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
dir_entries = b""
for s, data in zip(sizes, images):
    dir_entries += struct.pack("<BBBBHHII", 0 if s == 256 else s, 0 if s == 256 else s, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
(root / "plodo.ico").write_bytes(head + dir_entries + b"".join(images))
print("wrote plodo.icns, plodo.ico, plodo-1024.png")
