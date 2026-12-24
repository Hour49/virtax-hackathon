"""One test world: the app, its development stand-in for router and data, and a network without a way out. Fresh for every run.

A release is the root of a checkout: the app and its stand-in are in guests/class-app, the invented school is in contracts/.
"""
import functools
import io
import itertools
import json
import os
import re
import subprocess
import tarfile
import threading
import time
from pathlib import Path

import requests

HTML = "/var/www/html/"
RUN = os.urandom(4).hex()
COUNT, BUILDING = itertools.count(1), threading.Lock()


class Trouble(Exception):
    """Docker or the stand-in failed. It says nothing about a wish and is no try."""


class Broken(Exception):
    """The app doesn't start with these files. The text says where."""


def docker(*args, **more):
    done = subprocess.run(["docker", *args], capture_output=True, **more)
    if done.returncode:
        raise Trouble(f"docker {args[0]}: {done.stderr.decode('utf-8', 'replace').strip()[-300:]}")
    return done.stdout.decode("utf-8", "replace").strip()


class Release:
    def __init__(self, root):
        self.app, self.contracts = Path(root).resolve() / "guests/class-app", Path(root).resolve() / "contracts"
        self.seed = json.loads((self.contracts / "seed.json").read_text(encoding="utf-8")) | {"extras": []}
        self.school = self.seed  # as the app gets it, see look
        self.rules = {f"contracts/{f.relative_to(self.contracts).as_posix()}": f.read_text(encoding="utf-8")
                      for f in self.contracts.rglob("*") if f.suffix in (".json", ".py")}
        self.files = {}
        for file in sorted(f for folder in ("lib", "pages", "public") for f in (self.app / folder).rglob("*") if f.is_file()):
            try:
                self.files[file.relative_to(self.app).as_posix()] = file.read_bytes().decode("utf-8")
            except UnicodeDecodeError:
                pass  # a picture or a font: no change can touch it, and it is in the image

    @functools.cached_property
    def images(self):
        return [docker("build", "-q", "--label", "ft2", str(folder)) for folder in (self.app, self.app / "stub")]

    def look(self):
        """Asks the stand-in for the school as this release's app gets it. Release 2 keeps it in another format than contracts/seed.json."""
        with World(self) as url:
            self.school = requests.get(url + "/__test/state", timeout=20).json()["seed"]


class World:
    """`with World(release, files) as url:` runs the app with these files, and removes everything afterwards."""

    def __init__(self, release, files=None, extras=(), name=None):
        self.release, self.name = release, name or f"ft2-{RUN}-{next(COUNT)}"
        self.changed = {path: text for path, text in (files or {}).items() if release.files.get(path) != text}
        self.seed = release.seed | {"extras": list(extras)}

    def start(self):
        with BUILDING:
            app, stub = self.release.images
        mine = ("--label", f"ft2={RUN}")
        docker("network", "create", "--internal", *mine, self.name)
        # A published port needs a network with a way out. Only the stand-in gets it, never the app. It can't be Docker's own "bridge":
        # its client for Linux refuses that beside a network of ours.
        docker("network", "create", *mine, self.name + "-port")
        docker("create", "--name", self.name + "-app", *mine, "--network", f"name={self.name},alias=app", "--memory", "768m", "--cpus", "1",
               "-e", "APP_DATA_URL=http://stub:9000", app)
        if self.changed:
            docker("cp", "-", f"{self.name}-app:{HTML}", input=packed(self.changed))
        docker("start", self.name + "-app")
        docker("create", "--name", self.name + "-stub", *mine, "--network", f"name={self.name},alias=stub", "--network", self.name + "-port",
               "--memory", "768m", "--cpus", "1", "-e", "APP_URL=http://app", "-e", "CLASSAPP_TEST=1", "-p", "127.0.0.1::8080", stub)
        # Before it starts, because release 2's stand-in refuses a school that is sent to it later.
        docker("cp", "-", self.name + "-stub:/", input=packed(self.release.rules | {"contracts/seed.json": json.dumps(self.seed)}))
        docker("start", self.name + "-stub")
        url = "http://" + docker("port", self.name + "-stub", "8080").splitlines()[0]
        self.wait(url)
        return url

    def wait(self, url):
        """Until the app has loaded all its pages. The router answers 502 until it is up. Then a broken page gives 503, a broken lib/ 500."""
        end = time.monotonic() + 60
        while time.monotonic() < end:
            try:
                status = requests.get(url + "/health", timeout=20).status_code
            except requests.RequestException:
                status = None
            if status == 200:
                return
            if status not in (None, 502):
                raise Broken(self.mistakes())
            time.sleep(0.1)
        raise Trouble("the app did not start within 60 s")

    def mistakes(self):
        """What PHP says about the changed files, and where a page failed to load. The app logs places only, never texts."""
        said = []
        for path in self.changed:
            if path.endswith(".php"):
                lint = subprocess.run(["docker", "exec", self.name + "-app", "php", "-l", HTML + path], capture_output=True)
                said += re.findall(r"PHP .* in " + HTML + r"\S+ on line \d+", (lint.stdout + lint.stderr).decode("utf-8", "replace"))
        logs = subprocess.run(["docker", "logs", self.name + "-app"], capture_output=True)
        said += re.findall(r"\w+ in " + HTML + r"\S+:\d+", (logs.stdout + logs.stderr).decode("utf-8", "replace"))
        return "\n".join(dict.fromkeys(line.replace(HTML, "") for line in said)) or "PHP can't load it, and doesn't say why."

    def stop(self):
        subprocess.run(["docker", "rm", "-f", self.name + "-app", self.name + "-stub"], capture_output=True)
        subprocess.run(["docker", "network", "rm", self.name, self.name + "-port"], capture_output=True)

    def __enter__(self):
        try:
            return self.start()
        except BaseException:
            self.stop()
            raise

    def __exit__(self, *_):
        self.stop()


def packed(files):
    """The files as a tar for `docker cp`, so that no folder of this computer is mounted where AI-written code runs."""
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as tar:
        for path, text in files.items():
            entry = tarfile.TarInfo(path)
            entry.size, entry.mode, entry.mtime = len(text.encode("utf-8")), 0o644, int(time.time())
            tar.addfile(entry, io.BytesIO(text.encode("utf-8")))
    return out.getvalue()


def sweep(label="ft2"):
    """Removes what a crash or a Ctrl-C left: everything with this label, images only if it is the general one."""
    listed = lambda *kind: docker(*kind, "-q", "--filter", f"label={label}").split()
    if found := listed("ps", "-a"):
        docker("rm", "-f", *found)
    if found := listed("network", "ls"):
        docker("network", "rm", *found)
    if label == "ft2" and (found := listed("images", "-a")):  # without -a, Docker 29 hides untagged images
        docker("rmi", "-f", *found)
