#!/usr/bin/env python3
"""Draws the README's pictures again, in the look of the film and the website:

    python3 docs/pictures/draw.py            writes the SVG files beside this script
    python3 docs/pictures/draw.py --check    says which stored file is not what it would write, and changes nothing
    python3 docs/pictures/draw.py --social   prints the picture for links to the repository: social.mjs makes the PNG of it

It needs only Python. The letters come from letters.json (letters.py writes it, and says why they are outlines). The
tree and the two diagrams are the website's own drawings, from shapes.json (shapes.mjs writes it, with node).

One look: above the ground line is what people see, below it what runs. Colour says whose a thing is, shape says what
it is: a rounded square is an app's machine, a cylinder a database, an outline alone a snapshot. Red is what was
refused, and the test that fails without the wish. A strip of paper is a wish, as its person wrote it. The colours are those of site/src/tokens.json."""
import json
import math
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent

SKY, ON_SKY, ON_SKY_QUIET = "#dce8ee", "#1b2340", "#4a5573"
EARTH, EARTH_2, EARTH_3, ON_EARTH, ON_EARTH_QUIET = "#1e2140", "#2a2e55", "#383d6b", "#eceffa", "#b3b9da"
WHOSE = {"mira": "#f2b134", "iona": "#f08aa6", "cai": "#a394f2", "elia": "#5cc8a8", "everyone": "#f4f7f8", "database": "#6fb1f7"}
PAGE, PAGE_LINE, PAGE_HEAD = "#ffffff", "#c9d2d6", "#235b45"

# letters.py sets this to a set, and then every text that a picture asks for is noted instead of drawn.
WANTED = None


def n(value):
    """A number as an SVG wants it: one decimal at most."""
    text = f"{value:.1f}"
    return text[:-2] if text.endswith(".0") else text


class Sheet:
    """One picture: what is drawn so far, the letters it uses, and its words for somebody who can't see it."""

    def __init__(self, width, height, title, says, corner=22):
        self.width, self.height, self.title, self.says, self.corner = width, height, title, says, corner
        self.parts, self.glyphs, self.defs, self.texts = [], {}, [], []
        self.stored = json.loads((HERE / "letters.json").read_text(encoding="utf-8")) if (HERE / "letters.json").is_file() else {"glyphs": {}, "texts": {}}

    def add(self, *parts):
        self.parts.extend(parts)

    def outline(self, x, y, text, size, font="w7", fill=ON_SKY, anchor="start", tight=0.0, more=""):
        """A line of text as outlines, with its baseline at y: what to draw, and its width."""
        self.texts.append(text)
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
        return f'<g transform="translate({n(left)} {n(y)}) scale({scale:.4f} -{scale:.4f})" fill="{fill}"{more}>{"".join(uses)}</g>', width

    def words(self, x, y, text, size, font="w7", fill=ON_SKY, anchor="start", tight=0.0):
        """Draws a line of text. Returns its width."""
        drawn, width = self.outline(x, y, text, size, font, fill, anchor, tight)
        self.add(drawn)
        return width

    def svg(self):
        defs = "".join(f'<path id="{name}" d="{d}"/>' for name, d in sorted(self.glyphs.items()))
        return (
            f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width} {self.height}" width="{self.width}" height="{self.height}" '
            f'role="img" aria-labelledby="title says">\n<title id="title">{self.title}</title>\n<desc id="says">{self.says}</desc>\n'
            f'<defs><clipPath id="card"><rect width="{self.width}" height="{self.height}" rx="{self.corner}"/></clipPath>{"".join(self.defs)}{defs}</defs>\n'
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
    """Which of the two views this is, as the film says it in every shot: a line above its name, or one below.
    Returns where it begins."""
    wide = sheet.words(right, y, name, 18, fill=ink, anchor="end")
    sheet.add(f'<path d="M{n(right - wide - 34)} {n(y - (11 if above else 0))}h24" stroke="{ink}" stroke-width="3.5"/>')
    return right - wide - 34


# The website's two drawings (shapes.json, written by shapes.mjs from site/src/one-tree.js and one-diagram.js).

# The phase "Checking your wish" in the pictures. On: the list of a wish in docs/RESULTS.md has it as its second step, and the pictures
# use that list's names and numbers.
OKAY = True

