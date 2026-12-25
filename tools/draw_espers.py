#!/usr/bin/env python3
"""Draws the Espers, amormon's own team of students with powers, in a manga style.

Usage: draw_espers.py OUTPUT_DIR      (needs numpy and Pillow)

The girls are drawn large with smooth curves and flat cel shading, then scaled down.
SPDX-License-Identifier: GPL-3.0-or-later
"""
import math
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

W, H, GROUND = 168, 100, 98
CX = 70
K = 8  # drawn this much larger
Y, X = np.mgrid[0:H, 0:W].astype(float)


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def tones(text):
    return [rgb(c) for c in text.split()]


LINE = rgb("20203a")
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


class Canvas:
    """The finished size, where sparks and wind are added."""

    def __init__(self, px=None):
        self.px = np.zeros((H, W, 4), np.uint8) if px is None else px

    def fill(self, mask, colour):
        self.px[mask] = (*colour, 255)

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


def bezier(p0, p1, p2, n=14):
    return [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(p0, p1, p2))
            for t in np.linspace(0, 1, n)]


def smooth(points, closed=True, n=8):
    """A curve through all the points (Catmull-Rom)."""
    out, m = [], len(points)
    for i in range(m if closed else m - 1):
        if closed:
            p0, p1, p2, p3 = (points[(i + d) % m] for d in (-1, 0, 1, 2))
        else:
            p0, p1, p2, p3 = (points[min(max(i + d, 0), m - 1)] for d in (-1, 0, 1, 2))
        for t in np.linspace(0, 1, n, endpoint=False):
            out.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3)
                             for a, b, c, d in zip(p0, p1, p2, p3)))
    return out if closed else out + [points[-1]]


def oval(cx, cy, rx, ry, a0=0, a1=360, n=40):
    return [(cx + rx * math.cos(math.radians(a)), cy + ry * math.sin(math.radians(a))) for a in np.linspace(a0, a1, n)]


class Ink:
    """A large drawing surface working in final pixels."""

    def __init__(self):
        self.img = Image.new("RGB", (W * K, H * K))
        self.alpha = Image.new("L", self.img.size)
        self.pen, self.cover = ImageDraw.Draw(self.img), ImageDraw.Draw(self.alpha)

    def shape(self, pts, colour, line=None, width=1.0, shade=(), inside=None):
        """A filled outline. `shade` is a list of (points, colour) kept inside it."""
        big = [(x * K, y * K) for x, y in pts]
        if line:
            self.stroke(pts + pts[:1], line, width * 2, inside)
        if not shade and inside is None:
            self.pen.polygon(big, fill=colour)
            self.cover.polygon(big, fill=255)
            return
        mask = self.mask(pts)
        if inside is not None:
            mask = Image.fromarray(np.minimum(np.array(mask), np.array(inside)))
        self.img.paste(colour, mask=mask)
        self.alpha.paste(255, mask=mask)
        for more, tone in shade:
            part = np.minimum(np.array(self.mask(more)), np.array(mask))
            self.img.paste(tone, mask=Image.fromarray(part))

    def mask(self, pts):
        m = Image.new("L", self.img.size)
        ImageDraw.Draw(m).polygon([(x * K, y * K) for x, y in pts], fill=255)
        return m

    def stroke(self, pts, colour, width, inside=None, taper=False):
        n = len(pts) - 1
        for k, ((x0, y0), (x1, y1)) in enumerate(zip(pts, pts[1:])):
            w = width * (math.sin(math.pi * (k + 0.7) / (n + 0.4)) if taper else 1)
            r = w * K / 2
            for pen, tone in ((self.pen, colour), (self.cover, 255)):
                pen.line([(x0 * K, y0 * K), (x1 * K, y1 * K)], fill=tone, width=max(1, round(2 * r)))
                pen.ellipse([x1 * K - r, y1 * K - r, x1 * K + r, y1 * K + r], fill=tone)

    def limb(self, pts, radii, colours, line, width=0.9):
        """A rounded limb through its joints, with a shadow along the back."""
        for grow, tone in ((width, line), (0, colours[1])):
            self._tube(pts, [r + grow for r in radii], tone)
        self._tube([(x + r * 0.28, y - r * 0.1) for (x, y), r in zip(pts, radii)], [r * 0.7 for r in radii], colours[0])

    def _tube(self, pts, radii, colour):
        for (x0, y0), (x1, y1), r0, r1 in zip(pts, pts[1:], radii, radii[1:]):
            for t in np.linspace(0, 1, 16):
                x, y, r = (x0 + (x1 - x0) * t) * K, (y0 + (y1 - y0) * t) * K, (r0 + (r1 - r0) * t) * K
                self.pen.ellipse([x - r, y - r, x + r, y + r], fill=colour)
                self.cover.ellipse([x - r, y - r, x + r, y + r], fill=255)

    def lean(self, far, pivot):
        """Bend everything above the row `pivot` sideways, more and more towards the top."""
        for img in (self.img, self.alpha):
            a = np.array(img)
            for y in range(int(pivot * K)):
                a[y] = np.roll(a[y], round(far * K * (1 - y / K / pivot) ** 1.4), axis=0)
            img.paste(Image.fromarray(a))

    def finish(self):
        """Scale down, with a crisp outer edge: the desktop may have no compositor."""
        a = np.array(self.alpha.resize((W, H), Image.Resampling.BOX)).astype(float)
        c = np.array(self.img, float) * (np.array(self.alpha)[..., None] / 255)
        c = c.reshape(H, K, W, K, 3).mean((1, 3))
        c = np.where(a[..., None] > 0, c * 255 / np.maximum(a[..., None], 1), 0)
        solid = a > 110
        out = np.zeros((H, W, 4), np.uint8)
        out[solid] = np.concatenate([c, np.full((H, W, 1), 255.0)], 2)[solid].round().clip(0, 255)
        return out


