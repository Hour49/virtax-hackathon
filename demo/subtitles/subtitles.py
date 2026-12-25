#!/usr/bin/env -S python3 -I
"""The subtitles of the film, from the words in docs/DEMO.md. It changes no word there.

  subtitles.py make OUT [FORMS]                    film.srt and film-165.srt into the new folder OUT, checked
  subtitles.py check CUT FILE.srt                  a file again, for example after somebody moved a time in it
  subtitles.py burn CUT FILE.srt FILM.mp4 OUT.mp4 [--from SECOND]
                                                   the film with them in the picture. SECOND: where FILM begins in the cut

CUT is "film" (the plan of 178 seconds) or "165". Subtitled is what stands in quotes under "Said", and nothing else. What the plan puts
on the screen itself (who clicks, where it ran) belongs to the picture. The README beside this file has the limits and their sources.

FORMS: some sentences may be said only under a condition of the plan. If you don't say that it is met, the plan's other words are taken.
  --with NAME            it is met. Names: kill, mark, red-check, leaf, all-stored, run-stored (the README says what each one asks for)
  --lost N M             the run that we recorded lost N of M answered saves (cut of 165 seconds)
  --not-ended            or: it lost none, but did not get to its end
  --pause NAME=AT,LONG   a pause of the take: page-back (in the shot at 0:05) or switch (at 1:00). AT is the second of its shot in which it
                         begins, LONG how many seconds it lasts. No shot gets longer or shorter by it: the plan's table cuts the film
`make` writes them into forms.json beside the files, and `check` and `burn` read them there.

Exit code: 0 if everything is right, 1 if a check failed, 2 if nothing could be made."""
import argparse
import importlib.machinery
import importlib.util
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[2]
# Netflix, English (USA) Timed Text Style Guide: 42 characters in a line, two lines, 20 characters a second for adults and 17 for
# children. We take the slower one: many here read a second language, and look at the picture too.
LINE, LINES, FASTEST = 42, 2, 17.0
# Netflix, General Requirements: 5/6 of a second to 7 seconds. Its timing guide: at least 2 frames between two of them.
SHORTEST, LONGEST, GAP = 5 / 6, 7.0, 0.1
FILM = 178  # The entry may have 180, and an upload can round a film up
# How fast the words stand there in a shot that has a pause: about as fast as in the fastest shots without one.
PACE = 14.5
# A shot with few words doesn't stretch them: they come at least as fast as this, and then nobody speaks.
SLOWEST = 10.0
# The shots whose picture has a strip of its own in its lowest 60 lines, which nothing may cover. A shot's name is its beginning in the plan.
STRIPS = {"film": ("0:05", "0:20", "0:31", "0:50", "1:00", "2:02"), "165": ("0:35", "2:15")}
# "Send my wish" is pressed 3.3 s into the wish's take (docs/DEMO.md, row 0:31: the form is held for 3.3 s), and the button
# stands in the lines above the strip, from the left to x=617. A subtitle that begins before the press stands right of it.
# The cut of 165 seconds shows the same take from its first picture, at 0:35 (vx-ai). The 3.3 s belong to this take:
# another take, or another beginning of this one, needs another number.
BESIDE = {("film", "0:31"): 3.3, ("165", "0:35"): 3.3}
CUTS = {"film": ("### Shots, 178 seconds", "film.srt"), "165": ("**If the recorded run can't be used: a cut of 165 seconds", "film-165.srt")}

# The conditions of the plan, each with what has to be true before somebody names it.
SWITCHES = {
    "kill": "a stored run that passed killed the real control in its own switch, with a browser open",
    "mark": "that run has a kill on each side of the mark, and says which release was live after each",
    "red-check": "evidence/golden-1/results/red-without-the-change.txt is in next",
    "leaf": "in the take of 0:50 a leaf is asleep and wakes",
    "all-stored": "everything that the film shows is in next",
    "run-stored": "the output of the run that we recorded is in next",
}
# (switch, cut, shot, the words with it, the words without it). All of them stand in the plan. "" leaves the sentence out.
SENTENCES = (
    ("mark", "film", "1:00", "Killed before this mark, it goes back. After it, forward.", ""),
    ("red-check", "film", "0:31", "The AI writes the change, and a check that fails without it.", "The AI writes the change, and a check."),
    ("red-check", "165", "0:35", "The AI writes the change, and a check that fails without it.", "The AI writes the change, and a check."),
    ("leaf", "film", "0:50", "It can sleep while nobody uses it.", ""),
    ("all-stored", "film", "2:54", "What we showed is in the repository.", "The raw output is in the repository."),
    ("run-stored", "165", "2:35", "Its output is in the repository.", ""),
)
LOST, NOT_ENDED = "The run we recorded lost N of M answered saves.", "The run we recorded did not get to its end."
# The film opens with its name and what it is, and then the real kill. Without the kill the planted mistake stands at the kill's place,
# in the kill's seconds and with other words, which need no shot before them, and OTHER_KILL stands at the mistake's place.
KILL, MISTAKE = "0:05", "1:43"
TITLE = "Wishtree. You ask, and an AI writes your own version of the app."
OPENING = "We planted a mistake in one: this line sends every message twice. Both checks passed. We played the same day in five copies of the running database. In one, a message was saved twice. That stopped it."
OTHER_KILL = "A test program made of our server's parts updates a running app. We kill it. The real server repairs. We kill that too. Its second try works. At the end, each answered save was there once."
# The name of each pause, and the plan's note where it is.
PAUSES = {"page-back": "silence until the page is back", "switch": "the switch"}


