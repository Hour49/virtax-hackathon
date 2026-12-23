"""What the experiments share. Runs inside the VM."""
import json, os, pathlib, platform, random, statistics, subprocess, sys, threading, time, urllib.error, urllib.request

HOME = pathlib.Path.home()
LIVE = HOME / "live"
DOORMAN = "10.64.255.201"
REGISTRY = "10.0.2.15:5000"
ENV = dict(os.environ, VIRTAX_API="10.0.2.15",
           VIRTAX_API_KEY=(HOME / "virtax/.virtax-state/api-key").read_text().strip())


class Refused(Exception):
    pass


def vx(*words, limit=60, parse=True):
    done = subprocess.run([str(LIVE / "bin/vx"), *map(str, words)] + (["--json"] if parse else []), env=ENV,
                          capture_output=True, text=True, timeout=limit, stdin=subprocess.DEVNULL)
    if done.returncode:
        raise Refused((done.stdout + done.stderr).strip()[-600:])
    if not parse:
        return done.stdout
    return json.loads(done.stdout) if done.stdout.strip() else None


class Lab:
    """Makes things with one label, and removes everything with that label."""

    def __init__(self, name):
        self.label = f"lab={name}-{random.randrange(10**16):016}"
        self.name = name

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.clean()

    def network(self, name):
        return vx("network", "create", "--name", name, "--label", self.label)["id"]

    def disk(self, image):
        disk = vx("disk", "from-image", image, "--name", "boot", "--label", self.label)["id"]
        vx("disk", "wait", disk, parse=False, limit=180)
        return disk

    def machine(self, disk, name, net, *flags, args=(), limit=60):
        words = ["machine", "create", disk, "--name", name, "--label", self.label, "--net", f"eth0={net}",
                 "--wait", "--json", *flags] + (["--", *args] if args else [])
        return json.loads(vx(*words, parse=False, limit=limit))["id"]

    def point(self, machine):
        point = vx("machine", "capture", machine, "--label", self.label)["id"]
        vx("point", "wait", point, parse=False)
        return point

    def fork(self, point, name, net, *flags, limit=60):
        frozen = next(d["disk"] for d in vx("point", "get", point)["disks"] if d["name"] == "boot")
        copy = vx("disk", "copy", frozen, "--name", name, "--label", self.label)["id"]
        vx("disk", "wait", copy, parse=False)
        return self.machine(copy, name, net, "--point", point, *flags, limit=limit)

    def ids(self, kind):
        found = vx(kind, "list", "--label", self.label)
        return [thing["id"] for things in found.values() if isinstance(things, list) for thing in things]

    def remove(self, *machines):
        def one(machine):
            try:
                vx("machine", "stop", machine, "--force", "--wait", parse=False)
            except Refused:
                pass  # it sleeps, and a sleeping machine is removed as it is
            vx("machine", "remove", machine, "--disks", "all", parse=False)
        together(one, machines)

    def clean(self):
        self.remove(*self.ids("machine"))
        for kind in ("point", "disk", "network"):
            for thing in self.ids(kind):
                vx(kind, "remove", thing, parse=False)
        left = {kind: self.ids(kind) for kind in ("machine", "point", "disk", "network")}
        assert not any(left.values()), left


def together(work, things):
    failures = []

    def run(thing):
        try:
            work(thing)
        except Exception as error:  # raised below, after the others have ended
            failures.append(error)
    threads = [threading.Thread(target=run, args=(thing,)) for thing in things]
    [t.start() for t in threads]
    [t.join() for t in threads]
    if failures:
        raise failures[0]


def address(machine):
    def find(value):
        if isinstance(value, dict):
            if isinstance(value.get("address"), str) and value["address"].startswith("10."):
                yield value["address"]
            for inner in value.values():
                yield from find(inner)
        elif isinstance(value, list):
            for inner in value:
                yield from find(inner)
    return next(find(vx("machine", "get", machine)))


def inside(machine, *command, limit="10s"):
    """What a command in the machine printed, or None if it failed."""
    try:
        return vx("machine", "exec", machine, "--no-terminal", "--timeout", limit, "--", *command, parse=False)
    except Refused:
        return None


def get(url, limit=10):
    with urllib.request.urlopen(url, timeout=limit) as answer:
        return answer.status, answer.read()


def until(check, limit=30, every=0.02):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        try:
            found = check()
            if found:
                return found
        except OSError:
            pass
        time.sleep(every)
    raise TimeoutError("waited in vain")


def spread(values):
    return {"runs": len(values), "lowest": min(values), "middle": statistics.median(values), "highest": max(values)}


def about():
    return {"when": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "where": "nested VM, not for publishing",
            "virtax": vx("version", parse=False).strip(), "kernel": platform.release(),
            "cpus": os.cpu_count(), "command": " ".join(sys.argv)}


def keep(name, result):
    path = LIVE / "results" / "again" / f"{name}.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(json.dumps(result, indent=1) + "\n")
    print("kept", path)
