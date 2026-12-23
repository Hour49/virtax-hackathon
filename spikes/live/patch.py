"""PHP after a patch: is a changed file served at once, and what does it cost?

    patch.py RUNS

Each run takes a new fork of the PHP stand-in, asks it for pages until its
memory is calm, writes a changed page into it, and asks again. No restart.
"""
import re
from lib import *

exec((LIVE / "g2.py").read_text().split('if sys.argv[1] == "room"')[0].split("from lib import *")[1])

PAGE = "/app/pages/assignments.php"
runs = []
with Lab("patch") as lab:
    point = template(lab, "256M", "health")
    for number in range(int(sys.argv[1])):
        machine = lab.fork(point, f"patched-{number}", lab.network(f"person-{number}"), "--egress", "eth0=none")
        where = address(machine)
        healthy(where)
        ask(where, 0, 60)
        kib = lambda: own()[machine] / 1024
        calm = kib()
        ask(where, 0, 60)
        same = kib()
        old = inside(machine, "cat", PAGE)
        new = old.replace("'All assignments'", f"'Changed {number}'")
        assert new != old
        (LIVE / "changed.php").write_text(new)
        vx("machine", "fs", "write", machine, PAGE, "--input", LIVE / "changed.php", parse=False)
        written = time.monotonic()
        wrote = kib()
        tries = 1
        while f"Changed {number}".encode() not in get(f"http://{where}/assignments")[1]:
            tries += 1
        served = time.monotonic()
        # Every one of the 4 processes has to have it, and no page may be the old one again.
        stale = sum(f"Changed {number}".encode() not in get(f"http://{where}/assignments")[1] for _ in range(40))
        ask(where, 0, 60)
        runs.append({"tries until it was served": tries, "ms from written to served": (served - written) * 1000,
                     "old pages after that, of 40": stale, "KiB of its own before": calm,
                     "KiB added by 60 more pages, no patch": same - calm, "KiB added by writing the file": wrote - same,
                     "KiB added by the patch, with 101 pages after it": kib() - same})
        lab.remove(machine)
(LIVE / "changed.php").unlink()
result = {key: spread([run[key] for run in runs]) for key in runs[0]}
keep("patch", {"about": about(), "result": result, "runs": runs})
print(json.dumps(result, indent=1))
