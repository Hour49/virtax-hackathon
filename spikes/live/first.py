"""How long does a new fork need until its network works?

    first.py out RUNS [MS]   the fork calls the doorman
    first.py in RUNS [MS]    the server calls a web server that runs in the fork
    first.py hand RUNS       as g1.py first did it: `vx machine exec`, 3 s for each try.
                             A try that hangs is looked at from outside meanwhile

Each run starts two forks: one on the address of the fork before it, and one on
an address nobody had. A try may take MS (200), and the next one follows at once.

"out": the fork's own loop waits in the point and calls from the moment the
machine has its new name, so no `vx machine exec` is in the measured time. It
writes down each try with the address it had. When a try got through is read
from control's clock, which is the server's, like the start of the fork.
"""
import socket
from lib import *

CALLS = LIVE / "results" / "calls.jsonl"
WAY = sys.argv[1]
LIMIT = 3 if WAY == "hand" else int(sys.argv[3]) / 1000 if len(sys.argv) > 3 else 0.2
LOOP = f"""mkdir /w; echo page >/w/index.html; httpd -p 8080 -h /w
read was </proc/sys/kernel/hostname; me=$was
while [ "$me" = "$was" ]; do usleep 2000; read me </proc/sys/kernel/hostname; done
n=0; code=1
while [ {WAY} = out ] && [ $code != 0 ] && [ $n -lt 100 ]; do
    n=$((n + 1)); read up rest </proc/uptime
    set -- $(ip -4 -o addr show eth0); from=${{4:-none}}
    timeout {LIMIT} wget -q -O /dev/null "http://{DOORMAN}/whoami?first=$me&n=$n"; code=$?
    read now rest </proc/uptime
    echo "$n $code $from $up $now" >>/tries
done
echo done >>/tries
sleep 1000000"""


def out(machine, name, begin):
    """The tries as the fork wrote them down, and when control got the one that was answered."""
    lines = until(lambda: (lambda text: text if text and "done" in text else None)(inside(machine, "cat", "/tries")))
    tries = [dict(zip(("try", "exit", "from", "began", "ended"), line.split())) for line in lines.splitlines()[:-1]]
    assert tries[-1]["exit"] == "0", tries
    with CALLS.open() as log:
        log.seek(begin)
        got = [c for c in map(json.loads, log) if c["says"].get("first") == name and c["says"]["n"] == tries[-1]["try"]]
    assert len(got) == 1 and got[0]["vm"] == machine, got
    return got[0]["at"], tries


def look(machine, seen):
    """The fork's address and its connections that wait for a first answer."""
    said = inside(machine, "sh", "-c", "ip -4 -o addr show eth0; cat /proc/net/tcp") or ""
    now, *lines = said.splitlines() or [""]
    dotted = lambda text: ".".join(str(b) for b in reversed(bytes.fromhex(text.split(":")[0])))
    rows = [line.split() for line in lines[1:]]
    seen.append({"address": now.split()[3:4], "waiting": [
        {"from": dotted(r[1]), "to": dotted(r[2]), "sent again": int(r[6], 16)} for r in rows if r[3] == "02"]})  # SYN_SENT


def by_hand(machine, name):
    tries, url = [], f"http://{DOORMAN}/whoami?hand={name}"
    while len(tries) < 10:
        began = time.time()
        seen = []
        looks = [threading.Timer(after, look, (machine, seen)) for after in (0.6, 2.2)]
        [timer.start() for timer in looks]
        said = inside(machine, "wget", "-q", "-T", "3", "-O", "-", url)
        ended = time.time()
        [timer.cancel() for timer in looks]
        [timer.join() for timer in looks]
        tries.append({"began": began, "ended": ended, "exit": "0" if said else "no answer", "seen meanwhile": seen})
        if said:
            assert json.loads(said)["vm"] == machine, said
            return tries[-1]["ended"], tries
    raise TimeoutError(tries)


def into(machine, where):
    tries = []
    while len(tries) < 1000:
        began = time.time()
        try:
            with socket.create_connection((where, 8080), LIMIT) as web:
                web.settimeout(LIMIT)
                web.sendall(b"GET / HTTP/1.0\r\n\r\n")
                said = web.recv(1000)
            assert said.startswith(b"HTTP/1."), said
            tries.append({"began": began, "ended": time.time(), "exit": "0"})
            return tries[-1]["ended"], tries
        except OSError as error:
            tries.append({"began": began, "ended": time.time(), "exit": repr(error)})
    raise TimeoutError(tries)


with Lab("first") as lab:
    home, one, two = (lab.network(n) for n in ("home", "one", "two"))
    none = ("--egress", "eth0=none")
    source = lab.machine(lab.disk(f"{REGISTRY}/busybox:1.37"), "source", home, "--memory", "256M", *none,
                         args=("sh", "-c", LOOP))
    until(lambda: get(f"http://{address(source)}:8080/", 1))
    point = lab.point(source)
    # The source stays until this fork has an address, so that no fork gets the
    # source's: that one is in the point already, and would work from the start.
    old = lab.fork(point, "before", one, *none)
    origin = address(source)
    lab.remove(source)

    def measure(name, net, kind):
        begin = CALLS.stat().st_size if CALLS.exists() else 0
        frozen = next(d["disk"] for d in vx("point", "get", point)["disks"] if d["name"] == "boot")
        asked = time.time()
        copy = vx("disk", "copy", frozen, "--name", name, "--label", lab.label)["id"]
        vx("disk", "wait", copy, parse=False)
        create = time.time()
        machine = lab.machine(copy, name, net, "--point", point, *none)
        running = time.time()
        where = address(machine)
        answered, tries = (out(machine, name, begin) if WAY == "out" else
                           by_hand(machine, name) if WAY == "hand" else into(machine, where))
        runs.append({"address": kind, "at": where, "tries": len(tries),
                     "ms from running to the answer": (answered - running) * 1000,
                     "ms from the create command to the answer": (answered - create) * 1000,
                     "ms from the create command to running": (running - create) * 1000,
                     "ms from copying the disk to the answer": (answered - asked) * 1000, "every try": tries})
        return machine

    runs = []
    for number in range(int(sys.argv[2])):
        was = address(old)
        lab.remove(old)
        old = measure(f"used-{number}", f"{one}:{was}", "used")
        assert address(old) == was != origin
        lab.remove(measure(f"new-{number}", f"{two}:10.64.9.{number + 1}", "new"))

    def table(chosen):
        return {"forks": len(chosen), "more than one try": sum(r["tries"] > 1 for r in chosen), "most tries": max(r["tries"] for r in chosen),
                **{key: spread([round(r[key], 1) for r in chosen]) for key in runs[0] if key.startswith("ms ")}}
    result = {"all": table(runs), **{f"{kind} address": table([r for r in runs if r["address"] == kind]) for kind in ("used", "new")}}
    keep(f"first-{WAY}-{round(LIMIT * 1000)}ms", {"about": about(), "limit of a try, s": LIMIT, "load of the VM at the end": os.getloadavg(), "result": result, "runs": runs})
    print(json.dumps(result, indent=1))