class Wrong(Exception):
    """Nothing can be made. The text says why."""


class Forms(NamedTuple):
    """Which conditional sentences this film has, and its pauses: {name: (the second of its shot, how long)}."""
    on: tuple = ()
    lost: tuple = ()
    not_ended: bool = False
    pauses: dict = {}


class Shot(NamedTuple):
    name: str
    start: float
    end: float
    said: str
    screen: str
    place: str


class Cue(NamedTuple):
    start: float
    end: float
    text: str


def second(text):
    minutes, seconds = text.split(":")
    return int(minutes) * 60 + int(seconds)


def forms_from(raw):
    """The forms from the command line or from forms.json, if they fit together."""
    forms = Forms(tuple(sorted(set(raw["on"]))), tuple(raw["lost"]), raw["not_ended"], {name: tuple(pause) for name, pause in dict(raw["pauses"]).items()})
    if unknown := {*forms.on} - {*SWITCHES} | {*forms.pauses} - {*PAUSES}:
        raise Wrong(f"nobody knows this name: {', '.join(sorted(unknown))}")
    if "mark" in forms.on and "kill" not in forms.on:
        raise Wrong("the sentences about the mark need the stored kill too: --with kill")
    if "page-back" in forms.pauses and "kill" not in forms.on:
        raise Wrong("without the kill no page has to come back, so there is no such pause")
    if any(len(pause) != 2 or not all(0 < seconds < 60 for seconds in pause) for pause in forms.pauses.values()):
        raise Wrong("a pause is two numbers above 0 and below 60: the second of its shot in which it begins, and how long it lasts")
    if forms.lost and (forms.not_ended or len(forms.lost) != 2 or not 0 < forms.lost[0] <= forms.lost[1]):
        raise Wrong("--lost N M: N is at least 1 and at most M, and --not-ended is for a run that lost none")
    return forms


# The plan

def rows(plan, cut):
    """The rows of the table of this cut, as they stand there."""
    heading, _ = CUTS[cut]
    if plan.count(heading) != 1:
        raise Wrong(f"the plan has no single place that begins with: {heading}")
    lines = plan[plan.index(heading):].splitlines()
    first = next((at for at, line in enumerate(lines) if line.startswith("| Second |")), None)
    if first is None:
        raise Wrong(f"there is no table after: {heading}")
    names = [name.strip() for name in lines[first].strip("| ").split(" | ")]
    found = []
    for line in lines[first + 2:]:
        if not line.startswith("|"):
            break
        row = dict(zip(names, line.strip("| ").split(" | "), strict=True))
        times = re.fullmatch(r"(\d:\d\d) to (\d:\d\d)", row["Second"].strip())
        if not times:
            raise Wrong(f"no time of a shot: {row['Second']}")
        place = "above" if times[1] in STRIPS[cut] else "low"
        shot = Shot(times[1], second(times[1]), second(times[2]), row["Said"].strip(), row.get("Picture") or row["Shot"], place)
        if shot.start != (found[-1].end if found else 0) or shot.end <= shot.start:
            raise Wrong(f"the shot at {times[1]} does not begin where the one before it ends")
        found.append(shot)
    if missing := {*STRIPS[cut], *(name for _, of, name, _, _ in SENTENCES if of == cut)} - {shot.name for shot in found}:
        raise Wrong(f"the plan has no shot any more that begins at {', '.join(sorted(missing))} ({cut})")
    return found


def instead(shot, old, new):
    if shot.said.count(old) != 1:
        raise Wrong(f"the shot at {shot.name} does not say this once: {old}")
    return shot._replace(said=re.sub(" +", " ", shot.said.replace(old, new)))