TEXT = re.compile(r"<text ([^>]*)>([^<]*)</text>")
# The website sets Familjen Grotesk at many weights. letters.py knows a font "wNNN" as that weight.
WEIGHTS = {"700": "w7", "500": "w5"}


def shapes():
    return json.loads((HERE / "shapes.json").read_text(encoding="utf-8"))


def lettered(sheet, markup):
    """A drawing of the website with each of its texts as outlines: the same place, size, weight and colour."""

    def one(found):
        has = dict(re.findall(r'([\w-]+)="([^"]*)"', found.group(1)))
        other = set(has) - {"x", "y", "font-size", "font-weight", "fill", "text-anchor", "opacity"}
        if other or "&" in found.group(2):
            sys.exit(f"a text of the drawing that draw.py can't set as outlines: {found.group(0)}")
        more = f' opacity="{has["opacity"]}"' if "opacity" in has else ""
        font = WEIGHTS.get(has["font-weight"], "w" + has["font-weight"])
        return sheet.outline(float(has["x"]), float(has["y"]), found.group(2), float(has["font-size"]), font=font, fill=has["fill"], anchor=has.get("text-anchor", "start"), more=more)[0]

    made = TEXT.sub(one, markup)
    if "<text" in made:
        sys.exit("a text of the drawing is left that draw.py can't set as outlines")
    return made


# The steps, with the names of the lists "A wish" and "An update" in docs/RESULTS.md, and a few words for each.
STEPS = {
    "wish": (
        ("Ask", "Mira writes one sentence"),
        ("The test first", "it fails without the wish"),
        ("Build", "an AI writes the change"),
        ("Try", "Mira tries it, on a copy"),
        ("Keep", "only Mira’s app changes"),
    ),
    "update": (
        ("Copy", "a snapshot of the database"),
        ("Move", "the wish, on the new app"),
        ("Compare", "with the wish, and without it"),
        ("Decide", "the owner, if pages differ"),
        ("Switch", "everybody at one moment"),
    ),
}
OKAY_STEP = ("Checking your wish", "a first wall: it can be fooled")
# Mira's wish, as the README has it.
WISH = ("Show me who has", "missed two deadlines", "in a row.")
DIM = "#7880b0"
# How high the sky of the website's diagram is: the ground line of a picture is that far below the diagram's top.
SKY_OF_DIAGRAM = 168


def steps(kind, okay=False):
    """The steps of a picture in their order: (number, name, a few words)."""
    named = list(STEPS[kind])
    if okay and kind == "wish":
        named.insert(1, OKAY_STEP)
    return [(place + 1, name, words) for place, (name, words) in enumerate(named)]


def disc(sheet, x, y, number, fill, ink, edge, r=14, size=17):
    sheet.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}" fill="{fill}" stroke="{edge}" stroke-width="2.4"/>')
    sheet.words(x, y + size * 0.36, str(number), size, fill=ink, anchor="middle")


def listed(sheet, x, y, kind, lit, hue, okay=False):
    """The steps beside a diagram. Each number looks as it does on the diagram's ways: done, the one that is drawn, still to come."""
    all_of = steps(kind, okay)
    pitch = 66 if len(all_of) < 6 else 58
    for number, name, words in all_of:
        if number == lit:
            disc(sheet, x + 15, y - 8, number, hue, ON_SKY, ON_EARTH)
        elif number < lit:
            disc(sheet, x + 15, y - 8, number, ON_EARTH, ON_SKY, DIM)
        else:
            disc(sheet, x + 15, y - 8, number, EARTH, ON_EARTH_QUIET, DIM)
        sheet.words(x + 42, y, name, 23, fill=ON_EARTH)
        sheet.words(x + 42, y + 23, words, 16.5, font="w5", fill=ON_EARTH_QUIET)
        y += pitch


def sky_and_earth(sheet, ground):
    sheet.add(f'<rect width="{sheet.width}" height="{ground}" fill="{SKY}"/>', f'<rect y="{ground}" width="{sheet.width}" height="{sheet.height - ground}" fill="{EARTH}"/>')


