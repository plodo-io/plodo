#!/usr/bin/env python3
"""Makes the look of the disk image's window: `background.tiff` (1x and 2x) and `DS_Store` (window size, icon places).

Run it on a Mac, only when the look changes; the two files are committed and `ci/make-dmg.sh` copies them into the image, so the
release jobs need neither Python packages nor Finder.

    pip install pillow ds_store mac_alias
    python3 packaging/dmg/make-layout.py
"""
import os
import pathlib
import subprocess
import tempfile

from ds_store import DSStore
from mac_alias import Alias
from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
FONT = HERE.parent.parent / "assets/fonts/Quicksand-Bold.ttf"
EMOJI = "/System/Library/Fonts/Apple Color Emoji.ttc"
VOLUME = os.environ.get("PLODO_DMG_VOLUME", "plodo")  # the layout finds its background by this volume name
OUT = pathlib.Path(os.environ.get("PLODO_DMG_OUT", HERE))  # both only for trying a change beside a mounted "plodo"

WIDTH, HEIGHT = 660, 420  # the window's content, in points
ICON = 128
PLACES = {  # centres of the icons
    "plodo.app": (170, 205),
    "Applications": (490, 205),
    "If macOS will not open plodo.txt": (330, 340),  # only in an unsigned image
}
NAVY, BLUE, PAPER = "#06064f", "#0000cd", "#fbfcff"


def background(scale):
    s = 4  # drawn larger and scaled down, for smooth edges
    image = Image.new("RGBA", (WIDTH * scale * s, HEIGHT * scale * s), PAPER)
    draw = ImageDraw.Draw(image)
    k = scale * s

    title = ImageFont.truetype(str(FONT), 28 * k)
    draw.text((WIDTH / 2 * k, 62 * k), "Drag plodo to Applications", font=title, fill=NAVY, anchor="mm")

    # The arrow between the two icons.
    y, left, right = PLACES["plodo.app"][1], 270, 390
    w = 7 * k
    head = [((right - 20) * k, (y - 18) * k), (right * k, y * k), ((right - 20) * k, (y + 18) * k)]
    draw.line([(left * k, y * k), (right * k, y * k)], fill=BLUE, width=w)
    draw.line(head, fill=BLUE, width=w, joint="curve")
    for x, py in [(left * k, y * k), head[0], head[2], head[1]]:
        draw.ellipse([x - w / 2, py - w / 2, x + w / 2, py + w / 2], fill=BLUE)

    # What an audience sends, rising in the lower corners, clear of the icons and their names.
    emoji = ImageFont.truetype(EMOJI, 160)
    for glyph, x, ey, size, turn in [
        ("👏", 58, 372, 38, 12), ("❤️", 112, 330, 24, -10), ("👍", 160, 385, 22, 8),
        ("🎉", 600, 368, 40, -12), ("😂", 548, 326, 24, 10), ("🤯", 500, 386, 20, -8),
    ]:
        sprite = Image.new("RGBA", (200, 200))
        ImageDraw.Draw(sprite).text((100, 100), glyph, font=emoji, anchor="mm", embedded_color=True)
        sprite = sprite.resize((size * k * 200 // 160,) * 2, Image.LANCZOS).rotate(turn, Image.BICUBIC)
        image.alpha_composite(sprite, (x * k - sprite.width // 2, ey * k - sprite.height // 2))

    return image.resize((WIDTH * scale, HEIGHT * scale), Image.LANCZOS).convert("RGB")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        background(1).save(tmp / "1x.png", dpi=(72, 72))
        background(2).save(tmp / "2x.png", dpi=(144, 144))
        tiff = OUT / "background.tiff"
        subprocess.run(["tiffutil", "-cathidpicheck", tmp / "1x.png", tmp / "2x.png", "-out", tiff], check=True)

        # The background is referred to by an alias, which can only be made from a file on a volume of that name.
        image, mount = tmp / "layout.dmg", tmp / "mnt"
        mount.mkdir()
        subprocess.run(["hdiutil", "create", "-quiet", "-size", "8m", "-fs", "HFS+", "-volname", VOLUME, image], check=True)
        subprocess.run(["hdiutil", "attach", "-quiet", "-nobrowse", "-mountpoint", mount, image], check=True)
        try:
            (mount / ".background").mkdir()
            (mount / ".background/background.tiff").write_bytes(tiff.read_bytes())
            alias = Alias.for_file(str(mount / ".background/background.tiff"))
        finally:
            subprocess.run(["hdiutil", "detach", "-quiet", mount], check=True)

        # The alias recorded where the image was mounted just now. Say where a user's Mac will mount it instead.
        alias.volume.posix_path = f"/Volumes/{VOLUME}"
        alias.target.posix_path = "/.background/background.tiff"
        alias.target.carbon_path = f"{VOLUME}:.background:\0background.tiff".encode()
        alias.target.cnid_path = None
        alias = alias.to_bytes()

        store = tmp / "DS_Store"
        with DSStore.open(str(store), "w+") as ds:
            ds["."]["vSrn"] = ("long", 1)
            ds["."]["bwsp"] = {
                # The height includes the title bar.
                "WindowBounds": "{{200, 120}, {%d, %d}}" % (WIDTH, HEIGHT + 28),
                "ShowSidebar": False, "ShowToolbar": False, "ShowStatusBar": False, "ShowPathbar": False,
                "ShowTabView": False, "ContainerShowSidebar": False,
            }
            ds["."]["icvp"] = {
                "viewOptionsVersion": 1, "backgroundType": 2, "backgroundImageAlias": alias,
                "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
                "iconSize": float(ICON), "textSize": 13.0, "arrangeBy": "none", "gridSpacing": 100.0,
                "gridOffsetX": 0.0, "gridOffsetY": 0.0, "labelOnBottom": True, "showIconPreview": True,
                "showItemInfo": False,
            }
            ds["."]["icvl"] = ("type", b"icnv")
            for name, place in PLACES.items():
                ds[name]["Iloc"] = place
        (OUT / "DS_Store").write_bytes(store.read_bytes())
    print("wrote background.tiff and DS_Store")


if __name__ == "__main__":
    main()
