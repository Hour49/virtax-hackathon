#!/usr/bin/env python3
"""Did anybody see an answered save missing, or an old page after a new one? evidence/history/check.py SAVES LOOKS

It reads what the people of a live run did and saw, and nothing else. The two files, the rules and what the checker can't
see are in docs/specs/09-evidence.md, "One history, one checker".

Exit code: 0 if no rule is broken, 1 if one is, 2 if the run proves nothing, also because a line can't be read."""
import json
import re
import sys
import traceback
from collections import Counter
from typing import NamedTuple

HEARD = ("saved", "nothing", "refused", "unknown")
SAVE = re.compile(r"([0-9]+) ([0-9]+) (save-(\S+)-[0-9]+) (\S+)")


class Save(NamedTuple):
    sent: int
    answered: int
    who: str
    heard: str


class Look(NamedTuple):
    asked: int
    had: int
    who: str
    release: str
    saves: Counter

    def __str__(self):
        return f"the {self.release} page asked for at {self.asked} and there at {self.had}"


class Away(NamedTuple):
    asked: int
    who: str
    text: str


class Unreadable(Exception):
    """The history is not whole, so nothing can be said about the run."""


def each_line(path, read):
    """What `read` makes of each line. If it can't read some of them, all of those are named."""
    try:
        with open(path, "rb") as file:
            lines = file.read().split(b"\n")
    except OSError as error:
        raise Unreadable(f"{path}: {error.strerror}") from error
    if not lines[-1]:
        lines.pop()
    found, bad = [], []
    for number, line in enumerate(lines, 1):
        try:
            found.append(read(line.decode()))
        except ValueError as error:  # also what is no JSON and no UTF-8
            bad.append(f"{path}, line {number}: {error}")
    if bad:
        raise Unreadable("\n".join(bad))
    return found


def in_order(begins, ends):
    if begins > ends:
        raise ValueError(f"it ended at {ends}, before it began at {begins}")


def read_saves(path):
    """Each save by its text."""
    saves = {}

    def read(line):
        found = SAVE.fullmatch(line)
        if not found or found[5] not in HEARD:
            raise ValueError(f"not SENT ANSWERED save-PERSON-NUMBER and one of {', '.join(HEARD)}")
        save = Save(int(found[1]), int(found[2]), found[4], found[5])
        in_order(save.sent, save.answered)
        if found[3] in saves:
            raise ValueError(f"{found[3]} is there twice")
        saves[found[3]] = save

    each_line(path, read)
    return saves


def is_word(value):
    return isinstance(value, str) and re.fullmatch(r"\S+", value)


def read_look(line):
    one = json.loads(line)
    if not isinstance(one, dict):
        raise ValueError("not an object")
    asked, had, who = (one.get(name) for name in ("asked", "had", "who"))
    if type(asked) is not int or type(had) is not int or not is_word(who):
        raise ValueError("asked and had have to be numbers, and who a person")
    in_order(asked, had)
    if "away" in one:
        if not is_word(one["away"]) or "saves" in one:
            raise ValueError("away has to be the text of one save, and such a line has no saves")
        return Away(asked, who, one["away"])
    release, texts = one.get("release"), one.get("saves")
    if release not in ("old", "new"):
        raise ValueError("release has to be old or new")
    if not isinstance(texts, list) or not all(map(is_word, texts)):
        raise ValueError("saves has to be a list of texts")
    return Look(asked, had, who, release, Counter(texts))


class History:
    """`before` means everywhere: over by at least 1 ms when the other one began."""

    def __init__(self, saves, lines):
        self.saves = saves
        self.looks = sorted((one for one in lines if isinstance(one, Look)), key=lambda look: (look.asked, look.had))
        # When each save was finished at the latest, and how we know.
        self.finished = {text: (save.answered, "answered") for text, save in saves.items() if save.heard == "saved"}
        self.may_see = {(save.who, text) for text, save in saves.items()}
        for look in self.looks:
            for text in look.saves:
                self.may_see.add((look.who, text))
                seen = (look.had, f"on a page of {look.who}")
                self.finished[text] = min(self.finished.get(text, seen), seen)
        self.away = {}
        for one in lines:
            if isinstance(one, Away):
                key = (one.who, one.text)
                self.away[key] = min(one.asked, self.away.get(key, one.asked))

    def has_to_be_there(self):
        """Each look with each save that has to be on it."""
        for look in self.looks:
            for text in self.saves:
                put_away = self.away.get((look.who, text))
                if (
                    (look.who, text) in self.may_see
                    and text in self.finished
                    and self.finished[text][0] < look.asked
                    and (put_away is None or look.had < put_away)
                ):
                    yield look, text

    def wrong(self):
        """(rule, who, text, what shows it), once for each page that shows it."""
        for look, text in self.has_to_be_there():
            if text not in look.saves:
                at, how = self.finished[text]
                yield "missing", look.who, text, f"{how} at {at}, and not on {look}"
        first_new = {}
        for look in self.looks:
            for text, times in look.saves.items():
                save = self.saves.get(text)
                if times > 1:
                    yield "twice", look.who, text, f"{times} times on {look}"
                if save is None:
                    yield "nowhere", look.who, text, f"nobody sent it, and it is on {look}"
                elif look.had < save.sent:
                    yield "nowhere", look.who, text, f"sent at {save.sent}, and on {look}"
                elif save.heard in ("nothing", "refused"):
                    yield "refused", look.who, text, f"heard {save.heard} at {save.answered}, and on {look}"
            if look.release == "new" and look.had <= first_new.get(look.who, look).had:
                first_new[look.who] = look
        for look in self.looks:
            new = first_new.get(look.who)
            if look.release == "old" and new and new.had < look.asked:
                yield "back", look.who, "-", f"{look}, after {new}"

    def numbers(self):
        """How many looks, how often a finished save had to be there, and how often across the switch."""
        switch = min((look.asked for look in self.looks if look.release == "new"), default=None)
        all_of_them = list(self.has_to_be_there())
        across = [1 for look, text in all_of_them if look.release == "new" and self.finished[text][0] < switch]
        return len(self.looks), len(all_of_them), len(across)


def main(arguments):
    if len(arguments) != 2:
        print("usage: evidence/history/check.py SAVES LOOKS", file=sys.stderr)
        return 2
    try:
        history = History(read_saves(arguments[0]), each_line(arguments[1], read_look))
    except Unreadable as error:
        print(f"{error}\nIt proves nothing: the history is not whole.", file=sys.stderr)
        return 2
    broken = {}
    for rule, who, text, why in history.wrong():
        broken.setdefault((rule, who, text), []).append(why)
    for (rule, who, text), whys in broken.items():
        more = f" (and {len(whys) - 1} more like this)" if len(whys) > 1 else ""
        print(f"WRONG {rule} {who} {text} {whys[0]}{more}")
    looks, had_to, across = history.numbers()
    print(f"{looks} looks, {had_to} times a finished save had to be there, {across} of them across the switch")
    if broken:
        return 1
    if not had_to or not across:
        print("It proves nothing: no finished save had to be there" + (" after the switch." if had_to else "."), file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    try:
        code = main(sys.argv[1:])
    except Exception:  # Python would end with 1, and that means that a rule is broken.
        traceback.print_exc()
        code = 2
    sys.exit(code)