def diagram(sheet, drawn, markup, x, y):
    """The diagram on the sheet's own sky and earth. Its own two grounds are left out: under a picture that is shown
    smaller, their edges would stand as a thin line in the sheet's sky."""
    wide, high = drawn["diagram"]["box"]
    own = f'<rect width="{wide}" height="{high}" fill="{EARTH}"/><rect width="{wide}" height="{SKY_OF_DIAGRAM}" fill="{SKY}"/>'
    if not markup.startswith(own):
        sys.exit("the diagram no longer begins with its earth and its sky as draw.py knows them: look at diagram() in draw.py")
    sheet.add(f'<g transform="translate({n(x)} {n(y)})">{lettered(sheet, markup[len(own):])}</g>')


# The top picture: one wish on the tree, in its stages from left to right, and under the ground the diagram of a wish.


def wishtree(okay=None):
    okay = OKAY if okay is None else okay
    drawn = shapes()
    tree, (wide, high) = drawn["tree"], drawn["tree"]["box"]
    all_of = steps("wish", okay)
    number = {name: at for at, name, _ in all_of}
    width, top, line = 1200, 50, 333  # where the trees begin, and the line that they stand on
    k = (line - top) / high
    down, sky = 436, drawn["diagram"]["box"]  # where the diagram begins, under the three lines of the second tree
    ground = down + SKY_OF_DIAGRAM
    height = down + sky[1]
    phases = tree["stages"]["4"]["places_okay" if okay else "places"]["phases"]
    on_the_twig = [f"{phase['n']} {phase['name']}" for phase in phases]
    said = ", ".join(f"{at} {name}" for at, name, _ in all_of)
    copied = ", on a copy of the app, a fork"
    sheet = Sheet(
        width,
        height,
        "A wish: one wish on the tree, in four stages, and what runs below the ground",
        "A drawing, in two parts. Above the ground line, what you see: the same tree four times, from left to right. Its trunk is the "
        f"app that everybody uses. First, Mira’s wish is a thin twig: step 1, Ask{'' if okay else copied}. Second, the twig "
        f"carries the numbers of the next steps, {', '.join(on_the_twig)}{copied if okay else ''}: it is tested, and tried. Third, "
        f"step {number['Keep']}, Keep: Mira’s version is a branch of its own, full of leaves. Fourth: others can use it, a shared branch, "
        f"with one more person on it, in a box of their own, which is a machine of their own. That ran once on virtax: one person joined, with another person’s wish. Below the trees stand Mira and Mira’s app, and beside the app the wish on a strip of paper, with a thin line to the "
        f"button where it is typed: “{' '.join(WISH)}” "
        "Below the ground line, what runs behind it, on virtax: our server; the test, which fails without the wish and passes with it; the wish’s own machine; the door; and the database. "
        f"Numbers on the ways say where each step happens: {said}. Ask goes from Mira’s app to our server"
        + (", where an AI checks the wish before anything is built" if okay else "")
        + ". The test first goes from our server to the test. Build goes from our server to the wish’s own machine. Try goes from "
        "that machine up to Mira’s app, and down through the door to the database. Keep is between Mira and the app.",
    )
    sky_and_earth(sheet, ground)
    title = sheet.words(28, 38, "A wish", 30, tight=-0.02)
    sheet.words(28 + title + 16, 38, "Mira asks for a change, and the app changes only for Mira", 18.5, font="w5", fill=ON_SKY_QUIET)
    begins = view(sheet, 1172, 38, "what you see", ON_SKY, above=True)
    sheet.words(begins - 20, 38, "a drawing", 16.5, font="w5", fill=ON_SKY_QUIET, anchor="end")

    # One tree, four times: the wish behind the trunk, the tree, and what grows in front of it.
    sheet.defs += [f'<clipPath id="box"><rect width="{wide}" height="{high}"/></clipPath>', f'<g id="tree">{tree["crown"]}</g>']
    # With "Checking your wish" nothing is copied at Ask: the copy comes after that phase, as in the website's tree.
    # Its name is long, so it has a line of its own under the second tree.
    twig = [f"{number['Ask']} Ask · a thin twig" + ("" if okay else ": a copy (a fork)")]
    tried = [" · ".join(on_the_twig)] if not okay else [on_the_twig[0], " · ".join(on_the_twig[1:]), "on a copy (a fork)"]
    stages = (
        ("1", "Mira’s wish", twig),
        ("4", "Tested, and tried", tried),
        ("5", "Mira’s version", [f"{number['Keep']} Keep · a branch of its own"]),
        ("6", "Others can use it", ["a shared branch", "ran once on virtax: one person joined,", "with another person’s wish"]),
    )
    for place, (stage, name, lines) in enumerate(stages):
        left = 22 + place * 291
        # the drawing has 60 empty units at its left, and the next panel begins in them
        x = left - 60 * k
        at = lambda px, py: (x + px * k, top + py * k)
        sheet.add(
            f'<g transform="translate({n(x)} {n(top)}) scale({k:.4f})" clip-path="url(#box)">{tree["stages"][stage]["wish"]}<use href="#tree"/>{tree["stages"][stage]["front"]}</g>',
            f'<path d="M{left} {line}h283" stroke="{ON_SKY}" stroke-width="3"/>',
        )
        if stage == "1":
            tx, ty = at(tree["stages"][stage]["places"]["trunk"]["x"] + 8, tree["stages"][stage]["places"]["trunk"]["y"] - 10)
            sheet.words(tx, ty, "the app that", 15.5)
            sheet.words(tx, ty + 18, "everybody uses", 15.5)
        if stage == "4":
            for phase in phases:
                px, py = at(phase["x"], phase["y"])
                if phase["above"]:
                    # "Checking your wish" stands close to the next number on the twig, so it is lifted above it
                    sheet.add(f'<path d="M{n(px)} {n(py)}v-22" stroke="{ON_SKY}" stroke-width="2"/>')
                    py -= 30
                disc(sheet, px, py, phase["n"], WHOSE["everyone"], ON_SKY, ON_SKY, r=12, size=15)
        sheet.words(left, line + 29, name, 21)
        for row, words in enumerate(lines):
            sheet.words(left, line + 53 + row * 21, words, 16.5, font="w5", fill=ON_SKY_QUIET)

    diagram(sheet, drawn, drawn["diagram"]["wish"]["okay" if okay else "plain"], 22, down)
    # What Mira wrote, beside the app, with a thin line to the blue button at the app's side, where it is typed. The
    # button stands at 0.47 of the app's height in the website's diagram.
    app = drawn["diagram"]["app"]
    sheet.add(f'<path d="M{n(22 + app["x"] + app["w"] / 2 + 3)} {n(down + app["y"] + app["h"] * (0.47 - 0.5))}L800 {n(down + 76)}" stroke="{ON_SKY}" stroke-width="2" stroke-linecap="round"/>')
    strip(sheet, 912, down + 32, "mira", WISH, 1.6, width=238, size=21)
    view(sheet, 1172, ground + 40, "behind it", ON_EARTH, above=False)
    listed(sheet, 900, ground + 112, "wish", len(all_of), WHOSE["mira"], okay)
    return sheet


