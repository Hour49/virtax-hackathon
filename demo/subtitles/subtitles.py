#!/usr/bin/env -S python3 -I
"""The subtitles of the film, from the words in docs/DEMO.md. It changes no word there.

  subtitles.py make OUT                            film.srt and film-165.srt into the new folder OUT, checked
  subtitles.py check CUT FILE.srt                  a file again, for example after somebody moved a time in it
  subtitles.py burn CUT FILE.srt FILM.mp4 OUT.mp4 [--from SECOND]
                                                   the film with them in the picture. SECOND: where FILM begins in the cut

CUT is "film" (the plan of 180 seconds) or "165". Subtitled is what stands in quotes under "Said", and nothing else. What the plan puts
on the screen itself (who clicks, where it ran) belongs to the picture. The README beside this file has the limits and their sources.

Exit code: 0 if everything is right, 1 if a check failed, 2 if nothing could be made."""
import argparse
import importlib.machinery
import importlib.util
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
FILM = 180
# How fast the words stand there in a shot that has a pause: about as fast as in the fastest shots without one.
PACE = 14.5
# The beginnings of the shots whose picture has a strip of its own in its lowest 60 lines, which nothing may cover.
STRIPS = {"film": ("0:00", "0:17", "0:31", "0:50", "1:00", "2:02"), "165": ("0:35",)}
CUTS = {"film": ("### Shots, 180 seconds", "film.srt"), "165": ("**If the recorded run can't be used: a cut of 165 seconds", "film-165.srt")}


class Wrong(Exception):
    """Nothing can be made. The text says why."""


class Shot(NamedTuple):
    start: int
    end: int
    said: str
    screen: str


class Cue(NamedTuple):
    start: float
    end: float
    text: str


def second(text):
    minutes, seconds = text.split(":")
    return int(minutes) * 60 + int(seconds)


# The plan

def shots(plan, cut):
    """The rows of the table of this cut."""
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
        shot = Shot(second(times[1]), second(times[2]), row["Said"].strip(), row.get("Picture") or row["Shot"])
        if shot.start != (found[-1].end if found else 0) or shot.end <= shot.start:
            raise Wrong(f"the shot at {times[1]} does not begin where the one before it ends")
        found.append(shot)
    return found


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

def price(words, at):
    """How bad it is to break before the word `at`: best after a mark, then before a small word that begins something new."""
    before, after = words[at - 1], words[at].lower()
    if before[-1] in ".:;?!":
        return 0
    if before[-1] == ",":
        return 1
    if after in ("and", "or", "but", "that", "which", "who", "what", "because", "while", "with", "without", "in", "of", "on", "to", "for", "from", "before", "until"):
        return 3
    return 12 if before.lower() in ("a", "an", "the", "its", "their", "his", "her", "our", "is", "was", "of", "to", "in", "by", "not") else 7


def laid_out(words):
    """(how bad, the text) on one line or on two, or None if it needs more."""
    text = " ".join(words)
    if len(text) <= LINE:
        return 0, text
    ways = []
    for at in range(1, len(words)):
        above, below = " ".join(words[:at]), " ".join(words[at:])
        if max(len(above), len(below)) <= LINE:
            ways.append((price(words, at) + abs(len(above) - len(below)) / 6, f"{above}\n{below}"))
    return min(ways, default=None)


def split(sentence):
    """A sentence as few texts, each of at most two lines."""
    words = sentence.split()
    best = [(0, 0, [])]
    for end in range(1, len(words) + 1):
        ways = []
        for start in range(end):
            shape = laid_out(words[start:end]) if best[start] else None
            if shape:
                count, bad, texts = best[start]
                ways.append((count + 1, bad + shape[0] + (4 * price(words, start) if start else 0), [*texts, shape[1]]))
        best.append(min(ways, default=None))
    if not best[-1]:
        raise Wrong(f"a word is longer than a line: {sentence}")
    return best[-1][2]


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


