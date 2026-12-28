#!/usr/bin/env python3
"""Draws the README's pictures again, in the look of the film and the website:

    python3 docs/pictures/draw.py            writes the SVG files beside this script
    python3 docs/pictures/draw.py --check    says which stored file is not what it would write, and changes nothing

It needs only Python. The letters come from letters.json (letters.py writes it, and says why they are outlines). The
numbers of the update's picture are counted here from the ledger of that run, never typed in.

One look: above the ground line is what people see, below it what runs. Colour says whose a thing is, shape says what
it is: a rounded square is an app's machine, a cylinder a database, an outline alone a snapshot. Red is what was
stopped: a try that did not pass, a kill, a refused request. The colours are those of site/src/tokens.json."""
import json
import math
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent

SKY, ON_SKY, ON_SKY_QUIET = "#dce8ee", "#1b2340", "#4a5573"
EARTH, EARTH_2, EARTH_3, ON_EARTH, ON_EARTH_QUIET = "#1e2140", "#2a2e55", "#383d6b", "#eceffa", "#b3b9da"
WHOSE = {"mira": "#f2b134", "iona": "#f08aa6", "cai": "#a394f2", "elia": "#5cc8a8", "everyone": "#f4f7f8", "database": "#6fb1f7"}
LEAVES = ("#cfe6b0", "#bcdc9b", "#dcedc4")
PAGE, PAGE_LINE, PAGE_HEAD = "#ffffff", "#c9d2d6", "#235b45"

# letters.py sets this to a set, and then every text that a picture asks for is noted instead of drawn.
WANTED = None


def n(value):
    """A number as an SVG wants it: one decimal at most."""
    text = f"{value:.1f}"
    return text[:-2] if text.endswith(".0") else text


class Sheet:
    """One picture: what is drawn so far, the letters it uses, and its words for somebody who can't see it."""

    def __init__(self, width, height, title, says):
        self.width, self.height, self.title, self.says = width, height, title, says
        self.parts, self.glyphs = [], {}
        self.stored = json.loads((HERE / "letters.json").read_text(encoding="utf-8")) if (HERE / "letters.json").is_file() else {"glyphs": {}, "texts": {}}

    def add(self, *parts):
        self.parts.extend(parts)

    def words(self, x, y, text, size, font="w7", fill=ON_SKY, anchor="start", tight=0.0):
        """A line of text as outlines, with its baseline at y. Returns its width."""
        entry = self.stored["texts"].get(f"{font}|{text}")
        if WANTED is not None:
            WANTED.add((font, text))
            entry = entry or {"width": 520 * len(text), "letters": []}
        elif entry is None:
            sys.exit(f"letters.json has no {text!r} in {font}: run letters.py (its first lines say how)")
        scale = size / 1000
        letters = entry["letters"]
        width = (entry["width"] + tight * 1000 * max(0, len(letters) - 1)) * scale
        left = x - (width if anchor == "end" else width / 2 if anchor == "middle" else 0)
        uses = []
        for place, (glyph, at) in enumerate(letters):
            self.glyphs[glyph] = self.stored["glyphs"][glyph]
            uses.append(f'<use href="#{glyph}" x="{n(at + place * tight * 1000)}"/>')
        self.add(f'<g transform="translate({n(left)} {n(y)}) scale({scale:.4f} -{scale:.4f})" fill="{fill}">{"".join(uses)}</g>')
        return width

    def counted(self, x, y, pieces, size, font="w5", fill=ON_SKY):
        """A line in which a number is counted from a file: it is drawn digit by digit, so any number has its letters."""
        for piece in pieces:
            for part in str(piece) if isinstance(piece, int) else [piece]:
                x += self.words(x, y, part, size, font=font, fill=fill)
            if WANTED is not None and isinstance(piece, int):
                WANTED.update((font, digit) for digit in "0123456789")
        return x

    def svg(self):
        defs = "".join(f'<path id="{name}" d="{d}"/>' for name, d in sorted(self.glyphs.items()))
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width} {self.height}" width="{self.width}" height="{self.height}" '
            f'role="img" aria-labelledby="title says">\n<title id="title">{self.title}</title>\n<desc id="says">{self.says}</desc>\n'
            f'<defs><clipPath id="card"><rect width="{self.width}" height="{self.height}" rx="22"/></clipPath>{defs}</defs>\n'
            f'<g clip-path="url(#card)">\n' + "\n".join(self.parts) + "\n</g>\n</svg>\n"
        )


# Wood: a line that is wide at its beginning and narrow at its end, as in the film (demo/film/assets/world.js).