SKIN = tones("fff1e6 fbd0bc")
SKIN_LINE = rgb("9c5a54")
CLOTH = tones("ffffff d5dcf0")
CLOTH_LINE = rgb("5a6388")
NAVY = tones("3a4a80 28345e")
SHOE = tones("8a5240 5e3428")

# "hair": light, base, shadow, line, and the ring of shine
VOLT = {"hair": tones("cfe2fb b2cdf3 86a5da 3c4c80 ffffff"), "eyes": tones("123a86 2f86ee 9fe0ff"),
        "bow": tones("ffd84a e8a51c"), "legs": tones("3a3b52 262739"), "power": (rgb("4fb4ff"), rgb("f4fcff"))}
BLINK = {"hair": tones("c4f2d6 9fe2bd 6cbd97 256552 f8fffa"), "eyes": tones("8a1f50 ea5a94 ffc6dc"),
         "bow": tones("ff7fa8 d94a7c"), "legs": tones("ffffff d3d9ec"), "power": (rgb("ff7ab8"), rgb("fff0f8"))}
GALE = {"hair": tones("6a5a92 4a3d70 32284f 191230 c8b8ee"), "eyes": tones("0f5a4c 2eb796 b4f8e2"),
        "bow": tones("52d8bc 2a9c88"), "legs": tones("3a3b52 262739"), "power": (rgb("7ce0cc"), rgb("f0fffa"))}


