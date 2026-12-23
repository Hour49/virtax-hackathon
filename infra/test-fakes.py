#!/usr/bin/env python3
"""The programs around our scripts, faked for test.sh: vx, ssh, systemctl, date, sleep.

It is one file with five names. $FAKE is the directory of one test case.
What goes wrong is chosen from outside:

    BREAK   calls that match this pattern fail without an answer
    LATER   calls that match it fail from the second one on
    MUTE    calls that match it succeed and say nothing
    LEAK    set: machines on different networks reach each other
    WOKEN   set: somebody wakes each machine again as soon as it sleeps
    FORGETS set: a machine wakes with the memory that its point had
"""
import fcntl, json, os, re, sys

HERE = os.environ["FAKE"]
NAME, ARGS = os.path.basename(sys.argv[0]), sys.argv[1:]
LINE = " ".join([NAME, *ARGS])
PLURAL = {"registry-credential": "credentials"}


def answer(text="", code=0):
    if text:
        print(text)
    sys.exit(code)


with open(f"{HERE}/log", "a") as log:
    log.write(f"key={os.environ.get('VIRTAX_API_KEY', '')} api={os.environ.get('VIRTAX_API', '')} {LINE}\n".replace("\n", " ") + "\n")
if os.environ.get("BREAK") and re.search(os.environ["BREAK"], LINE):
    print("the fake is told to fail", file=sys.stderr)
    answer(code=1)
if os.environ.get("LATER") and re.search(os.environ["LATER"], LINE):
    with open(f"{HERE}/log") as log:
        if sum(bool(re.search(os.environ["LATER"], line)) for line in log) > 1:
            answer(code=1)
if os.environ.get("MUTE") and re.search(os.environ["MUTE"], LINE):
    answer()

if NAME == "date":  # one second that never ends
    if ARGS == ["+%s"]:
        answer("1700000000")
    os.execv("/usr/bin/date", ["date", *ARGS])

if NAME == "sleep":
    answer()

if NAME == "systemctl":
    active = os.path.exists(f"{HERE}/vm-runs")
    answer("" if "--quiet" in ARGS else "active" if active else "inactive", 0 if active else 3)

if NAME == "ssh":
    if "poweroff" in LINE:
        os.path.exists(f"{HERE}/vm-runs") and os.remove(f"{HERE}/vm-runs")
    elif "tar -C" in LINE:
        sys.stdin.buffer.read()
    elif "cat ~/virtax" in LINE:
        answer("new-key-0123456789")
    elif "/var/lib/virtax" in LINE:
        answer(os.environ.get("INSTALLED", "yes"))
    answer()

# vx, with its things in one file.
store = open(f"{HERE}/state.json", "a+")
fcntl.flock(store, fcntl.LOCK_EX)
store.seek(0)
state = json.loads(store.read() or '{"things": {}, "count": 0}')
things = state["things"]


def save():
    store.seek(0)
    store.truncate()
    store.write(json.dumps(state))
    store.flush()


def flag(name):
    return ARGS[ARGS.index(name) + 1] if name in ARGS else None


def make(kind, **more):
    state["count"] += 1
    number = state["count"]
    thing = {"id": f"{kind[:3]}_{number}", "kind": kind, "label": flag("--label"), **more}
    things[thing["id"]] = thing
    save()
    return thing


def reaches(machine, target):
    """Whether `machine` gets an answer from `target`, an address without its port."""
    if target == "127.0.0.1":
        return True
    for other in things.values():
        if other["kind"] == "machine" and other["address"] == target:
            return other["phase"] == "running" and (other["net"] == machine["net"] or "LEAK" in os.environ)
    return target == "1.1.1.1" and not machine["closed"]


kind, verb, *rest = ARGS
if verb == "list":
    found = [t for t in things.values() if t["kind"] == kind and flag("--label") in (None, t["label"])
             and flag("--phase") in (None, t.get("phase"))]
    if kind == "machine":
        found = [{"wanted": t["phase"], **t} for t in found]
    answer(json.dumps({PLURAL.get(kind, kind + "s"): found}))
if verb == "create" and kind == "machine":
    source = things.get(flag("--point"))
    machine = make("machine", phase="running", net=flag("--net").split("=")[1], closed="--egress" in ARGS,
                   address=f"10.64.0.{state['count']}", mark=source and source["mark"], born_with=source and source["mark"])
    answer(json.dumps(machine))
if verb == "capture":
    answer(json.dumps(make("point", mark=things[rest[0]]["mark"])))
if verb in ("create", "from-image", "copy"):
    answer(json.dumps(make(kind, registry=rest[0])))
if verb == "wait" or (kind, verb) == ("node", "list"):
    answer()
if (kind, verb) == ("node", "get"):
    answer("Memory:         8 GiB\nMemory in use:  1 GiB\nMemory given:   2 GiB")
if rest and rest[0] not in things:
    print("there is no such thing", file=sys.stderr)
    answer(code=1)
thing = things[rest[0]]
if verb == "get":
    devices = [{"kind": "net", "address": thing.get("address")}]
    answer(json.dumps({**thing, "shape": {"devices": devices}, "disks": [{"name": "boot", "disk": "dsk_frozen"}]}))
if verb in ("hibernate", "wake", "stop"):
    if verb == "stop" and thing["phase"] == "hibernated":
        answer(code=1)
    thing["phase"] = {"hibernate": "hibernated", "wake": "running", "stop": "stopped"}[verb]
    thing["wanted"] = "running" if verb == "hibernate" and "WOKEN" in os.environ else thing["phase"]
    if verb == "wake" and "FORGETS" in os.environ:
        thing["mark"] = thing["born_with"]
    save()
    answer()
if verb == "remove":
    del things[rest[0]]
    save()
    answer()
if verb == "exec":
    words = ARGS[ARGS.index("--") + 1:]
    asked = " ".join(words)
    if thing["phase"] != "running":
        answer(code=1)
    if written := re.search(r"echo (\S+) >/dev/shm/mark", asked):
        thing["mark"] = written[1]
        save()
        answer()
    if words == ["cat", "/dev/shm/mark"]:
        answer(thing["mark"])
    addresses = re.findall(r"\d+\.\d+\.\d+\.\d+", asked)
    good = bool(addresses) and reaches(thing, addresses[0])
    if words[0] == "sh":
        answer("reached" if good else "blocked")
    answer("hello" if good else "", 0 if good else 1)
print(f"the fake does not know: {LINE}", file=sys.stderr)
answer(code=2)