def cues(shot):
    """The words fill the shot. If it has a pause, they come at PACE and the pauses get what is left."""
    parts = pieces(shot.said)
    letters = sum(len(text) for kind, text in parts if kind == "said")
    begins = [(at, re.fullmatch(r"the (\w+) seconds begin", text)) for at, (kind, text) in enumerate(parts) if kind == "note"]
    if any(match for _, match in begins):  # What comes after it has these last seconds.
        [(at, match)] = begins
        words = {"four": 4, "five": 5, "six": 6, "seven": 7}
        if match[1] not in words:
            raise Wrong(f"how many seconds are that: {match[0]}")
        middle = shot.end - words[match[1]]
        quoted = [" ".join(f'"{text}"' for _, text in half) for half in (parts[:at], parts[at + 1:])]
        return cues(Shot(shot.start, middle, quoted[0], "")) + cues(Shot(middle, shot.end, quoted[1], ""))
    pauses = sum(kind == "note" for kind, _ in parts)
    length = shot.end - shot.start
    pace = max(letters / length, PACE) if pauses else letters / length
    pause = (length - letters / pace) / pauses if pauses else 0
    found, now = [], float(shot.start)
    for kind, text in parts:
        if kind == "note":
            now += pause
            continue
        own = texts(text)
        each = len(text) / pace / sum(map(len, own))
        for one in own:
            end = now + len(one) * each
            found.append(Cue(round(now, 3), round(min(end - GAP, now + LONGEST), 3), one))
            now = end
    return found


def of_cut(plan, cut):
    return [cue for shot in shots(plan, cut) for cue in cues(shot)]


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
        say = lambda what: wrong.append(f"{number}, {stamp(cue.start)}: {what}: {cue.text!r}")
        if len(lines) > LINES:
            say(f"{len(lines)} lines, at most {LINES}")
        if max(map(len, lines)) > LINE:
            say(f"a line of {max(map(len, lines))} characters, at most {LINE}")
        if not all(line.strip() for line in lines):
            say("an empty line")
        if cue.start < before - 0.0005:
            say(f"it begins before the one above it ends, at {stamp(before)}")
        if length < SHORTEST - 0.0005:
            say(f"{length:.2f} s, at least {SHORTEST:.2f}")
        elif speed(cue) > FASTEST:
            say(f"{speed(cue):.1f} characters a second, at most {FASTEST:.0f}")
        if length > LONGEST + 0.0005:
            say(f"{length:.2f} s, at most {LONGEST:.0f}")
        if cue.end > longest + 0.0005:
            say(f"it ends after {longest} s")
        before = max(before, cue.end)
    return wrong


def spoken(said):
    return " ".join(text for kind, text in pieces(said) if kind == "said")


def same_words(all_cues, plan, cut):
    """The words of the plan, each once and in their order."""
    ours = " ".join(cue.text for cue in all_cues).split()
    theirs = " ".join(spoken(shot.said) for shot in shots(plan, cut)).split()
    if ours == theirs:
        return []
    at = next((at for at, (one, other) in enumerate(zip(ours, theirs)) if one != other), min(len(ours), len(theirs)))
    return [f"other words than in the plan, from here: {' '.join(ours[at:at + 6])!r}, and the plan has {' '.join(theirs[at:at + 6])!r}"]


# The numbers

