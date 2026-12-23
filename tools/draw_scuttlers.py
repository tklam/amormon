#!/usr/bin/env python3
"""Draws the Scuttlers, amormon's own spider machines: six legs and two hands each.

Usage: draw_scuttlers.py OUTPUT_DIR      (needs numpy and Pillow)

SPDX-License-Identifier: GPL-3.0-or-later
"""
import math
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image

from draw_espers import GROUND, W, Ink, oval, rgb, tones

CX = W / 2
TAU = 2 * math.pi
LINE = rgb("2b2433")
SCREEN = rgb("1d2030")
RED = rgb("e8455a")
# armour light, armour shade, frame light, frame shade, glow, glow core
LOOKS = {
    "pip": tones("ff9d3c c9601c 6a6f80 454a5c ffe27a ffffff"),
    "dot": tones("8fe0b0 4a9f7c 70808a 47555f a8fff0 ffffff"),
    "crank": tones("a765b8 6c3a83 d9a63a 94691f ffb3d9 ffffff"),
    "skitter": tones("ece4d2 b3a68e 565264 393646 ff4438 ffd0b8"),
    "harrow": tones("6f7a4c 4a5335 565264 393646 ffb020 fff0b0"),
}
# height of the hull above the ground, thickness of the legs, how far they spread
BUILD = {"pip": (20, 1.35, 0.94), "dot": (21, 0.7, 0.9), "crank": (19, 1.1, 1), "skitter": (19, 0.9, 1), "harrow": (19, 1.3, 1)}
# hip, knee and foot along the ground, height of the knee, far side, phase
LEGS = ((-6, -18, -25, 34, True, 0.5), (0, -6, -8, 36, True, 0), (7, 19, 29, 34, True, 0.5),
        (-8, -24, -34, 31, False, 0), (-3, -11, -17, 33, False, 0.5), (5, 16, 23, 32, False, 0))


# --- parts ------------------------------------------------------------------------------------