def curve(line, steps=48):
    """Points along "x0 y0 C x1 y1 x2 y2 x3 y3", evenly spaced along its length."""
    (x0, y0), (x1, y1), (x2, y2), (x3, y3) = line
    fine = []
    for i in range(401):
        t, u = i / 400, 1 - i / 400
        fine.append((u**3 * x0 + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t**3 * x3, u**3 * y0 + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t**3 * y3))
    run = [0.0]
    for a, b in zip(fine, fine[1:]):
        run.append(run[-1] + math.hypot(b[0] - a[0], b[1] - a[1]))
    points, at = [], 0
    for i in range(steps + 1):
        want = run[-1] * i / steps
        while at < 400 and run[at + 1] < want:
            at += 1
        points.append(fine[at])
    return points


def wood(line, wide, narrow, fill):
    points = curve(line)
    left, right = [], []
    for i, (x, y) in enumerate(points):
        (ax, ay), (bx, by) = points[max(0, i - 1)], points[min(len(points) - 1, i + 1)]
        length = math.hypot(bx - ax, by - ay) or 1
        nx, ny = -(by - ay) / length, (bx - ax) / length
        half = (wide + (narrow - wide) * i / (len(points) - 1)) / 2
        left.append(f"{n(x + nx * half)} {n(y + ny * half)}")
        right.append(f"{n(x - nx * half)} {n(y - ny * half)}")
    return f'<path d="M{"L".join(left)}L{"L".join(reversed(right))}Z" fill="{fill}"/>'


class Chance:
    """The film's own row of numbers, from a fixed beginning: the same leaves in every drawing."""

    def __init__(self, seed=20261228):
        self.seed = seed

    def next(self):
        self.seed = (self.seed * 1664525 + 1013904223) % 4294967296
        return self.seed / 4294967296


def leaves(line, whose, chance, size):
    points = curve(line, 200)
    count = 9 if whose == "everyone" else 11
    out = []
    for i in range(count):
        at = min(199, int(200 * (0.3 + 0.7 * (i + chance.next() * 0.6) / count)))
        (x, y), (bx, by) = points[at], points[at + 1]
        turn = math.degrees(math.atan2(by - y, bx - x)) + (1 if i % 2 else -1) * (48 + chance.next() * 30)
        s = size * (15 + chance.next() * 9) / 15
        fill = LEAVES[i % 3] if whose == "everyone" else WHOSE[whose]
        out.append(
            f'<path d="M0 0C{n(s * 0.5)} {n(-s * 0.7)} {n(s * 1.5)} {n(-s * 0.7)} {n(s * 2.1)} 0C{n(s * 1.5)} {n(s * 0.7)} {n(s * 0.5)} {n(s * 0.7)} 0 0Z" '
            f'transform="translate({n(x)} {n(y)}) rotate({n(turn)})" fill="{fill}" stroke="{ON_SKY}" stroke-width="1.6"/>'
        )
    return out


def moved(numbers, move):
    """The film's line (eight numbers of its 1920 by 1080 picture) in this picture's place."""
    return [move(numbers[i], numbers[i + 1]) for i in range(0, 8, 2)]


# Things that every picture shares.


def machine(sheet, x, y, size, whose, name, edge=None):
    """An app's machine: a rounded square in the colour of whose it is, with a page in it. The page is a drawing."""
    pad = size * 0.07
    inner = size - 2 * pad
    high = size * 0.62
    parts = [f'<rect x="{n(x)}" y="{n(y)}" width="{n(size)}" height="{n(size)}" rx="{n(size * 0.16)}" fill="{WHOSE[whose]}"' + (f' stroke="{edge}" stroke-width="3"' if edge else "") + "/>"]
    parts.append(f'<rect x="{n(x + pad)}" y="{n(y + pad)}" width="{n(inner)}" height="{n(high)}" rx="{n(size * 0.1)}" fill="{PAGE}"/>')
    bar = lambda bx, by, w, h, fill: f'<rect x="{n(x + pad + inner * bx)}" y="{n(y + pad + high * by)}" width="{n(inner * w)}" height="{n(high * h)}" rx="{n(high * h / 2)}" fill="{fill}"/>'
    parts += [bar(0.08, 0.12, 0.09, 0.13, PAGE_HEAD), bar(0.21, 0.14, 0.3, 0.09, PAGE_LINE), bar(0.08, 0.38, 0.6, 0.11, ON_SKY)]
    if whose != "everyone":
        # what the wish added to this person's app
        parts += [bar(0.08, 0.6, 0.5, 0.24, WHOSE[whose]), bar(0.63, 0.66, 0.26, 0.09, PAGE_LINE)]
    else:
        parts += [bar(0.08, 0.6, 0.78, 0.09, PAGE_LINE), bar(0.08, 0.77, 0.5, 0.09, PAGE_LINE)]
    sheet.add(*parts)
    sheet.words(x + size / 2, y + pad + high + (size - pad - high) / 2 + size * 0.045, name, size * 0.125, fill=ON_SKY, anchor="middle")