def shots(plan, cut, forms):
    """The shots of this film: with the sentences that it may say, at the times of the plan's table."""
    for words in (NOT_ENDED, TITLE, OPENING, OTHER_KILL, *(without for *_, without in SENTENCES if without)):
        if f'"{words}"' not in plan:
            raise Wrong(f"the plan no longer has these words in quotes: {words}")
    found = {shot.name: shot for shot in rows(plan, cut)}
    for switch, of, name, with_it, without in SENTENCES:
        if of == cut:
            found[name] = instead(found[name], with_it, with_it if switch in forms.on else without)
    if cut == "165":
        last = [*found][-1]
        found[last] = instead(found[last], LOST, NOT_ENDED if forms.not_ended else lost(forms))
    elif "kill" not in forms.on:
        kill, mistake = found[KILL], found[MISTAKE]
        other = {KILL: mistake._replace(said=f'"{OPENING}"', end=mistake.start + kill.end - kill.start),
                 # A take too, with its line in the strip.
                 MISTAKE: kill._replace(said=f'"{OTHER_KILL}"', screen="", end=kill.start + mistake.end - mistake.start)}
        found = dict(enumerate(other.get(name, shot) for name, shot in found.items()))
    now, placed = 0.0, []
    for shot in found.values():
        length = shot.end - shot.start
        placed.append(shot._replace(start=now, end=now + length))
        now += length
    return placed


def lost(forms):
    return LOST.replace("N of M", "{} of {}".format(*forms.lost)) if forms.lost else LOST


def pause_of(note, forms):
    """(the second of its shot, how long) of the pause with this note in the take, or None."""
    return next((forms.pauses.get(name) for name, text in PAUSES.items() if text == note), None)


def open_pause(note):
    """What stands in the file as long as nobody has measured the pause. It is too plain to be taken for a subtitle."""
    return f"[{note}:\nits length comes from the take]"


def letters(said):
    return sum(len(text) for kind, text in pieces(said) if kind == "said")


def pieces(said):
    """The quoted words, and between them the notes for the cut: [("said" or "note", text)]."""
    found, at = [], 0
    for one in re.finditer(r'"([^"]+)"|\*\(([^)]+)\)\*', said):
        if said[at:one.start()].strip():
            raise Wrong(f"this is neither in quotes nor a note: {said[at:one.start()].strip()}")
        found.append(("said", one[1].strip()) if one[1] else ("note", one[2].strip()))
        at = one.end()
    if said[at:].strip() or not found:
        raise Wrong(f"this is neither in quotes nor a note: {said[at:].strip() or 'nothing at all'}")
    return found


# Cues

SMALL = ("and", "or", "but", "that", "which", "who", "whose", "what", "because", "while", "with", "without", "in", "of", "on", "to", "for", "from", "before", "until")
TIED = ("a", "an", "the", "its", "their", "his", "her", "our", "is", "was", "of", "to", "in", "by", "not")


def price(words, at):
    """How bad it is to break before the word `at`: best after a mark, then before a small word that begins something new."""
    before, after = words[at - 1], words[at].lower()
    if before[-1] in ".:;?!":
        return 0
    if before[-1] == ",":
        return 1
    if re.fullmatch(NUMBER, before, re.I) or before == "of" and re.fullmatch(NUMBER, after):  # "nine / of ten", "nine of / ten", "127 / milliseconds"
        return 80
    return 3 if after in SMALL else 12 if before.lower() in TIED else 7


def laid_out(words):
    """(how bad, the text) on one line or on two, or None if it needs more."""
    text = " ".join(words)
    if len(text) <= LINE:
        return 0, text
    ways = []
    for at in range(1, len(words)):
        above, below = " ".join(words[:at]), " ".join(words[at:])
        if max(len(above), len(below)) <= LINE:
            ways.append((price(words, at) + abs(len(above) - len(below)) / 4, f"{above}\n{below}"))
    return min(ways, default=None)


def split(sentence):
    """A sentence as few texts, each of at most two lines. One text more is better than a break inside of "nine of ten"."""
    words = sentence.split()
    best = [(0, [])]
    for end in range(1, len(words) + 1):
        ways = []
        for start in range(end):
            shape = laid_out(words[start:end]) if best[start] else None
            if shape:
                bad, before = best[start]
                ways.append((bad + 25 + shape[0] + (4 * price(words, start) if start else 0), [*before, shape[1]]))
        best.append(min(ways, default=None))
    if not best[-1]:
        raise Wrong(f"a word is longer than a line: {sentence}")
    return best[-1][1]


def texts(said):
    """The subtitles of one piece. A sentence begins a new one, but a very short one stands with its neighbour."""
    found = []
    for sentence in re.split(r"(?<=[.?!]) ", said):
        last = found[-1] if found else ""
        both = laid_out(f"{last} {sentence}".split()) if last else None
        if both and min(len(last), len(sentence)) < 22:
            found[-1] = both[1]
        else:
            found += split(sentence)
    return found