# The update: the diagram of an update, at the step in which the same clicks run in every machine.


def update():
    drawn = shapes()
    width, down = 1200, 64
    ground, height = down + SKY_OF_DIAGRAM, down + drawn["diagram"]["box"][1]
    said = ", ".join(f"{at} {name}" for at, name, _ in steps("update"))
    sheet = Sheet(
        width,
        height,
        "An update, behind Mira’s app: copy, move, compare, decide, switch",
        "A drawing of what runs behind Mira’s app when the app that everybody uses gets a new release, on virtax. Above the ground "
        "line: the owner of the app, and Mira’s app. Below it: our server; the test; four machines where the wish’s own machine stood, the old app, the "
        "new app, the old app with the wish and the new app with the wish; the door; the database, and beside it its snapshot, a "
        f"dashed outline. Numbers on the ways say where each step happens: {said}. Copy goes from the database to its snapshot, a "
        "photo of it. Move goes from our server to the wish’s machine: the wish is put on the new app. Compare is the step that the "
        "drawing shows: the same clicks in all machines. Of the five worlds that are compared it shows four: the old app runs twice, "
        "and what differs between those two is noise. Decide goes from the test up through our server to the owner: if pages look "
        "different, the owner says yes or no. Switch goes from the machine up to Mira’s app: everybody moves at one "
        "moment, or nobody.",
    )
    sky_and_earth(sheet, ground)
    title = sheet.words(28, 42, "An update", 30, tight=-0.02)
    sheet.words(28 + title + 16, 42, "the app itself changes, and Mira’s wish should come along", 18.5, font="w5", fill=ON_SKY_QUIET)
    begins = view(sheet, 1172, 42, "behind it", ON_SKY, above=False)
    sheet.words(begins - 20, 42, "a drawing", 16.5, font="w5", fill=ON_SKY_QUIET, anchor="end")
    diagram(sheet, drawn, drawn["diagram"]["update"], 22, down)
    listed(sheet, 900, ground + 96, "update", 3, WHOSE["database"])
    return sheet