def database(sheet, cx, top, rx, high, name=None, fill=None, edge=EARTH, size=18):
    ry = rx / 6
    fill = fill or WHOSE["database"]
    sheet.add(
        f'<path d="M{n(cx - rx)} {n(top)}V{n(top + high)}A{n(rx)} {n(ry)} 0 0 0 {n(cx + rx)} {n(top + high)}V{n(top)}Z" fill="{fill}"/>',
        f'<ellipse cx="{n(cx)}" cy="{n(top)}" rx="{n(rx)}" ry="{n(ry)}" fill="{fill}" stroke="{edge}" stroke-width="3"/>',
    )
    if name:
        sheet.words(cx, top + ry + (high - ry) / 2 + size * 0.5, name, size, fill=ON_SKY, anchor="middle")


def strip(sheet, cx, top, whose, lines, turn, width=200, size=19):
    """A wish, as its person wrote it, on a strip of paper."""
    high = 20 + len(lines) * size * 1.14
    sheet.add(
        f'<g transform="rotate({turn} {n(cx)} {n(top)})">',
        f'<rect x="{n(cx - width / 2)}" y="{n(top + 4)}" width="{width}" height="{n(high)}" rx="3" fill="{ON_SKY}" fill-opacity="0.16"/>',
        f'<rect x="{n(cx - width / 2)}" y="{n(top)}" width="{width}" height="{n(high)}" rx="3" fill="{WHOSE[whose]}"/>',
    )
    for row, line in enumerate(lines):
        sheet.words(cx - width / 2 + 13, top + 9 + (row + 0.8) * size * 1.14, line, size, font="s4", fill=ON_SKY)
    sheet.add("</g>")


def view(sheet, right, y, name, ink, above):
    """Which of the two views this is, as the film says it in every shot: a line above its name, or one below."""
    wide = sheet.words(right, y, name, 18, fill=ink, anchor="end")
    sheet.add(f'<path d="M{n(right - wide - 34)} {n(y - (11 if above else 0))}h24" stroke="{ink}" stroke-width="3.5"/>')


# The top picture: the tree on its ground line, and under it the machines as its roots.

TREE = (
    # the film's opening (demo/film/compositions/hook.html): a branch, how wide it begins and ends, whose it is
    ((956, 300, 900, 120, 520, 78, 288, 170), (22, 7), "elia"),
    ((958, 380, 930, 230, 830, 176, 728, 176), (22, 7), "mira"),
    ((962, 380, 990, 230, 1090, 176, 1192, 176), (22, 7), "cai"),
    ((964, 300, 1010, 150, 1200, 84, 1372, 112), (22, 5), "everyone"),
    ((960, 240, 950, 170, 900, 96, 820, 60), (22, 5), "everyone"),
    ((960, 220, 968, 150, 1010, 80, 1080, 40), (22, 5), "everyone"),
)
# The trunk and its root stand straight on the ground line here (the film's lean a little there), so that they meet.
TRUNK = (960, 940, 960, 700, 968, 420, 960, 150)
ROOTS = (
    ((944, 20, 900, 130, 430, 30, 288, 124), (16, 7), "elia"),
    ((950, 30, 930, 100, 770, 56, 728, 124), (16, 7), "mira"),
    ((970, 30, 990, 100, 1150, 56, 1192, 124), (16, 7), "cai"),
    ((960, 0, 960, 44, 964, 86, 960, 126), (64, 24), "everyone"),
)
THIN = (
    ((288, 330, 296, 440, 780, 350, 944, 438), (9, 5), "elia"),
    ((728, 330, 734, 396, 910, 376, 952, 438), (9, 5), "mira"),
    ((1192, 330, 1186, 396, 1010, 376, 968, 438), (9, 5), "cai"),
    ((960, 330, 958, 366, 962, 402, 960, 438), (14, 9), "everyone"),
)
WISHES = (
    ("elia", 288, ("At the top of my home", "page, tell me how many", "of my tasks I have", "handed in."), -2.2),
    ("mira", 728, ("Show me who has", "missed two deadlines", "in a row."), 1.6),
    ("cai", 1192, ("Show me one page", "with everything for", "this week."), -1.4),
)
PEOPLE = (("elia", 288, "Élia’s version"), ("mira", 728, "Mira’s version"), ("everyone", 960, "the app for all"), ("cai", 1192, "Cai’s version"))


