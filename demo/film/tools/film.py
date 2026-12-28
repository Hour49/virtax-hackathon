#!/usr/bin/env python3
"""The film's clock is its voice. This reads film.json and

  speak   makes assets/voice/ID.wav for every sentence whose words changed (Kokoro, on this computer)
  place   reads how long each sentence is, and writes assets/film.js (the times that the scenes use, when each
          phase begins, and the film's settings), compositions/subs.html (the subtitles) and the marked part of
          index.html (scenes and voice)
  times   prints what place would write, and changes nothing

place and times refuse a film in which two sentences overlap or have less than the pause between them (also
from one scene to the next), a sentence runs past its scene, a subtitle is faster than the limit of signs a
second, or the whole is longer than film.json allows.
"""

import array
import html
import json
import math
import os
import pathlib
import re
import shlex
import subprocess
import sys
import wave

HERE = pathlib.Path(__file__).resolve().parent.parent
VOICE = HERE / "assets" / "voice"
QUIET = 330  # of 32768: below this a sample counts as silence (about -40 dB)


class Refused(Exception):
    pass


def read_film(path=None, every=False):
    """film.json. A sentence with "if" is in the film only when the film's settings ("with") say the same; `every`
    gives all of them, for the voice, so that a setting can change without a new voice."""
    film = json.loads((path or HERE / "film.json").read_text(encoding="utf-8"))
    settings = film.get("with", {})
    seen = set()
    for scene in film["scenes"]:
        for line in scene["lines"]:
            if line["id"] in seen:
                raise Refused(f"two sentences are called {line['id']}")
            seen.add(line["id"])
            for name in line.get("if", {}):
                if name not in settings:
                    raise Refused(f"{line['id']}: the film has no setting {name}")
        if not every:
            scene["lines"] = [line for line in scene["lines"] if all(settings[k] == v for k, v in line.get("if", {}).items())]
    return film


def spoken(line):
    return line.get("say") or line["sub"].replace(" | ", " ")


def heard(path):
    """Where the speech begins and ends in a WAV, in seconds, and how long the file is."""
    with wave.open(str(path), "rb") as wav:
        if wav.getsampwidth() != 2 or wav.getnchannels() != 1:
            raise Refused(f"{path.name}: expected 16 bit, one channel")
        rate = wav.getframerate()
        samples = array.array("h", wav.readframes(wav.getnframes()))
    if sys.byteorder == "big":
        samples.byteswap()
    loud = [i for i, s in enumerate(samples) if abs(s) > QUIET]
    if not loud:
        raise Refused(f"{path.name}: nothing is said in it")
    return loud[0] / rate, (loud[-1] + 1) / rate, len(samples) / rate


def speak(film):
    command = shlex.split(os.environ.get("HYPERFRAMES", "npx --yes hyperframes@0.10.80"))
    VOICE.mkdir(parents=True, exist_ok=True)
    made = 0
    for scene in film["scenes"]:
        for line in scene["lines"]:
            words = spoken(line)
            said = f"{film['voice']} {film['speed']}\n{words}\n"
            text = VOICE / (line["id"] + ".txt")
            out = VOICE / (line["id"] + ".wav")
            if out.exists() and text.exists() and text.read_text(encoding="utf-8") == said:
                continue
            only = VOICE / (line["id"] + ".say")
            only.write_text(words + "\n", encoding="utf-8")
            done = subprocess.run(
                command
                + ["tts", "--text-file", str(only), "--voice", film["voice"], "--speed", str(film["speed"])]
                + ["--output", str(out), "--json"],
                cwd=HERE,
                capture_output=True,
                text=True,
            )
            only.unlink()
            if done.returncode != 0 or not out.exists():
                raise Refused(f"{line['id']}: the voice was not made:\n{done.stdout[-600:]}\n{done.stderr[-600:]}")
            text.write_text(said, encoding="utf-8")
            made += 1
            print(f"{line['id']}: {heard(out)[1] - heard(out)[0]:.2f} s  {words}")
    print(f"{made} made, the others were there")


