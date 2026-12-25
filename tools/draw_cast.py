#!/usr/bin/env python3
"""Draws the group pictures of the characters shown in the README, from the packs' own sprites.

Usage: draw_cast.py      (needs Python 3.11 and Pillow; writes docs/cast/)
SPDX-License-Identifier: GPL-3.0-or-later
"""
import re
import tomllib
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
GAP, ZOOM = 10, 2
PAGE = 830  # wider pictures would be shrunk, and blurred, by GitHub
RUST = (ROOT / "src/sprite.rs").read_text()


def colors(name):
    """A colour table from the program itself, so that both paint alike."""
    table = re.search(rf"const {name}: [^=]*= \[(.*?)\];", RUST, re.S)[1]
    return [tuple(bytes.fromhex(c)) for c in re.findall(r"0x([0-9A-Fa-f]{6})", table)]


MAGENTA, TEAMS = colors("TEAM_MAGENTA"), colors("TEAM_COLORS")


def recolor(rgb, team):
    """The same as recolor() in src/sprite.rs."""
    v, ref = sum(rgb) / 3, sum(MAGENTA[0]) / 3
    if v <= ref:
        return tuple(round(t * v / ref) for t in team)
    k = (255 - v) / (255 - ref)
    return tuple(round(t * k + 255 * (1 - k)) for t in team)


def portrait(folder, pack, character, team):
    """The first standing frame, cleaned up as the program does it and cropped."""
    first = re.sub(r"\{(\d+)\.\.\d+\}", r"\1", character["anims"]["stand"]["frames"])
    img = Image.open(folder / first).convert("RGBA")
    strip = [tuple(bytes.fromhex(c)) for c in character.get("strip_colors", [])]
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            *rgb, a = px[x, y]
            rgb = tuple(rgb)
            if rgb in strip or (pack.get("strip_translucent") and a < 255):
                px[x, y] = (0, 0, 0, 0)
            elif pack.get("team_color") and a == 255 and rgb in MAGENTA:
                px[x, y] = (*recolor(rgb, team), a)
    return img.crop(img.getchannel("A").getbbox())


def draw(name, portraits):
    """Everybody side by side, feet on one line."""
    width = sum(p.width for p in portraits) + GAP * (len(portraits) - 1)
    height = max(p.height for p in portraits)
    out, x = Image.new("RGBA", (width, height)), 0
    for p in portraits:
        out.paste(p, (x, height - p.height))
        x += p.width + GAP
    zoom = ZOOM if width * ZOOM <= PAGE else 1
    out = out.resize((width * zoom, height * zoom), Image.NEAREST)
    path = ROOT / "docs/cast" / f"{name}.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    out.save(path, optimize=True)
    print(path.relative_to(ROOT), out.size)


for manifest in sorted((ROOT / "assets/packs").glob("*/pack.toml")):
    pack = tomllib.loads(manifest.read_text())
    groups = {}
    for i, c in enumerate(pack["character"]):
        group = pack["name"]
        if group == "critters":
            group = c["category"].lower()
        elif group == "wesnoth" and "category" not in c:
            group = "wesnoth-evolved"
        groups.setdefault(group, []).append((c["name"], portrait(manifest.parent, pack, c, TEAMS[i % len(TEAMS)])))
    for group, members in groups.items():
        print(", ".join(n for n, _ in members))
        draw(group, [p for _, p in members])