def student(look, style, bob=0, near=(-2, 0), far=(4, 0), arm=(12, 10), far_arm=(-10, -4), eye="open", mouth="smile",
            head=(0, 0), sway=0.0, lift=0.0, effects=(), aloft=0.0, tilt=0.0):
    """One frame. Limb poses are (angle at the joint, extra bend) in degrees, forwards positive.

    `sway` moves hair and skirt back, `lift` lets them float up. `effects` are called with
    the canvas and the near hand's position once everything else is drawn. `aloft` lifts both arms
    from the sides (just over 0) until they meet over the head (1), and `tilt` leans the body
    sideways so that the top of the head moves that far.
    """
    ink = Ink()
    light, base, dark, line, ring = look["hair"]
    ox, oy = CX, GROUND - 56 + bob  # the middle of the head
    hx, hy = ox + head[0], oy + head[1]
    neck, hip = oy + 15, oy + 35

    def at(*pts):
        return [(hx + x, hy + y) for x, y in pts]

    def on(*pts):
        return [(ox + x, neck + y) for x, y in pts]

    def reach(origin, pose, upper, lower):
        a, b = math.radians(pose[0]), math.radians(pose[0] + pose[1])
        mid = (origin[0] + upper * math.sin(a), origin[1] + upper * math.cos(a))
        return mid, (mid[0] + lower * math.sin(b), mid[1] + lower * math.cos(b))

    def leg(pose, dx):
        start = (ox + dx, hip)
        knee, foot = reach(start, pose, 9.5, 9.5)
        foot = (foot[0], min(foot[1], GROUND - 2.4))
        ink.limb([start, knee, foot], [3.1, 2.6, 1.9], look["legs"], LINE)
        ink.limb([(foot[0] - 0.6, foot[1] + 0.4), (foot[0] + 3.2, foot[1] + 0.7)], [1.9, 1.5], SHOE, rgb("38201c"), 0.8)

    def draw_arm(pose, dx):
        start = (ox + dx, neck + 3.4)
        elbow, hand = reach(start, pose, 6.8, 6.6)
        ink.limb([elbow, hand], [1.7, 1.5], SKIN, SKIN_LINE, 0.8)
        ink.limb([hand, (hand[0] + 0.6, hand[1] + 0.3)], [1.9, 1.7], SKIN, SKIN_LINE, 0.8)
        cuff = (start[0] + (elbow[0] - start[0]) * 0.9, start[1] + (elbow[1] - start[1]) * 0.9)
        ink.limb([start, cuff], [2.5, 3.2], CLOTH, CLOTH_LINE, 0.8)
        # a navy band round the short sleeve
        ux, uy = (cuff[0] - start[0]) / 6.1, (cuff[1] - start[1]) / 6.1
        ink.stroke([(cuff[0] - uy * 2.6, cuff[1] + ux * 2.6), (cuff[0] + uy * 2.6, cuff[1] - ux * 2.6)], NAVY[0], 1.3)
        return hand

    def lock(a, ca, tip, cb, b, tone=base, shadow=True, width=0.75):
        """A pointed, curved strand from a..b down to `tip`, in head coordinates."""
        left, right = bezier(a, ca, tip), bezier(tip, cb, b)
        pts = at(*left, *right)
        middle = tuple((p + q) / 2 for p, q in zip(ca, cb))
        shade = [(at(*left, *bezier(tip, middle, a)), dark)] if shadow else []
        ink.shape(pts, tone, line, width, shade)

    def raise_arm(side):
        """Behind the hair, in an arc round that large head."""
        start = (ox + side * 4, neck + 3.4)
        turn = math.radians(90 * aloft)
        elbow = (ox + side * (11 + 9 * math.sin(turn)), neck + 3 - 17 * aloft)
        hand = (ox + side * (2 + 15 * math.cos(turn)), neck + 2.4 - 42 * math.sin(turn))
        arc = bezier(start, (2 * elbow[0] - (start[0] + hand[0]) / 2, 2 * elbow[1] - (start[1] + hand[1]) / 2), hand, 10)
        ink.limb(arc, [2.0] * 9 + [1.8], SKIN, SKIN_LINE, 0.8)
        ink.limb(arc[:4], [2.5, 2.8, 3.0, 3.2], CLOTH, CLOTH_LINE, 0.8)
        return hand

    if aloft:
        raise_arm(1)
        raised = raise_arm(-1)
    s, f = sway, lift
    # ---- hair behind the body
    if style == "volt":  # a fluffy short bob
        for x, y, dx in ((-13, 13, -4), (-9, 17, -3.5), (-3.5, 17.5, -2.5), (8, 15, 2)):
            lock((x - 5, 0), (x - 6, y * 0.7), (x + dx - s * 2, y - f), (x + 3, y * 0.75), (x + 6, 0), dark, False)
    elif style == "blink":  # shoulder length, turned in at the ends
        for x, y, dx in ((-12, 19, 2), (-6, 21, 3), (9, 18, -2)):
            lock((x - 5, 0), (x - 7 - s, y * 0.7), (x + dx - s * 2, y - f), (x + 5 - s, y * 0.8), (x + 6, 0), dark, False)
    else:  # straight and very long
        for x, y, dx in ((-13, 47, -3), (-8, 50, -2), (-3, 47, 0)):
            lock((x - 4, -4), (x - 7 - s * 2, y * 0.5), (x + dx - s * 9, y - f * 3), (x + 4 - s * 4, y * 0.6 - f), (x + 7, -2), base, True)
    ink.shape(at(*smooth([(-16, -2), (-14, -12), (-5, -18), (6, -17), (14, -10), (15, 0), (11, 11), (0, 14), (-11, 12)])), dark, line, 0.8)
    if style == "blink":  # buns
        for bx, by in ((-10.5, -15), (9, -15.5)):
            ink.shape(at(*oval(bx, by, 6, 5.6)), base, line, 0.9, [(at(*oval(bx - 1.6, by + 2.8, 6, 5)), dark)])
            ink.stroke(at(*oval(bx + 0.4, by + 0.4, 3.4, 3, 160, 330)), line, 0.55)
            ink.stroke(at(*oval(bx + 0.6, by - 0.6, 3.6, 3.2, 235, 300)), ring, 1.1)

    # ---- body
    if not aloft:
        draw_arm(far_arm, 4)
    leg(far, 2.6)
    leg(near, -2)
    hem = 25 - f * 0.25
    left, right = -10.5 - s * 1.4, 10 - s * 0.6
    skirt = on((-5, 14), (4.6, 14), (right, hem), ((right + left) / 2, hem + 1.2), (left, hem))
    ink.shape(skirt, NAVY[0], LINE, 0.8, [(on((-5, 14), (-2, 14), (left + 5, hem + 2), (left, hem)), NAVY[1])])
    for k in (0.2, 0.4, 0.6, 0.8):
        ink.stroke(on((-5 + 9.6 * k, 15.5), (left + (right - left) * k, hem + 0.6)), NAVY[1], 0.7)
    ink.stroke(on((left + 0.7, hem - 2), ((right + left) / 2, hem - 0.9), (right - 0.7, hem - 2)), CLOTH[0], 0.6)
    top = on((-5, 1), (4.5, 1), (5.4, 8), (5, 15.4), (-5.4, 15.4), (-5.6, 8))
    ink.shape(top, CLOTH[0], CLOTH_LINE, 0.8, [(on((-6, 0), (-2.4, 0), (-3, 9), (-1.5, 16), (-7, 16)), CLOTH[1])])
    ink.limb(on((0.5, -2.5), (0.4, 1.5)), [1.9, 1.9], [SKIN[1], SKIN[1]], SKIN_LINE, 0.6)
    # the sailor collar, its white stripe, and the neckerchief
    collar = on((-5.8, 0.6), (-1.6, -0.4), (2, 6.4), (4.4, -0.2), (6, 1), (5.4, 4.6), (2.2, 8), (-2, 6.6), (-6.4, 5.4))
    ink.shape(collar, NAVY[0], LINE, 0.6)
    ink.stroke(on((-5.6, 4.3), (-2, 5.4), (2, 7), (4.7, 4.2)), CLOTH[0], 0.55)
    for tip, bend in (((-3.4, 13.4), (-2.4, 8)), ((5.2, 13), (5.4, 8.4))):
        ink.shape(on(*bezier((1, 7.4), bend, tip), *bezier(tip, (2, 11), (3, 7.8))), look["bow"][0], rgb("6a3a2a"), 0.55)
    ink.shape(on(*smooth([(-2.6, 5.4), (2, 6.8), (6.4, 5), (6.2, 9.2), (2, 8.2), (-2.4, 9.4)])), look["bow"][0], rgb("6a3a2a"), 0.55)
    ink.shape(on(*oval(2, 7.4, 1.3, 1.4)), look["bow"][1])

    # ---- the face: soft cheeks and a small pointed chin
    face = at(*smooth([(-12.5, -6), (-12.4, 2), (-10, 8), (-4.5, 12.6), (2.6, 15.4), (8.4, 12.4), (12.2, 7), (13.4, 1), (13, -7), (4, -14), (-7, -13)]))
    # shadow cast by the fringe
    ink.shape(face, SKIN[0], SKIN_LINE, 0.75, [(at((-14, -15), (15, -15), (14, -3.6), (8, -4.6), (3, -3.2), (-3, -4.2), (-8, -2), (-9, 7), (-14, 6)), SKIN[1])])
    for bx in (-5, 11):
        ink.shape(at(*oval(bx, 8.6, 2.5 if bx < 0 else 1.7, 1.3)), rgb("ffc0b6"))
        for d in (-1, 0.4):
            ink.stroke(at((bx + d + 0.5, 7.9), (bx + d - 0.1, 9.2)), rgb("f08c88"), 0.4)

    deep, mid, pale = look["eyes"]
    for cx, wide in ((-1.6, 3.9), (8.6, 3.0)):
        cy = 3.6
        if eye in ("open", "fierce"):
            low = 0.0 if eye == "open" else 1.5
            white = at(*smooth([(cx - wide, cy - 1.8 + low), (cx - wide * 0.4, cy - 4.8 + low), (cx + wide * 0.6, cy - 4.6 + low),
                                (cx + wide, cy - 1.2 + low), (cx + wide * 0.75, cy + 3.6), (cx, cy + 4.6), (cx - wide * 0.75, cy + 3.4)]))
            ink.shape(white, rgb("ffffff"))
            hole = ink.mask(white)
            ix, r = cx + 0.45, wide * 0.8
            ink.shape(at(*oval(ix, cy + 0.2, r, 4.9)), deep, inside=hole)
            ink.shape(at(*oval(ix, cy + 2.2, r * 0.86, 3)), mid, inside=hole)
            ink.shape(at(*oval(ix, cy + 3.4, r * 0.6, 1.5)), pale, inside=hole)
            ink.shape(at(*oval(ix, cy + 0.1, r * 0.36, 1.9)), rgb("0c1030"), inside=hole)
            ink.shape(at(*oval(ix - r * 0.42, cy - 2.1 + low, r * 0.46, 1.5)), WHITE, inside=hole)
            ink.shape(at(*oval(ix + r * 0.5, cy + 2.2, r * 0.24, 0.7)), WHITE, inside=hole)
            # heavy upper lashes with a flick at the outer corner
            out = -1 if cx < 4 else 1  # towards the outer corner
            lid = [(cx + out * (wide + 0.7), cy - 0.9 + low), (cx + out * wide * 0.75, cy - 3.6 + low), (cx, cy - 5 + low),
                   (cx - out * wide * 0.7, cy - 4.3 + low + (eye == "fierce"))]
            ink.stroke(at(*smooth(lid, False)), rgb("1c1630"), 1.35)
            ink.stroke(at((cx + out * (wide + 0.4), cy - 1.3 + low), (cx + out * (wide + 1.4), cy - 2.4 + low)), rgb("1c1630"), 0.8)
            ink.stroke(at(*bezier((cx - wide * 0.45, cy + 4.7), (cx, cy + 5.1), (cx + wide * 0.5, cy + 4.6))), SKIN_LINE, 0.45)
        else:
            curve = bezier((cx - wide, cy + 1.2), (cx, cy + 4.2), (cx + wide, cy + 1))
            ink.stroke(at(*curve), rgb("1c1630"), 1.15)
            for k in (1, 4):
                ink.stroke(at(curve[k], (curve[k][0] - 0.9, curve[k][1] + 1.3)), rgb("1c1630"), 0.5)
    ink.stroke(at((6, 8.4), (6.5, 8.9)), rgb("d88a7c"), 0.7)
    if mouth == "smile":
        ink.stroke(at(*bezier((2.9, 11), (4.8, 12.5), (6.7, 10.8))), rgb("a8484c"), 0.65)
    elif mouth == "open":
        ink.shape(at(*bezier((2.6, 10.4), (4.8, 11.1), (7, 10.2)), *bezier((7, 10.2), (5.4, 15), (2.6, 10.4))), rgb("c8444e"), rgb("8c343c"), 0.4)
        ink.shape(at(*oval(4.9, 12.2, 1.1, 0.6)), rgb("ff9c98"))
    else:
        ink.stroke(at((3.8, 11.4), (5.9, 11.2)), rgb("a8484c"), 0.6)

    # ---- hair in front: the crown, then the fringe strand by strand
    crown = smooth([(-15.6, 1), (-15.8, -8), (-10, -16.4), (0, -19.4), (9.5, -16.8), (15, -9.4), (15, -1), (12.4, -6), (4, -8), (-6, -7), (-12, -3)])
    ink.shape(at(*crown), base, line, 0.9, [(at((-18, 4), (-18, -10), (-12, -18), (-9, -16), (-13, -8), (-11, 0)), dark)])
    fringe = {
        "volt": ((-13, -7, (-12.4, 3)), (-9.5, -2.5, (-6.8, 0.8)), (-4.5, 3, (-2.6, 0.2)), (6.5, 14, (13.2, 1)), (0.5, 9, (6.6, -0.2))),
        "blink": ((-13, -8, (-11, 1)), (8, 14.4, (12.6, 0.2)), (-9.5, -3.5, (-6.4, -0.4)), (3.6, 10, (7.8, -0.8)), (-4.8, 4.6, (0.4, -0.6))),
        "gale": ((-13, -7.6, (-11, 0)), (-9, -4, (-7, -0.6)), (-5, 0, (-2.6, -0.9)), (-1, 4, (1.8, -1)), (3, 8, (6, -1)), (7, 14, (11, -0.6))),
    }[style]
    for x0, x1, tip in fringe:
        lean = {"volt": -1.5, "blink": 0, "gale": 0}[style]
        lock((x0, -10), (x0 + lean, -4), (tip[0] - s * 0.4, tip[1]), (x1 + 0.4, -4), (x1, -10.5))
    # hide the roots of the strands
    ink.shape(at(*smooth([(-12.6, -9), (-9, -15.4), (0, -18.2), (8.8, -15.8), (13.6, -9.6), (6, -9.2), (-4, -9.2)])), base)
    # long strands beside the face
    drop = {"volt": 10, "blink": 14, "gale": 24}[style]
    lock((-15.4, -7), (-16.6, 4), (-12.4 - s * 1.2, drop - f), (-10, 4), (-10.6, -7))
    lock((12.6, -8), (13, 2), (14.4 - s * 0.8, drop * 0.8 - f * 0.6), (16, 2), (14.6, -7), light)
    # the ring of shine, broken up like brush strokes
    for x0, x1, y, w in ((-9.6, -6, -10.6, 1.5), (-4.6, 0.6, -12.4, 1.9), (2, 6.4, -12.4, 1.8), (7.8, 10.6, -10.8, 1.3)):
        ink.stroke(at(*bezier((x0, y + 0.8), ((x0 + x1) / 2, y - 0.7), (x1, y + 0.7))), ring, w, taper=True)
    for x0, y0, x1, y1 in ((-3, -18, -5, -13.8), (3, -18.4, 3.4, -14.4), (8, -16, 9.6, -12.8)):
        ink.stroke(at((x0, y0), (x1, y1)), dark, 0.5)
    if style == "volt":  # one wayward strand, and a lightning clip
        ink.stroke(at(*bezier((0, -18.6), (1 + s, -25), (7 + s, -23.4))), line, 1.9, taper=True)
        ink.stroke(at(*bezier((0, -18.4), (1 + s, -24.6), (6 + s, -23.4))), base, 0.9, taper=True)
        ink.shape(at((-9.4, -8.6), (-6, -9), (-7.4, -6), (-5.2, -6.2), (-9.4, -1.4), (-8.6, -4.8), (-10.6, -4.6)), look["bow"][0], rgb("8a5a14"), 0.5)
    elif style == "blink":
        for bx, by in ((-9, -10.6), (9.4, -11)):  # ribbons under the buns
            for d in (-1, 1):
                ink.shape(at((bx, by), (bx + d * 4.4, by - 2.4), (bx + d * 4.2, by + 2)), look["bow"][0], rgb("7a2444"), 0.5)
            ink.shape(at(*oval(bx, by, 1.2, 1.3)), look["bow"][1])
    else:  # a large bow at the back of the head
        for d, up in ((-1, -3.4), (1, -3)):
            ink.shape(at(*smooth([(-10.5, -14), (-10.5 + d * 4, -14 + up * 1.5), (-10.5 + d * 7.4, -14 + up), (-10.5 + d * 6.6, -12), (-10.5 + d * 3, -12.4)])),
                      look["bow"][0], rgb("125046"), 0.6)
        ink.shape(at(*oval(-10.5, -13.6, 1.6, 1.8)), look["bow"][1], rgb("125046"), 0.4)

    hand = raised if aloft else draw_arm(arm, -4)
    if tilt:
        ink.lean(tilt, hip)
    c = Canvas(ink.finish())
    for effect in effects:
        effect(c, hand, look["power"])
    return c.image()


