#!/usr/bin/env python3
"""vx, faked with Docker, so that test.sh can try start.sh and try.sh without virtax. It knows only the commands and flags that
they use, as docs.virtax.dev/reference/vx has them. A machine is a container, and a point is a copy of its files: Docker can't
copy running programs, so a fork starts again here, and its times mean nothing.

    BREAK   calls that match this pattern fail
    REFUSE  of each command, the first call that matches is refused for now
    SPOIL   "PATTERN=>COMMAND" on each line: after a call that matches, the command runs in that machine
    OPEN    set: machines reach the internet

It has room for two machines, because the scripts promise not to need more.
"""
import fcntl, json, os, re, socket, subprocess, sys

HERE, ARGS = os.environ["FAKE"], sys.argv[1:]
LINE = " ".join(ARGS)
NAMED = {"--name": 1, "--label": 1, "--json": 0}
FLAGS = {
    "network create": NAMED, "disk from-image": NAMED, "disk copy": NAMED, "machine capture": NAMED,
    "machine create": {**NAMED, "--point": 1, "--cpus": 1, "--memory": 1, "--net": 1, "--egress": 1, "--wait": 0},
    "machine exec": {"--no-terminal": 0, "--timeout": 1}, "machine logs": {"--follow": 0, "--tail": 1},
    "machine tunnel": {"--listen": 1}, "machine stop": {"--force": 0, "--wait": 0}, "machine remove": {"--disks": 1},
    "machine list": {"--label": 1, "--phase": 1, "--json": 0},
    **{f"{kind} list": {"--label": 1, "--json": 0} for kind in ("disk", "point", "network")},
    **{f"{kind} get": {"--json": 0} for kind in ("disk", "point", "machine", "node")},
    **{f"{kind} {verb}": {} for kind in ("disk", "point", "network") for verb in ("wait", "remove")},
    "cluster version": {}, "cluster pool": {}, "version": {},
}


def stop(text, code=1):
    print(f"error: {text}", file=sys.stderr)
    sys.exit(code)


def docker(*words):
    done = subprocess.run(["docker", *words], capture_output=True, text=True)
    if done.returncode:
        stop(f"docker {' '.join(words)}: {done.stderr.strip()}")
    return done.stdout.strip()


def spoil(machine):
    for rule in os.environ.get("SPOIL", "").splitlines():
        pattern, _, command = rule.partition("=>")
        if re.search(pattern, LINE):
            docker("exec", machine, "sh", "-c", command)


with open(f"{HERE}/calls", "a") as calls:
    calls.write(LINE.replace("\n", " ") + "\n")
if os.environ.get("BREAK") and re.search(os.environ["BREAK"], LINE):
    stop("the fake is told to fail")
if os.environ.get("REFUSE") and re.search(os.environ["REFUSE"], LINE) and not os.path.exists(f"{HERE}/refused-{ARGS[1]}"):
    open(f"{HERE}/refused-{ARGS[1]}", "w").close()
    if ARGS[1] == "create":
        stop("no worker has room for the machine")
    stop("another worker has not let the disk go yet", 4)

command = ARGS[0] if ARGS[:1] == ["version"] else " ".join(ARGS[:2])
if command not in FLAGS:
    stop(f"the fake does not know: {LINE}", 2)
words, given, rest = [], {}, ARGS[len(command.split()):]
while rest:
    word = rest.pop(0)
    if word == "--":
        break
    if not word.startswith("--"):
        words.append(word)
    elif word not in FLAGS[command]:
        stop(f"no such flag of {command}: {word}", 2)
    else:
        given[word] = rest.pop(0) if FLAGS[command][word] else True
kind, _, verb = command.partition(" ")

store = open(f"{HERE}/state.json", "a+")


def things(change=None):
    fcntl.flock(store, fcntl.LOCK_EX)
    store.seek(0)
    found = json.loads(store.read() or "{}")
    if change:
        change(found)
        store.seek(0)
        store.truncate()
        store.write(json.dumps(found))
        store.flush()
    fcntl.flock(store, fcntl.LOCK_UN)
    return found