FAILED = "#ff7a66"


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
        "person’s rows. Mira’s rows, asked for with Mira’s pass, come through. The same machine asks for Iona’s rows, and our server "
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
    # Mira's own rows: through the door and our server, to the database
    way = [(404, top + 124), (398, top + 160), (420, door - 40), (416, band + 80)]
    sheet.add(wood(way, 7, 5, amber))
    x, y = curve(way, 100)[30]
    sheet.add(f'<circle cx="{n(x)}" cy="{n(y)}" r="5.5" fill="{ON_EARTH}" stroke="{EARTH}" stroke-width="2.5"/>')
    sheet.words(376, top + 172, "Mira’s rows,", 17, fill=ON_EARTH, anchor="end")
    sheet.words(376, top + 194, "with Mira’s pass", 17, font="w5", fill=ON_EARTH_QUIET, anchor="end")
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


# The front page: the name, the README's words for it, and the tree with one wish on it. No claim and no number.
NAME, PROMISE = "Wishtree", "Apps that become yours"


def front(width, height, ground, name, promise, left, base, tree_left, tree_top, corner=22):
    """The name at the left, and at the right the website's tree at step 5: Mira's wish is a branch of its own. `name` and
    `promise` are the sizes of the letters, `base` is the line under the name."""
    drawn = shapes()["tree"]
    wide, high = drawn["box"]
    stage, k = drawn["stages"]["5"], (ground - tree_top) / high
    sheet = Sheet(
        width,
        height,
        f"{NAME}: {PROMISE.lower()}",
        f"A drawing. At the left the name, {NAME}, and under it: {PROMISE}. At the right, on the line of the ground, a tree with "
        "light green leaves. It stands for the app that everybody uses. One branch of it, with leaves of its own, is amber: it is "
        "one person’s wish, and it grows towards the name. The rest of the tree is as it was.",
        corner,
    )
    sky_and_earth(sheet, ground)
    sheet.defs += [f'<clipPath id="box"><rect width="{wide}" height="{high}"/></clipPath>', f'<g id="tree">{drawn["crown"]}</g>']
    sheet.add(f'<g transform="translate({n(tree_left)} {n(tree_top)}) scale({k:.4f})" clip-path="url(#box)">{stage["wish"]}<use href="#tree"/>{stage["front"]}</g>')
    sheet.words(left, base, NAME, name, tight=-0.035)
    sheet.words(left, base + promise * 1.45, PROMISE, promise, font="w5", fill=ON_SKY_QUIET)
    return sheet


def banner():
    # On a phone it is shown at less than a third of its size, so the letters are large.
    return front(1200, 380, 344, name=148, promise=55, left=52, base=190, tree_left=758, tree_top=4)


def social():
    """The picture that a link to the repository shows, 1280x640. Not in the README: a person uploads it. Its corners are
    square, and nothing stands close to an edge, because each program cuts it in its own way."""
    return front(1280, 640, 566, name=156, promise=55, left=72, base=306, tree_left=698, tree_top=90, corner=0)


PICTURES = {"wishtree.svg": wishtree, "update.svg": update, "request.svg": request}
# The name at the top of the README. It explains nothing, so it is apart from the three.
FRONT_PAGE = {"banner.svg": banner}


def texts_wanted():
    """Every text that the pictures ask for, as (font, text): for letters.py."""
    global WANTED
    WANTED = set()
    for make in (*PICTURES.values(), *FRONT_PAGE.values(), social):
        make()
    # both settings of "Checking your wish", so that the setting alone can be changed, without letters.py
    wishtree(okay=not OKAY)
    wanted, WANTED = WANTED, None
    return wanted


def main(argv):
    if argv[1:] == ["--social"]:
        return print(social().svg(), end="")
    check = argv[1:] == ["--check"]
    if argv[1:] and not check:
        sys.exit(__doc__)
    differ = []
    for name, make in {**PICTURES, **FRONT_PAGE}.items():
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
