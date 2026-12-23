#!/usr/bin/env python3
"""Draws the Espers, amormon's own team of students with powers.

Usage: draw_espers.py OUTPUT_DIR      (needs numpy and Pillow)
SPDX-License-Identifier: GPL-3.0-or-later
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H, GROUND = 128, 72, 70
CX = W // 2
Y, X = np.mgrid[0:H, 0:W].astype(float)


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def tones(text):
    return [rgb(c) for c in text.split()]


LINE = rgb("20203a")
SKIN = tones("fff0e2 fcd9c2 eab49c")
SKIN_LINE = rgb("a8645c")
WHITE = rgb("ffffff")


def ellipse(cx, cy, rx, ry, deg=0.0):
    a = math.radians(deg)
    dx, dy = X - cx, Y - cy
    u = (dx * math.cos(a) + dy * math.sin(a)) / rx
    v = (-dx * math.sin(a) + dy * math.cos(a)) / ry
    return u * u + v * v <= 1


def limb(x0, y0, x1, y1, r0, r1=None):
    """A tapering stroke from one point to another."""
    r1 = r0 if r1 is None else r1
    dx, dy = x1 - x0, y1 - y0
    t = np.clip(((X - x0) * dx + (Y - y0) * dy) / max(dx * dx + dy * dy, 1e-6), 0, 1)
    return np.hypot(X - x0 - t * dx, Y - y0 - t * dy) <= r0 + (r1 - r0) * t


def poly(*pts):
    inside = np.zeros((H, W), bool)
    for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
        if y0 != y1:
            cross = (y0 > Y) != (y1 > Y)
            inside ^= cross & (X < (x1 - x0) * (Y - y0) / (y1 - y0) + x0)
    return inside


def grow(m):
    n = m.copy()
    n[1:] |= m[:-1]
    n[:-1] |= m[1:]
    n[:, 1:] |= m[:, :-1]
    n[:, :-1] |= m[:, 1:]
    return n


class Canvas:
    def __init__(self):
        self.px = np.zeros((H, W, 4), np.uint8)

    def fill(self, mask, colour):
        self.px[mask] = (*colour, 255)

    def part(self, mask, shades, line=LINE, light=(0.4, -0.9)):
        """A shape with an outline, lit from the upper right."""
        self.fill(grow(mask) & ~mask, line)
        if not mask.any():
            return
        ys, xs = np.nonzero(mask)
        size = max(np.ptp(xs), np.ptp(ys), 2) / 2
        glow = ((X - xs.mean()) * light[0] + (Y - ys.mean()) * light[1]) / size
        for shade, low in zip(reversed(shades), (-9, -0.45, 0.4)):
            self.fill(mask & (glow >= low), shade)

    def dot(self, x, y, colour, w=1, h=1):
        x, y = round(x), round(y)
        self.px[max(y, 0):y + h, x:x + w] = (*colour, 255)

    def image(self):
        return Image.fromarray(self.px, "RGBA")


def spark(c, x, y, points, colours, width=1.3):
    """A crackle of electricity through `points`, relative to (x, y)."""
    pts = [(x + a, y + b) for a, b in points]
    for colour, r in zip(colours, (width, width * 0.45)):
        for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
            c.fill(limb(x0, y0, x1, y1, r), colour)


# The academy uniform is shared; ribbon, eyes, hair and leggings are each girl's own.
UNIFORM = {
    "blouse": tones("ffffff eef1fa c3cbe2"),
    "vest": tones("56699e 3f5085 2e3b68"),
    "skirt": tones("8a96b8 6b779c 4c567a"),
    "shoes": tones("9a6248 74442f 502c20"),
    "crest": rgb("ffd84a"),
}
VOLT = UNIFORM | {
    "hair": tones("e2effd b0cbee 7898cc"), "hair_line": rgb("34426e"), "eyes": tones("164a9c 3a8cf0 9ad4ff"),
    "ribbon": tones("ffe978 ffc928 d89010"), "legs": tones("3c3c54 2c2c42 202032"),
    "power": (rgb("4fb4ff"), rgb("f4fcff")),
}
BLINK = UNIFORM | {
    "hair": tones("d2f7dc 8fdcae 53a988"), "hair_line": rgb("1f5648"), "eyes": tones("8c2a52 e0588c ffb4cc"),
    "ribbon": tones("ff9cb8 ee5c88 b83860"), "legs": tones("ffffff e6e9f4 b8bfd6"),
    "power": (rgb("ff7ab8"), rgb("fff0f8")),
}
GALE = UNIFORM | {
    "hair": tones("a884c4 6d4a90 482e68"), "hair_line": rgb("28183e"), "eyes": tones("1c6a58 36b494 a4f0d8"),
    "ribbon": tones("a0f0dc 4cc8ac 2c9080"), "legs": tones("5a4a70 423456 2e243e"),
    "power": (rgb("7ce0cc"), rgb("f0fffa")),
}


def student(look, style, bob=0, near=(-3, 0), far=(5, 0), arm=(10, 6), far_arm=(-8, -4), eye="open", mouth="smile",
            head=(0, 0), sway=0.0, lift=0.0, effects=()):
    """One frame. Limb poses are (angle at the joint, extra bend) in degrees, forwards positive.

    `sway` moves hair and skirt back, `lift` lets them float up. `effects` are called with
    the canvas and the near hand's position once everything else is drawn.
    """
    c = Canvas()
    hair, edge = look["hair"], look["hair_line"]
    hip, shoulder = (CX - 1, 51 + bob), (CX - 1, 38.5 + bob)
    hx, hy = CX + 1 + head[0], 25 + bob + head[1]

    def reach(origin, pose, upper, lower):
        a, b = math.radians(pose[0]), math.radians(pose[0] + pose[1])
        mid = (origin[0] + upper * math.sin(a), origin[1] + upper * math.cos(a))
        return mid, (mid[0] + lower * math.sin(b), mid[1] + lower * math.cos(b))

    def leg(pose, dx):
        knee, foot = reach((hip[0] + dx, hip[1]), pose, 9, 9)
        foot = (foot[0], min(foot[1], GROUND - 2))
        c.part(limb(hip[0] + dx, hip[1], *knee, 2.7, 2.3) | limb(*knee, *foot, 2.3, 1.7), look["legs"])
        c.part(limb(foot[0] - 0.6, foot[1] + 0.2, foot[0] + 3, foot[1] + 0.5, 1.8, 1.5), look["shoes"])

    def arm_part(pose, dx):
        elbow, hand = reach((shoulder[0] + dx, shoulder[1]), pose, 6, 6)
        c.part(limb(*elbow, *hand, 1.7, 1.6), SKIN, SKIN_LINE)
        start = (shoulder[0] + dx, shoulder[1])
        cuff = (start[0] + (elbow[0] - start[0]) * 0.75, start[1] + (elbow[1] - start[1]) * 0.75)
        c.part(limb(*start, *cuff, 2.4, 2.9), look["blouse"], rgb("5c6690"))
        return hand

    def lock(*pts, shades=hair):
        """A pointed strand through the given points."""
        m = np.zeros((H, W), bool)
        n = len(pts) - 1
        for k, ((x0, y0, r0), (x1, y1, r1)) in enumerate(zip(pts, pts[1:])):
            m |= limb(x0, y0, x1, y1, r0, r1 if k < n - 1 else max(r1, 0.3))
        c.part(m, shades, edge)

    dark = [hair[1], hair[2], hair[2]]
    # --- behind the body
    if style == "volt":  # a layered bob with flicked ends
        c.part(ellipse(hx - 1.5, hy, 11.2, 10.8), dark, edge)
        for dx, ln, r in ((-10, 12, 2.8), (-7, 14, 3), (-3.5, 13, 3)):
            lock((hx + dx + 2, hy + 1, r), (hx + dx, hy + 8, r), (hx + dx - 3 - sway, hy + ln - lift, 0.3), shades=dark)
    elif style == "blink":  # two buns with ribbons and a short nape
        for bx in (-9, 5):
            c.part(ellipse(hx + bx, hy - 9.5, 4.6, 4.4), hair, edge)
            c.fill(ellipse(hx + bx + 0.6, hy - 11, 1.8, 1), WHITE)
            lock((hx + bx - 1, hy - 5.5, 1.3), (hx + bx - 4 - sway, hy - 2 - lift, 1.8), (hx + bx - 5 - sway * 2, hy + 3 - lift, 0.5),
                 shades=look["ribbon"])
        c.part(ellipse(hx - 1.5, hy + 0.5, 10.8, 10.2), dark, edge)
        lock((hx - 8, hy + 2, 2.6), (hx - 8.5, hy + 8, 2.2), (hx - 10 - sway, hy + 11 - lift, 0.3), shades=dark)
    else:  # a long, high ponytail
        tail = ((hx - 7, hy - 8, 3), (hx - 14 - sway, hy - 5 - lift * 0.4, 4.2), (hx - 18 - sway * 2, hy + 6 - lift, 4.4),
                (hx - 18 - sway * 3.2, hy + 17 - lift * 1.7, 3), (hx - 22 - sway * 4.4, hy + 25 - lift * 2.4, 0.3))
        lock(*tail, shades=[hair[0], hair[1], hair[2]])
        lock((hx - 15 - sway, hy + 2 - lift * 0.6, 1.6), (hx - 14 - sway * 2, hy + 13 - lift * 1.4, 1.5),
             (hx - 15 - sway * 3, hy + 20 - lift * 2, 0.3), shades=dark)
        c.part(ellipse(hx - 1.5, hy, 10.8, 10.4), dark, edge)

    # --- the body
    arm_part(far_arm, 3.6)
    leg(far, 2)
    leg(near, -2)
    waist, hem = 48 + bob, 56 + bob - max(lift, 0) * 0.15
    skirt = poly((CX - 5, waist - 1), (CX + 4, waist - 1), (CX + 8 - sway * 0.3, hem), (CX - 9 - sway * 0.8, hem))
    c.part(skirt, look["skirt"])
    for k in (-5.5, -2, 1.5, 5):  # pleats
        c.fill(skirt & (abs(X - (CX - 0.5 + k * (0.55 + (Y - waist) / 16) - sway * 0.4)) < 0.5) & (Y > waist), look["skirt"][2])
    vest = poly((CX - 5, 36 + bob), (CX + 4, 36 + bob), (CX + 4.5, 49 + bob), (CX - 5.5, 49 + bob))
    c.part(vest, look["vest"])
    c.fill(poly((CX - 1, 35 + bob), (CX + 5, 35 + bob), (CX + 2.5, 41 + bob)) & vest, look["blouse"][1])
    c.fill(vest & (Y >= 47 + bob) & (Y < 48 + bob), look["vest"][0])
    c.dot(CX - 2, 41 + bob, look["crest"], 2, 2)
    # a bow at the collar
    for side in (-1, 1):
        c.part(poly((CX + 2, 38 + bob), (CX + 2 + side * 4, 36 + bob), (CX + 2 + side * 4, 40 + bob)), look["ribbon"])
    c.dot(CX + 2, 37 + bob, look["ribbon"][2], 1, 2)

    # --- the face, with a small pointed chin
    face = ellipse(hx + 1, hy - 0.5, 9.2, 8.6) | poly((hx - 6, hy + 3), (hx + 9.6, hy + 3), (hx + 5, hy + 10), (hx + 3, hy + 10))
    c.part(face, [SKIN[0], SKIN[0], SKIN[1]], SKIN_LINE)
    deep, mid, pale = look["eyes"]
    for ex, w in ((hx - 0.5, 4), (hx + 6, 3)):
        ey = hy - 0.5
        if eye in ("open", "fierce"):
            tall = 6 if eye == "open" else 5
            top = ey if eye == "open" else ey + 1
            c.dot(ex, top, WHITE, w, tall)
            c.dot(ex + (w == 4), top + 1, deep, 3, tall - 1)
            c.dot(ex + (w == 4), top + 3, mid, 3, tall - 3)
            c.dot(ex + (w == 4) + 1, top + tall - 1, pale, 1, 1)
            c.dot(ex + (w == 4), top + 1, WHITE, 1, 2)
            c.dot(ex - 0.6 * (w == 4), top, LINE, w + (w == 4), 1)
            if eye == "fierce":
                c.dot(ex, ey - 2, edge, w, 1)
        else:
            c.dot(ex, ey + 4, LINE, w, 1)
            c.dot(ex - 1, ey + 3, LINE)
    for bx in (hx - 2, hx + 8):
        c.dot(bx, hy + 5.6, rgb("ffb0a8"), 2, 1)
    lips = rgb("b05058")
    if mouth == "smile":
        c.dot(hx + 3, hy + 7, lips, 3, 1)
    elif mouth == "open":
        c.dot(hx + 3, hy + 6.6, lips, 3, 2)
        c.dot(hx + 4, hy + 7.6, rgb("ff9a98"))
    else:
        c.dot(hx + 4, hy + 7, lips, 2, 1)

    # --- hair in front: a crown, then separate strands of fringe
    c.part(ellipse(hx - 0.4, hy - 3.2, 10.8, 8.6) & (Y < hy - 3) | ellipse(hx - 0.6, hy - 1, 10.8, 10) & (X < hx - 5) & (Y < hy + 2),
           hair, edge)
    fringe = {
        "volt": ((-6, -8, 1), (-1.5, -3.5, -0.5), (3, 2.5, -1.2), (6.5, 6, -1.8), (9.5, 9.8, -1)),
        "blink": ((-5, -5.5, -1), (-1.5, -1.5, -1.6), (2, 2.5, -1.6), (5.5, 6, -1.6), (9, 9.4, -1.4)),
        "gale": ((-6, -7, 1.5), (-3, -5, -0.6), (4, 5.5, -1.6), (7, 9, -1.2), (8.5, 10.6, 0)),
    }[style]
    for x0, x1, drop in fringe:
        lock((hx + x0 * 0.7 + 0.5, hy - 8, 2.4), (hx + (x0 + x1) / 2, hy - 4.5, 2.1), (hx + x1, hy + drop, 0.3))
    for side, x0, r in ((-1, -7.5, 1.8), (1, 11.2, 0.9)):  # locks framing the face
        ln = {"volt": 9, "blink": 7, "gale": 12}[style] - (side > 0) * 2
        lock((hx + x0, hy - 4, r), (hx + x0 - 0.4 * (side < 0), hy + 3, r), (hx + x0 + 0.6 * -side - sway * 0.6, hy + ln - lift * 0.4, 0.3))
    crown = ellipse(hx - 0.4, hy - 3.2, 10, 8)
    shine = crown & ~ellipse(hx - 0.4, hy - 1.4, 9.4, 8) & (X > hx - 5) & (X < hx + 7) & (Y > hy - 10) & ((X + Y) % 5 > 1)
    c.fill(shine, hair[0] if style != "gale" else rgb("cfb0e6"))
    if style == "volt":
        lock((hx - 1, hy - 10.5, 1.2), (hx + 2.5 + sway * 0.4, hy - 14, 1), (hx + 6 + sway * 0.4, hy - 13.5, 0.3))
        for dx, dy in ((-5, -5), (-6, -4), (-5, -4), (-4, -4), (-5, -3), (-6, -2)):  # a bolt-shaped clip
            c.dot(hx + dx, hy + dy, look["crest"])
    elif style == "gale":
        c.part(ellipse(hx - 7.5, hy - 8.5, 2, 2.6, 30), look["ribbon"])

    hand = arm_part(arm, -3)
    for effect in effects:
        effect(c, hand, look["power"])
    return c.image()


# --- effects -------------------------------------------------------------------------------

ZIG = [(0, 0), (3, -4), (4, 0), (7, -4)]
ZAG = [(0, 0), (-3, 3), (0, 4), (-3, 8)]
TICK = [(0, 0), (2, -3), (3, 1)]


def crackle(x, y, shape):
    return lambda c, hand, power: spark(c, CX + x, y, shape, power)


def palm(shape):
    return lambda c, hand, power: spark(c, hand[0] + 1, hand[1] - 2, shape, power)


def beam(width, phase):
    """A straight lance of light with lightning coiling round it."""
    def draw(c, hand, power):
        x, y = hand[0] + 3, hand[1]
        end = W - 3
        coil = [(k, 3.6 * math.sin(k * 0.55 + phase)) for k in range(0, int(end - x), 3)]
        spark(c, x, y, coil, power, 1.0)
        c.fill(limb(x, y, end, y, width, width * 0.6), power[0])
        c.fill(limb(x, y, end, y, width * 0.55, width * 0.3), power[1])
        c.fill(ellipse(x, y, width + 2.4, width + 2.4), power[0])
        c.fill(ellipse(x, y, width + 1, width + 1), power[1])
    return draw


def motes(seed, n, spread):
    """Bright squares, as when Blink folds space."""
    def draw(c, hand, power):
        rng = np.random.default_rng(seed)
        for _ in range(n):
            x, y = CX + rng.normal(0, spread), 42 + rng.normal(0, spread * 1.3)
            size = int(rng.integers(1, 4))
            if 2 < x < W - 5 and 2 < y < H - 5:
                c.dot(x, y, power[int(rng.integers(0, 2))], size, size)
    return draw


def gust(x, y, length, phase):
    """A curl of wind."""
    def draw(c, hand, power):
        pts = [(k, 2.2 * math.sin(k * 0.3 + phase)) for k in range(0, length, 2)]
        curl = [(length + 3.5 * math.sin(a), -3.5 + 3.5 * math.cos(a) + pts[-1][1]) for a in np.linspace(0, 4.4, 9)]
        spark(c, CX + x, y, pts + curl, power, 0.95)
    return draw


def keep_columns(img, share, shift):
    """Leave only some vertical slices of a picture, pushed up and down: half here, half there."""
    a = np.array(img)
    out = np.zeros_like(a)
    for x0 in range(0, W, 3):
        k = (x0 // 3 * 7) % 10 / 10
        if k < share:
            n = int(shift * (0.5 if x0 % 2 else -1))
            strip = np.roll(a[:, x0:x0 + 3], n, axis=0)
            strip[:n if n > 0 else 0] = 0
            if n < 0:
                strip[n:] = 0
            out[:, x0:x0 + 3] = strip
    return Image.fromarray(out, "RGBA")


# --- animations ----------------------------------------------------------------------------

def common(look, style, stride=32):
    """What all three do: stand, run, sleep, and dangle from the mouse."""
    def pose(**kw):
        return student(look, style, **kw)

    run = []
    for i in range(8):
        p = 2 * math.pi * i / 8
        swing, up = math.sin(p), math.cos(p)
        run.append(pose(
            bob=round(1 - 2 * abs(swing)), near=(stride * swing, -52 * max(0, up) - 6), far=(-stride * swing, -52 * max(0, -up) - 6),
            arm=(-34 * swing, 50), far_arm=(34 * swing, 50), sway=1.4 + 0.7 * math.sin(p * 2), lift=1.5 + math.cos(p * 2)))
    return pose, {
        "stand": [pose(), pose(sway=0.4), pose(bob=1, sway=0.8), pose(bob=1, sway=0.4), pose(), pose(eye="shut")],
        "run": run,
        "sleep": [pose(bob=b, head=(1, 2), eye="shut", mouth="flat", sway=w) for b, w in ((0, 0), (1, 0.3), (1, 0.6), (0, 0.3))],
        "held": [pose(bob=-3, near=(a, -24), far=(-a, -24), arm=(-105 - a, -12), far_arm=(105 + a, 12), mouth="open", sway=s, lift=3)
                 for a, s in ((20, -0.6), (-12, 0.8))],
    }


GUARD = dict(near=(-20, -4), far=(24, -8), eye="fierce", mouth="flat")


def volt():
    pose, sets = common(VOLT, "volt")
    sets["idle"] = [pose(arm=(60, 45), mouth=m, sway=w, effects=e) for m, w, e in (
        ("smile", 0, ()), ("smile", 0.4, (palm(TICK),)), ("open", 0.8, (palm(ZIG),)),
        ("open", 0.4, (palm(TICK), crackle(-17, 18, ZAG))), ("open", 0, (palm(ZIG), crackle(17, 14, ZAG))),
        ("smile", 0.4, (palm(TICK), crackle(-15, 12, TICK))))]
    sets["attack"] = [
        pose(arm=(-50, 60), effects=(crackle(-16, 40, TICK),), **GUARD),
        pose(arm=(-60, 80), lift=2, effects=(crackle(-15, 36, ZIG), crackle(17, 14, ZAG)), **GUARD),
        pose(arm=(88, 4), sway=1, lift=2, effects=(palm(ZIG), crackle(-16, 16, ZAG)), **GUARD),
        *(pose(arm=(90, 0), sway=2.2 + 0.4 * i, lift=4, effects=(beam(w, i * 2.0),), **GUARD) for i, w in enumerate((1.6, 2.6, 2.2))),
        pose(arm=(84, 8), sway=1, lift=1, effects=(palm(TICK),), **GUARD),
    ]
    return sets


def blink():
    pose, sets = common(BLINK, "blink", 34)
    sets["idle"] = [pose(arm=(-6, 4), far_arm=(150, 10), eye=e, mouth=m, effects=f) for e, m, f in (
        ("open", "smile", ()), ("open", "smile", (motes(3, 4, 12),)), ("shut", "open", (motes(4, 8, 13),)),
        ("shut", "open", (motes(5, 8, 13),)), ("open", "open", (motes(6, 5, 13),)), ("open", "smile", ()))]
    whole = pose(eye="shut", arm=(70, 60), far_arm=(80, 50), lift=2)
    gone = []
    for i, share in enumerate((0.9, 0.55, 0.2, 0.0, 0.0, 0.2, 0.55, 0.9)):
        c = Canvas()
        c.px[:] = np.array(keep_columns(whole, share, (1 - share) * 8))
        motes(20 + i, 6 + int(16 * (1 - share)), 6 + 6 * (1 - share))(c, None, BLINK["power"])
        gone.append(c.image())
    sets["blink"] = gone

    def appear(x, share):  # a kick from a fold in the air
        hit = pose(near=(82, -4), far=(-6, -10), arm=(-40, 60), far_arm=(50, 60), eye="fierce", mouth="open", sway=1.5, lift=2)
        c = Canvas()
        c.px[:] = np.roll(np.array(keep_columns(hit, share, (1 - share) * 6)), x, axis=1)
        motes(40 + x, 7, 10)(c, None, BLINK["power"])
        return c.image()
    sets["attack"] = [pose(**GUARD), gone[1], gone[3], appear(10, 0.6), appear(14, 1), appear(14, 1), gone[4], gone[6]]
    return sets


def gale():
    pose, sets = common(GALE, "gale")
    sets["idle"] = [pose(arm=(100, 20), eye=e, sway=s, lift=l, effects=(gust(-26, 56, 26 + 3 * (i % 3), i),)) for i, (e, s, l) in enumerate(
        (("open", 0.5, 2), ("open", 1, 4), ("shut", 1.4, 6), ("shut", 1.2, 7), ("shut", 1, 6), ("open", 0.6, 3)))]
    sets["fly"] = [pose(bob=-3 + b, near=(-24, -30), far=(-6, -34), arm=(-62, -8), far_arm=(66, 8), sway=1.6 + w, lift=6 + 2 * w,
                        effects=(gust(-30, 66, 40, i * 1.6), gust(-24, 59, 22, i * 1.6 + 2)))
                   for i, (b, w) in enumerate(((0, 0), (0, 0.5), (1, 0.8), (0, 0.3)))]
    sets["attack"] = [
        pose(arm=(-50, 50), sway=0.4, lift=2, effects=(gust(-28, 46, 14, 0),), **GUARD),
        pose(arm=(-30, 70), sway=0.8, lift=4, effects=(gust(-30, 40, 18, 1), gust(-28, 56, 16, 2)), **GUARD),
        *(pose(arm=(90, 0), sway=2 + 0.3 * i, lift=7, effects=(gust(14, 34, 30, i), gust(14, 42, 34, i + 1.5), gust(14, 50, 28, i + 3)), **GUARD)
          for i in range(4)),
        pose(arm=(80, 10), sway=1, lift=3, **GUARD),
    ]
    return sets


def main(out):
    for name, sets in {"volt": volt(), "blink": blink(), "gale": gale()}.items():
        (out / name).mkdir(parents=True, exist_ok=True)
        for old in (out / name).glob("*.png"):
            old.unlink()
        for anim, frames in sets.items():
            for i, frame in enumerate(frames, 1):
                frame.save(out / name / f"{anim}{i}.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
