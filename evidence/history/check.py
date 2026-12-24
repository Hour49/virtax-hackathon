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


def each_line(path, read):
    """What `read` makes of each line, and what it can't read: the reasons, with the file and the line."""
    try:
        with open(path, "rb") as file:
            lines = file.read().split(b"\n")
    except OSError as error:
        return [], [f"{path}: {error.strerror}"]
    if not lines[-1]:
        lines.pop()
    found, lost = [], []
    for number, line in enumerate(lines, 1):
        try:
            found.append(read(line.decode()))
        except (ValueError, RecursionError) as error:  # also what is no JSON, no UTF-8, or too deep
            lost.append(f"{path}, line {number}: {error}")
    return found, lost


def in_order(begins, ends):
    if begins > ends:
        raise ValueError(f"it ended at {ends}, before it began at {begins}")


def read_saves(path):
    """Each save by its text, and what can't be read. Of a text that is there twice, nobody knows which one is right."""
    saves, twice = {}, set()

    def read(line):
        found = SAVE.fullmatch(line)
        if not found or found[5] not in HEARD:
            raise ValueError(f"not SENT ANSWERED save-PERSON-NUMBER and one of {', '.join(HEARD)}")
        save = Save(int(found[1]), int(found[2]), found[4], found[5])
        in_order(save.sent, save.answered)
        if found[3] in saves:
            twice.add(found[3])
            raise ValueError(f"{found[3]} is there twice")
        saves[found[3]] = save

    lost = each_line(path, read)[1]
    return {text: save for text, save in saves.items() if text not in twice}, lost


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

    def __init__(self, saves_file, looks_file):
        self.saves, self.lost_saves = read_saves(saves_file)
        lines, self.lost_looks = each_line(looks_file, read_look)
        self.looks = sorted((one for one in lines if isinstance(one, Look)), key=lambda look: (look.asked, look.had))
        self.away = {}
        for one in lines:
            if isinstance(one, Away):
                key = (one.who, one.text)
                self.away[key] = min(one.asked, self.away.get(key, one.asked))

        # (rule, why, look, text) for what should not be on a page. Such a save says nothing else.
        self.wrongly_there = [(*found, look, text) for look in self.looks for text in look.saves if (found := self.why_not(look, text))]
        wrong = {text for *_, text in self.wrongly_there}
        good = {text: save for text, save in self.saves.items() if text not in wrong}
        # Since when each save was certainly there, and how we know.
        self.finished = {text: (save.answered, "answered") for text, save in good.items() if save.heard == "saved"}
        # (who, sender): this person has to see all saves of this sender.
        self.has_to_see = {(save.who, save.who) for save in good.values()}
        for look in self.looks:
            for text in look.saves:
                if text in good:
                    self.has_to_see.add((look.who, good[text].who))
                    seen = (look.had, f"on a page of {look.who}")
                    self.finished[text] = min(self.finished.get(text, seen), seen)

    def why_not(self, look, text):
        """The rule and the reason, if this save should not be on this page."""
        save = self.saves.get(text)
        if save is None:
            # It can be in the line that nobody can read.
            return None if self.lost_saves else ("nowhere", "nobody sent it")
        if look.had < save.sent:
            return "nowhere", f"sent only at {save.sent}"
        if save.heard in ("nothing", "refused"):
            return "refused", f"its sender heard '{save.heard}' at {save.answered}"
        return None

    def had_to_be_there(self):
        """Each look with each finished save that had to be on it."""
        for look in self.looks:
            for text, (since, _) in self.finished.items():
                put_away = self.away.get((look.who, text))
                if (
                    since < look.asked
                    and (look.who, self.saves[text].who) in self.has_to_see
                    and (put_away is None or look.had < put_away)
                ):
                    yield look, text

    def broken(self):
        """(rule, who, text, what shows it), once for each page that shows it."""
        # If a line of the looks is lost, somebody could have put the message away there.
        for look, text in [] if self.lost_looks else self.had_to_be_there():
            if text not in look.saves:
                since, how = self.finished[text]
                yield "missing", look.who, text, f"{how} at {since}, and not on {look}"
        for rule, why, look, text in self.wrongly_there:
            yield rule, look.who, text, f"{why}, and it is on {look}"
        for look in self.looks:
            for text, times in look.saves.items():
                if times > 1:
                    yield "twice", look.who, text, f"{times} times on {look}"
        first_new = {}
        for look in sorted(self.looks, key=lambda look: look.had):
            if look.release == "new":
                first_new.setdefault(look.who, look)
        for look in self.looks:
            new = first_new.get(look.who)
            if look.release == "old" and new and new.had < look.asked:
                yield "back", look.who, "-", f"{look}, after {new}"

    def numbers(self):
        """How many looks, how often a finished save had to be there, and how often across the switch."""
        switch = min((look.asked for look in self.looks if look.release == "new"), default=None)
        had_to = list(self.had_to_be_there())
        across = [text for look, text in had_to if look.release == "new" and self.finished[text][0] < switch]
        return len(self.looks), len(had_to), len(across)

    def proves_nothing(self):
        """Each reason why this run proves nothing."""
        yield from self.lost_saves + self.lost_looks
        last = {}
        for look in self.looks:
            last[look.who] = look.asked
        for text, save in self.saves.items():
            # If a line of the looks is lost, it can be this one.
            if save.heard == "saved" and last.get(save.who, 0) <= save.answered and not self.lost_looks:
                yield f"{save.who} never opened the page after {text} was answered at {save.answered}"
        _, had_to, across = self.numbers()
        if not had_to:
            yield "no finished save had to be on any page"
        elif not across:
            yield "no save that was finished before the switch had to be on a page after it"


def main(arguments):
    if len(arguments) != 2:
        print("usage: evidence/history/check.py SAVES LOOKS", file=sys.stderr)
        return 2
    history = History(*arguments)
    broken = {}
    for *rule, why in history.broken():
        broken.setdefault(tuple(rule), []).append(why)
    nothing = list(history.proves_nothing())

    for rule, whys in broken.items():
        more = f" (and {len(whys) - 1} more like this)" if len(whys) > 1 else ""
        print("WRONG", *rule, whys[0] + more)
    for why in nothing:
        print(f"IT PROVES NOTHING: {why}")
    for who, looks in sorted(Counter(look.who for look in history.looks).items()):
        new = sum(look.who == who and look.release == "new" for look in history.looks)
        print(f"{who}: {looks} looks, {new} of them of the new release")
    looks, had_to, across = history.numbers()
    print(f"{looks} looks, {had_to} times a finished save had to be there, {across} of them across the switch")
    return 1 if broken else 2 if nothing else 0


if __name__ == "__main__":
    try:
        code = main(sys.argv[1:])
    except Exception:  # Python would end with 1, and that means that a rule is broken.
        traceback.print_exc()
        code = 2
    sys.exit(code)
