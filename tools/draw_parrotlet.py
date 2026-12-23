#!/usr/bin/env python3
"""Draws the blue Pacific parrotlet (Forpus coelestis) of the critters pack.

Usage: draw_parrotlet.py OUTPUT_DIR      (needs numpy and Pillow)
SPDX-License-Identifier: GPL-3.0-or-later
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H, GROUND = 52, 48, 46
Y, X = np.mgrid[0:H, 0:W].astype(float)


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


OUTLINE = rgb("1c2850")
BODY = [rgb(c) for c in ("b4dcf8", "8ec4f0", "6ca6de", "4f86c4")]
FACE = [rgb(c) for c in ("dcf2ff", "c2e4fb", "a2d0f4", "82b6e4")]
WING = [rgb(c) for c in ("86b8e8", "6698d4", "4c7cbc", "3c66a4")]
COBALT, COBALT_DARK = rgb("2c44c8"), rgb("2032a0")
BEAK, BEAK_DARK = rgb("f8dcc4"), rgb("dcae94")
FOOT = rgb("e0a4a4")


def ellipse(cx, cy, rx, ry, deg=0.0):
    """Signed coordinates inside a rotated ellipse; the mask is u² + v² <= 1."""
    a = math.radians(deg)
    dx, dy = X - cx, Y - cy
    return (dx * math.cos(a) + dy * math.sin(a)) / rx, (-dx * math.sin(a) + dy * math.cos(a)) / ry


class Bird:
    def __init__(self):
        self.px = np.zeros((H, W, 4), np.uint8)

    def fill(self, mask, colour):
        self.px[mask] = (*colour, 255)

    def ball(self, cx, cy, rx, ry, deg, tones):
        """An ellipse lit from the upper right."""
        u, v = ellipse(cx, cy, rx, ry, deg)
        inside = u * u + v * v <= 1
        light = ((X - cx) * 0.45 - (Y - cy) * 0.9) / max(rx, ry)
        for tone, low in zip(reversed(tones), (-9, -0.55, -0.1, 0.45)):
            self.fill(inside & (light >= low), tone)

    def wing(self, cx, cy, length, width, deg):
        """A wing from the shoulder (cx, cy), pointing along `deg`; cobalt towards the tip."""
        a = math.radians(deg)
        mx, my = cx + math.cos(a) * length / 2, cy + math.sin(a) * length / 2
        u, v = ellipse(mx, my, length / 2 + 1, width / 2, deg)
        inside = u * u + v * v <= 1
        rim = (u * u + v * v > 0.72) & inside
        for tone, low in zip(WING[::-1], (-9, -0.4, 0.1, 0.6)):
            self.fill(inside & (-v >= low), tone)
        self.fill(rim, WING[3])
        self.fill(inside & (u > 0.12) & (v > -0.15), COBALT)
        self.fill(inside & (u > 0.55), COBALT_DARK)

    def head(self, cx, cy, eye="open"):
        self.ball(cx, cy, 7.6, 7.2, 0, FACE)
        # crown a little bluer than the face
        u, v = ellipse(cx, cy, 7.6, 7.2)
        self.fill((u * u + v * v <= 1) & (v < -0.62) & (u < 0.5), BODY[1])
        # hooked little beak
        u, v = ellipse(cx + 7, cy + 1.6, 2.6, 2.9, 15)
        self.fill(u * u + v * v <= 1, BEAK)
        x, y = int(round(cx)), int(round(cy))
        for dx, dy in ((8, 4), (9, 3), (7, 4), (8, 5)):
            self.px[y + dy, x + dx] = (*BEAK_DARK, 255)
        # the cobalt streak behind the eye
        for dx, dy in ((0, 0), (-1, 0), (-2, 0), (-3, 1), (-4, 1), (-1, 1), (-2, 1), (-5, 2), (-4, 2)):
            self.px[y + dy, x + dx] = (*COBALT, 255)
        if eye == "open":
            self.px[y - 2:y + 2, x + 1:x + 4] = (*rgb("10101c"), 255)
            self.px[y - 2, x + 3] = (255, 255, 255, 255)
        else:
            self.px[y, x + 1:x + 5] = (*OUTLINE, 255)
            self.px[y - 1, x + 1] = (*OUTLINE, 255)

    def legs(self, xs, lift=(0, 0)):
        for x, up in zip(xs, lift):
            y = GROUND - 1 - up
            self.px[y - 3:y, x] = (*FOOT, 255)
            self.px[y, x - 1:x + 3] = (*FOOT, 255)

    def tail(self, x, y, dx, dy):
        for t in np.linspace(0, 1, 24):
            u, v = ellipse(x + dx * t, y + dy * t, 2.6 - t * 0.9, 2.2 - t * 0.6)
            self.fill(u * u + v * v <= 1, WING[2] if t < 0.6 else WING[3])

    def finish(self):
        solid = self.px[..., 3] > 0
        near = np.zeros_like(solid)
        near[1:] |= solid[:-1]
        near[:-1] |= solid[1:]
        near[:, 1:] |= solid[:, :-1]
        near[:, :-1] |= solid[:, 1:]
        self.px[near & ~solid] = (*OUTLINE, 255)
        return Image.fromarray(self.px, "RGBA")


def perched(dy=0, head=(0, 0), eye="open", steps=(0, 0), fluff=0.0, wing=112, hop=0):
    b = Bird()
    b.tail(17, 38 + dy - hop, -6, 5)
    b.legs((22, 27), (steps[0] + hop, steps[1] + hop))
    b.ball(24, 32.5 + dy - hop, 9.2 + fluff, 10.2 + fluff * 0.6, 18, BODY)
    b.head(28 + head[0], 20 + dy + head[1] - hop, eye)
    b.wing(21.5 - fluff / 2, 26.5 + dy - hop, 15, 9.5, wing)
    return b.finish()


def flying(angle, dy):
    b = Bird()
    b.tail(13, 31 + dy, -7, 2)
    b.wing(24, 25 + dy, 17, 8, angle - 12)  # the far wing
    b.ball(22, 29 + dy, 11, 7.6, -14, BODY)
    b.head(33, 23 + dy)
    b.wing(22, 26 + dy, 19, 9.5, angle)
    b.px[35 + dy:37 + dy, 20:23] = (*FOOT, 255)
    return b.finish()


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    sets = {
        # breathing, with a blink
        "stand": [perched(), perched(), perched(dy=1), perched(dy=1), perched(), perched(eye="shut")],
        # little parrot steps, head bobbing
        "walk": [
            perched(steps=(2, 0), head=(1, 0)),
            perched(dy=-1, head=(2, 0)),
            perched(steps=(0, 2), head=(1, 0)),
            perched(dy=1, head=(-1, 0)),
        ],
        # curious looks, a bow and a wing stretch
        "idle": [
            perched(head=(-3, 0)), perched(head=(-3, 1)), perched(head=(0, -1)), perched(head=(2, 0)),
            perched(dy=1, head=(3, 4)), perched(dy=1, head=(4, 7)), perched(dy=1, head=(3, 4)),
            perched(wing=140), perched(wing=165), perched(wing=140),
        ],
        # fluffed up into a ball
        "sleep": [perched(dy=1, head=(-2, 3), eye="shut", fluff=f) for f in (1.2, 1.6, 2.0, 1.6)],
        "fly": [flying(a, d) for a, d in ((-118, 2), (-150, 1), (165, 0), (128, -1), (100, -1), (160, 1))],
        "peck": [perched(head=(-3, -1)), perched(head=(5, 3)), perched(head=(6, 6)), perched(head=(2, 1))],
    }
    for name, frames in sets.items():
        for i, frame in enumerate(frames, 1):
            frame.save(out / f"{name}{i}.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