def lasting(weights, whole):
    """The whole time, shared by weight, but nobody gets less than what the shortest subtitle needs."""
    least, short = SHORTEST + GAP, set()
    while True:
        rest = whole - least * len(short)
        others = sum(weight for at, weight in enumerate(weights) if at not in short)
        times = [least if at in short else rest * weight / others for at, weight in enumerate(weights)]
        new = {at for at, time in enumerate(times) if time < least} - short
        if not new or len(short | new) == len(weights):
            return times
        short |= new


def cues(shot, forms):
    """The words fill the shot, but not slower than SLOWEST. Before and after a pause of the take they fill what it leaves.
    As long as nobody has measured the pause, they come at PACE, and the pause gets the rest."""
    parts = pieces(shot.said)
    begins = [(at, re.fullmatch(r"the (\w+) seconds begin", text)) for at, (kind, text) in enumerate(parts) if kind == "note"]
    if any(match for _, match in begins):  # No pause: what comes after it has these last seconds.
        [(at, match)] = begins
        if match[1] not in VALUES:
            raise Wrong(f"how many seconds are that: {match[0]}")
        middle = shot.end - VALUES[match[1]]
        first, second_half = (" ".join(f'"{text}"' for _, text in half) for half in (parts[:at], parts[at + 1:]))
        return cues(shot._replace(end=middle, said=first), forms) + cues(shot._replace(start=middle, said=second_half), forms)
    notes = [text for kind, text in parts if kind == "note"]
    if len(notes) > 1 or {*notes} - {*PAUSES.values()}:
        raise Wrong(f"the shot at {shot.name} has a note that nobody knows: {notes}")
    length, all_letters = shot.end - shot.start, letters(shot.said)
    if notes and pause_of(notes[0], forms):
        begins, lasts = pause_of(notes[0], forms)
        if begins + lasts >= length:
            raise Wrong(f"the pause ({notes[0]}) ends at second {begins + lasts:g} of its shot, and the shot has {length:g}: no time is left for what is said after it")
        before, after = (" ".join(f'"{text}"' for _, text in half) for half in (parts[:parts.index(("note", notes[0]))], parts[parts.index(("note", notes[0])) + 1:]))
        middle = shot.start + begins
        return cues(shot._replace(end=middle, said=before), forms) + cues(shot._replace(start=middle + lasts, said=after), forms)
    pace = max(all_letters / length, PACE if notes else SLOWEST)
    found, now = [], shot.start
    for kind, text in parts:
        if kind == "note":
            pause = length - all_letters / pace
            found.append(Cue(round(now, 3), round(now + pause - GAP, 3), open_pause(text)))
            now += pause
            continue
        own = texts(text)
        whole = max(len(text) / pace, 0 if notes else min(length, len(own) * (SHORTEST + GAP)))
        if whole < len(own) * (SHORTEST + GAP) - 0.0005:
            raise Wrong(f"{whole:.1f} s are left in the shot at {shot.name} for {text!r}, and its {len(own)} subtitles need at least {len(own) * (SHORTEST + GAP):.1f}")
        for one, time in zip(own, lasting([*map(len, own)], whole)):
            found.append(Cue(round(now, 3), round(now + min(time - GAP, LONGEST), 3), one))
            now += time
    return found


def of_cut(plan, cut, forms):
    return [cue for shot in shots(plan, cut, forms) for cue in cues(shot, forms)]


# The file

def stamp(seconds):
    whole = round(seconds * 1000)
    return f"{whole // 3600000:02}:{whole // 60000 % 60:02}:{whole // 1000 % 60:02},{whole % 1000:03}"


def as_srt(all_cues):
    return "\n".join(f"{number}\n{stamp(cue.start)} --> {stamp(cue.end)}\n{cue.text}\n" for number, cue in enumerate(all_cues, 1))


def from_srt(text):
    time = r"(\d\d):(\d\d):(\d\d),(\d{3})"
    found = []
    for number, block in enumerate(re.split(r"\n{2,}", text.replace("\r\n", "\n").strip()), 1):
        lines = block.split("\n")
        times = re.fullmatch(f"{time} --> {time}", lines[1]) if len(lines) > 2 else None
        if not times or lines[0] != str(number):
            raise Wrong(f"this is no subtitle with the number {number}: {block[:80]!r}")
        parts = [int(part) for part in times.groups()]
        start, end = (part[0] * 3600 + part[1] * 60 + part[2] + part[3] / 1000 for part in (parts[:4], parts[4:]))
        found.append(Cue(start, end, "\n".join(lines[2:])))
    return found


# The checks

def speed(cue):
    return len(cue.text.replace("\n", " ")) / (cue.end - cue.start)