def place(film):
    """Every scene with its start and length, every sentence with its times, every subtitle with its times."""
    scenes = []
    start = 0.0
    pause = film.get("pause", 0.3)
    before = None  # the sentence before, in the whole film: its name and the second at which it ends
    for scene in film["scenes"]:
        if scene.get("off"):
            continue
        at = film["lead"]
        said = []
        for i, line in enumerate(scene["lines"]):
            wav = VOICE / (line["id"] + ".wav")
            if not wav.exists():
                raise Refused(f"{line['id']}: no voice yet (film.py speak)")
            first, last, _ = heard(wav)
            earliest = at if i == 0 else at + line.get("gap", film["gap"])
            begin = line.get("at", earliest)
            if i > 0 and begin < at:
                raise Refused(f"{line['id']}: begins at {begin:.2f}, but {scene['lines'][i - 1]['id']} ends at {at:.2f}")
            if before and round(start + begin - before[1], 3) < pause:
                raise Refused(
                    f"{line['id']}: begins {start + begin - before[1]:.2f} s after {before[0]} has ended,"
                    f" the pause is at least {pause} s"
                )
            end = begin + (last - first)
            before = (line["id"], start + end)
            subs = [{"text": piece} for piece in line["sub"].split(" | ")]
            said.append(
                {
                    "id": line["id"],
                    "at": round(begin, 3),
                    "end": round(end, 3),
                    "skip": round(first, 3),
                    "subs": subs,
                }
            )
            at = end
        # A sound is placed so that its loudest moment comes one frame after its picture.
        heard_at = {line["id"]: line for line in said}
        sounds = []
        for sound in scene.get("sounds", []):
            kind = film["sfx"][sound["play"]]
            base = heard_at[sound["at"]]["at"] if isinstance(sound["at"], str) else sound["at"]
            moment = base + sound.get("plus", 0)
            sounds.append(
                {
                    "file": kind["file"],
                    "at": round(max(0, moment - kind["peak"] + 1 / 30), 3),
                    "length": kind["length"],
                    "volume": sound.get("volume", kind["volume"]),
                }
            )
        needed = at + film["tail"]
        length = scene.get("length", math.ceil(needed * 10) / 10)
        if at > length:
            raise Refused(f"{scene['id']}: its last sentence ends at {at:.2f}, the scene at {length}")
        # A phase begins with its sentence: from then on its name is lit on the screen.
        phases = [[line["phase"], heard_at[line["id"]]["at"]] for line in scene["lines"] if "phase" in line]
        scenes.append(
            {"id": scene["id"], "start": round(start, 3), "length": length, "said": said, "sounds": sounds, "phases": phases}
        )
        start += length
    total = round(start, 3)
    if total > film["longest"]:
        raise Refused(f"the film is {total} s long, and may be {film['longest']}")
    # A sentence's subtitle stays until the next sentence of its scene begins, or 1.2 s after its last word. A long
    # one comes in two pieces, which share that time by their length: nobody has to read faster than the limit.
    for scene in scenes:
        for i, line in enumerate(scene["said"]):
            later = scene["said"][i + 1]["at"] if i + 1 < len(scene["said"]) else scene["length"]
            off = min(later, line["end"] + 1.2)
            signs = sum(len(sub["text"]) for sub in line["subs"])
            rate = signs / (off - line["at"])
            if rate > film["signs_a_second"]:
                raise Refused(f"{scene['id']} {line['id']}: {rate:.1f} signs a second, the limit is {film['signs_a_second']}")
            shown = line["at"]
            for sub in line["subs"]:
                sub["at"] = round(shown, 3)
                shown += (off - line["at"]) * len(sub["text"]) / signs
                sub["off"] = round(shown, 3)
    return {"length": total, "with": film.get("with", {}), "scenes": scenes}


def table(placed):
    rows = []
    for scene in placed["scenes"]:
        rows.append(f"{scene['start']:7.2f}  {scene['id']}  ({scene['length']} s)")
        for line in scene["said"]:
            for sub in line["subs"]:
                rows.append(f"    {scene['start'] + sub['at']:7.2f} to {scene['start'] + sub['off']:7.2f}  {sub['text']}")
    words = sum(len(s["text"].split()) for sc in placed["scenes"] for l in sc["said"] for s in l["subs"])
    rows.append(f"{placed['length']:7.2f}  the end. {words} words")
    return "\n".join(rows)


def film_js(placed):
    scenes = {
        s["id"]: {
            "start": s["start"],
            "length": s["length"],
            "said": {l["id"]: {"at": l["at"], "end": l["end"]} for l in s["said"]},
            "phases": s["phases"],
        }
        for s in placed["scenes"]
    }
    return (
        "// Written by tools/film.py place from film.json and the voice: when each scene, sentence and phase begins.\n"
        "window.FILM = " + json.dumps({"length": placed["length"], "with": placed["with"], "scenes": scenes}, indent=2) + ";\n"
    )


