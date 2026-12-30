#!/usr/bin/env python3
"""Render officer portraits to assets/portraits/. Needs Pillow.

  art/portraits/build.py              all officers, three variants each
  art/portraits/build.py KEY...       only these officers
  art/portraits/build.py --sheet OUT.jpg [KEY...]   contact sheet instead (with 64 px row)
"""
import os
import sys
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from officers import OFFICERS, render  # noqa: E402

VARIANTS = ("normal", "wounded", "captured")
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "portraits")


def name(key, variant):
    return key if variant == "normal" else f"{key}_{variant}"


def sheet(path, keys):
    cell_w, cell_h = 256 * 3 + 64 * 3 + 40, 320 + 34
    cols = 2 if len(keys) > 2 else 1
    rows = -(-len(keys) // cols)
    im = Image.new("RGB", (cols * cell_w, rows * cell_h), "#05090c")
    d = ImageDraw.Draw(im)
    for i, key in enumerate(keys):
        x, y = (i % cols) * cell_w, (i // cols) * cell_h
        d.text((x + 8, y + 8), key, fill="#ffffff")
        for j, v in enumerate(VARIANTS):
            p = render(key, v)
            im.paste(p.resize((256, 320), Image.LANCZOS), (x + j * 256, y + 30))
            im.paste(p.resize((51, 64), Image.LANCZOS), (x + 3 * 256 + 12 + j * 64, y + 30))
    im.save(path, quality=90)


def main(args):
    if args and args[0] == "--sheet":
        return sheet(args[1], args[2:] or list(OFFICERS))
    os.makedirs(OUT, exist_ok=True)
    for key in args or OFFICERS:
        for v in VARIANTS:
            render(key, v).save(os.path.join(OUT, name(key, v) + ".png"), optimize=True)
        print(key)


if __name__ == "__main__":
    main(sys.argv[1:])