def shape_and_time(all_cues, longest=FILM):
    """What is wrong with the subtitles as such."""
    wrong, before = [], 0.0
    if not all_cues:
        return ["there is no subtitle"]
    for number, cue in enumerate(all_cues, 1):
        lines, length = cue.text.split("\n"), cue.end - cue.start
        waits = cue.text.startswith("[")  # A pause that nobody has measured is no text to read.
        say = lambda what: wrong.append(f"{number}, {stamp(cue.start)}: {what}: {cue.text!r}")
        if len(lines) > LINES:
            say(f"{len(lines)} lines, at most {LINES}")
        if max(map(len, lines)) > LINE:
            say(f"a line of {max(map(len, lines))} characters, at most {LINE}")
        if not all(line.strip() for line in lines):
            say("an empty line")
        if cue.start < before - 0.0005:
            say(f"it begins before the one above it ends, at {stamp(before)}")
        if length < SHORTEST - 0.0005 and not waits:
            say(f"{length:.2f} s, at least {SHORTEST:.2f}")
        elif speed(cue) > FASTEST and not waits:
            say(f"{speed(cue):.1f} characters a second, at most {FASTEST:.0f}")
        if length > LONGEST + 0.0005 and not waits:
            say(f"{length:.2f} s, at most {LONGEST:.0f}")
        if cue.end > longest + 0.0005:
            say(f"it ends after {longest} s")
        before = max(before, cue.end)
    return wrong


def spoken(said):
    return " ".join(text for kind, text in pieces(said) if kind == "said")


def expected(shot, forms):
    """The words that the file has to have for this shot, with the place of a pause that nobody has measured."""
    parts = pieces(shot.said)
    return " ".join(text if kind == "said" else open_pause(text) for kind, text in parts if kind == "said" or text in PAUSES.values() and pause_of(text, forms) is None)


def same_words(all_cues, plan, cut, forms):
    """The words of the plan, each once and in their order."""
    ours = " ".join(cue.text for cue in all_cues).split()
    theirs = " ".join(expected(shot, forms) for shot in shots(plan, cut, forms)).split()
    if ours == theirs:
        return []
    at = next((at for at, (one, other) in enumerate(zip(ours, theirs)) if one != other), min(len(ours), len(theirs)))
    return [f"other words than in the plan, from here: {' '.join(ours[at:at + 6])!r}, and the plan has {' '.join(theirs[at:at + 6])!r}"]


def same_times(all_cues, plan, cut, forms):
    """Each subtitle inside of the shot whose words it has. Only for a file with the plan's words: they say which shot that is."""
    wrong, places, left = [], iter(shots(plan, cut, forms)), 0
    for number, cue in enumerate(all_cues, 1):
        if not left:
            shot = next(places)
            left = len(expected(shot, forms).split())
        left -= len(cue.text.split())
        if left < 0:
            return [*wrong, f"{number}, {stamp(cue.start)}: it has words of two shots: {cue.text!r}"]
        if cue.start < shot.start - 0.0015 or cue.end > shot.end + 0.0015:
            wrong.append(f"{number}, {stamp(cue.start)}: not inside of its shot, which is from {stamp(shot.start)} to {stamp(shot.end)}: {cue.text!r}")
        for note in (text for kind, text in pieces(shot.said) if kind == "note" and pause_of(text, forms)):
            begins, lasts = pause_of(note, forms)
            if cue.start < shot.start + begins + lasts - 0.0015 and cue.end > shot.start + begins + 0.0015:
                wrong.append(f"{number}, {stamp(cue.start)}: words in the pause ({note}): {cue.text!r}")
    return wrong


# The numbers