UNITS = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()
VALUES = {word: number for number, word in enumerate(UNITS, 1)} | {word: 10 * number for number, word in enumerate(TENS, 2)}
VALUES |= {f"{ten}-{unit}": VALUES[ten] + VALUES[unit] for ten in TENS for unit in UNITS[:9]}
NUMBER = rf"(?:\d+(?:\.\d+)*|\b(?:{'|'.join(sorted(VALUES, key=len, reverse=True))})\b)"
MEMORY = r"one more person added <container> MiB against <fork>.*?<fork> MiB against <machine>"
# What the film says or shows, and the words of the README with the same numbers. `<name>` is a number.
COMPARED = (
    ("<all> attack scenes", "<all> attack scenes,"),
    ("For <shown> we switch the defence off", "<shown> stopped, and we show by what"),
    ("For <not_shown> we can't show it", "<not_shown> were stopped or not tried"),
    ("<open> still works: <versions> hostile versions", "<open> still works: <versions> hostile versions"),
    ("the counts <all>, <shown>, <open> and <not_shown>", "<all> attack scenes,.*?<shown> stopped, and.*?<not_shown> were stopped or not tried.*?<open> still works"),
    ("<on> of the <all> scenes ran on virtax, <off> without it", "<all> attack scenes,.*?<on> on virtax, <off> without it"),
    ("Our target: <target> of <all> wishes survive an update. <did> did", "<did> of <all> survived. Our target was <target>"),
    ("<did> of <all>: in containers", "<did> of <all> survived"),
    ("<passed> of <all> passed, and at most <right> were right in every line", "<passed> of <all> came out, but only 2 or <right> of the <all> wishes were right in every line"),
    ("comparison stops <stopped> of <all> harmless changes", "but <stopped> of <all> harmless changes were stopped by mistake"),
    ("The <stopped> of <all>: in containers", "but <stopped> of <all> harmless changes were stopped by mistake"),
    ("Saves sent up to <late> milliseconds", "saves sent up to <late> ms after the answer"),
    ("sent up to <late> ms after the answer", "saves sent up to <late> ms after the answer"),
    ("<runs> runs so far, with <wishes> different wishes", "Passed in <runs> of <runs> runs with <wishes> sentences"),
    ("<fork> mebibytes, a container <container>, a whole machine <machine>", MEMORY),
    ("<fork> MiB with a fork, <container> with a container, <machine> with a whole machine", MEMORY),
    ("Git alone merged <merged> of our <all> wishes without a conflict. In <broken> of these <merged> a page was unavailable (<status>)",
     "git alone merged <merged> of our <all> wishes into a new release without a conflict, and in <broken> of these <merged> a page was unavailable (<status>)"),
    ("Diffy, from <year>", "Diffy (<year>)"),
    ("Diffy, <year>", "Diffy (<year>)"),
    ("in <copies> copies of the running database", "The same clicks run in <copies> worlds"),
    ("Two of the <copies> copies run the old app", "The same clicks run in <copies> worlds"),
    ("Built on virtax <version>", "with virtax <version> in a VM"),
)
# What the picture itself shows at that moment. It is no result, and the README has no such number.
SCENE = ("four people", "Three of them have their own version", "Two of the")


def pattern(words):
    """These words as a pattern. A name that is there twice has to be the same number twice."""
    seen, found = set(), []
    for part in re.split(r"(<\w+>|\.\*\?)", words):
        name = part.strip("<>") if part.startswith("<") else None
        if part == ".*?":
            found.append(part)
        elif name:
            found.append(f"(?P={name})" if name in seen else f"(?P<{name}>{NUMBER})")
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


def numbers(plan, readme):
    """[(right, line)]: each number that is said, and those on the screen that COMPARED knows, against the README."""
    readme, found = readme_as_text(readme), []
    every = [(cut, shot) for cut in CUTS for shot in shots(plan, cut)]
    covered = {}
    for ours, theirs in COMPARED:
        wanted, was_there = pattern(theirs).search(readme), False
        for cut, shot in every:
            for where, text in (("said", spoken(shot.said)), ("on the screen", shot.screen)):
                for match in pattern(ours).finditer(text):
                    was_there = True
                    covered.setdefault((cut, shot.start, where), []).append(match.span())
                    own = {name: value(word) for name, word in match.groupdict().items()}
                    there = {name: value(word) for name, word in wanted.groupdict().items() if name in own} if wanted else None
                    place = f"{cut} {shot.start // 60}:{shot.start % 60:02}, {where}"
                    if own == there:
                        found.append((True, f"{place}: {' '.join(match[0].split())}"))
                    else:
                        found.append((False, f"{place}: {match[0]!r}, and the README has {there or 'no such sentence: ' + theirs}"))
        if not was_there:
            found.append((False, f"the plan has no such words any more: {ours}"))
    for cut, shot in every:
        text = spoken(shot.said)
        known = covered.get((cut, shot.start, "said"), []) + [match.span() for one in SCENE for match in re.finditer(re.escape(one), text)]
        for match in re.finditer(NUMBER, text, re.I):
            inside = any(start <= match.start() and match.end() <= end for start, end in known)
            # "One" is mostly no number: "one school app". As a result it is compared above.
            if not inside and match[0].lower() != "one":
                found.append((False, f"{cut} {shot.start // 60}:{shot.start % 60:02}, said: nobody compares {match[0]!r} in {text[max(0, match.start() - 30):match.end() + 30]!r}"))
    return found


OPEN = re.compile(r"\b[NM] of [NM]\b")


