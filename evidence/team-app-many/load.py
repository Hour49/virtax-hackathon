#!/usr/bin/env -S python3 -I
"""Once a second: the load of this computer, how many threads are busy with our run and with anything else, and with what.

evidence/team-app-many/load.py FILE.jsonl CGROUP      # until it is ended

CGROUP is the folder of the Docker that the run uses, below /sys/fs/cgroup. Our run is that Docker and the program whole_wish.
A program that begins and ends between two looks has no name here. It counts all the same."""
import json
import os
import re
import sys
import time
from collections import Counter
from pathlib import Path

HERTZ = os.sysconf("SC_CLK_TCK")
# The file is public, and other projects use this computer. So only these names are written down. They don't say whose work it was.
KNOWN = {"bash", "cargo", "cc", "chrome", "claude", "containerd", "dockerd", "ffmpeg", "firefox", "git", "ld", "node", "php", "postgres",
         "python", "rustc", "uv"}


def busy():
    """Seconds that all threads together have worked since the start of the computer."""
    user, nice, system, _idle, _wait, irq, soft, steal = map(int, Path("/proc/stat").read_text().split("\n")[0].split()[1:9])
    return (user + nice + system + irq + soft + steal) / HERTZ


def of_the_docker(folder):
    lines = (Path(folder) / "cpu.stat").read_text().splitlines()
    return int(next(line for line in lines if line.startswith("usage_usec")).split()[1]) / 1e6


def programs():
    """Of each process its name and the seconds that it has worked."""
    all_ = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            name, rest = stat.read_text().split("(", 1)[1].rsplit(")", 1)
        except (OSError, IndexError):
            continue
        all_[int(stat.parent.name)] = (name, sum(map(int, rest.split()[11:13])) / HERTZ)
    return all_


def is_our_run(name):
    return name.startswith("whole_wish")


def is_in(folder, process):
    try:
        group = Path(f"/proc/{process}/cgroup").read_text().strip().removeprefix("0::")
    except OSError:
        return False
    return (group + "/").startswith(folder.removeprefix("/sys/fs/cgroup").rstrip("/") + "/")


def most(last, now, seconds, is_in_our_docker):
    """The three names that kept the most threads busy since the last look, without our run."""
    used = Counter()
    for process, (name, worked) in now.items():
        threads = (worked - last.get(process, (name, 0.0))[1]) / seconds
        if threads >= 0.1 and not is_our_run(name) and not is_in_our_docker(process):
            name = re.sub(r"[\d.]+$", "", name)
            used[name if name in KNOWN else "another program"] += threads
    return {name: round(threads, 2) for name, threads in used.most_common(3)}


def main():
    _, file, folder = sys.argv
    last = None
    with open(file, "w", encoding="utf-8") as out:
        while True:
            at, all_ = time.time(), programs()
            now = (at, busy(), of_the_docker(folder), sum(worked for name, worked in all_.values() if is_our_run(name)))
            line = {"at": round(now[0] * 1000), "load": float(Path("/proc/loadavg").read_text().split()[0]), "ours": None, "others": None, "most": {}}
            if last:
                # The program can have ended since the last look.
                whole, docker, program = (max(0, (new - old) / (now[0] - last[0])) for new, old in zip(now[1:], last[1:]))
                line["ours"] = round(docker + program, 2)
                line["others"] = round(max(0, whole - docker - program), 2)
                line["most"] = most(processes, all_, now[0] - last[0], lambda process: is_in(folder, process))
            print(json.dumps(line), file=out, flush=True)
            last, processes = now, all_
            time.sleep(1)


if __name__ == "__main__":
    main()