def make(what, thing_id=None, **more):
    thing_id = thing_id or f"{ {'machine': 'mch', 'disk': 'dsk', 'point': 'pnt', 'network': 'net'}[what]}_{os.urandom(8).hex()}"
    thing = {"id": thing_id, "kind": what, "label": given.get("--label"), "name": given.get("--name"), **more}
    things(lambda all_: all_.update({thing_id: thing}))
    return thing


def phase(machine):
    return "running" if docker("inspect", "-f", "{{.State.Running}}", machine) == "true" else "stopped"


if kind in ("version", "cluster", "node"):
    print("a fake vx made of Docker")
    sys.exit()
if verb == "list":
    found = [t for t in things().values() if t["kind"] == kind and given.get("--label") in (None, t["label"])]
    if kind == "machine":
        found = [{**t, "phase": phase(t["id"])} for t in found]
        found = [{**t, "wanted": t["phase"]} for t in found if given.get("--phase") in (None, t["phase"])]
    print(json.dumps({f"{kind}s": found}))
    sys.exit()
if words and verb not in ("from-image",) and words[0] not in things():
    stop(f"no such {kind}", 3)
thing = things().get(words[0]) if words else None

if command == "network create":
    made = make("network")
    docker("network", "create", *([] if os.environ.get("OPEN") else ["--internal"]), made["id"])
    docker("network", "connect", made["id"], socket.gethostname())  # for the tunnels
    print(json.dumps(made))
elif command == "disk from-image":
    image = words[0].replace(os.environ["VIRTAX_REGISTRY"], os.environ["VIRTAX_REGISTRY_PUSH"])
    docker("pull", "-q", image)
    print(json.dumps(make("disk", image=image)))
elif command == "disk copy":
    print(json.dumps(make("disk", image=thing["image"])))
elif command == "machine create":
    point = things()[given["--point"]] if "--point" in given else None
    if point and ("--memory" in given or "--cpus" in given or thing["image"] != point["image"]):
        stop("a machine from a point has its size, and needs a copy of its disk", 2)
    if given["--egress"] != "eth0=none":
        stop("the machine may send", 2)
    if sum(phase(t["id"]) == "running" for t in things().values() if t["kind"] == "machine") >= 2:
        stop("no worker has room for the machine")
    size = point["size"] if point else [given["--cpus"], given["--memory"].lower()]
    made = make("machine", disk=words[0], size=size)
    docker("run", "-d", "--name", made["id"], "--hostname", given["--name"], "--network", given["--net"].split("=")[1],
           "--cpus", size[0], "--memory", size[1], "--memory-swap", size[1], "--tmpfs", "/run", "--tmpfs", "/tmp", thing["image"])
    print(json.dumps(made))
elif command == "machine capture":
    image = f"fake-point:{os.urandom(8).hex()}"
    docker("commit", words[0], image)
    frozen = make("disk", image=image, label=None)
    print(json.dumps(make("point", image=image, size=thing["size"], disks=[{"name": "boot", "disk": frozen["id"]}])))
elif command == "machine exec":
    seconds = given["--timeout"].removesuffix("s")
    code = subprocess.run(["timeout", seconds, "docker", "exec", words[0], *rest]).returncode
    if code == 0:
        spoil(words[0])
    sys.exit(code)
elif command == "machine logs":
    os.execvp("docker", ["docker", "logs", "-f", words[0]])
elif command == "machine tunnel":
    os.execvp("socat", ["socat", f"TCP-LISTEN:{given['--listen']},bind=127.0.0.1,fork,reuseaddr", f"TCP:{words[0]}:{words[1]}"])
elif command == "machine stop":
    docker("kill" if "--force" in given else "stop", words[0])
elif verb == "remove":
    if kind == "machine":
        docker("rm", words[0]) if phase(words[0]) == "stopped" else stop("it runs", 4)
    if kind == "network":
        docker("network", "disconnect", words[0], socket.gethostname())
        docker("network", "rm", words[0])
    gone = [words[0], thing.get("disk")] + [disk["disk"] for disk in thing.get("disks", [])]
    things(lambda all_: [all_.pop(one, None) for one in gone])
    if kind == "point":
        docker("image", "rm", "-f", thing["image"])
elif verb == "get":
    print(json.dumps({**thing, **({"phase": phase(words[0])} if kind == "machine" else {})}))