def subs_html(placed):
    divs = []
    times = []
    for scene in placed["scenes"]:
        for line in scene["said"]:
            for n, sub in enumerate(line["subs"]):
                name = f"sb-{line['id']}-{n + 1}"
                divs.append(f'    <div class="wt-sub" id="{name}">{html.escape(sub["text"], quote=False)}</div>')
                times.append([name, round(scene["start"] + sub["at"], 3), round(scene["start"] + sub["off"], 3)])
    return f"""<!-- Written by tools/film.py place: every spoken sentence as a subtitle, so that the film works without sound. -->
<template>
  <style>
    #root {{
      position: absolute;
      inset: 0;
    }}
    #root .wt-sub {{
      opacity: 0;
    }}
  </style>
  <div id="root" data-composition-id="subs" data-width="1920" data-height="1080">
{chr(10).join(divs)}
  </div>
  <script>
    (() => {{
      const tl = gsap.timeline({{ paused: true }});
      const SUBS = {json.dumps(times)};
      SUBS.forEach(([name, at, off]) => {{
        const sub = "#" + name;
        tl.fromTo(sub, {{ opacity: 0 }}, {{ opacity: 1, duration: 0.12, ease: "power2.out" }}, Math.max(at, 0.001));
        tl.to(sub, {{ opacity: 0, duration: 0.12, ease: "power2.in" }}, off - 0.12);
        tl.set(sub, {{ opacity: 0, visibility: "hidden" }}, off);
      }});
      tl.set({{}}, {{}}, {placed["length"]});
      window.__timelines["subs"] = tl;
    }})();
  </script>
</template>
"""


def host(name, start, length, kind, z):
    return (
        f'      <div id="{name}" data-composition-id="{name}" data-composition-src="compositions/{name}.html"'
        f' data-start="{start:g}" data-duration="{length:g}" data-track-index="{2 if kind == "captions" else 1}"'
        f' data-track-kind="{kind}" data-width="1920" data-height="1080" style="z-index: {z}"></div>'
    )


def index_part(placed):
    rows = []
    missing = []
    for scene in placed["scenes"]:
        if (HERE / "compositions" / (scene["id"] + ".html")).exists():
            rows.append(host(scene["id"], scene["start"], scene["length"], "graphics", 1))
        else:
            missing.append(scene["id"])
    rows.append(host("subs", 0, placed["length"], "captions", 20))
    for scene in placed["scenes"]:
        for line in scene["said"]:
            rows.append(
                f'      <audio id="v-{line["id"]}" class="clip" src="assets/voice/{line["id"]}.wav"'
                f' data-start="{scene["start"] + line["at"]:.3f}" data-duration="{line["end"] - line["at"]:.3f}"'
                f' data-media-start="{line["skip"]:.3f}" data-track-index="5" data-volume="1"></audio>'
            )
    n = 0
    for scene in placed["scenes"]:
        for sound in scene["sounds"]:
            n += 1
            length = min(sound["length"], placed["length"] - scene["start"] - sound["at"])
            rows.append(
                f'      <audio id="s-{n}" class="clip" src="assets/sfx/{sound["file"]}"'
                f' data-start="{scene["start"] + sound["at"]:.3f}" data-duration="{length:.3f}"'
                f' data-track-index="{6 + n % 2}" data-volume="{sound["volume"]}"></audio>'
            )
    return "\n".join(rows), missing


def write(placed):
    (HERE / "assets" / "film.js").write_text(film_js(placed), encoding="utf-8")
    (HERE / "compositions" / "subs.html").write_text(subs_html(placed), encoding="utf-8")
    index = HERE / "index.html"
    page = index.read_text(encoding="utf-8")
    part, missing = index_part(placed)
    marked = re.compile(r"(<!-- film:begin[^>]*-->\n).*?( *<!-- film:end -->)", re.S)
    if not marked.search(page):
        raise Refused("index.html has no <!-- film:begin --> and <!-- film:end -->")
    page = marked.sub(lambda m: m.group(1) + part + "\n" + m.group(2), page)
    page, n = re.subn(r'(data-composition-id="main" data-start="0" data-duration=")[^"]*(")', rf"\g<1>{placed['length']:g}\2", page)
    if n != 1:
        raise Refused("index.html: the root's data-duration was not found")
    index.write_text(page, encoding="utf-8")
    if missing:
        print("no scene file yet for: " + ", ".join(missing), file=sys.stderr)


def main(argv):
    if len(argv) != 2 or argv[1] not in ("speak", "place", "times"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        film = read_film(every=argv[1] == "speak")
        if argv[1] == "speak":
            speak(film)
            return 0
        placed = place(film)
        if argv[1] == "place":
            write(placed)
        print(table(placed))
        return 0
    except Refused as why:
        print("film.py: " + str(why), file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