# --- effects -------------------------------------------------------------------------------

ZIG = [(0, 0), (3, -4), (4, 0), (7, -4)]
ZAG = [(0, 0), (-3, 3), (0, 4), (-3, 8)]
TICK = [(0, 0), (2, -3), (3, 1)]


def crackle(x, y, shape):
    return lambda c, hand, power: spark(c, CX + x * 1.4, y + 16, shape, power)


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
            x, y = CX + rng.normal(0, spread * 1.3), 58 + rng.normal(0, spread * 1.8)
            size = int(rng.integers(1, 4))
            if 2 < x < W - 5 and 2 < y < H - 5:
                c.dot(x, y, power[int(rng.integers(0, 2))], size, size)
    return draw


def gust(x, y, length, phase):
    """A curl of wind."""
    def draw(c, hand, power):
        pts = [(k, 2.2 * math.sin(k * 0.3 + phase)) for k in range(0, length, 2)]
        curl = [(length + 3.5 * math.sin(a), -3.5 + 3.5 * math.cos(a) + pts[-1][1]) for a in np.linspace(0, 4.4, 9)]
        spark(c, CX + x * 1.2, y + 27, pts + curl, power, 0.95)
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


REST = dict(bob=0, near=(-2, 0), far=(4, 0), arm=(12, 10), far_arm=(-10, -4), sway=0.0, lift=0.0, aloft=0.0, tilt=0.0)
SIDES = dict(arm=(-92, 0), far_arm=(92, 0))  # arms straight out


