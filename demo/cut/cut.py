#!/usr/bin/env python3
"""Puts the film together from a list: takes, pictures, lines on the screen, and grey cards for what is missing.

    demo/cut/cut.py LIST OUT [--takes FOLDER] [--subtitles SRT]

OUT is a new folder: rough.mp4 (1920x1080, 30 pictures a second, no sound), a part and a still for each row, and
cut.txt with what went in. With --subtitles, a file that demo/subtitles/subtitles.py made, with-subtitles.mp4 too.

The list, one thing a line. A line that begins with `#` is a note:

    shot 2:02 2:23 try-to-break-it        a row of the film: from, to (minutes:seconds of the film), and its name
    take takes/run.x/takes/it.mp4 [FROM] [top=LINES]
                                          what the row shows: a take, from its second FROM on (0); with top=96 without
                                          its upper 96 lines, which stay dark,
    picture evidence/film/it.png          or a picture that stands still,
    missing the end card                  or a grey card that says what is not made yet
    line 0 21 strip WORDS                 a line on the screen, from and to in seconds of the row: white in a black
    line 17 21 box 667 606 564 WORDS      strip over the lowest 60 lines, or in a dark box at X Y, W wide (| = new line),
    line 0 6 top WORDS                    or in the dark band that top=LINES leaves, in one line or two

A file is looked for in the repository, and one that begins with `takes/` in FOLDER, because films are not in the
repository. A file that is not there gets a grey card with its name: the cut is made anyway, and cut.txt says MISSING.
A take that is shorter than its row keeps its last picture, and cut.txt says for how long.

It refuses, and makes nothing, if the rows do not follow each other from 0:00 without a gap, if a row has no source or
two, if a line leaves its row or is too long for its place (ffmpeg would cut both its ends off without a word: 95 signs
in the strip, and in a box or at the top 16 px a sign), if a line at the top has no band of 96 lines to stand in, so that
it would cover the take, or if the film is longer than 178 seconds: the entry may have three minutes, and an upload can
round a film up. Nothing is ever replaced.
"""
import argparse
import hashlib
import subprocess
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
STRIP_SIGNS, SIGN = 95, 16  # the strip's longest line, as demo/record/label.sh has it; px of one sign at 28 px, rounded up
BAND, TOP_SIGNS, MOST_OFF = 96, (1920 - 36) // 16, 540  # two lines of 28 px need 96 lines; a take keeps half of its lines at least
MOST = 178  # seconds. The entry may have 180, and an upload can round a film up
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
SHAPE = "fps=30,scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2:color=0x141412,format=yuv420p"
ENCODE = ["-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p", "-r", "30"]


class Wrong(Exception):
    """Nothing can be made. The text says why."""


def seconds(text):
    minutes, _, rest = text.rpartition(":")
    return int(minutes or 0) * 60 + float(rest)


