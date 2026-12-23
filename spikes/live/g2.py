"""G2: how many forks run at once, and what does each really cost?

    g2.py grid RUN      forks, separately started machines and containers
    g2.py again RUN     only 5 and 10 forks of 256 MiB, and 5 and 10 containers
    g2.py room SIZE     forks until virtax refuses, each answering 100 pages
    g2.py smoke         one person each way, nothing kept

The app is a stand-in (php/), not the class app. Memory is read in two ways that
never count a shared page twice: the server's own total, and what virtax's
kernel module holds. Nothing else may run on the server meanwhile.
"""
import re
from lib import *

IMAGE = f"{REGISTRY}/standin:spike"
SLICE = pathlib.Path("/sys/fs/cgroup/live.slice")
# The rows of each page and the id of its last one, from the data in control.py.
# /missing has the most missing work first. Ana, first in the list of people,
# misses only every fifth assignment.
PAGES = {"/assignments": (40, b"assignment-40"), "/messages": (60, b"message-60"), "/missing": (6, b"person-ana")}
MIB = 2**20


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout.strip()


def held():
    return json.loads(run("sudo", str(LIVE / "bin/virtax-module-look"), "held"))["in_memory"]


def own():
    listed = json.loads(run("sudo", str(LIVE / "bin/virtax-module-look"), "regions"))["machines"]
    return {machine: sums["held"] for machine, sums in listed.items()}


def meminfo():
    lines = (line.split() for line in open("/proc/meminfo"))
    return {words[0][:-1]: int(words[1]) * 1024 for words in lines}


def sample():
    """The memory in use once it has stopped moving, at most 25 seconds later."""
    run("sync")
    last, end, calm = None, time.monotonic() + 25, 0
    while calm < 3 and time.monotonic() < end:
        info = meminfo()
        now = (info["MemTotal"] - info["MemAvailable"], held())
        calm = calm + 1 if last and all(abs(a - b) < MIB for a, b in zip(now, last)) else 0
        last = now
        time.sleep(0.5)
    group = None
    if SLICE.exists():
        stat = dict(line.split() for line in (SLICE / "memory.stat").read_text().splitlines())
        group = {"current": int((SLICE / "memory.current").read_text()),
                 **{key: int(stat[key]) for key in ("anon", "file", "kernel", "inactive_file")}}
    return {"server": last[0], "module": last[1], "group": group, "calm": calm >= 3,
            "MemFree": info["MemFree"], "Cached": info["Cached"], "Slab": info["Slab"]}


def complete(body, rows, last):
    """Every row is there, the last one is the right one, and the page has its end."""
    found = re.findall(rb'<tr id="([^"]+)">', body)
    return len(found) == rows and found[-1] == last and body.endswith(b"</table></main></body></html>")


def ask(where, first, count):
    """`count` pages, one after the other, each checked to be complete."""
    for number in range(first, first + count):
        path, (rows, last) = list(PAGES.items())[number % len(PAGES)]
        status, body = get(f"http://{where}{path}")
        assert status == 200 and complete(body, rows, last), (where, path, status, body[-200:])


def healthy(where):
    until(lambda: get(f"http://{where}/health", 2)[1] == b"ok\n")


def measure(start, sleep, remove):
    """One set of people from nothing to nothing."""
    result = {"before": sample()}
    begin = time.monotonic()
    people = start()
    result["seconds until all were healthy"] = time.monotonic() - begin
    result["0 pages"] = sample()
    begin = time.monotonic()
    together(lambda where: ask(where, 0, 10), people)
    result["10 pages"] = sample()
    together(lambda where: ask(where, 10, 90), people)
    result["100 pages"] = sample()
    result["own"] = sorted(own().values())
    if sleep:
        sleep()
        result["asleep"] = sample()
    remove()
    result["removed"] = sample()
    return result


ENVIRONMENT = ("--env", f"DATA=http://{DOORMAN}")


def boot(lab):
    """A disk with the image. It is fetched once for each run, and copied after that."""
    if not hasattr(lab, "image"):
        lab.image = lab.disk(IMAGE)
    copy = vx("disk", "copy", lab.image, "--name", "copy", "--label", lab.label)["id"]
    vx("disk", "wait", copy, parse=False)
    return copy


def whole(lab, size, name, net):
    return lab.machine(boot(lab), name, net, "--memory", size, "--egress", "eth0=none", *ENVIRONMENT)