def wishtree():
    width, height, ground = 1200, 740, 340
    sheet = Sheet(
        width,
        height,
        "Wishtree: the tree above the ground line, and the machines below it",
        "A drawing. Above the ground line, what people see: a tree whose trunk is the app that everybody has. Three branches carry a "
        "wish each, on a strip of paper: “At the top of my home page, tell me how many of my tasks I have handed in.”, “Show me "
        "who has missed two deadlines in a row.” and “Show me one page with everything for this week.” Below the ground line, what "
        "runs behind it: our server, which sends each person to their own version; a virtual machine for Élia’s version, for "
        "Mira’s, for Cai’s and for the app for all, each at the tip of a root; the doorman, the one door to the data; and the database.",
    )
    # The film's tree has a long trunk, for the windows under it. Here the crown keeps its shape and the trunk is short.
    above = lambda x, y: (600 + (x - 960) * 0.6, 22 + (y - 40) * 0.6 if y <= 400 else 238 + (y - 400) * (ground - 238) / 540)
    top, door = ground + 78, ground + 260  # where the machines begin, and the doorman
    under = lambda x, y: (600 + (x - 960) * 0.6, ground + y * (top - ground + 3) / 124)
    low = lambda x, y: (600 + (x - 960) * 0.6, top + 124 + (y - 330) * (door - top - 124) / 108)

    sheet.add(f'<rect width="{width}" height="{ground}" fill="{SKY}"/>')
    chance = Chance()
    green, branches = [], []
    for line, (wide, narrow), whose in TREE:
        line = moved(line, above)
        green += leaves(line, whose, chance, 9.5)
        branches += [wood(line, 18, 8.4 if whose != "everyone" else 7.2, ON_SKY), wood(line, wide * 0.6, narrow * 0.6, WHOSE[whose])]
    for whose, x, lines, turn in WISHES:
        tip = above(x, 172)
        sheet.add(f'<path d="M{n(tip[0])} {n(tip[1])}V{n(tip[1] + 22)}" stroke="{ON_SKY}" stroke-width="2"/>')
    sheet.add(*green, *branches)
    trunk = moved(TRUNK, above)
    sheet.add(wood(trunk, 47, 20, ON_SKY), wood(trunk, 41, 15, WHOSE["everyone"]))
    for whose, x, lines, turn in WISHES:
        strip(sheet, above(x, 0)[0], above(x, 172)[1] + 20, whose, lines, turn)
    sheet.words(880, 150, "Wishtree", 70, tight=-0.03)
    sheet.words(882, 190, "apps that become yours", 26, font="w5", fill=ON_SKY_QUIET)
    view(sheet, 1160, ground - 22, "what you see", ON_SKY, above=True)

    sheet.add(f'<rect y="{ground}" width="{width}" height="{height - ground}" fill="{EARTH}"/>')
    for line, (wide, narrow), whose in ROOTS:
        sheet.add(wood(moved(line, under), 41 if whose == "everyone" else wide * 0.55, narrow * 0.55, WHOSE[whose]))
    for line, (wide, narrow), whose in THIN:
        sheet.add(wood(moved(line, low), wide * 0.6, narrow * 0.6, WHOSE[whose]))
    for whose, x, name in PEOPLE:
        machine(sheet, above(x, 0)[0] - 62, top, 124, whose, name)
    # our server lies right under the ground line, and the trunk goes through it
    sheet.add(
        f'<path d="M0 {ground}H576.5V{ground + 44}H0ZM623.5 {ground}H{width}V{ground + 44}H623.5Z" fill="{EARTH_2}"/>',
        f'<path d="M0 {ground}H576.5V{ground + 6}H0ZM623.5 {ground}H{width}V{ground + 6}H623.5Z" fill="{EARTH_3}"/>',
    )
    sheet.words(40, ground + 32, "our server", 20, fill=ON_EARTH)
    sheet.words(1160, ground + 31, "sends each person to their own version", 17, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    # the doorman, and the one door in it
    sheet.add(
        f'<rect x="80" y="{door}" width="1040" height="34" rx="8" fill="{EARTH_3}"/>',
        f'<rect x="578" y="{door - 3}" width="44" height="40" fill="{EARTH}"/>',
        f'<path d="M578 {door}V{door + 34}M622 {door}V{door + 34}" stroke="{ON_EARTH}" stroke-width="3"/>',
        wood([(600, door), (598, door + 20), (602, door + 40), (600, door + 62)], 12, 10, WHOSE["database"]),
    )
    sheet.words(100, door + 24, "the doorman", 19, fill=ON_EARTH)
    sheet.words(1100, door + 23, "one door to the data", 17, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    database(sheet, 600, door + 68, 96, 46, "the database")
    # a save on its way down each root
    for (line, _, _), share in zip(THIN, (0.55, 0.4, 0.62, 0.5)):
        x, y = curve(moved(line, low), 100)[int(share * 100)]
        sheet.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="5.5" fill="{ON_EARTH}" stroke="{EARTH}" stroke-width="2.5"/>')
    sheet.words(880, top + 54, "Behind it", 46, fill=ON_EARTH, tight=-0.025)
    sheet.words(882, top + 86, "the same second, opened up", 20, font="w5", fill=ON_EARTH_QUIET)
    return sheet


# The update: what happens behind the app when it gets a new release, with the numbers of one run.

RUN = "evidence/golden-2/results/golden-2-2026-12-25-072530"
AUTHORS = {"teacher-1": "mira", "parent-1": "iona", "parent-2": "cai", "pupil-3": "elia"}
# How each wish ended in that run: whose, the name in the run's files, the tries that did not pass, whether it came
# along, and the words. The test compares this with the run's own row of the update.
ENDS = (
    ("elia", "handed-in", 0, True, "Élia’s", "came along: merged, and nobody asked the AI"),
    ("mira", "missed-deadlines", 1, True, "Mira’s", "written again by the AI, and the owner said yes"),
    ("iona", "put-away", 0, True, "Iona’s", "written again by the AI, and the owner said yes"),
    ("cai", "this-week", 3, False, "Cai’s", "he keeps his old version, tested with the new data"),
)
WORLDS = (("old", "everyone"), ("old again", "everyone"), ("old + wish", "mira"), ("new", "everyone"), ("new + wish", "mira"))
FAILED = "#ff7a66"


def machines_of(root):
    """Every machine in the ledger of the run, in its order: what it is, whose, and whether it still ran at the end."""
    import sqlite3

    # never written to: the ledger is evidence
    ledger = sqlite3.connect(f"file:{root / (RUN + '.ledger')}?mode=ro&immutable=1", uri=True)
    try:
        authors = {name: json.loads(rest)["author"] for name, rest in ledger.execute("select id, rest from versions")}
        found = []
        for state, rest in ledger.execute("select state, rest from machines order by place"):
            purpose = json.loads(rest)["purpose"]
            if purpose == "database":
                found.append(("database", "database", state == "running"))
            elif "workspace" in purpose:
                found.append(("workspace", None, state == "running"))
            else:
                version = purpose["app"].get("version")
                found.append(("app", AUTHORS[authors[version]] if version else "everyone", state == "running"))
        return found
    finally:
        ledger.close()


def tick(x, y, passed):
    if passed:
        return f'<path d="M{n(x)} {n(y + 1)}l5 5.5 9-12" fill="none" stroke="{ON_EARTH}" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"/>'
    return f'<path d="M{n(x + 1)} {n(y - 6)}l12 12m0-12l-12 12" fill="none" stroke="{FAILED}" stroke-width="3.2" stroke-linecap="round"/>'


def heading(sheet, x, y, number, name):
    sheet.add(f'<circle cx="{n(x + 13)}" cy="{n(y - 8)}" r="14" fill="{ON_EARTH}"/>')
    sheet.words(x + 13, y - 2, str(number), 17, fill=EARTH, anchor="middle")
    sheet.words(x + 38, y, name, 23, fill=ON_EARTH)


def grounds(sheet, ground):
    sheet.add(
        f'<rect width="{sheet.width}" height="{ground}" fill="{SKY}"/>',
        f'<rect y="{ground}" width="{sheet.width}" height="{sheet.height - ground}" fill="{EARTH}"/>',
        f'<rect y="{ground}" width="{sheet.width}" height="6" fill="{EARTH_3}"/>',
    )


def small_app(sheet, x, y, size, whose):
    sheet.add(
        f'<rect x="{n(x)}" y="{n(y)}" width="{size}" height="{size}" rx="{n(size * 0.2)}" fill="{WHOSE[whose]}"/>',
        f'<rect x="{n(x + size * 0.14)}" y="{n(y + size * 0.14)}" width="{n(size * 0.72)}" height="{n(size * 0.5)}" rx="{n(size * 0.1)}" fill="{PAGE}"/>',
        f'<rect x="{n(x + size * 0.24)}" y="{n(y + size * 0.3)}" width="{n(size * 0.4)}" height="{n(size * 0.1)}" rx="2" fill="{ON_SKY}"/>',
    )


def update(root=None):
    root = root or HERE.parents[1]
    found = machines_of(root)
    made, running = len(found), sum(1 for *_, runs in found if runs)
    width, height, ground = 1200, 780, 96
    sheet = Sheet(
        width,
        height,
        "An update, behind the app: snapshot, five worlds, each wish's end, the switch",
        "A drawing of what runs when the app gets a new release, with the numbers of one update run on virtax, 25 December 2026, in "
        "which all people were test programs. 1, Snapshot: virtax takes a snapshot of the running database, with its disk and memory, "
        "and saves wait for that moment. 2, Five worlds, each a fork of the snapshot, and the same clicks are played in each: the old "
        "app, the old app again, the old app with the wish, the new app, and the new app with the wish. What differs between the "
        "first two is noise. 3, Each wish gets its end: Élia’s came along, merged, and nobody asked the AI. Mira’s failed once, was "
        "written again by the AI, and the owner said yes. Iona’s was written again by the AI, and the owner said yes. Cai’s failed "
        "three times, and he keeps his old version, tested with the new data. 4, The switch: everybody moves at one moment, or "
        f"nobody. Killed before the mark, it goes back to release 1; killed after it, forward to release 2: both kills were made in other runs. Below, every machine of "
        f"this run as one mark: {made} were made, {made - running} removed again, and {running} still ran at the end.",
    )
    grounds(sheet, ground)
    sheet.words(40, 52, "Release 2", 38, tight=-0.025)
    sheet.words(42, 80, "the app itself changes, and every wish should come along", 19, font="w5", fill=ON_SKY_QUIET)
    view(sheet, 1160, 46, "behind it", ON_SKY, above=False)
    sheet.words(1160, 78, "a drawing · one update run on virtax, 25 December 2026 · all people are test programs", 15.5, font="w5", fill=ON_SKY_QUIET, anchor="end")

    # 1: the snapshot
    heading(sheet, 40, 150, 1, "Snapshot")
    database(sheet, 118, 208, 60, 54, size=16)
    blue = WHOSE["database"]
    sheet.add(
        f'<path d="M212 208V262A60 10 0 0 0 332 262V208" fill="none" stroke="{blue}" stroke-width="3" stroke-dasharray="7 6"/>',
        f'<ellipse cx="272" cy="208" rx="60" ry="10" fill="none" stroke="{blue}" stroke-width="3" stroke-dasharray="7 6"/>',
        f'<path d="M184 236h20m-7-6l7 6-7 6" fill="none" stroke="{ON_EARTH_QUIET}" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>',
    )
    sheet.words(118, 300, "the running database", 16, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(272, 300, "its snapshot:", 16, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(272, 320, "disk and memory", 16, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(118, 320, "saves wait a moment", 16, font="w5", fill=ON_EARTH_QUIET, anchor="middle")

    # 2: five worlds, each a fork of it
    heading(sheet, 400, 150, 2, "Five worlds, each a fork of the snapshot")
    for place, (name, whose) in enumerate(WORLDS):
        cx = 480 + place * 148
        sheet.add(wood([(334, 234), (374, 216 - place * 11), (cx - 78, 210 - place * 11), (cx - 30, 223)], 6, 3, blue))
    for place, (name, whose) in enumerate(WORLDS):
        cx = 480 + place * 148
        database(sheet, cx - 30, 232, 24, 30)
        small_app(sheet, cx + 2, 220, 50, whose)
        sheet.words(cx, 302, name, 18, fill=ON_EARTH, anchor="middle")
    bracket = lambda a, b: f'<path d="M{a} 314v8H{b}v-8" fill="none" stroke="{ON_EARTH_QUIET}" stroke-width="2" stroke-linejoin="round"/>'
    sheet.add(bracket(436, 672), bracket(880, 1116))
    sheet.words(554, 346, "the same app twice: what differs is noise", 15.5, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(998, 346, "what differs only here is the wish’s doing", 15.5, font="w5", fill=ON_EARTH_QUIET, anchor="middle")

    # 3: how each wish ended
    heading(sheet, 40, 418, 3, "Each wish gets its end")
    for row, (whose, _, failed, came, name, words) in enumerate(ENDS):
        y = 468 + row * 40
        sheet.add(f'<rect x="44" y="{y - 17}" width="22" height="22" rx="5.5" fill="{WHOSE[whose]}"/>')
        sheet.words(80, y, name, 18, fill=ON_EARTH)
        marks = [False] * failed + ([True] if came else [])
        sheet.add(*(tick(150 + place * 25, y - 6, passed) for place, passed in enumerate(marks)))
        sheet.words(232, y, words, 17, font="w5", fill=ON_EARTH)

    # 4: the switch, and its mark
    heading(sheet, 700, 418, 4, "The switch")
    sheet.words(738, 444, "everybody moves at one moment, or nobody", 16, font="w5", fill=ON_EARTH_QUIET)
    sheet.add(
        f'<path d="M712 536H1148" stroke="{EARTH_3}" stroke-width="10" stroke-linecap="round"/>',
        f'<path d="M930 506V566" stroke="{ON_EARTH}" stroke-width="4.5" stroke-linecap="round"/>',
        f'<path d="M902 524C880 478 760 478 738 522m-1-13l1 13 12-4" fill="none" stroke="{ON_EARTH}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>',
        f'<path d="M958 548C980 594 1100 594 1122 550m1 13l-1-13-12 4" fill="none" stroke="{ON_EARTH}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>',
        f'<circle cx="902" cy="536" r="11" fill="{FAILED}"/><path d="M897 531l10 10m0-10l-10 10" stroke="{EARTH}" stroke-width="2.6" stroke-linecap="round"/>',
        f'<circle cx="958" cy="536" r="11" fill="{FAILED}"/><path d="M953 531l10 10m0-10l-10 10" stroke="{EARTH}" stroke-width="2.6" stroke-linecap="round"/>',
    )
    sheet.words(930, 496, "the mark", 16, fill=ON_EARTH, anchor="middle")
    sheet.words(820, 474, "killed before it: back", 15.5, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(1040, 612, "killed after it: forward", 15.5, font="w5", fill=ON_EARTH_QUIET, anchor="middle")
    sheet.words(1148, 474, "the two kills: in other runs", 15.5, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    sheet.words(712, 566, "release 1", 15, fill=ON_EARTH)
    sheet.words(1148, 520, "release 2", 15, fill=ON_EARTH, anchor="end")

    # every machine of the run, in the ledger's order
    sheet.words(40, 668, "Every machine of this run", 19, fill=ON_EARTH)
    sheet.counted(292, 668, (made, " made · ", made - running, " removed again · ", running, " still running"), 17, fill=ON_EARTH_QUIET)
    legend = 1160
    for name, kind in (("workspace", "workspace"), ("database", "database"), ("app", "app")):
        legend -= sheet.words(legend, 668, name, 15, font="w5", fill=ON_EARTH_QUIET, anchor="end") + 8
        sheet.add(mark(legend - 8, 662, kind, ON_EARTH_QUIET, True))
        legend -= 30
    per_row = 56
    for place, (kind, whose, runs) in enumerate(found):
        x = 49 + (place % per_row) * 20
        y = 698 + (place // per_row) * 25
        sheet.add(mark(x, y, kind, WHOSE[whose] if whose else ON_EARTH_QUIET, runs))
    return sheet


def mark(x, y, kind, colour, runs):
    """One machine of the band: a square is an app, a circle a database, a diamond a workspace. Full: it still runs."""
    look = f'fill="{colour}" stroke="{colour}"' if runs else f'fill="none" stroke="{colour}" stroke-opacity="0.8"'
    look += ' stroke-width="2"'
    if kind == "database":
        return f'<circle cx="{n(x)}" cy="{n(y)}" r="6" {look}/>'
    if kind == "app":
        return f'<rect x="{n(x - 6)}" y="{n(y - 6)}" width="12" height="12" rx="3.4" {look}/>'
    return f'<path d="M{n(x)} {n(y - 7)}l7 7-7 7-7-7Z" {look}/>'


# One request: who is calling, and what a hostile version gets.


def request():
    width, height, ground = 1200, 700, 150
    sheet = Sheet(
        width,
        height,
        "Who is calling? One request for data, and one from a hostile version",
        "A drawing. Above the ground line, Mira’s browser. At the ground line our server, which knows who is signed in and signs a "
        "short pass for each page. Below it the machine of Mira’s version: AI-written code that nobody reviews, with no key, no "
        "internet and no database connection. Each data request goes to the doorman, which asks virtax which machine is calling and "
        "passes that on. Our server checks the pass against that machine, and it alone talks to the database, which holds each "
        "person’s rows. Mira’s rows, asked for with her pass, come through. The same machine asks for Iona’s rows, and our server "
        "refuses. On virtax, a hostile version asked in six ways and got nothing: "
        "51 of 51 checks, in each of two runs on 24 December 2026.",
    )
    sheet.add(
        f'<rect width="{width}" height="{ground}" fill="{SKY}"/>',
        f'<rect x="356" y="58" width="128" height="120" rx="11" fill="{PAGE}" stroke="{ON_SKY}" stroke-width="3"/>',
        f'<path d="M356 80h128" stroke="{ON_SKY}" stroke-width="3"/><path d="M359 69a8 8 0 0 1 8-8h106a8 8 0 0 1 8 8v9.5h-122Z" fill="{WHOSE["mira"]}"/>',
        f'<rect x="370" y="92" width="14" height="14" rx="4" fill="{PAGE_HEAD}"/><rect x="390" y="95" width="44" height="8" rx="4" fill="{PAGE_LINE}"/>',
        f'<rect x="370" y="116" width="78" height="10" rx="5" fill="{ON_SKY}"/><rect x="370" y="134" width="60" height="9" rx="4.5" fill="{WHOSE["mira"]}"/>',
        f'<rect y="{ground}" width="{width}" height="{height - ground}" fill="{EARTH}"/>',
        f'<path d="M0 {ground}H{width}V{ground + 44}H0Z" fill="{EARTH_2}"/>',
        f'<rect y="{ground}" width="{width}" height="6" fill="{EARTH_3}"/>',
    )
    sheet.words(40, 66, "Who is calling?", 38, tight=-0.025)
    sheet.words(42, 96, "every data request is checked,", 19, font="w5", fill=ON_SKY_QUIET)
    sheet.words(42, 120, "outside the machine that sends it", 19, font="w5", fill=ON_SKY_QUIET)
    sheet.words(420, 44, "Mira’s browser", 16, anchor="middle")
    view(sheet, 1160, 46, "behind it", ON_SKY, above=False)
    sheet.words(1160, 78, "a drawing · on virtax, 24 December 2026:", 15.5, font="w5", fill=ON_SKY_QUIET, anchor="end")
    sheet.words(1160, 98, "a hostile version asked in six ways and got nothing,", 15.5, font="w5", fill=ON_SKY_QUIET, anchor="end")
    sheet.words(1160, 118, "51 of 51 checks, in each of two runs", 15.5, font="w5", fill=ON_SKY_QUIET, anchor="end")
    sheet.words(40, ground + 32, "our server", 20, fill=ON_EARTH)
    sheet.words(1160, ground + 31, "knows who is signed in, and signs a short pass for each page", 17, font="w5", fill=ON_EARTH_QUIET, anchor="end")

    amber = WHOSE["mira"]
    top, door = 262, 480
    band = door + 62  # our server again: it is the one that decides, and the only one that talks to the database
    sheet.add(wood([(420, ground + 44), (416, ground + 70), (424, top - 30), (420, top + 4)], 10, 6, amber))
    # the pass that goes with the page
    sheet.add(f'<rect x="440" y="{ground + 58}" width="62" height="26" rx="13" fill="{EARTH}" stroke="{amber}" stroke-width="2.4"/>')
    sheet.words(471, ground + 76, "pass", 15, fill=amber, anchor="middle")
    machine(sheet, 358, top, 124, "mira", "Mira’s version")
    sheet.words(520, top + 44, "AI-written code, and nobody reviews it", 19, fill=ON_EARTH)
    sheet.words(520, top + 72, "no key, no internet, no database connection", 17, font="w5", fill=ON_EARTH_QUIET)
    sheet.words(520, top + 98, "so every version counts as hostile", 17, font="w5", fill=ON_EARTH_QUIET)

    # the doorman, the one door in it, and virtax, which it asks
    sheet.add(
        f'<rect x="80" y="{door}" width="800" height="34" rx="8" fill="{EARTH_3}"/>',
        f'<rect x="398" y="{door - 3}" width="52" height="40" fill="{EARTH}"/>',
        f'<path d="M398 {door}V{door + 34}M450 {door}V{door + 34}" stroke="{ON_EARTH}" stroke-width="3"/>',
        f'<path d="M880 {door + 17}H930" stroke="{ON_EARTH_QUIET}" stroke-width="2.4" stroke-dasharray="5 6"/>',
        f'<rect x="930" y="{door - 6}" width="190" height="46" rx="14" fill="none" stroke="{ON_EARTH_QUIET}" stroke-width="2.4"/>',
    )
    sheet.words(100, door + 24, "the doorman", 19, fill=ON_EARTH)
    sheet.words(862, door + 23, "asks virtax which machine is calling, and passes that on", 16, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    sheet.words(1025, door + 24, "virtax", 20, fill=ON_EARTH, anchor="middle")
    # our server checks the pass against that machine, and refuses the rows of others
    sheet.add(f'<rect x="80" y="{band}" width="1040" height="34" rx="8" fill="{EARTH_2}"/>')
    sheet.words(100, band + 24, "our server", 19, fill=ON_EARTH)
    sheet.words(1100, band + 23, "checks the pass against that machine, and refuses the rows of others", 16, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    # her own rows: through the door and our server, to the database
    way = [(404, top + 124), (398, top + 160), (420, door - 40), (416, band + 80)]
    sheet.add(wood(way, 7, 5, amber))
    x, y = curve(way, 100)[30]
    sheet.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="5.5" fill="{ON_EARTH}" stroke="{EARTH}" stroke-width="2.5"/>')
    sheet.words(376, top + 172, "Mira’s rows,", 17, fill=ON_EARTH, anchor="end")
    sheet.words(376, top + 194, "with her pass", 17, font="w5", fill=ON_EARTH_QUIET, anchor="end")
    # somebody else's rows: the doorman passes it on too, and our server refuses it
    sheet.add(
        wood([(446, top + 124), (470, top + 176), (438, door - 44), (436, door + 20)], 7, 5, FAILED),
        wood([(436, door + 20), (436, door + 40), (446, band - 12), (446, band + 17)], 5, 4, FAILED),
        f'<circle cx="446" cy="{band + 17}" r="13" fill="{FAILED}"/><path d="M440 {band + 11}l12 12m0-12l-12 12" stroke="{EARTH}" stroke-width="3" stroke-linecap="round"/>',
    )
    sheet.words(500, door - 22, "the same machine asks for Iona’s rows", 17, fill=ON_EARTH)
    sheet.words(470, band + 24, "refused", 19, fill=FAILED)
    database(sheet, 416, band + 78, 96, 46, "each person’s rows")
    return sheet

PICTURES = {"wishtree.svg": wishtree, "update.svg": update, "request.svg": request}


def texts_wanted():
    """Every text that the pictures ask for, as (font, text): for letters.py."""
    global WANTED
    WANTED = set()
    for make in PICTURES.values():
        make()
    wanted, WANTED = WANTED, None
    return wanted


def main(argv):
    check = argv[1:] == ["--check"]
    if argv[1:] and not check:
        sys.exit(__doc__)
    differ = []
    for name, make in PICTURES.items():
        made = make().svg()
        path = HERE / name
        if check:
            if not path.is_file() or path.read_text(encoding="utf-8") != made:
                differ.append(name)
        else:
            path.write_text(made, encoding="utf-8")
    if differ:
        sys.exit("not what draw.py writes now: " + ", ".join(differ))


if __name__ == "__main__":
    main(sys.argv)
