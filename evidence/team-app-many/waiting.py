#!/usr/bin/env -S python3 -I
"""How long the saves of a run with 60 people waited for each other (LOCK.md says what we look for):

evidence/team-app-many/waiting.py RUN.jsonl POSTGRES.log [LOAD.jsonl] [--keep FILE.jsonl]

RUN is VX_WISH_RAW of `whole-wish.sh many`, POSTGRES.log its VX_WISH_STATEMENTS, and LOAD what load.py wrote meanwhile.
--keep writes one line for each press, with its transactions."""
import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import mean, median

LINE = re.compile(r"^(\d+\.\d+) (\d+) (LOG|DETAIL):  (.*)$")
DURATION = re.compile(r"duration: ([\d.]+) ms  (statement|execute [^:]*): (.*)$")
PERSON = re.compile(r"[Pp]arameters: \$1 = '([^']*)'")
# crates/adapters/postgres/src/app/mod.rs, ONE_BY_ONE. The gate has a shared lock with nearly the same name.
SAVES = "pg_advisory_xact_lock(hashtext('app'), hashtext('saves'))"
# The first line of the statement that keeps the row of the person who saves (crates/adapters/postgres/src/v1/access.rs).
PERSONS_ROW = "SELECT person, version, epoch,"
MOMENTS = {"comment, pressed twice": "comment", "move of the same task": "move"}
# LOCK.md, "The third try": more than the four PHP processes of one container can have open.
TOGETHER = 5
SLACK = 3  # Milliseconds. Postgres logs whole ones, and two clocks are read.


def transactions(lines):
    """Those that ended: who, when it began and ended, and if it took the lock, when it got it and how long it had waited."""
    open_, done, asks = {}, [], {}
    for line in lines:
        found = LINE.match(line)
        if not found:
            continue
        at, process, level, said = float(found[1]) * 1000, found[2], found[3], found[4]
        now = open_.get(process)
        if level == "DETAIL":
            who = PERSON.search(said)
            if now is not None and who and asks.pop(process, False):
                now["person"] = who[1]
            continue
        asks.pop(process, None)
        one = DURATION.match(said)
        if not one:
            continue
        ms, sql = float(one[1]), one[3]
        if sql.startswith("BEGIN"):
            open_[process] = {"person": None, "begin": at - ms, "end": None, "got": None, "waited": 0.0, "commit": 0.0}
        elif now is None:
            continue
        elif sql.startswith(("COMMIT", "ROLLBACK")):
            now["end"], now["commit"] = at, ms if sql.startswith("COMMIT") else 0.0
            done.append(open_.pop(process))
        elif SAVES in sql:
            now["got"], now["waited"] = at, ms
        elif sql.startswith(PERSONS_ROW) and now["person"] is None:
            asks[process] = True
    return done


def to_presses(presses, done):
    """Each transaction with the lock goes to the press of its person that it lies in. How many fit none."""
    for press in presses:
        press["saves"] = []
    of = defaultdict(list)
    for press in presses:
        of[press["person"]].append(press)
    lost = 0
    for one in sorted((one for one in done if one["got"] is not None), key=lambda one: one["end"]):
        fits = [press for press in of[one["person"]] if press["at"] - SLACK <= one["begin"] and one["end"] <= press["at"] + press["ms"] + SLACK]
        if fits:
            min(fits, key=lambda press: (len(press["saves"]), press["ms"]))["saves"].append(one)
        else:
            lost += 1
    return lost


def taken(spans, begin, end):
    """Which part of the time between these two one of the spans covers."""
    covered, until = 0.0, begin
    for first, last in sorted(spans):
        first, last = max(first, until), min(last, end)
        if last > first:
            covered, until = covered + last - first, last
    return covered / (end - begin)


def most_at_once(spans):
    """How many of them were open at the same time at most."""
    now = most = 0
    for _, step in sorted([(first, 1) for first, _ in spans] + [(last, -1) for _, last in spans]):
        now += step
        most = max(most, now)
    return most


def pairs(presses):
    """Of how many double presses both saves were open at the same time, and how many double presses there are."""
    all_ = defaultdict(list)
    for press in presses:
        if press["kind"] == "comment, pressed twice":
            all_[(press["round"], press["person"])] += [(one["begin"], one["end"]) for one in press["saves"]]
    return sum(most_at_once(spans) > 1 for spans in all_.values()), len(all_)


def moments(presses):
    """All presses at the same moment, by round and what was pressed."""
    all_ = defaultdict(list)
    for press in presses:
        all_[(press["round"], MOMENTS.get(press["kind"], "work"))].append(press)
    return all_


def look(presses, done):
    lost = to_presses(presses, done)
    held = [(one["got"], one["end"]) for one in done if one["got"] is not None]
    parts = {}
    for name, own in sorted(moments(presses).items()):
        begin, end = min(press["at"] for press in own), max(press["at"] + press["ms"] for press in own)
        spans = [(one["begin"], one["end"]) for one in done if one["got"] is not None and begin <= one["end"] and one["begin"] <= end]
        parts[name] = {"lock_taken": taken(held, begin, end), "ms": end - begin, "open": most_at_once(spans)}
    return parts, lost


