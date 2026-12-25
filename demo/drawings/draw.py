#!/usr/bin/env python3
"""draw.py OUT: the video's three drawings of where virtax surprised us, 1920x1080, each growing in three steps (OUT/1-snapshot-1.png and so on).

Every number is counted from its raw file in spikes/live/results. If the files don't carry a picture, it says why, ends with 1 and makes nothing.
It needs a Chromium that can run without a window: CHROME, or the newest one that Playwright keeps."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
RAW = "spikes/live/results/"
WHERE = "virtax 0.1.19, stand-in app, in a VM on a desktop PC"


def raw(repo, name):
    return json.loads((repo / RAW / name).read_text())


def want(right, why):
    if not right:
        sys.exit(f"draw.py: {why}")


def numbers(repo):
    single = raw(repo, "postgres-single.json")["result"]
    late = round(single["newest save in a copy, ms after the capture call returned"]["highest"])
    want(single["saves sent after the point was ready, in the copies"] == {"0": 10}, "a save from after 'ready' is in a copy")
    locked = freed = copies = 0
    for name in ("free", "single", "gate"):
        result = raw(repo, f"postgres-{name}.json")["result"]
        for answer, times in result["copies: the gate can be closed a second later"].items():
            copies += times
            locked += times * (answer == "False")
        freed += result["copies: the gate can be closed after ending them"].get("True", 0)
    want(copies == locked == freed, "a copy was not locked, or stayed locked")
    again = raw(repo, "again/g1-run2.json")["address used again"]
    want(all(one["same address"] and one["removed"] != one["new"] for one in again), "an address was not used again")
    told = sum(one["verdict"] == "right" for one in again)
    want(told == len(again) and len({one["address"] for one in again}) == 1, "one was not told apart, or there was more than one address")
    return {"late": late, "copies": copies, "locked": locked, "told": told, "cycles": len(again), "address": again[0]["address"]}


STYLE = """
  html, body { margin: 0; width: 1920px; height: 1080px; background: #141412; overflow: hidden; }
  text { font-family: "DejaVu Sans", sans-serif; fill: #ece8de; font-size: 38px; }
  .mark { font-size: 34px; letter-spacing: 2px; } .head { font-size: 58px; font-weight: bold; } .big { font-size: 96px; font-weight: bold; }
  .result { font-size: 46px; font-weight: bold; } .asked { font-size: 48px; } .soft { fill: #c9c4b6; } .small { font-size: 28px; fill: #c9c4b6; } .mid { text-anchor: middle; } .end { text-anchor: end; }
  .box { fill: #1f1f1b; stroke: #8d897c; stroke-width: 3; } .line { stroke: #8d897c; stroke-width: 4; fill: none; } .strong { stroke: #ece8de; stroke-width: 5; fill: none; }
  .save { fill: #ece8de; } .red { fill: #ff5a4d; } .redline { stroke: #ff5a4d; stroke-width: 6; fill: none; } .good { fill: #7fd49a; } .goodline { stroke: #7fd49a; stroke-width: 5; fill: none; }
  .ghost { stroke: #8d897c; stroke-width: 4; stroke-dasharray: 12 10; fill: none; }
"""


def person(x, y, kind):
    return f'<g class="{kind}"><circle cx="{x}" cy="{y}" r="42"/><path d="M{x - 78} {y + 150} q0 -92 78 -92 q78 0 78 92 z"/></g>'


def database(x, y):
    return (f'<path class="box" d="M{x - 130} {y} v210 a130 38 0 0 0 260 0 v-210"/><ellipse class="box" cx="{x}" cy="{y}" rx="130" ry="38"/>')


def lock(x, y, colour):
    return (f'<path d="M{x - 34} {y} v-34 a34 34 0 0 1 68 0 v34" fill="none" stroke="{colour}" stroke-width="13"/>'
            f'<rect x="{x - 54}" y="{y}" width="108" height="84" rx="12" fill="{colour}"/><circle cx="{x}" cy="{y + 36}" r="11" fill="#141412"/><rect x="{x - 5}" y="{y + 38}" width="10" height="26" fill="#141412"/>')


def saves(xs, y, kind):
    return "".join(f'<circle class="{kind}" cx="{x}" cy="{y}" r="27"/>' for x in xs)


def up(by, inner):
    """The film's subtitles stand on the lower 130 lines, so everything has to be above 950."""
    return f'<g transform="translate(0 -{by})">{inner}</g>'


def late():
    head = ["The snapshot call answers", "before the memory is taken."]
    one = ('<text x="60" y="330">live database: saves go on</text><path class="line" d="M60 440 H1860"/>'
           + saves((130, 260, 390, 520), 440, "save") + '<path class="strong" d="M640 350 V530"/><text class="mid" x="640" y="582">the call</text><text class="mid" x="640" y="628">answers</text>')
    two = (saves((780, 920), 440, "red") + '<path class="strong" d="M1060 350 V530"/><text class="mid" x="1060" y="582">the memory</text><text class="mid" x="1060" y="628">is taken</text>'
           + saves((1200, 1340, 1480, 1620, 1760), 440, "save") + '<text class="small end" x="1860" y="330">not to scale</text>')
    three = ('<rect class="box" x="60" y="680" width="860" height="150" rx="14"/><text x="90" y="768">in the copy</text>' + saves((420, 500, 580, 660), 755, "save") + saves((760, 840), 755, "red")
             + '<text class="red" style="fill:#ff5a4d;font-size:46px;font-weight:bold" x="970" y="742">sent up to {late} ms</text>'
             + '<text class="red" style="fill:#ff5a4d;font-size:46px;font-weight:bold" x="970" y="804">after the answer</text>'
             + '<text class="result" x="60" y="932">So all saves wait until virtax says: the snapshot is ready.</text>')
    return head, [up(85, step) for step in (one, two, three)], RAW + "postgres-single.json"


def locked():
    head = ["A copy wakes up locked,", "by somebody who is not there."]
    one = ('<rect class="box" x="60" y="260" width="820" height="480" rx="14" style="fill:none"/><text x="100" y="322">the database</text>'
           + person(230, 440, "save") + '<path class="strong" d="M320 520 H540"/>' + database(690, 410) + lock(690, 520, "#ece8de")
           + '<text class="mid soft" x="470" y="712">a client holds a lock</text>')
    two = ('<path class="strong" d="M890 500 H1010 M985 478 L1012 500 L985 522"/><rect class="box" x="1040" y="260" width="820" height="480" rx="14" style="fill:none"/><text x="1080" y="322">its copy</text>'
           + person(1210, 440, "ghost") + '<path class="ghost" d="M1300 520 H1520"/>' + database(1670, 410) + lock(1670, 520, "#ff5a4d")
           + '<text class="mid" style="fill:#ff5a4d" x="1450" y="712">nobody there, still locked</text>')
    three = ('<text class="result" x="60" y="838"><tspan style="fill:#ff5a4d">Locked: {locked} of {copies} copies. We held a lock on purpose in each test.</tspan></text>'
             '<text class="result" x="60" y="906">After we end the old connections: 0 of {copies}.</text>')
    return head, [up(38, step) for step in (one, two, three)], RAW + "postgres-free, -single, -gate.json"


def address():
    head = ["The same address,", "another machine."]
    def machine(x, name):
        return (f'<rect class="box" x="{x}" y="260" width="620" height="250" rx="14"/><text class="mid" style="font-size:52px;font-weight:bold" x="{x + 310}" y="350">{name}</text>'
                f'<rect x="{x + 110}" y="395" width="400" height="80" rx="10" fill="#ece8de"/><text class="mid" style="fill:#141412;font-size:46px;font-weight:bold" x="{x + 310}" y="452">{{address}}</text>')
    one = machine(60, "machine A")
    two = ('<rect x="56" y="256" width="628" height="258" fill="#141412" opacity="0.6"/><rect x="60" y="260" width="620" height="250" rx="14" class="redline" stroke-dasharray="16 12"/><text class="mid" style="fill:#ff5a4d" x="370" y="566">removed</text>'
           '<path class="strong" d="M700 385 H1220 M1195 363 L1222 385 L1195 407"/><text class="mid asked" x="960" y="300">our test asked for</text><text class="mid asked" x="960" y="360">the same address</text><text class="mid asked" x="960" y="450">each time</text>' + machine(1240, "machine B") + '<text class="mid" x="1550" y="566">new</text>')
    three = ('<text x="60" y="690">A request from</text><rect x="60" y="715" width="400" height="80" rx="10" fill="#ece8de"/><text class="mid" style="fill:#141412;font-size:46px;font-weight:bold" x="260" y="772">{address}</text>'
             '<path class="strong" d="M480 755 H650 M625 733 L652 755 L625 777"/><rect class="box" x="675" y="670" width="560" height="150" rx="14"/><text class="mid" x="955" y="730">we ask virtax:</text><text class="mid" style="font-weight:bold" x="955" y="785">who is it now?</text>'
             '<path class="goodline" d="M1255 755 H1425 M1400 733 L1427 755 L1400 777"/><text class="good" style="fill:#7fd49a;font-size:58px;font-weight:bold" x="1455" y="775">machine B</text>'
             '<text class="result" x="60" y="932">Told apart: {told} of {cycles} times.</text>')
    return head, [up(40, one), up(40, two), up(75, three)], RAW + "again/g1-run2.json"


def page(drawing, step, count):
    head, steps, source = drawing
    body = ('<rect x="60" y="48" width="196" height="62" fill="none" stroke="#ece8de" stroke-width="2"/><text class="mark mid" x="158" y="91">drawing</text>'
            + "".join(f'<text class="head" x="330" y="{100 + 76 * n}">{line}</text>' for n, line in enumerate(head)) + "".join(steps[:step])
            + f'<path d="M60 892 H1860" stroke="#8d897c" stroke-width="2"/><text class="small" x="60" y="930">{source}</text><text class="small end" x="1860" y="930">{WHERE}</text>')
    body = body.format(**count)
    return f'<!doctype html><html lang="en"><head><meta charset="utf-8"><title>drawing</title><style>{STYLE}</style></head><body><svg width="1920" height="1080" viewBox="0 0 1920 1080">{body}</svg></body></html>'


DRAWINGS = {"1-snapshot": late(), "2-lock": locked(), "3-address": address()}


def browser():
    kept = Path.home().glob(".cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell")
    found = os.environ.get("CHROME") or max(kept, key=lambda path: int(path.parts[-3].rpartition("-")[2]), default=None)
    want(found, "there is no Chromium, set CHROME")
    return found


def main(out):
    count = numbers(REPO)
    chromium = browser()
    out.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as work:
        for name, drawing in DRAWINGS.items():
            for step in (1, 2, 3):
                html = Path(work, "page.html")
                html.write_text(page(drawing, step, count))
                picture = out / f"{name}-{step}.png"
                subprocess.run([chromium, "--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", f"--user-data-dir={work}/profile", "--window-size=1920,1080",
                                f"--screenshot={picture.resolve()}", f"file://{html}"], check=True, capture_output=True, timeout=60)
                want(picture.is_file(), f"the browser made no {picture.name}")
    print("counted:", count)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: draw.py OUT, a folder that is not there yet")
    main(Path(sys.argv[1]))
