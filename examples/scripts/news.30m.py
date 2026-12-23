#!/usr/bin/env python3
"""Reads out one new headline from an RSS or Atom feed every 30 minutes.

Change FEEDS to the ones you like, and the "30m" in the file name to change how often.
"""
import os
import sys
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

FEEDS = ["https://planet.kde.org/global/atom.xml"]
SEEN = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "amormon" / "news-seen"


def headlines(url):
    request = urllib.request.Request(url, headers={"User-Agent": "amormon-news"})
    with urllib.request.urlopen(request, timeout=20) as reply:
        tree = ET.fromstring(reply.read(5_000_000))
    for item in tree.iter():
        if item.tag.split("}")[-1] in ("item", "entry"):  # RSS, Atom
            for part in item:
                if part.tag.split("}")[-1] == "title":
                    yield " ".join("".join(part.itertext()).split())


seen = SEEN.read_text().splitlines() if SEEN.exists() else []
for feed in FEEDS:
    try:
        new = next((h for h in headlines(feed) if h and h not in seen), None)
    except (OSError, ET.ParseError) as error:
        print(f"{feed}: {error}", file=sys.stderr)
        continue
    if new:
        print("News:", new)
        SEEN.parent.mkdir(parents=True, exist_ok=True)
        SEEN.write_text("\n".join((seen + [new])[-500:]) + "\n")
        break