def checked(plan, cut, all_cues):
    """Prints what is wrong with one file, and how it is as a whole."""
    wrong = shape_and_time(all_cues) + same_words(all_cues, plan, cut)
    for line in wrong:
        print(f"FAILED  {cut}: {line}")
    for cue in all_cues:
        if OPEN.search(cue.text):
            print(f"  OPEN  {cut}, {stamp(cue.start)}: the number of the run is still missing: {cue.text!r}")
    if all_cues:
        print(f"{cut}: {len(all_cues)} subtitles to {all_cues[-1].end:.1f} s, the fastest {max(map(speed, all_cues)):.1f} characters a second (at most {FASTEST:.0f}), {len(wrong)} failed")
    return not wrong


def make(plan, readme, out):
    if out.exists():
        raise Wrong(f"{out} is there already: nothing is replaced")
    both = {cut: of_cut(plan, cut) for cut in CUTS}
    out.mkdir(parents=True)
    fine = [checked(plan, cut, all_cues) for cut, all_cues in both.items()]
    for cut, all_cues in both.items():
        (out / CUTS[cut][1]).write_text(as_srt(all_cues), encoding="utf-8")
    lines = numbers(plan, readme)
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

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""


def as_ass(all_cues, plan, cut, begin=0.0):
    """For ffmpeg: white on a dark box, in the lowest 130 lines or right above the strip. `begin` is where the film starts in the cut."""
    def time(seconds):
        parts = round(seconds * 100)
        return f"{parts // 360000}:{parts // 6000 % 60:02}:{parts // 100 % 60:02}.{parts % 100:02}"
    strips = {second(one) for one in STRIPS[cut]}
    ranges = [(shot.start, shot.end) for shot in shots(plan, cut) if shot.start in strips]
    if len(ranges) != len(strips):
        raise Wrong(f"the plan has other shots than STRIPS names for {cut}")
    lines = []
    for cue in all_cues:
        if re.search(r"[{}\\]", cue.text):
            raise Wrong(f"ffmpeg would read a sign in this as a command: {cue.text!r}")
        if cue.end <= begin:
            continue
        middle = (cue.start + cue.end) / 2
        style = "above" if any(start <= middle < end for start, end in ranges) else "low"
        text = cue.text.replace("\n", "\\N")
        lines.append(f"Dialogue: 0,{time(max(0, cue.start - begin))},{time(cue.end - begin)},{style},,0,0,0,,{text}\n")
    return STYLE + "".join(lines)


def burn(plan, cut, all_cues, film, out, begin):
    if out.suffix != ".mp4" or not film.is_file():
        raise Wrong(f"it needs a film and the name of a new one that ends with .mp4: {film}, {out}")
    if out.exists():
        raise Wrong(f"{out} is there already: nothing is replaced")
    if any(OPEN.search(cue.text) for cue in all_cues):
        raise Wrong("a number of the run is still missing (\"N of M\"), so this can't go into the picture")
    size = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0", str(film)], capture_output=True, text=True)
    if size.returncode or size.stdout.strip() != "1920,1080":
        raise Wrong(f"{film} is not 1920x1080: {size.stdout.strip() or size.stderr.strip()}")
    part = out.with_suffix(".part.mp4")
    with tempfile.TemporaryDirectory(prefix="subtitles-") as folder:
        Path(folder, "all.ass").write_text(as_ass(all_cues, plan, cut, begin), encoding="utf-8")
        done = subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-xerror", "-y", "-i", str(film.absolute()), "-vf", "ass=all.ass", "-c:v", "libx264", "-preset", "veryfast",
                               "-crf", "18", "-pix_fmt", "yuv420p", "-c:a", "copy", str(part.absolute())], cwd=folder)
    if done.returncode:
        raise Wrong(f"ffmpeg failed, and {part} is no film")
    part.rename(out)


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--plan", type=Path, default=ROOT / "docs/DEMO.md")
    parser.add_argument("--readme", type=Path, default=ROOT / "README.md")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("make").add_argument("out", type=Path)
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
            return 0 if make(plan, given.readme.read_text(encoding="utf-8"), given.out) else 1
        all_cues = from_srt(given.srt.read_text(encoding="utf-8"))
        if not checked(plan, given.cut, all_cues):
            return 1
        if given.command == "burn":
            burn(plan, given.cut, all_cues, given.film, given.out, given.begin)
        return 0
    except (Wrong, OSError, UnicodeError) as error:
        print(f"subtitles.py: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
