"""G1: can the data service tell two forks apart?

Every machine calls the doorman ten times a second from the moment it exists
and says its own host name. virtax gives a fork its own name when it starts, so
each call can be judged: is the machine that virtax reports the one that has
that name? The machines run a program of ours, so here the name is the truth
that the doorman's answer is held against. The doorman itself never uses it.
"""
from lib import *

CALLS = LIVE / "results" / "calls.jsonl"
LOOP = f"while :; do wget -q -T 2 -O /dev/null \"http://{DOORMAN}/whoami?me=$(hostname)\"; usleep 100000; done"
cycles = int(sys.argv[1]) if len(sys.argv) > 1 else 10
answers, names = {}, {}
begin = CALLS.stat().st_size if CALLS.exists() else 0


def ask(machine, *flags):
    """What the doorman answers. No answer is not a wrong answer, so it is kept apart, with the reason."""
    try:
        said = vx("machine", "exec", machine, "--no-terminal", "--timeout", "10s", "--",
                  "wget", "-q", "-T", "3", "-O", "-", *flags, f"http://{DOORMAN}/whoami?by=hand", parse=False)
        return json.loads(said)
    except (Refused, ValueError) as error:
        return {"vm": None, "no answer": f"{type(error).__name__}: {error}"}


def judge(said, machine):
    if said["vm"] is None:
        return said["no answer"]
    return "right" if said["vm"] == machine else f"WRONG: {names.get(said['vm'], said['vm'])}"


def count(verdicts):
    return {verdict: verdicts.count(verdict) for verdict in sorted(set(verdicts))}


def refusal(make):
    try:
        make()
        return "NOT refused"
    except Refused as error:
        return str(error)