UNITS = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
VALUES = {word: number for number, word in enumerate(UNITS, 1)} | {word: 10 * number for number, word in enumerate(TENS, 2)}
VALUES |= {f"{ten}-{unit}": VALUES[ten] + VALUES[unit] for ten in TENS for unit in UNITS[:9]}
NUMBER = rf"(?:\d+(?:\.\d+)*|\b(?:{'|'.join(sorted(VALUES, key=len, reverse=True))})\b)"
MEMORY = r"each further one <fork> MiB and not <machine>.*?A container needs less (<container> MiB)"
# What the film says or shows, and the words of the README with the same numbers. `<name>` is a number.
COMPARED = (
    ("<all> attack scenes", "<all> attack scenes,"),
    ("For <shown> we switch the defence off", "<shown> stopped, and we show by what"),
    ("For <not_shown> we can't show it", "<not_shown> were stopped or not tried"),
    ("<open> still work. One: <versions> hostile versions", "<open> still work: <versions> hostile versions"),
    ("the counts <all>, <shown>, <open> and <not_shown>", "<all> attack scenes,.*?<shown> stopped, and.*?<not_shown> were stopped or not tried.*?<open> still work"),
    ("<on> of the <all> scenes ran on virtax, <off> without it", "<all> attack scenes,.*?<on> on virtax, <off> without it"),
    ("Our target: <target> of <all> wishes survive an update. <did> did", "<did> of <all> survived. Our target was <target>"),
    ("<did> of <all>: in containers, not on virtax", "<did> of <all> survived"),
    ("<passed> of <all> passed their check, at most <right> were right in every line", "<passed> of <all> came out, but only 2 or <right> of the ten wishes were right in every line"),
    # None: not the README, but the stored run FAULTS (see there). `<day>` is the day that the film names with these numbers.
    ("stopped <stopped> of <all> harmless changes by mistake, and asked a person about <asked> more", None),
    ("In a test on <day> it also stopped <stopped> of <all> harmless changes, and asked a person about <asked> more", None),
    ("In a test on <day>: <stopped> of <all> harmless changes stopped by mistake, <asked> more asked of a person", None),
    ("In a test on <day>: <stopped> of <all> stopped, <asked> more asked of a person", None),
    ("Saves sent up to <late> milliseconds", "saves sent up to <late> ms after the answer"),
    ("sent up to <late> ms after the answer", "saves sent up to <late> ms after the answer"),
    ("<runs> runs so far, with <wishes> different wishes", "Passed in <runs> of <runs> runs with <wishes> sentences"),
    ("<fork> mebibytes, a container <container>, a whole machine <machine>", MEMORY),
    ("<fork> MiB with a fork, <container> with a container, <machine> with a whole machine", MEMORY),
    ("Git merged <merged> of our <all> wishes without a conflict. In <broken>, a page was unavailable (<status>)",
     "git alone merged <merged> of our <all> wishes into a new release without a conflict, and in <broken> of these <merged> a page was unavailable (<status>)"),
    ("in <copies> copies of the running database", "The same clicks run in <copies> worlds"),
    ("Two of the <copies> copies run the old app", "The same clicks run in <copies> worlds"),
    ("The <copies>-copy comparison", "The same clicks run in <copies> worlds"),
    ("Built on virtax <version>", "with virtax <version> in a VM"),
)
# The harmless changes of the planted faults: the film says how many were stopped and asked about in the past tense and with the day of
# one run. So these numbers are counted in that run's stored file, as evidence/faults/show.py counts its rows, and not looked up in the
# README, which follows the newest run: a later run changes the README and leaves the film true.
FAULTS = "evidence/faults/results/2026-12-24-162200.json"
DAY = r"\d+ [A-Za-z]+"
MONTHS = ("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December")
# No results: what the picture itself shows at that moment, and the year of somebody else's program. The README has no such numbers.
SCENE = ("Diffy, 2015", "four people", "Three of them have their own version", "Two of the", "those two")


def pattern(words):
    """These words as a pattern. A name that is there twice has to be the same number twice."""
    seen, found = set(), []
    for part in re.split(r"(<\w+>|\.\*\?)", words):
        name = part.strip("<>") if part.startswith("<") else None
        if part == ".*?":
            found.append(part)
        elif name:
            found.append(f"(?P={name})" if name in seen else f"(?P<{name}>{DAY if name == 'day' else NUMBER})")
            seen.add(name)
        else:
            found.append(re.escape(part).replace(r"\ ", r"\s+"))
    return re.compile("".join(found), re.I | re.S)


def value(word):
    return str(VALUES.get(word.lower(), word))


