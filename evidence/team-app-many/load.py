#!/usr/bin/env -S python3 -I
"""Once a second: the load of this computer, and how many threads are busy with our run and with anything else.

evidence/team-app-many/load.py FILE.jsonl CGROUP      # until it is ended

CGROUP is the folder of the Docker that the run uses, below /sys/fs/cgroup. Our run is that Docker and the program whole_wish."""
import json
import os
import sys
import time
from pathlib import Path

HERTZ = os.sysconf("SC_CLK_TCK")


def busy():
    """Seconds that all threads together have worked since the start of the computer."""
    user, nice, system, _idle, _wait, irq, soft, steal = map(int, Path("/proc/stat").read_text().split("\n")[0].split()[1:9])
    return (user + nice + system + irq + soft + steal) / HERTZ


def of_the_docker(folder):
    lines = (Path(folder) / "cpu.stat").read_text().splitlines()
    return int(next(line for line in lines if line.startswith("usage_usec")).split()[1]) / 1e6


def of_the_program():
    seconds = 0
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            name, rest = stat.read_text().split("(", 1)[1].rsplit(")", 1)
        except (OSError, IndexError):
            continue
        if name.startswith("whole_wish"):
            seconds += sum(map(int, rest.split()[11:13]))
    return seconds / HERTZ


def main():
    _, file, folder = sys.argv
    last = None
    with open(file, "w", encoding="utf-8") as out:
        while True:
            now = (time.time(), busy(), of_the_docker(folder), of_the_program())
            line = {"at": round(now[0] * 1000), "load": float(Path("/proc/loadavg").read_text().split()[0]), "ours": None, "others": None}
            if last:
                # The program can have ended since the last look.
                whole, docker, program = (max(0, (new - old) / (now[0] - last[0])) for new, old in zip(now[1:], last[1:]))
                line["ours"] = round(docker + program, 2)
                line["others"] = round(max(0, whole - docker - program), 2)
            print(json.dumps(line), file=out, flush=True)
            last = now
            time.sleep(1)


if __name__ == "__main__":
    main()