def template(lab, size, warm):
    """A clean point, warmed as spec 07 says, and the machine it came from gone."""
    points = lab.__dict__.setdefault("points", {})
    if (size, warm) in points:
        return points[size, warm]
    source = whole(lab, size, "template", lab.network("template"))
    where = address(source)
    healthy(where)
    for _ in range(20):
        healthy(where)
    if warm == "pages":
        ask(where, 0, 40)
    point = lab.point(source)
    lab.remove(source)
    points[size, warm] = point
    return point


def forks(lab, size, count, warm="health"):
    point = template(lab, size, warm)
    nets = [lab.network(f"person-{n}") for n in range(count)]
    made = []

    def start():
        together(lambda n: made.append(lab.fork(point, f"person-{n}", nets[n], "--egress", "eth0=none")), range(count))
        where = [address(m) for m in made]
        together(healthy, where)
        return where
    return measure(start, lambda: together(lambda m: vx("machine", "hibernate", m, "--wait", parse=False), made),
                   lambda: lab.remove(*made))


def machines(lab, size, count):
    nets = [lab.network(f"person-{n}") for n in range(count)]
    made = []

    def start():
        together(lambda n: made.append(whole(lab, size, f"person-{n}", nets[n])), range(count))
        where = [address(m) for m in made]
        together(healthy, where)
        return where
    return measure(start, None, lambda: lab.remove(*made))


def containers(_, count):
    made = []

    def start():
        for _ in range(count):
            made.append(run("sudo", "podman", "run", "-d", "-q", "--cgroup-parent=live.slice", "--memory=512m", "--cpus=1",
                            "--label", "lab=containers", "-e", "DATA=http://10.0.2.15:9001", "--tls-verify=false", IMAGE))
        where = [run("sudo", "podman", "inspect", "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}", c) for c in made]
        together(healthy, where)
        return where

    def remove():
        run("sudo", "podman", "rm", "-f", "-t", "1", *made)
        made.clear()
    try:
        return measure(start, None, remove)
    finally:
        if made:
            remove()


def room(size):
    """Forks until virtax says no. Each answers 100 pages before the next starts."""
    with Lab("room") as lab:
        point = template(lab, size, "health")
        before, made, refusal = sample(), [], None
        while refusal is None:
            net = lab.network(f"person-{len(made)}")
            try:
                machine = lab.fork(point, f"person-{len(made)}", net, "--egress", "eth0=none", limit=20)
            except (Refused, subprocess.TimeoutExpired) as error:
                refusal = str(error)[-300:]
                break
            healthy(address(machine))
            ask(address(machine), 0, 100)
            made.append(machine)
        everyone = [address(m) for m in made]
        together(lambda where: ask(where, 0, 6), everyone)
        return {"forks at once, all answering": len(made), "virtax then says": refusal, "before": before, "after": sample(),
                "node": vx("node", "get", "worker-0", parse=False)}


if sys.argv[1] == "room":
    keep(f"g2-room-{sys.argv[2]}", {"about": about(), "size": sys.argv[2], **room(sys.argv[2])})
elif sys.argv[1] == "smoke":
    with Lab("smoke") as lab:
        for work, words in ((forks, ("256M", 1)), (machines, ("256M", 1)), (containers, (1,))):
            begin = time.monotonic()
            result = work(lab, *words)
            print(work.__name__, f"{time.monotonic() - begin:.0f} s", {
                key: (value["server"] // MIB, value["module"] // MIB, (value["group"] or {}).get("current", 0) // MIB, value["calm"])
                for key, value in result.items() if isinstance(value, dict)})
else:
    number = int(sys.argv[2])
    cases = [("forks", s, n, "health") for s in ("256M", "512M") for n in (1, 5, 10)]
    cases += [("forks", "256M", 10, "pages"), ("forks", "256M", 5, "pages")]
    cases += [("machines", s, n) for s in ("256M", "512M") for n in (1, 5)]
    cases += [("containers", n) for n in (1, 5, 10)]
    if sys.argv[1] == "again":
        cases = [("forks", "256M", 5, "health"), ("forks", "256M", 10, "health"), ("containers", 5), ("containers", 10)]
    turn = number * 5 % len(cases)  # each run in another order
    with Lab("grid") as lab:
        boot(lab)
        for size, warm in sorted({(case[1], case[3]) for case in cases if case[0] == "forks"}):
            template(lab, size, warm)
        for case in cases[turn:] + cases[:turn]:
            begin = time.monotonic()
            result = globals()[case[0]](lab, *case[1:])
            name = "-".join(map(str, case))
            keep(f"g2-{name}-run{number}", {"about": about(), "case": case, **result})
            print(f"{name}: {time.monotonic() - begin:.0f} s", flush=True)
