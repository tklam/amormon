#!/usr/bin/env python3
"""Announces new email from an IMAP account every 2 minutes. It only looks: messages
stay unread.

Needs ~/.config/amormon/mail.ini:

    [mail]
    host = imap.example.org
    user = me@example.org
    # A command that prints the password, so that it is not lying about in a file.
    # First store it with: secret-tool store --label=amormon service amormon
    password_command = secret-tool lookup service amormon

Many providers want an "app password" here instead of your normal one.
"""
import configparser
import email
import email.header
import email.utils
import imaplib
import os
import subprocess
from pathlib import Path

CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "amormon" / "mail.ini"
STATE = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache") / "amormon" / "mail-last"
AT_MOST = 3  # announcements at a time


def readable(value):
    return str(email.header.make_header(email.header.decode_header(value or "")))


config = configparser.ConfigParser(interpolation=None)
if not config.read(CONFIG):
    raise SystemExit(f"please create {CONFIG}; see the top of this script")
mail = config["mail"]
password = subprocess.run(mail["password_command"], shell=True, check=True, capture_output=True, text=True).stdout.strip()

with imaplib.IMAP4_SSL(mail["host"], timeout=30) as imap:
    imap.login(mail["user"], password)
    imap.select("INBOX", readonly=True)
    validity = imap.response("UIDVALIDITY")[1][0].decode()
    old = STATE.read_text().split() if STATE.exists() else []
    # On the first run, only take note of where the inbox is.
    last = int(old[1]) if len(old) == 2 and old[0] == validity else None
    uids = [int(u) for u in imap.uid("SEARCH", None, "ALL" if last is None else f"UNSEEN UID {last + 1}:*")[1][0].split()]
    if last is not None:
        new = [u for u in uids if u > last]
        for uid in new[-AT_MOST:]:
            parts = imap.uid("FETCH", str(uid), "(BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])")[1]
            head = email.message_from_bytes(parts[0][1])
            name, address = email.utils.parseaddr(readable(head["From"]))
            print(f"Mail from {name or address}: {readable(head['Subject']) or '(no subject)'}")
        if len(new) > AT_MOST:
            print(f"...and {len(new) - AT_MOST} more new messages.")
    STATE.parent.mkdir(parents=True, exist_ok=True)
    STATE.write_text(f"{validity} {max(uids + [last or 0])}\n")