def flow(pose, *keys):
    """Yoga: glide from one pose into the next, and at last back to standing at ease.

    Each key is (frames to get there, frames to hold it, pose); poses build on REST.
    """
    def blend(a, b, t):
        return tuple(blend(p, q, t) for p, q in zip(a, b)) if isinstance(a, tuple) else a + (b - a) * t

    frames, last = [], REST
    for glide, hold, key in (*keys, (2, 0, {})):
        face = {k: v for k, v in key.items() if k not in REST}
        goal = REST | {k: v for k, v in key.items() if k in REST}
        for i in range(1, glide + 1):
            t = i / glide
            t = t * t * (3 - 2 * t)
            frames.append(pose(**{k: blend(last[k], goal[k], t) for k in REST}, **face))
        for i in range(hold):  # breathe
            frames.append(pose(**goal | {"sway": goal["sway"] + (0.4 if i % 2 == 0 else 0)}, **face))
        last = goal
    assert len(frames) == 24, len(frames)  # six seconds, twice in every stretch
    return frames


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
    # reach up, bend to either side, then the warrior
    high, calm = dict(aloft=1.0), dict(eye="shut")
    warrior = dict(SIDES, bob=5, near=(-52, 6), far=(66, -62))
    sets["stretch"] = flow(
        pose, (1, 0, SIDES), (2, 1, high), (2, 2, dict(high, tilt=-22, **calm)), (3, 2, dict(high, tilt=22, **calm)),
        (2, 0, high), (1, 0, SIDES), (2, 4, dict(warrior, eye="fierce", mouth="flat")))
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
    # the tree, on one leg
    foot_up = dict(near=(-62, 118))
    sets["stretch"] = flow(
        pose, (2, 1, dict(foot_up, **SIDES)), (3, 5, dict(foot_up, aloft=1.0, eye="shut")), (2, 2, dict(foot_up, aloft=1.0, tilt=6, mouth="open")),
        (2, 1, dict(foot_up, aloft=1.0, eye="shut")), (2, 0, dict(foot_up, **SIDES)), (2, 0, SIDES))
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
    # sit down cross-legged, and float
    lotus = dict(near=(-76, 158), far=(76, -158), arm=(-38, 62), far_arm=(38, -62), lift=8, eye="shut")
    sets["stretch"] = flow(
        pose, (2, 1, dict(aloft=1.0)), (3, 1, dict(lotus, bob=16)), (3, 2, dict(lotus, bob=6, sway=0.8, effects=(gust(-28, 66, 42, 0),))), (2, 1, dict(lotus, bob=8, sway=0.4, effects=(gust(-24, 66, 38, 2),))),
        (2, 1, dict(lotus, bob=5, sway=0.8, effects=(gust(-28, 66, 42, 4),))), (3, 1, dict(lotus, bob=16)))
    return sets


def main(out):
    with ProcessPoolExecutor() as pool:
        girls = {name: pool.submit(draw) for name, draw in (("volt", volt), ("blink", blink), ("gale", gale))}
        girls = {name: job.result() for name, job in girls.items()}
    for name, sets in girls.items():
        (out / name).mkdir(parents=True, exist_ok=True)
        for old in (out / name).glob("*.png"):
            old.unlink()
        for anim, frames in sets.items():
            for i, frame in enumerate(frames, 1):
                frame.save(out / name / f"{anim}{i}.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