def verdict(parts):
    """What LOCK.md says for these parts of the time. Written before the run."""
    most = 0.8 * len(parts)
    if sum(part["lock_taken"] >= 0.8 for part in parts.values()) >= most:
        return "the lock"
    if sum(part["lock_taken"] < 0.4 for part in parts.values()) >= most:
        return "not the lock"
    return "partly the lock"


def waited(presses):
    """How long the saves waited for the lock: the median, the longest, and how many waited at least a millisecond."""
    all_ = [one["waited"] for press in presses for one in press["saves"]]
    if not all_:
        return "no save with the lock"
    return f"a save waited for the lock {median(all_):.1f} ms in the median, {max(all_):.1f} ms at most, and {sum(one >= 1 for one in all_)} of {len(all_)} at least 1 ms"


def says(parts, saves, lost):
    """The verdict, or that there is none (LOCK.md, "When the run says nothing")."""
    if not saves or lost > 0.05 * saves:
        return f"no verdict, because {lost} of {saves} saves with the lock fit no press: this run says nothing"
    met = sum(part["open"] >= TOGETHER for part in parts.values())
    if met < 0.8 * len(parts):
        return f"no verdict, because only {met} of {len(parts)} moments had {TOGETHER} saves with the lock open at once: this run says nothing"
    return f"verdict: {verdict(parts)}"


def others(load, begin, end):
    """Threads that all programs but this run used between these two, on average."""
    own = [line["others"] for line in load if begin <= line["at"] <= end and line["others"] is not None]
    return mean(own) if own else None


def by_name(load, begin, end):
    """Those threads by the names in LOAD, and how many have none: programs that ended between two looks, small ones, and unknown names."""
    lines = [line for line in load if begin <= line["at"] <= end and "most" in line and line["others"] is not None]
    if not lines:
        return ""
    used = Counter()
    for line in lines:
        used.update({name: threads / len(lines) for name, threads in line["most"].items() if name != "another program"})
    rest = max(0, mean(line["others"] for line in lines) - sum(used.values()))
    return ", ".join([f"{name} {threads:.1f}" for name, threads in used.most_common()] + [f"without a name here {rest:.1f}"])


def counts_for(before, during):
    """What a run at this load can answer (LOCK.md, "When the run says nothing")."""
    if before > 4 or during is None or during > 4:
        return "the computer was busy: the verdict on the lock is for a computer with this load, and the run says nothing about the busy computer"
    return "the computer was quiet"


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("run")
    ask.add_argument("log")
    ask.add_argument("load", nargs="?")
    ask.add_argument("--keep")
    ask = ask.parse_args()
    read = lambda path: [json.loads(line) for line in Path(path).read_text(encoding="utf-8").splitlines()]
    presses = [line for line in read(ask.run) if "status" in line]
    done = transactions(Path(ask.log).read_text(encoding="utf-8", errors="replace").splitlines())
    parts, lost = look(presses, done)
    saves = sum(one["got"] is not None for one in done)
    print(f"{len(presses)} presses, {saves} saves with the lock, {lost} that fit no press")
    print("moment               lasted   the lock was taken   saves with the lock open at once")
    for (round_, what), part in parts.items():
        print(f"  round {round_}, {what:9} {part['ms']:6.0f} ms   {part['lock_taken']:4.0%}   {part['open']:18}")
    print("median of a press:      all    waits for the lock   has the lock   of that the commit   the rest")
    for kind in sorted({press["kind"] for press in presses}):
        own = [press for press in presses if press["kind"] == kind]
        sums = [(press["ms"], sum(one["waited"] for one in press["saves"]), sum(one["end"] - one["got"] for one in press["saves"]),
                 sum(one["commit"] for one in press["saves"])) for press in own]
        cells = [median(one[i] for one in sums) for i in range(4)] + [median(one[0] - one[1] - one[2] for one in sums)]
        print(f"  {kind:22} " + " ".join(f"{cell:8.1f} ms" for cell in cells))
    print(waited(presses))
    both, all_ = pairs(presses)
    print(f"both saves of a double press were open at once: {both} of {all_}")
    print(says(parts, saves, lost))
    if ask.load:
        load, begin = read(ask.load), min(press["at"] for press in presses)
        end = max(press["at"] + press["ms"] for press in presses)
        print(f"load of the last minute before the run: {load[0]['load']}; other programs, also ours that are not this run, while everybody saved: {others(load, begin, end):.1f} threads")
        if names := by_name(load, begin, end):
            print(f"of these: {names}")
        print(counts_for(load[0]["load"], others(load, begin, end)))
    if ask.keep:
        Path(ask.keep).write_text("".join(json.dumps(press) + "\n" for press in presses), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
