#!/usr/bin/env python3
"""Reads out desktop notifications as they arrive: mail, chat, calendar, anything.

No interval in the name: it keeps running. Needs busctl, which is part of systemd.
"""
import html
import json
import re
import subprocess

IGNORE = {"Spectacle", "Volume"}  # applications to leave out

monitor = subprocess.Popen(
    ["busctl", "--user", "--json=short", "monitor",
     "--match=type='method_call',interface='org.freedesktop.Notifications',member='Notify'"],
    stdout=subprocess.PIPE, text=True)
for line in monitor.stdout:
    try:
        message = json.loads(line)
        app, _, _, title, body = message["payload"]["data"][:5]
    except (ValueError, KeyError, TypeError):
        continue
    if message.get("member") != "Notify" or app in IGNORE:
        continue
    body = html.unescape(re.sub(r"<[^>]+>", " ", body))
    print(" ".join(f"{title}: {body}".split()).strip(": "), flush=True)
raise SystemExit(monitor.wait())
