"""Looks for personal data in files that will be published: `python personal.py <file or folder>...`. Exit 1 if it finds any.

It prints the place and the kind, never the data. What belongs to the people here is read from this computer when it runs, so that this
file doesn't give it away either.
"""
import functools
import getpass
import json
import re
import socket
import subprocess
import sys
from pathlib import Path

KINDS = {
    "e-mail address": r"[\w.+-]+@(?!example\.(?:test|com)\b)[\w-]+(?:\.[\w-]+)+",
    "folder of a user": r"(?i)(?:\b[a-z]:|/[a-z]|/mnt/[a-z])?[\\/]+(?:users|home)[\\/]+(?!<)[\w.-]+",
    "key or token": r"\b(?:sk-ant-|ghp_|gho_|github_pat_|xox[abp]-)[\w-]{8,}",
    "ID of a session, request or account": r"\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b|\b(?:req|msg)_01\w{10,}",
}


@functools.cache
def owned():
    """Names, addresses and IDs of whoever runs this and of everybody who committed here."""
    def git(*args):
        return subprocess.run(["git", *args], capture_output=True, text=True, encoding="utf-8", cwd=Path(__file__).parent).stdout.splitlines()

    words = {getpass.getuser(), Path.home().name, socket.gethostname(), *git("config", "user.name"), *git("config", "user.email"),
             *git("log", "--format=%an%n%ae%n%cn%n%ce")}
    try:
        account = json.loads((Path.home() / ".claude.json").read_text(encoding="utf-8")).get("oauthAccount") or {}
    except (OSError, ValueError):
        account = {}
    words |= {account.get(k) for k in ("accountUuid", "emailAddress", "organizationUuid", "organizationName", "displayName")} - {None}
    words |= {word.split("@")[0] for word in words if "@" in word}
    words |= {part for word in words for part in word.split() if "@" not in word}  # a first name alone counts too
    return {w for w in words if len(w) >= 4 and w.lower() not in ("github", "noreply", "claude", "organization", "root", "user", "users.noreply.github.com")}


def patterns(words=None):
    words = owned() if words is None else words
    return KINDS | ({"name, address or ID of somebody here": r"(?i)(?<!\w)(?:" + "|".join(map(re.escape, sorted(words))) + r")(?!\w)"} if words else {})


def kinds(text, words=None):
    return [kind for kind, pattern in patterns(words).items() if re.search(pattern, text)]


def hidden(text):
    for kind, pattern in patterns().items():
        text = re.sub(pattern, f"<{kind}>", text)
    return text


def search(paths, words=None):
    """(file, line, kind) for every find, and the number of files."""
    known = patterns(words)
    files = sorted(f for p in map(Path, paths) for f in ([p] if p.is_file() else p.rglob("*")) if f.is_file() and "__pycache__" not in f.parts)
    return [(str(f), n, kind) for f in files for n, line in enumerate(f.read_bytes().decode("utf-8", "replace").splitlines(), 1)
            for kind, pattern in known.items() if re.search(pattern, line)], len(files)


if __name__ == "__main__":
    finds, count = search(sys.argv[1:] or [Path(__file__).parent])
    for file, line, kind in finds:
        print(f"{file}:{line}: {kind}")
    print(f"{count} files, {len(finds)} finds")
    sys.exit(bool(finds))
