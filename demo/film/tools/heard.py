#!/usr/bin/env python3
"""heard.py TRANSCRIPT.json CUT.wav: a finished cut's voice, written down and measured, against film.json.

TRANSCRIPT.json is what a speech recognition wrote down from the cut: a list of words, each with "text", "start"
and "end" in seconds (`hyperframes transcribe CUT.wav --engine parakeet --json`, on this computer). CUT.wav is the
cut's sound, 16 bit, one channel (`ffmpeg -i CUT.mp4 -vn -ac 1 -ar 16000 CUT.wav`). This prints

  every place where the words that were heard are not the words that the voice was asked to say, with its second,
  and the silence in the cut's sound between each two sentences, the shortest first. It needs the voice files,
  because the places of the sentences come from them (film.py place).

It ends with 1 if a silence between two sentences is shorter than film.json's "pause" and no sound effect plays
there. A word that differs does not make it end with 1: a recognition spells names and numbers in its own way, so
a person reads that list. Its times are within about half a second, so the pauses are not measured with them.
"""

import array
import difflib
import json
import pathlib
import re
import sys
import unicodedata
import wave

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import film  # noqa: E402


def plain(text):
    """Words as they are compared: small letters, no accents, no signs but the apostrophe inside a word."""
    text = unicodedata.normalize("NFKD", text.replace("’", "'")).encode("ascii", "ignore").decode()
    text = re.sub(r"\b([A-Za-z])\.([A-Za-z])\.", r"\1\2", text)  # A.I. is one word, and A.I.'s too
    return [word.strip("'") for word in re.findall(r"[a-z0-9']+", text.lower()) if word.strip("'")]


def script(the_film):
    """Every word that the voice was asked to say, in the film's order, with the sentence it belongs to."""
    words = []
    for scene in the_film["scenes"]:
        if scene.get("off"):
            continue
        for line in scene["lines"]:
            words += [(word, line["id"]) for word in plain(film.spoken(line))]
    return words


def heard(transcript):
    """The transcript's words, one entry for each word as it is compared: (word, start, end)."""
    entries = transcript["words"] if isinstance(transcript, dict) else transcript
    words = []
    for entry in entries:
        for word in plain(entry.get("text") or entry.get("word") or ""):
            words.append((word, float(entry["start"]), float(entry["end"])))
    return words


def compare(wanted, got):
    """Where the two differ: (second, sentence, what the script has, what was heard)."""
    matcher = difflib.SequenceMatcher(a=[w for w, _ in wanted], b=[w for w, _, _ in got], autojunk=False)
    differs = []
    for kind, a0, a1, b0, b1 in matcher.get_opcodes():
        if kind == "equal":
            continue
        at = got[b0][1] if b0 < len(got) else got[-1][2] if got else 0.0
        line = wanted[a0][1] if a0 < len(wanted) else wanted[-1][1]
        differs.append((round(at, 2), line, " ".join(w for w, _ in wanted[a0:a1]), " ".join(w for w, _, _ in got[b0:b1])))
    return differs


def silences(path, floor=film.QUIET, least=0.1):
    """Every stretch of a WAV in which no sample is louder than the floor, if it lasts at least this long: (from, to)."""
    with wave.open(str(path), "rb") as wav:
        if wav.getsampwidth() != 2 or wav.getnchannels() != 1:
            raise film.Refused(f"{pathlib.Path(path).name}: expected 16 bit, one channel")
        rate = wav.getframerate()
        samples = array.array("h", wav.readframes(wav.getnframes()))
    if sys.byteorder == "big":
        samples.byteswap()
    found = []
    begun = None
    for i, sample in enumerate(samples):
        if -floor <= sample <= floor:
            if begun is None:
                begun = i
        elif begun is not None:
            if i - begun >= least * rate:
                found.append((begun / rate, i / rate))
            begun = None
    if begun is not None and len(samples) - begun >= least * rate:
        found.append((begun / rate, len(samples) / rate))
    return found


def pauses(placed, quiet):
    """For each two sentences that follow each other: the longest silence of the cut's sound that lies where the
    first was placed to end and the second to begin (half a second around it), and whether a sound effect was
    placed there: (seconds, before, after, a sound plays)."""
    said = [(scene["start"] + line["at"], scene["start"] + line["end"], line["id"]) for scene in placed["scenes"] for line in scene["said"]]
    sounds = [(scene["start"] + s["at"], scene["start"] + s["at"] + s["length"]) for scene in placed["scenes"] for s in scene["sounds"]]
    found = []
    for (_, end, before), (begin, _, after) in zip(said, said[1:]):
        lo, hi = end - 0.5, begin + 0.5
        longest = max((min(to, hi) - max(start, lo) for start, to in quiet if to > lo and start < hi), default=0.0)
        plays = any(start < begin and to > end for start, to in sounds)
        found.append((round(longest, 2), before, after, plays))
    return found


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        the_film = film.read_film()
        placed = film.place(the_film)
        quiet = silences(argv[2])
    except film.Refused as why:
        print("heard.py: " + str(why), file=sys.stderr)
        return 1
    wanted = script(the_film)
    got = heard(json.loads(pathlib.Path(argv[1]).read_text(encoding="utf-8")))
    differs = compare(wanted, got)
    print(f"{len(wanted)} words in the script, {len(got)} heard, {len(differs)} places differ")
    for at, line, has, was in differs:
        print(f"  {at:7.2f} s  {line:3}  script: {has or '(nothing)'}  |  heard: {was or '(nothing)'}")
    found = pauses(placed, quiet)
    least = the_film.get("pause", 0.3)
    short = [pause for pause in found if pause[0] < least and not pause[3]]
    print(f"{len(found)} pauses between sentences; the shortest silences in the cut's sound:")
    for seconds, before, after, plays in sorted(found)[:6]:
        print(f"  {seconds:5.2f} s  between {before} and {after}" + ("  (a sound effect plays there)" if plays else ""))
    if short:
        print(f"{len(short)} shorter than {least} s without a sound effect", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
