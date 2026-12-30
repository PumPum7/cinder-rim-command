#!/usr/bin/env python3
"""Tile stills into one contact sheet for review: sheet.py out.png a.png b.png ... (needs Pillow)."""
import sys
from PIL import Image, ImageDraw

out, paths = sys.argv[1], sys.argv[2:]
cols = 2 if len(paths) <= 4 else 3
w, h = 640, 360
rows = -(-len(paths) // cols)
sheet = Image.new("RGB", (cols * w, rows * h))
for i, path in enumerate(paths):
    im = Image.open(path).convert("RGB").resize((w, h))
    ImageDraw.Draw(im).text((8, 6), path.rsplit("/", 1)[-1], fill=(255, 255, 255))
    sheet.paste(im, ((i % cols) * w, (i // cols) * h))
sheet.save(out)