def read(text):
    """[{name, start, end, kind, source, begin, lines: [(from, to, place, words)]}]"""
    rows = []
    for number, line in enumerate(text.splitlines(), 1):
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        try:
            if words[0] == "shot":
                rows.append({"name": words[3], "start": seconds(words[1]), "end": seconds(words[2]), "kind": None, "lines": []})
                continue
            if not rows:
                raise Wrong("it comes before the first shot")
            row = rows[-1]
            if words[0] in ("take", "picture", "missing"):
                if row["kind"]:
                    raise Wrong(f"the shot {row['name']} has a source already")
                more = words[2:] if words[0] == "take" else []
                top, begin = ([one for one in more if one.startswith("top=") is wanted] for wanted in (True, False))
                if len(top) > 1 or len(begin) > 1 or top and not 0 < int(top[0][4:]) <= MOST_OFF:
                    raise Wrong(f"a take is `take FILE [FROM] [top=LINES]`, and at most {MOST_OFF} lines are left out")
                row.update(kind=words[0], source=" ".join(words[1:]) if words[0] == "missing" else words[1],
                           begin=float(begin[0]) if begin else 0.0, top=int(top[0][4:]) if top else 0)
            elif words[0] == "line":
                place, rest = (words[3], words[4:]) if words[3] in ("strip", "top") else (tuple(int(one) for one in words[4:7]), words[7:])
                if words[3] not in ("strip", "box", "top") or not rest:
                    raise Wrong("a line is `line FROM TO strip WORDS`, `line FROM TO box X Y W WORDS` or `line FROM TO top WORDS`")
                longest = max(len(one.strip()) for one in " ".join(rest).split("|"))
                room = STRIP_SIGNS if place == "strip" else TOP_SIGNS if place == "top" else (place[2] - 36) // SIGN
                if longest > room:
                    raise Wrong(f"a line of {longest} signs does not fit {'the strip' if place == 'strip' else 'the top' if place == 'top' else 'a box of this width'}, which holds {room}")
                if place == "top" and " ".join(rest).count("|") > 1:
                    raise Wrong("the top holds two lines, and this has more")
                row["lines"].append((float(words[1]), float(words[2]), place, " ".join(rest)))
            else:
                raise Wrong(f"it begins with {words[0]}, and not with shot, take, picture, missing or line")
        except (IndexError, ValueError) as error:
            raise Wrong(f"line {number} can't be read ({error}): {line.strip()}") from None
        except Wrong as error:
            raise Wrong(f"line {number}: {error}") from None
    at = 0.0
    for row in rows:
        long = row["end"] - row["start"]
        if abs(row["start"] - at) > 0.001 or long <= 0:
            raise Wrong(f"the shot {row['name']} begins at {row['start']:g} s, and the one before it ends at {at:g} s")
        if not row["kind"]:
            raise Wrong(f"the shot {row['name']} has no take, picture or missing")
        for begin, end, place, words in row["lines"]:
            if not 0 <= begin < end <= long + 0.001:
                raise Wrong(f"a line of the shot {row['name']} is on the screen from {begin:g} to {end:g} s, and the shot has {long:g} s: {words}")
            if place == "top" and row.get("top", 0) < BAND:
                raise Wrong(f"a line at the top of the shot {row['name']} would cover its picture: only a take with top={BAND} or more has a dark band there: {words}")
        at = row["end"]
    if not rows or at > MOST:
        raise Wrong(f"the film is {at:g} s long, and it may have {MOST} s at most" if rows else "the list has no shot")
    return rows