def readme_as_text(readme):
    loader = importlib.machinery.SourceFileLoader("check_readme", str(ROOT / "evidence/check-readme"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("check_readme", loader))
    sys.dont_write_bytecode = True
    loader.exec_module(module)
    return module.plain(readme)


def stored_run():
    """({all, stopped, asked, day} of the harmless changes in FAULTS, None), or (None, why it can't be counted)."""
    try:
        result = json.loads((ROOT / FAULTS).read_text(encoding="utf-8"))
        loader = importlib.machinery.SourceFileLoader("show", str(ROOT / "evidence/faults/show.py"))
        show = importlib.util.module_from_spec(importlib.util.spec_from_loader("show", loader))
        sys.dont_write_bytecode = True
        loader.exec_module(show)
        harmless = [row for row in show.rows(result) if row["id"].startswith("H")]
        _, month, day = (int(part) for part in result["date"][:10].split("-"))
        counted = {"all": len(harmless), "stopped": sum(row["with"].startswith("stops") for row in harmless),
                   "asked": sum(row["with"] == "asks" for row in harmless), "day": f"{day} {MONTHS[month - 1]}"}
    # show.py ends with SystemExit when the two runs of a check don't agree.
    except (OSError, ValueError, KeyError, TypeError, IndexError, SystemExit) as error:
        return None, f"{FAULTS} can't be read: {error!r}"
    return {name: str(one) for name, one in counted.items()}, None


def numbers(plan, readme, forms):
    """[(right, line)]: each number that is said, and those on the screen that COMPARED knows, against the README, or against the stored run FAULTS."""
    readme, found = readme_as_text(readme), []
    stored, why_not = stored_run()
    every = [(cut, shot) for cut in CUTS for shot in shots(plan, cut, forms)]
    covered = {}
    for ours, theirs in COMPARED:
        wanted, was_there = pattern(theirs).search(readme) if theirs else None, False
        for cut, shot in every:
            for where, text in (("said", spoken(shot.said)), ("on the screen", shot.screen)):
                for match in pattern(ours).finditer(text):
                    was_there = True
                    covered.setdefault((cut, shot.name, where), []).append(match.span())
                    own = {name: value(word) for name, word in match.groupdict().items()}
                    there = {name: value(word) for name, word in wanted.groupdict().items() if name in own} if wanted else None
                    place = f"{cut}, the shot at {shot.name}, {where}"
                    if theirs is None:
                        there = {name: stored[name] for name in own} if stored else None
                        found.append((True, f"{place}: {' '.join(match[0].split())}") if own == there else
                                     (False, f"{place}: {match[0]!r}, and {why_not or f'{FAULTS} has {there}'}"))
                        continue
                    if own == there:
                        found.append((True, f"{place}: {' '.join(match[0].split())}"))
                    else:
                        found.append((False, f"{place}: {match[0]!r}, and the README has {there or 'no such sentence: ' + theirs}"))
        if not was_there:
            found.append((False, f"the plan has no such words any more: {ours}"))
    for cut, shot in every:
        text = spoken(shot.said)
        known = covered.get((cut, shot.name, "said"), []) + [match.span() for one in (*SCENE, lost(forms)) for match in re.finditer(re.escape(one), text)]
        for match in re.finditer(NUMBER, text, re.I):
            inside = any(start <= match.start() and match.end() <= end for start, end in known)
            # "One" is mostly no number: "one school app". As a result it is compared above.
            if not inside and match[0].lower() != "one":
                found.append((False, f"{cut}, the shot at {shot.name}, said: nobody compares {match[0]!r} in {text[max(0, match.start() - 30):match.end() + 30]!r}"))
    return found


def still_open(cue):
    return cue.text.startswith("[") or "N of M" in " ".join(cue.text.split())


def checked(plan, cut, all_cues, forms):
    """Prints what is wrong with one file, and how it is as a whole."""
    other_words = same_words(all_cues, plan, cut, forms)
    wrong = shape_and_time(all_cues) + (other_words or same_times(all_cues, plan, cut, forms))
    for line in wrong:
        print(f"FAILED  {cut}: {line}")
    for cue in filter(still_open, all_cues):
        print(f"  OPEN  {cut}, {stamp(cue.start)}: {' '.join(cue.text.split())}")
    fastest = max((speed(cue) for cue in all_cues if not still_open(cue)), default=0)
    print(f"{cut}: {len(all_cues)} subtitles to {all_cues[-1].end if all_cues else 0:.1f} s, the fastest {fastest:.1f} characters a second (at most {FASTEST:.0f}), {len(wrong)} failed")
    return not wrong


def make(plan, readme, out, forms):
    if out.exists():
        raise Wrong(f"{out} is there already: nothing is replaced")
    both, lines = {cut: of_cut(plan, cut, forms) for cut in CUTS}, numbers(plan, readme, forms)
    out.mkdir(parents=True)
    for name, needs in SWITCHES.items():
        print(f"{'  with' if name in forms.on else 'without'} {name}: {needs}")
    if forms.lost:
        print("lost {} of {}: from the command line. Compare it with the file of that run".format(*forms.lost))
    fine = [checked(plan, cut, all_cues, forms) for cut, all_cues in both.items()]
    for cut, all_cues in both.items():
        (out / CUTS[cut][1]).write_text(as_srt(all_cues), encoding="utf-8")
    (out / "forms.json").write_text(json.dumps(forms._asdict(), indent=2) + "\n", encoding="utf-8")
    for right, line in lines:
        print(f"{'    ok' if right else 'FAILED'}  {line}")
    print(f"{len(lines)} places with a number, {sum(not right for right, _ in lines)} failed")
    return all(fine) and all(right for right, _ in lines)


# Into the picture

STYLE = """[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 2
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: low,DejaVu Sans,54,&H00FFFFFF,&H00FFFFFF,&H00141210,&H00141210,0,0,0,0,100,100,0,0,4,6,0,2,60,60,10,1
Style: above,DejaVu Sans,54,&H00FFFFFF,&H00FFFFFF,&H00141210,&H00141210,0,0,0,0,100,100,0,0,4,6,0,2,60,60,70,1
Style: beside,DejaVu Sans,54,&H00FFFFFF,&H00FFFFFF,&H00141210,&H00141210,0,0,0,0,100,100,0,0,4,6,0,2,450,60,70,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""


def as_ass(all_cues, plan, cut, forms, begin=0.0):
    """For ffmpeg: white on a dark box, in the lowest 130 lines or right above the strip, and there right of a button while it is
    pressed (`beside`: its middle is at x=1155, so the longest line that a subtitle may have begins at about x=640).
    `begin` is where the film starts in the cut."""
    def time(seconds):
        parts = round(seconds * 100)
        return f"{parts // 360000}:{parts // 6000 % 60:02}:{parts // 100 % 60:02}.{parts % 100:02}"
    places, lines = shots(plan, cut, forms), []
    for cue in all_cues:
        if re.search(r"[{}\\]", cue.text):
            raise Wrong(f"ffmpeg would read a sign in this as a command: {cue.text!r}")
        if cue.end <= begin:
            continue
        middle = (cue.start + cue.end) / 2
        shot = next((shot for shot in places if shot.start <= middle < shot.end), None)
        place = shot.place if shot else "low"
        if shot and cue.start < shot.start + BESIDE.get((cut, shot.name), 0):
            place = "beside"
        text = cue.text.replace("\n", "\\N")
        lines.append(f"Dialogue: 0,{time(max(0, cue.start - begin))},{time(cue.end - begin)},{place},,0,0,0,,{text}\n")
    if not lines:
        raise Wrong(f"no subtitle comes after second {begin:g}")
    return STYLE + "".join(lines)


def burn(plan, cut, all_cues, forms, film, out, begin):
    if out.suffix != ".mp4" or not film.is_file():
        raise Wrong(f"it needs a film and the name of a new one that ends with .mp4: {film}, {out}")
    if out.exists():
        raise Wrong(f"{out} is there already: nothing is replaced")
    if waits := [cue for cue in all_cues if still_open(cue)]:
        raise Wrong(f"this is still open, so it can't go into the picture: {' '.join(waits[0].text.split())}")
    size = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", str(film)], capture_output=True, text=True)
    if size.returncode or size.stdout.strip() != "1920,1080":
        raise Wrong(f"{film} is not 1920x1080: {size.stdout.strip() or size.stderr.strip()}")
    part = out.with_suffix(".part.mp4")
    with tempfile.TemporaryDirectory(prefix="subtitles-") as folder:
        Path(folder, "all.ass").write_text(as_ass(all_cues, plan, cut, forms, begin), encoding="utf-8")
        done = subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-xerror", "-y", "-i", str(film.absolute()), "-vf", "ass=all.ass", "-c:v", "libx264", "-preset", "veryfast",
                               "-crf", "18", "-pix_fmt", "yuv420p", "-c:a", "copy", str(part.absolute())], cwd=folder)
    if done.returncode:
        raise Wrong(f"ffmpeg failed, and {part} is no film")
    part.rename(out)


def a_pause(text):
    name, _, numbers = text.partition("=")
    return name, [float(number) for number in numbers.split(",")]


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--plan", type=Path, default=ROOT / "docs/DEMO.md")
    parser.add_argument("--readme", type=Path, default=ROOT / "README.md")
    commands = parser.add_subparsers(dest="command", required=True)
    command = commands.add_parser("make")
    command.add_argument("out", type=Path)
    command.add_argument("--with", dest="on", action="append", default=[], choices=SWITCHES)
    command.add_argument("--lost", nargs=2, type=int, default=(), metavar=("N", "M"))
    command.add_argument("--not-ended", action="store_true")
    command.add_argument("--pause", action="append", default=[], type=a_pause, metavar="NAME=AT,LONG")
    for name in ("check", "burn"):
        command = commands.add_parser(name)
        command.add_argument("cut", choices=CUTS)
        command.add_argument("srt", type=Path)
    command.add_argument("film", type=Path)
    command.add_argument("out", type=Path)
    command.add_argument("--from", dest="begin", type=float, default=0.0)
    given = parser.parse_args(arguments)
    try:
        plan = given.plan.read_text(encoding="utf-8")
        if given.command == "make":
            forms = forms_from({"on": given.on, "lost": given.lost, "not_ended": given.not_ended, "pauses": given.pause})
            return 0 if make(plan, given.readme.read_text(encoding="utf-8"), given.out, forms) else 1
        forms = forms_from(json.loads((given.srt.parent / "forms.json").read_text(encoding="utf-8")))
        all_cues = from_srt(given.srt.read_text(encoding="utf-8"))
        if not checked(plan, given.cut, all_cues, forms):
            return 1
        if given.command == "burn":
            burn(plan, given.cut, all_cues, forms, given.film, given.out, given.begin)
        return 0
    except (Wrong, OSError, ValueError, KeyError, TypeError) as error:
        print(f"subtitles.py: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
