"""G1: can the data service tell two forks apart?

Every machine calls the doorman ten times a second from the moment it exists
and says its own host name. virtax gives a fork its own name when it starts, so
each call can be judged: is the machine that virtax reports the one that has
that name? Each machine also writes down every call it began and how it ended,
because a call that got no answer leaves no trace anywhere else. The machines
run a program of ours, so here the name is the truth that the doorman's answer
is held against. The doorman itself never uses it.
"""
from lib import *

CALLS = LIVE / "results" / "calls.jsonl"
LOOP = f"""n=0
while :; do
    read me </proc/sys/kernel/hostname; n=$((n + 1))
    echo "began $me $n" >>/calls
    got=$(wget -q -T 2 -O - "http://{DOORMAN}/whoami?me=$me&n=$n"); echo "ended $me $n $? $got" >>/calls
    usleep 100000
done"""
cycles = int(sys.argv[1]) if len(sys.argv) > 1 else 10
answers, names, at, diaries = {}, {}, {}, {}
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


def read_diary(machine):
    """How every call of this machine ended.

    A fork also has the lines that its source wrote before the point. If the
    point was taken in the middle of a call, the last of these calls is
    inherited: the fork ends it, but with the source's name in it.
    """
    began, ended, others = [], {}, []
    for line in vx("machine", "exec", machine, "--no-terminal", "--timeout", "10s", "--", "cat", "/calls",
                   parse=False).splitlines():
        what, me, number, *rest = line.split(" ", 4)
        if me != names[machine]:
            others.append(line)
        elif what == "began":
            began.append(int(number))
        else:
            ended[int(number)] = {"exit": int(rest[0]), "said": json.loads(rest[1]) if rest[0] == "0" else None}
    assert began == list(range(began[0], began[0] + len(began))) if began else True, (names[machine], "lines are missing")
    answered = {n: end["said"] for n, end in ended.items() if end["exit"] == 0}
    inherited = None
    if others and others[-1].startswith("began"):
        inherited = {"n": others[-1].split()[2], "ended": "still waiting"}
    elif others and machine != source:
        _, _, number, code, *said = others[-1].split(" ", 4)
        if code != "0":
            inherited = {"n": number, "ended": "no answer"}
        elif json.loads(said[0])["vm"] != source:
            inherited = {"n": number, "ended": "answered", "told": json.loads(said[0])["vm"]}
    diaries[machine] = {
        "name": names[machine], "asked": len(began), "answered": len(answered),
        "failed": sorted(n for n, end in ended.items() if end["exit"]), "still open": sorted(set(began) - set(ended)),
        "first own call": min(began, default=None), "first answered call": min(answered, default=None),
        "told another machine's ID": sorted(n for n, said in answered.items() if said["vm"] != machine),
        "told another address": sorted(n for n, said in answered.items() if said["address"] != at[machine]),
        "inherited call": inherited}