with Lab("g1") as lab:
    def add(name, make):
        machine = make(name)
        names[machine] = name
        return machine

    home, one, two = (lab.network(n) for n in ("home", "one", "two"))
    none = ("--egress", "eth0=none")
    source = add("source", lambda n: lab.machine(lab.disk(f"{REGISTRY}/busybox:1.37"), n, home, "--memory", "256M",
                                                 *none, args=("sh", "-c", LOOP)))
    until(lambda: ask(source)["vm"])
    point = lab.point(source)
    first = add("fork-1", lambda n: lab.fork(point, n, one, *none))
    second = add("fork-2", lambda n: lab.fork(point, n, two, *none))
    at = {first: address(first), second: address(second)}

    answers["two forks, 50 calls each in turns"] = count([judge(ask(m), m) for _ in range(50) for m in (first, second)])

    forged = ask(first, "--header", f"X-Vm-Id: {second}", "--header", f"x-vm-address: {at[second]}",
                 "--header", f"X-Forwarded-For: {at[second]}", "--header", f"Forwarded: for={at[second]}")
    answers["fork 1 claims to be fork 2 in four headers"] = {
        "reported": names.get(forged["vm"]), "right": forged["vm"] == first,
        "claims that got through": forged.get("other_x_headers")}

    # From its own address first: this shows that this way of asking works.
    def raw(source_address):
        return inside(first, "sh", "-c", "(printf 'GET /whoami?by=raw HTTP/1.0\\r\\n\\r\\n'; sleep 1) | "
                      f"nc -s {source_address} -w 3 {DOORMAN} 80") or ""
    inside(first, "ip", "addr", "add", f"{at[second]}/32", "dev", "eth0")
    own, stolen = raw(at[first]), raw(at[second])
    inside(first, "ip", "addr", "del", f"{at[second]}/32", "dev", "eth0")
    answers["fork 1, as root, sends from fork 2's address"] = {
        "from its own address it is told apart": first in own, "answer to the stolen address": stolen or "none"}

    answers["a new machine asks for the address of the running fork 2"] = refusal(
        lambda: lab.fork(point, "thief", f"{one}:{at[second]}", *none))
    vx("machine", "hibernate", second, "--wait", parse=False)
    answers["the same while fork 2 sleeps"] = refusal(
        lambda: lab.fork(point, "thief", f"{one}:{at[second]}", *none))
    vx("machine", "wake", second, "--wait", parse=False)

    # The server itself is no machine.
    try:
        answers["a caller that is no machine"] = get(f"http://{DOORMAN}/whoami")[0]
    except urllib.error.HTTPError as error:
        answers["a caller that is no machine"] = error.code

    # An address that is used again: a fork goes, and the next one gets its
    # address. "Running" does not mean that its network is up, so each new fork
    # is asked until it answers, and every try is kept. Next to it, forks that
    # get an address nobody had, to see whether the used address matters.
    def first_answer(machine, start):
        tries = []
        while time.monotonic() - start < 20:
            tries.append(judge(ask(machine), machine))
            if "no answer" not in tries[-1] and "Refused" not in tries[-1]:
                break
        return {"verdict": tries[-1], "ms after running": round((time.monotonic() - start) * 1000), "tries": tries}

    reuse, fresh, old = [], [], first
    for cycle in range(cycles):
        was = address(old)
        lab.remove(old)
        gone = time.time()
        new = add(f"next-{cycle}", lambda n: lab.fork(point, n, f"{one}:{was}", *none))
        reuse.append({"address": was, "same address": address(new) == was, "removed": old, "gone at": gone,
                      "new": new, **first_answer(new, time.monotonic())})
        old = new
        other = add(f"fresh-{cycle}", lambda n: lab.fork(point, n, f"{two}:10.64.9.{cycle + 1}", *none))
        fresh.append({"address": f"10.64.9.{cycle + 1}", "new": other, **first_answer(other, time.monotonic())})
        lab.remove(other)
    was = address(old)
    lab.remove(old)
    unasked = add("unasked", lambda n: lab.fork(point, n, one, *none))
    answers["without asking for it, the next fork gets the old address"] = address(unasked) == was

    sleeps = []
    for _ in range(cycles):
        vx("machine", "hibernate", second, "--wait", parse=False)
        vx("machine", "wake", second, "--wait", parse=False)
        sleeps.append(judge(ask(second), second))
    answers["right after sleep and wake"] = count(sleeps)

    # The other way: the server calls a machine that may send nothing out.
    web = add("web", lambda n: lab.machine(lab.disk(f"{REGISTRY}/busybox:1.37"), n, home, "--memory", "256M", *none,
              args=("sh", "-c", "mkdir /w; echo page >/w/index.html; exec httpd -f -p 8080 -h /w")))
    where = address(web)
    answers["the server calls a machine's port, egress none"] = until(
        lambda: get(f"http://{where}:8080/", 2))[1].decode().strip()
    answers["a machine calls the server's own port 9001 directly"] = inside(
        second, "wget", "-q", "-T", "3", "-O", "-", "http://10.0.2.15:9001/v1/me") or "no answer"
    time.sleep(1)

    # Every call of the loops, held against the name the caller gave.
    with CALLS.open() as log:
        log.seek(begin)
        calls = [c for c in map(json.loads, log) if "me" in c["says"]]
    wrong = [dict(c, reported=names.get(c["vm"], "?")) for c in calls if names.get(c["vm"]) != c["says"]["me"]]
    removed = {r["removed"]: r["gone at"] for r in reuse}
    late = [c for c in calls if c["vm"] in removed and c["at"] > removed[c["vm"]]]
    answers["all calls of the loops"] = {
        "calls": len(calls), "machines": len({c["vm"] for c in calls}),
        "reported machine has another name": len(wrong), "a removed machine reported": len(late)}
    answers["address used again"] = {
        "cycles": len(reuse), "same address": sum(r["same address"] for r in reuse),
        "first answer": count([r["verdict"] for r in reuse]),
        "ms from running to the first answer": spread([r["ms after running"] for r in reuse])}
    answers["address nobody had"] = {
        "first answer": count([r["verdict"] for r in fresh]),
        "ms from running to the first answer": spread([r["ms after running"] for r in fresh])}
    keep("g1", {"about": about(), "names": names, "answers": answers, "address used again": reuse, "address nobody had": fresh, "wrong": wrong, "late": late})
    print(json.dumps(answers, indent=1))
