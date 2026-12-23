#!/usr/bin/env python3
"""Cuts the downloaded critter sheets into the frames of the critters pack.

Usage: cut_critters.py DOWNLOADS OUTPUT_DIR      (needs numpy and Pillow)
Everything is turned to face right; tiny originals are enlarged by whole numbers.
SPDX-License-Identifier: GPL-3.0-or-later
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageSequence

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])


def find(pattern):
    return next(iter(sorted(SRC.glob(pattern))))


def key_out(img):
    """Make the backdrop, taken from the top-left corner, transparent."""
    a = np.array(img.convert("RGBA"))
    if a[0, 0, 3]:
        a[(a[..., :3] == a[0, 0, :3]).all(-1)] = 0
    return Image.fromarray(a)


def save(name, anim, frames, flip=False, zoom=1):
    (OUT / name).mkdir(parents=True, exist_ok=True)
    for i, f in enumerate(frames, 1):
        if flip:
            f = f.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
        f = f.resize((f.width * zoom, f.height * zoom), Image.Resampling.NEAREST)
        f.save(OUT / name / f"{anim}{i}.png", optimize=True)


def strip(path, w, h, row=0, cols=None):
    img = Image.open(path).convert("RGBA")
    return [img.crop((c * w, row * h, c * w + w, row * h + h)) for c in cols or range(img.width // w)]


def gif(path, shrink=1):
    """Whole frames of an animation, at the size the artist drew them."""
    frames = []
    for f in ImageSequence.Iterator(Image.open(path)):
        a = np.array(f.convert("RGBA"))
        a[a[..., 3] < 128] = 0
        frames.append(key_out(Image.fromarray(a[::shrink, ::shrink])))
    return frames


fox, rabbit = "fox/x/Fox/Fox_{}.png", "rabbit/x/Rabbit/Rabbit_{}.png"
save("fox", "walk", strip(SRC / fox.format("Walk"), 64, 36), flip=True)
save("fox", "stand", strip(SRC / fox.format("Idle"), 64, 36), flip=True)
save("fox", "pounce", strip(SRC / fox.format("Run"), 64, 36), flip=True)
save("rabbit", "hop", strip(SRC / rabbit.format("Hop"), 32, 26), flip=True)
save("rabbit", "graze", strip(SRC / rabbit.format("Idle"), 32, 26), flip=True)

save("cat", "walk", gif(find("cat/x/*/catwalkx2.gif"), 2), flip=True, zoom=2)
save("cat", "run", gif(find("cat/x/*/catrunx2.gif"), 2), flip=True, zoom=2)
sheet = key_out(Image.open(find("cat/x/*/catspritesoriginal.gif")))
solid = np.array(sheet)[:16, :, 3] > 0
edges = np.flatnonzero(np.diff(np.concatenate([[0], solid.any(0).astype(int), [0]])))
poses = []
for left, right in zip(edges[::2], edges[1::2]):
    if right - left > 6:
        tile = Image.new("RGBA", (30, 17))
        tile.paste(sheet.crop((left, 0, right, 17)), (15 - (right - left) // 2, 0))
        poses.append(tile)
save("cat", "pose", poses, flip=True, zoom=2)

save("kiwi", "walk", gif(find("kiwi/x/*/kiwiprofilewalkx2.gif"), 2), flip=True, zoom=3)
save("kiwi", "stand", gif(find("kiwi/x/*/kiwiprofilestaticx2.gif"), 2), flip=True, zoom=3)

save("blackbird", "fly", gif(SRC / "blackbird/blackbird.gif"))
bird = SRC / "bird2/b.png"
for anim, row, cols in (("startled", 0, range(2)), ("look", 1, range(9)), ("stand", 2, range(8)),
                        ("peck", 3, range(8)), ("hop", 4, range(6)), ("fly", 6, range(9))):
    save("bluebird", anim, strip(bird, 48, 32, row, cols))