with Lab("g1") as lab:
    def remove(machine):
        read_diary(machine)
        lab.remove(machine)

    def add(name, make):
        machine = make(name)
        names[machine], at[machine] = name, address(machine)
        return machine

    home, one, two = (lab.network(n) for n in ("home", "one", "two"))
    none = ("--egress", "eth0=none")
    source = add("source", lambda n: lab.machine(lab.disk(f"{REGISTRY}/busybox:1.37"), n, home, "--memory", "256M",
                                                 *none, args=("sh", "-c", LOOP)))
    until(lambda: ask(source)["vm"])
    point = lab.point(source)
    first = add("fork-1", lambda n: lab.fork(point, n, one, *none))
    second = add("fork-2", lambda n: lab.fork(point, n, two, *none))

    answers["two forks, 50 calls each in turns"] = count([judge(ask(m), m) for _ in range(50) for m in (first, second)])

    # All that says who is calling, as control gets it: only the doorman's own two lines may be there.
    claims = {"X-Vm-Id": second, "x-vm-address": at[second], "X-Forwarded-For": at[second], "Forwarded": f"for={at[second]}"}
    truth = sorted([["x-vm-id", first], ["x-vm-address", at[first]]])
    forged = ask(first, *(word for claim in claims.items() for word in ("--header", ": ".join(claim))))
    past_the_doorman = json.loads(urllib.request.urlopen(urllib.request.Request(
        "http://127.0.0.1:9000/whoami?by=hand", headers=claims), timeout=5).read())
    answers["fork 1 claims to be fork 2 in four headers"] = {
        "reported": names.get(forged["vm"]), "right ID and address, and nothing else": forged.get("who") == truth,
        "control got": forged.get("who"),
        "the same claims without the doorman, to see that the check finds them": past_the_doorman["who"]}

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
        return {"verdict": tries[-1], "tries": tries}

    reuse, fresh, old = [], [], first
    for cycle in range(cycles):
        was = address(old)
        remove(old)
        gone = time.time()
        new = add(f"next-{cycle}", lambda n: lab.fork(point, n, f"{one}:{was}", *none))
        reuse.append({"address": was, "same address": address(new) == was, "removed": old, "gone at": gone,
                      "new": new, **first_answer(new, time.monotonic())})
        old = new
        other = add(f"fresh-{cycle}", lambda n: lab.fork(point, n, f"{two}:10.64.9.{cycle + 1}", *none))
        fresh.append({"address": f"10.64.9.{cycle + 1}", "new": other, **first_answer(other, time.monotonic())})
        remove(other)
    was = address(old)
    remove(old)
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
    for machine in (source, second, unasked):
        read_diary(machine)

    # Every call that reached control, held against the name the caller gave.
    with CALLS.open() as log:
        log.seek(begin)
        calls = [c for c in map(json.loads, log) if "me" in c["says"]]
    def is_inherited(call):
        """The answer to this call arrived in the machine that it names, as that machine's inherited call."""
        mine = diaries.get(call["vm"], {}).get("inherited call")
        return (call["says"]["me"] == names[source] and mine is not None and mine["ended"] == "answered"
                and mine["n"] == call["says"]["n"] and mine["told"] == call["vm"])
    other = [dict(c, reported=names.get(c["vm"], "?")) for c in calls if names.get(c["vm"]) != c["says"]["me"]]
    wrong = [c for c in other if not is_inherited(c)]
    removed = {r["removed"]: r["gone at"] for r in reuse}
    late = [c for c in calls if c["vm"] in removed and c["at"] > removed[c["vm"]]]
    arrived = {(c["says"]["me"], int(c["says"]["n"])) for c in calls}
    for diary in diaries.values():
        diary["failed, but control saw it"] = [n for n in diary["failed"] if (diary["name"], n) in arrived]
    total = lambda key: sum(d[key] if isinstance(d[key], int) else len(d[key]) for d in diaries.values())
    answers["all calls of the loops, as the callers saw them"] = {
        "machines": len(diaries), **{key: total(key) for key in (
            "asked", "answered", "failed", "still open", "told another machine's ID", "told another address",
            "failed, but control saw it")},
        "inherited calls": count([d["inherited call"]["ended"] for d in diaries.values() if d["inherited call"]]),
        "machines without an answer": {d["name"]: {k: d[k] for k in ("asked", "failed", "still open", "inherited call")}
                                       for d in diaries.values() if not d["answered"]}}
    answers["all calls of the loops, as control saw them"] = {
        "calls": len(calls), "machines": len({c["vm"] for c in calls}),
        "reported machine has another name": len(wrong),
        "inherited, has the source's name and is reported as the fork that sent it": len(other) - len(wrong),
        "reported address is another": sum(c["address"] != at.get(c["vm"]) for c in calls),
        "a removed machine reported": len(late)}
    answers["address used again"] = {
        "cycles": len(reuse), "same address": sum(r["same address"] for r in reuse),
        "first answer": count([r["verdict"] for r in reuse])}
    answers["address nobody had"] = {
        "first answer": count([r["verdict"] for r in fresh])}
    keep("g1", {"about": about(), "names": names, "addresses": at, "answers": answers, "calls of each machine": list(diaries.values()), "address used again": reuse, "address nobody had": fresh, "wrong": wrong, "inherited": [c for c in other if is_inherited(c)], "late": late})
    print(json.dumps(answers, indent=1))