def run(*words, cwd=None):
    done = subprocess.run([str(word) for word in words], cwd=cwd, capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if done.returncode:
        raise Wrong(f"{words[0]} failed: {done.stderr.strip()[-600:]}")
    return done.stdout.strip()


def part(row, number, out, takes, notes):
    """One row as a film of its own, with its lines, and a still from its middle."""
    long, name = row["end"] - row["start"], f"{number:02}-{row['name']}"
    work = out / "parts"
    file = None if row["kind"] == "missing" else (takes / row["source"].removeprefix("takes/") if row["source"].startswith("takes/") else ROOT / row["source"])
    filters, card = [SHAPE], None
    if file is not None and not file.is_file():
        card = f"MISSING: {row['source']}"
    elif file is None:
        card = f"NOT MADE YET: {row['source']}"
    if card:
        source = ["-f", "lavfi", "-t", f"{long:g}", "-i", "color=c=0x4a4a4a:s=1920x1080:r=30"]
        (work / f"{name}.card").write_text(f"{row['name']}\n{textwrap.fill(card, 70)}", encoding="utf-8")
        filters.append(f"drawtext=fontfile={FONT}:textfile={name}.card:expansion=none:fontsize=44:fontcolor=white:line_spacing=24:x=80:y=440")
        notes.append(f"{row['start']:6g} to {row['end']:6g}  {row['name']}: a grey card, {card}")
    elif row["kind"] == "picture":
        source = ["-loop", "1", "-framerate", "30", "-t", f"{long:g}", "-i", file]
        notes.append(f"{row['start']:6g} to {row['end']:6g}  {row['name']}: picture {row['source']} sha256 {hashlib.sha256(file.read_bytes()).hexdigest()[:16]}")
    else:
        has = float(run("ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", file)) - row["begin"]
        held = max(0.0, long - has)
        source = ["-ss", f"{row['begin']:g}", "-t", f"{long:g}", "-i", file]
        if held > 0.1:
            filters.insert(0, f"tpad=stop_mode=clone:stop_duration={held + 1:g}")
        if row["top"]:  # Cut off and not painted over: what is left stands where it stood, and the band above it is dark.
            filters.insert(0, f"crop=iw:ih-{row['top']}:0:{row['top']},pad=iw:ih+{row['top']}:0:{row['top']}:color=0x141412")
        notes.append(f"{row['start']:6g} to {row['end']:6g}  {row['name']}: take {row['source']} from its second {row['begin']:g}, sha256 "
                     f"{hashlib.sha256(file.read_bytes()).hexdigest()[:16]}" + (f", without its upper {row['top']} lines" if row["top"] else "")
                     + (f", ITS LAST PICTURE HELD FOR {held:.1f} s" if held > 0.1 else ""))
    for at, (begin, end, place, words) in enumerate(row["lines"]):
        text = f"{name}.line{at}"
        (work / text).write_text(words.replace(" | ", "\n").replace("|", "\n"), encoding="utf-8")
        when = f"enable='between(t,{begin:g},{end:g})'"
        if place == "strip":
            filters += [f"drawbox=x=0:y=1020:w=1920:h=60:color=black:t=fill:{when}",
                        f"drawtext=fontfile={FONT}:textfile={text}:expansion=none:fontsize=28:fontcolor=white:x=(w-text_w)/2:y=1020+(60-text_h)/2:{when}"]
        elif place == "top":  # Always from the same corner, so a first line that stays does not move when the second changes.
            filters.append(f"drawtext=fontfile={FONT}:textfile={text}:expansion=none:fontsize=28:fontcolor=white:line_spacing=8:x=18:y=14:{when}")
        else:
            x, y, wide = place
            high = 32 + 40 * (words.count("|") + 1)
            filters += [f"drawbox=x={x}:y={y}:w={wide}:h={high}:color=0x101214:t=fill:{when}", f"drawbox=x={x}:y={y}:w={wide}:h={high}:color=0xd0d0d0:t=2:{when}",
                        f"drawtext=fontfile={FONT}:textfile={text}:expansion=none:fontsize=28:fontcolor=white:line_spacing=8:x={x + 18}:y={y + 18}:{when}"]
        notes.append(f"                  on the screen from {begin:g} to {end:g} s of it, {'in the strip' if place == 'strip' else 'at the top' if place == 'top' else f'in a box at {place}'}: {words}")
    run("ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-xerror", *source, "-vf", ",".join(filters), "-t", f"{long:g}", *ENCODE, f"{name}.mp4", cwd=work)
    run("ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-ss", f"{long / 2:g}", "-i", f"{name}.mp4", "-frames:v", "1", out / "stills" / f"{name}.png", cwd=work)
    return f"{name}.mp4"


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("list", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--takes", type=Path, default=Path("/nowhere"))
    parser.add_argument("--subtitles", type=Path)
    given = parser.parse_args(arguments)
    try:
        rows = read(given.list.read_text(encoding="utf-8"))
        if given.out.exists():
            raise Wrong(f"{given.out} is there already: nothing is replaced")
        out = given.out.absolute()
        for folder in (out / "parts", out / "stills"):
            folder.mkdir(parents=True)
        notes = [f"list: {given.list} sha256 {hashlib.sha256(given.list.read_bytes()).hexdigest()[:16]}"]
        parts = [part(row, number, out, given.takes.absolute(), notes) for number, row in enumerate(rows, 1)]
        (out / "parts/all.txt").write_text("".join(f"file '{one}'\n" for one in parts), encoding="utf-8")
        run("ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-xerror", "-f", "concat", "-safe", "0", "-i", "all.txt", "-c", "copy", out / "rough.mp4", cwd=out / "parts")
        long = float(run("ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", out / "rough.mp4"))
        notes.append(f"rough.mp4: {long:.2f} s, {len(rows)} rows, {sum('a grey card' in note for note in notes)} of them grey cards")
        # The notes are written before the subtitles: if those are refused, the cut and what went into it are there.
        (out / "cut.txt").write_text("\n".join(notes) + "\n", encoding="utf-8")
        print("\n".join(notes))
        if given.subtitles:
            run(sys.executable, "-B", ROOT / "demo/subtitles/subtitles.py", "burn", "film", given.subtitles.absolute(), out / "rough.mp4", out / "with-subtitles.mp4")
            with (out / "cut.txt").open("a", encoding="utf-8") as file:
                file.write(f"with-subtitles.mp4: the subtitles of {given.subtitles}\n")
            print(f"with-subtitles.mp4: the subtitles of {given.subtitles}")
        if long > MOST + 0.5:
            raise Wrong(f"rough.mp4 is {long:.2f} s long, and the film may have {MOST} s")
        return 0
    except (Wrong, OSError) as error:
        print(f"cut.py: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
