"""Prints the G2 tables from the raw files in results/. Runs anywhere.

    summary.py          the three runs of the first scripts
    summary.py again    the one run after the review, in results/again/

"One more" is what one more person adds: from 5 to 10 people, or from 1 to 5
for whole machines. Each cell is lowest / middle / highest of the runs, in MiB.
"""
import json, pathlib, statistics, sys

RAW = pathlib.Path(__file__).parent.joinpath("results", *sys.argv[1:])
MIB = 2**20
STAGES = ["0 pages", "10 pages", "100 pages"]
READ = {"server": lambda s: s["server"], "virtax": lambda s: s["module"],
        "group": lambda s: s["group"]["current"], "group, no idle files": lambda s: s["group"]["current"] - s["group"]["inactive_file"]}


def load(case):
    return [json.loads(path.read_text()) for path in sorted(RAW.glob(f"g2-{case}-run*.json"))]


def cell(values):
    return f"{min(values):.1f} / **{statistics.median(values):.1f}** / {max(values):.1f}" if values else "-"


def added(run, stage, read):
    base = run["before"]
    return (read(run[stage]) - (read(base) if base["group"] or read not in (READ["group"], READ["group, no idle files"]) else 0)) / MIB


def one_more(small, large, few, many, stage, read):
    return [(added(b, stage, read) - added(a, stage, read)) / (many - few) for a, b in zip(load(small), load(large))]


KINDS = [("Fork, 256 MiB", "forks-256M-{}-health", 5, 10, ["server", "virtax"]),
         ("Fork, 512 MiB", "forks-512M-{}-health", 5, 10, ["server", "virtax"]),
         ("Fork, 256 MiB, point warmed with pages", "forks-256M-{}-pages", 5, 10, ["server", "virtax"]),
         ("Whole machine, 256 MiB", "machines-256M-{}", 1, 5, ["server", "virtax"]),
         ("Whole machine, 512 MiB", "machines-512M-{}", 1, 5, ["server", "virtax"]),
         ("Container", "containers-{}", 5, 10, ["server", "group", "group, no idle files"])]

if __name__ == "__main__":
    print("### What one more person adds\n\n| | Counted by | " + " | ".join(STAGES) + " |\n|---|---|---|---|---|")
    for name, case, few, many, reads in KINDS:
        for read in reads:
            print(f"| {name} | {read} | " + " | ".join(
                cell(one_more(case.format(few), case.format(many), few, many, s, READ[read])) for s in STAGES) + " |")
    print("\n### Everything together, over the empty server\n\n| | People | Counted by | "
          + " | ".join(STAGES + ["asleep", "removed"]) + " |\n|---|---|---|---|---|---|---|---|")
    for name, case, few, many, reads in KINDS:
        for people in (1, 5, 10):
            runs = load(case.format(people))
            for read in reads if runs else []:
                print(f"| {name} | {people} | {read} | " + " | ".join(
                    cell([added(r, s, READ[read]) for r in runs if s in r and (r[s]["group"] or "group" not in read)])
                    for s in STAGES + ["asleep", "removed"]) + " |")
    print("\n### What a fork keeps for itself after 100 pages (virtax, KiB)\n")
    for size in ("256M", "512M"):
        own = [v / 1024 for r in load(f"forks-{size}-10-health") for v in r["own"]]
        print(f"- {size}: {len(own)} forks, {min(own):.0f} / {statistics.median(own):.0f} / {max(own):.0f}" if own else size)
    for path in sorted(RAW.glob("g2-room-*.json")):
        room = json.loads(path.read_text())
        print(f"- room {room['size']}: {room['forks at once, all answering']} forks, then: {room['virtax then says']}")
    calm = [s["calm"] for p in RAW.glob("g2-*run*.json") for s in json.loads(p.read_text()).values() if isinstance(s, dict) and "calm" in s]
    print(f"- readings: {len(calm)}, of these not calm after 25 s: {calm.count(False)}")