def bar(a, b, wa, wb):
    """A flat-sided strut, wa wide at one end and wb at the other."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    d = math.hypot(dx, dy) or 1
    nx, ny = -dy / d, dx / d
    return [(a[0] + nx * wa, a[1] + ny * wa), (b[0] + nx * wb, b[1] + ny * wb), (b[0] - nx * wb, b[1] - ny * wb), (a[0] - nx * wa, a[1] - ny * wa)]


def blade_leg(ink, hip, knee, foot, look, far, thick):
    """A thin strut up to the knee, and an armoured shin tapering to a point."""
    ink.shape(bar(hip, knee, 0.8 + thick * 0.8, 1.2), look[3] if far else look[2], LINE, 0.8)
    calf = (knee[0] + (foot[0] - knee[0]) * 0.35, knee[1] + (foot[1] - knee[1]) * 0.35)
    tone = look[1] if far else look[0]
    ink.shape(bar(knee, calf, 1.7, 2.4 * thick), tone, LINE, 0.8)
    ink.shape(bar(calf, foot, 2.4 * thick, 0.5), tone, LINE, 0.8)
    ink.shape(oval(*knee, 1.9, 1.9, n=7), look[3] if far else look[4], LINE, 0.7)


def step(phase, stride, high):
    """Where a foot is: pushed back along the ground, then swung forward through the air."""
    phase %= 1
    if phase < 0.5:
        return stride * (1 - 4 * phase), 0
    t = (phase - 0.5) * 2
    return stride * (2 * t - 1), -high * math.sin(math.pi * t)


def turned(x, y, deg, *points):
    a = math.radians(deg)
    return [(x + p * math.cos(a) - q * math.sin(a), y + p * math.sin(a) + q * math.cos(a)) for p, q in points]


def hand(ink, who, x, y, deg, grip, look, far):
    """What each holds out in front: `grip` runs from 0, shut, to 1, wide open."""
    tone = look[1] if far else look[0]
    if who == "skitter":  # a scythe
        ink.shape(turned(x, y, deg + 40 - 40 * grip, (-1, -2.2), (7, -2.4), (14, 3), (6, 1.8), (-1, 2)), tone, LINE, 0.8)
    else:
        size, thick = {"crank": (12, 4.6), "harrow": (8.5, 3), "pip": (7.5, 3), "dot": (6, 1.8)}[who]
        for side in (-1, 1):  # two fingers that meet at the tips
            finger = ((0, 0), (size * 0.45, side * thick), (size, side * 0.6), (size * 0.5, side * 0.4))
            ink.shape(turned(x, y, deg + side * (6 + 30 * grip), *finger), tone, LINE, 0.8)
    ink.shape(oval(x, y, 2, 2, n=7), look[2], LINE, 0.7)


def eyes(ink, at, x, y, mood, glow, gap=7):
    """Two glowing marks on a screen."""
    for side in (-1, 1):
        ex = x + side * gap / 2
        lines = {"open": ((0, -1.6), (0, 1.6)), "shut": ((-1.6, 1), (1.6, 1)), "happy": ((-2, 1.2), (0, -1.3), (2, 1.2)),
                 "wow": ((-1.6, -2), (1.6, -2), (1.6, 2), (-1.6, 2), (-1.6, -2)), "fierce": ((side * 2, -1.8), (-side * 1.5, 1.2))}[mood]
        ink.stroke(at(*((ex + a, y + b) for a, b in lines)), glow, 2.2 if mood == "open" else 1.4)


def plates(ink, at, look, rows):
    """An abdomen of overlapping armour plates, from the tail forward."""
    for a, b, tone in rows:
        ink.shape(at((a - 5, -b - 1), (a + 5, -b - 2), (a + 12, -2), (a + 8, b - 1), (a, b - 2)), look[tone], LINE, 0.9,
                  shade=[(at((a - 8, 0), (a + 14, 0), (a + 14, 9), (a - 8, 9)), look[1])])


# --- hulls: the back is drawn behind the near legs, the head in front of them ------------------

def pip_back(ink, at, look, sway=0.0, **_):
    tip = at((-13 + sway * 3, -25))[0]
    ink.stroke([*at((-10, -11), (-12 - sway, -18)), tip], LINE, 1.7)
    ink.shape(oval(*tip, 2.2, 2.2, n=7), look[4], LINE, 0.8)
    # a cargo box, strapped shut
    ink.shape(at((-21, -8), (-17, -13), (2, -13), (6, -8), (6, 5), (-16, 6), (-21, 1)), look[0], LINE, 1,
              shade=[(at((-24, -1), (8, -1), (8, 8), (-24, 8)), look[1])])
    for a in (-14, -4):
        ink.stroke(at((a, -12), (a, 4)), look[2], 1.8)


def pip_head(ink, at, look, mood, tool=0.0, **_):
    if tool:
        coil = at(*((18 + tool * i / 8, 6 + (2.4 if i % 2 else -2.4)) for i in range(9)))
        ink.stroke(coil, LINE, 2.6)
        ink.stroke(coil, rgb("c9ced6"), 1.2)
        g = 20 + tool
        ink.shape(at((g - 3, 1), (g + 5, 0.5), (g + 8, 4), (g + 7, 10), (g - 2, 11)), RED, LINE, 0.9)
    ink.shape(at((-2, -8), (3, -12), (17, -12), (22, -6), (22, 3), (17, 8), (3, 8), (-2, 4)), look[0], LINE, 1,
              shade=[(at((-4, 4), (24, 4), (24, 10), (-4, 10)), look[1])])
    ink.shape(at((2, -6.5), (5, -9), (16, -9), (19.5, -5), (19.5, 1), (16, 4), (5, 4), (2, 1.5)), SCREEN, LINE, 0.6)
    eyes(ink, at, 11, -2.5, mood, look[4])


def dot_back(ink, at, look, spin=0.0, **_):
    ink.shape(at((-27, -7), (-20, -6), (-6, -7), (4, -4), (4, 4), (-8, 5), (-20, 0)), look[0], LINE, 0.9,
              shade=[(at((-28, -1), (6, -1), (6, 7), (-28, 7)), look[1])])
    for cx in (-15, 9):  # two shrouded rotors on struts
        ink.shape(bar(*at((cx * 0.5 - 2, -4), (cx, -16)), 1.5, 1.1), look[2], LINE, 0.7)
        ink.shape(at((cx - 11, -18.5), (cx + 11, -18.5), (cx + 9, -14.5), (cx - 9, -14.5)), look[0], LINE, 0.8,
                  shade=[(at((cx - 12, -16.5), (cx + 12, -16.5), (cx + 12, -13), (cx - 12, -13)), look[1])])
        blade = max(2, 9 * abs(math.cos(spin + cx)))
        ink.stroke(at((cx - blade, -20.6), (cx + blade, -20.6)), LINE, 1.5)
        ink.shape(at((cx - 1.5, -22), (cx + 1.5, -22), (cx + 1.5, -18.5), (cx - 1.5, -18.5)), look[2], LINE, 0.5)


def dot_head(ink, at, look, mood, puff=0, **_):
    ink.shape(at((-3, -4), (4, -9), (13, -9), (23, 0), (17, 5), (3, 6), (-3, 2)), look[0], LINE, 1,
              shade=[(at((-4, 2.6), (25, 2.6), (25, 8), (-4, 8)), look[1])])
    ink.shape(at((3, -4), (6, -6.5), (12.5, -6.5), (18.5, -0.6), (15.5, 2.4), (5, 2.4), (3, 0.5)), SCREEN, LINE, 0.6)
    eyes(ink, at, 10, -2, mood, look[4], 6)
    for i in range(puff):  # blades of wind
        a, h = 27 + i * 8, 4 + i * 1.8
        for tone, width in ((LINE, 2.8), (look[4], 1.4)):
            ink.stroke(at((a, -h - 1), (a + 4, -1), (a, h - 1)), tone, width)


def crank_back(ink, at, look, turn=0.0, **_):
    ink.stroke(at((-15, -6), (-20, -16)), LINE, 3)
    ink.stroke(at((-15, -6), (-20, -16)), look[2], 1.5)
    wide = 1.4 + 3.4 * abs(math.cos(turn))  # the key
    for side in (-1, 1):
        kx, ky = at((-20.5 + side * wide, -18 - side * wide * 0.5))[0]
        ink.shape(oval(kx, ky, wide * 0.8 + 0.8, 3.3, n=9), look[2], LINE, 0.9)
    ink.shape(at((-23, -3), (-17, -9), (0, -11), (6, -6), (6, 5), (-14, 6), (-23, 2)), look[0], LINE, 1,
              shade=[(at((-25, 0), (8, 0), (8, 8), (-25, 8)), look[1])])
    gx, gy = at((-6, -10))[0]  # a gear showing through the hull
    teeth = [(gx + r * math.cos(a), gy + r * math.sin(a)) for i in range(32)
             for r, a in (((7.4 if i // 2 % 2 else 5.2), turn / 2 + TAU * i / 32),)]
    ink.shape(teeth, look[2], LINE, 0.8)
    ink.shape(oval(gx, gy, 2.2, 2.2, n=8), look[3], LINE, 0.5)


def crank_head(ink, at, look, mood, **_):
    ink.shape(at((-1, -5), (5, -10), (16, -9), (23, -3), (21, 5), (12, 8), (2, 6)), look[0], LINE, 1,
              shade=[(at((-3, 3.4), (25, 3.4), (25, 10), (-3, 10)), look[1])])
    ink.shape(at((3, -5), (7, -7.5), (15, -6.8), (20, -2.5), (18.5, 2.5), (6, 3.2), (3, 1)), SCREEN, look[2], 1)
    eyes(ink, at, 11, -2, mood, look[4])


def skitter_back(ink, at, look, mood, **_):
    plates(ink, at, look, ((-23, 4, 1), (-16, 5.5, 0), (-9, 6.5, 0)))
    for a in (-17, -10):  # vents
        ink.stroke(at((a, -3), (a + 3, 1)), look[3] if mood == "shut" else look[4], 1.3)


def harrow_back(ink, at, look, mood, charge=0, bolt=0, kick=0, **_):
    skitter_back(ink, at, look, mood)
    k = -kick  # the cannon rides high, clear of the legs, and recoils
    ink.shape(at((-9, -7), (-6, -19), (2, -19), (6, -7)), look[2], LINE, 0.9)
    ink.shape(at((k - 14, -25), (k + 3, -25), (k + 6, -23), (k + 21, -23), (k + 21, -20), (k + 6, -20), (k + 3, -17), (k - 14, -17)),
              look[0], LINE, 0.9, shade=[(at((k - 16, -21), (k + 23, -21), (k + 23, -15), (k - 16, -15)), look[1])])
    ink.shape(at((k + 19, -24.5), (k + 23, -24.5), (k + 23, -18.5), (k + 19, -18.5)), look[2], LINE, 0.8)
    mx, my = at((k + 26, -21.5))[0]
    if bolt:
        ink.shape(bar((mx, my), (mx + bolt, my), 2.6, 1.2), look[4])
        ink.shape(bar((mx, my), (mx + bolt, my), 1.2, 0.5), look[5])
    if charge:
        ink.shape(oval(mx, my, charge, charge), look[4])
        ink.shape(oval(mx, my, charge * 0.5, charge * 0.5), look[5])


def visor_head(ink, at, look, mood, scan=0.5, **_):
    """A wedge with fangs, and one long visor with a light moving along it."""
    for side in (0, 3):
        ink.shape(at((13 + side, 4), (17 + side, 4), (19 + side, 10), (15 + side, 7)), look[2], LINE, 0.7)
    ink.shape(at((-2, -5), (6, -9), (16, -7), (24, 0), (20, 5), (4, 6), (-2, 2)), look[0], LINE, 1,
              shade=[(at((-4, 2.5), (26, 2.5), (26, 9), (-4, 9)), look[1])])
    ink.shape(at((8, -4), (16, -4), (21.5, 0), (19, 1.5), (8, 0.5)), SCREEN, LINE, 0.5)
    if mood != "shut":
        e = 10 + 8 * scan
        ink.shape(at((e - 2.6, -3), (e + 1.6, -3), (e + 2.4, 0.4), (e - 2.6, 0.2)), look[4])
        ink.shape(at((e - 1, -2.4), (e + 0.6, -2.4), (e + 0.8, -0.4), (e - 1, -0.4)), look[5])


HULLS = {"pip": (pip_back, pip_head), "dot": (dot_back, dot_head), "crank": (crank_back, crank_head),
         "skitter": (skitter_back, visor_head), "harrow": (harrow_back, visor_head)}


# --- the whole machine ------------------------------------------------------------------------

def machine(who, bob=0.0, dx=0.0, hop=0.0, gait=None, curl=None, tilt=0.0, near=(0, 0), far=(0, 0), grip=0.3, mood="open", **kw):
    """`near` and `far` move the hands out and up, `tilt` raises the head."""
    look, (height, thick, spread) = LOOKS[who], BUILD[who]
    ink = Ink()
    x, y = CX + dx, GROUND - height + bob - hop

    def at(*points):
        return [(x + a, y + b - tilt * a / 10) for a, b in points]

    def legs(side):
        for hip, knee, foot, high, behind, phase in LEGS:
            if behind != side:
                continue
            k = (CX + dx * 0.6 + knee * spread, GROUND - high + bob * 0.6 - hop)
            f = (CX + foot * spread, GROUND - 1.0 - hop * 0.8)
            if gait is not None:
                sx, sy = step(gait + phase, 7, 7)
                k, f = (k[0] + sx * 0.6, k[1] + sy * 0.6), (f[0] + sx, f[1] + sy)
            if curl is not None:  # hanging in the air, legs drawn in
                wave = 2 * math.sin(curl + phase * 7 + hip)
                k, f = (x + knee * 0.9, y - 9 + wave), (x + foot * 0.6 + wave, y + 14 - wave * 0.6)
            blade_leg(ink, at((hip, 1))[0], k, f, look, side, thick)

    def arm(move, side):
        out, up = move
        shoulder, elbow, wrist = ((13, -2), (22, -7), (28, -8)) if side else ((9, 5), (18, 9), (26, 5))
        elbow = (elbow[0] + out * 0.4, elbow[1] - up * 0.35)
        wrist = (wrist[0] + out, wrist[1] - up)
        s, e, w = at(shoulder, elbow, wrist)
        tone = look[3] if side else look[2]
        ink.shape(bar(s, e, 1.6, 1.4), tone, LINE, 0.8)
        ink.shape(bar(e, w, 1.7, 1.3), look[1] if side else look[0], LINE, 0.8)
        hand(ink, who, *w, -10 - up * 2.2, grip, look, side)

    back, head = HULLS[who]
    legs(True)
    arm(far, True)
    back(ink, at, look, mood=mood, **kw)
    legs(False)
    head(ink, at, look, mood=mood, **kw)
    arm(near, False)
    return Image.fromarray(ink.finish(), "RGBA")


def draw(who):
    def pose(**kw):
        return machine(who, **kw)

    def swing(i, n=8):
        return math.sin(TAU * i / n)
    sets = {
        "walk": [pose(gait=i / 8, bob=-1.4 * abs(swing(i)), sway=swing(i), scan=0.7, spin=i * 0.4, turn=i * math.pi / 8,
                      near=(swing(i), 1 + swing(i)), far=(-swing(i), 1 - swing(i))) for i in range(8)],
        # breathing, and a curious tilt of the head
        "stand": [pose(bob=b, tilt=t, scan=e, mood=m, sway=t / 2, turn=i * 0.3, near=(0, b), far=(0, t * 2)) for i, (b, t, e, m) in enumerate(
            ((0, 0, 0.5, "open"), (0.6, 0.6, 0.8, "open"), (1, 1.4, 1, "open"), (0.8, 1.4, 0.6, "open"), (0.4, 0.6, 0.2, "open" if who in ("skitter", "harrow") else "shut"), (0, 0, 0, "open")))],
        # crouch, then a hop with both hands in the air
        "idle": [pose(bob=b, hop=h, tilt=t, near=(o, u), far=(-o / 2, u * 0.8), grip=g, mood="happy", scan=g, sway=s, spin=i * 0.9, turn=i * 0.5)
                 for i, (b, h, t, o, u, g, s) in enumerate(((3, 0, 0, 0, 2, 0.2, 0), (0, 5, 1.5, 1, 14, 1, -1), (0, 7, 2, -2, 19, 0.2, -1.5),
                                                            (2, 0, 1, 2, 15, 1, 1), (0, 0, 1, -3, 18, 0.2, 1.5), (0, 0, 0.5, 2, 9, 1, 0)))],
        "sleep": [pose(bob=8 + b, mood="shut", near=(-4, -1), far=(-5, -5), grip=0, sway=-1.5) for b in (0, 0.5, 1, 0.5)],
        "held": [pose(bob=-9, curl=c, near=(-2, u), far=(-2, 14 - u), grip=1, mood="wow", scan=e, sway=e * 2 - 1, spin=c, turn=c)
                 for c, u, e in ((0, 12, 0), (math.pi, 4, 1))],
        "attack": ATTACKS[who](lambda **kw: pose(mood="fierce", scan=1, **kw)),
    }
    if who == "dot":
        sets["fly"] = [pose(bob=-9 + b, curl=i * TAU / 4, near=(-6, -2), far=(-7, -3), grip=0, mood="happy", spin=s)
                       for i, (b, s) in enumerate(((0, 0), (0.7, 1.0), (1.2, 1.7), (0.7, 2.5)))]
    return sets


ATTACKS = {
    "pip": lambda pose: [pose(dx=d, bob=b, tool=t, sway=s, near=(-6, 6), far=(-6, 4)) for d, b, t, s in (
        (-2, 1, 0, 0), (-5, 3, 3, 1), (1, 0, 18, -1.5), (3, 0, 27, -2), (2, 0, 20, -1), (0, 0, 7, 0))],
    "dot": lambda pose: [pose(dx=d, tilt=t, puff=p, spin=i * 0.9, near=(-4, 0), far=(-4, 2)) for i, (d, t, p) in enumerate(
        ((-1, 1, 0), (-4, 2, 0), (0, 0, 1), (1, 0, 2), (1, 0, 3), (0, 0, 0)))],
    "crank": lambda pose: [pose(dx=d, tilt=t, near=(o, u), far=(o * 0.7, u), grip=g, turn=i * 0.8) for i, (d, t, o, u, g) in enumerate(
        ((-2, 1, -3, 5, 0.5), (-5, 2, -5, 10, 1), (3, 0, 7, 4, 1.1), (5, 0, 12, 1, 0), (4, 0, 9, 1, 0), (0, 0, 2, 2, 0.4)))],
    "skitter": lambda pose: [pose(dx=d, tilt=t, near=(o, u), far=(o, u), grip=g) for d, t, o, u, g in (
        (-3, 2, -2, 12, 1), (-5, 4, -4, 20, 1), (2, 1, 8, 12, 0.6), (6, 0, 14, 0, 0), (5, 0, 12, -2, 0), (1, 0, 4, 1, 0.3))],
    "harrow": lambda pose: [pose(dx=d, bob=b, tilt=t, charge=c, bolt=n, kick=k, near=(-3, -2), far=(-3, -4)) for d, b, t, c, n, k in (
        (0, 1, 0, 2, 0, 0), (0, 2, 0, 3.4, 0, 0), (0, 3, 0, 4.6, 0, 0), (-4, 1, 1, 5, 27, 5), (-5, 1, 1, 3, 29, 4), (-2, 0, 0.5, 0, 0, 1))],
}


def main(out):
    with ProcessPoolExecutor(4) as pool:
        crew = dict(zip(LOOKS, pool.map(draw, LOOKS)))
    for name, sets in crew.items():
        (out / name).mkdir(parents=True, exist_ok=True)
        for old in (out / name).glob("*.png"):
            old.unlink()
        for anim, frames in sets.items():
            for i, frame in enumerate(frames, 1):
                frame.save(out / name / f"{anim}{i}.png", optimize=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
