#!/usr/bin/env python3
"""Makes src/pages/teacher-1-normal.html and .css: the start page of the normal app as Mira (teacher-1) sees it, in our school app, release 1.

    .agents/turn.sh light site/normal.py        needs Docker

The app's own image draws it, with the app's own stand-in for our data service and the invented school of contracts/seed.json. No line of the page is typed by hand.
The stored runs kept no such page of hers: they looked at her version. Everything that this makes in Docker is removed at the end, also after a mistake."""
import os
import subprocess
import time
import uuid
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "guests/class-app"
FETCH = """
import http.cookiejar, sys, urllib.request as r
web = r.build_opener(r.HTTPCookieProcessor(http.cookiejar.CookieJar()))
web.open("http://127.0.0.1:8080/__dev/as/teacher-1", timeout=10).read()
sys.stdout.write(web.open("http://127.0.0.1:8080" + sys.argv[1], timeout=10).read().decode())
"""


def docker(*words, check=True):
    return subprocess.run(["docker", *words], check=check, text=True, stdout=subprocess.PIPE, stderr=None if check else subprocess.DEVNULL).stdout


def main():
    name = f"site-normal-{uuid.uuid4().hex[:8]}"
    app, stub = f"{name}-app", f"{name}-stub"
    try:
        docker("build", "-q", "-t", app, str(APP))
        docker("build", "-q", "-t", stub, str(APP / "stub"))
        docker("network", "create", "--internal", name)
        docker("run", "-d", "--name", app, "--network", name, "--network-alias", "app", "--memory", "512m", "-e", "APP_DATA_URL=http://stub:9000", app)
        docker("run", "-d", "--name", stub, "--network", name, "--network-alias", "stub", "--memory", "256m", "-e", "APP_URL=http://app", "-v", f"{HERE.parent / 'contracts'}:/contracts:ro", stub)
        for left in range(30, -1, -1):
            try:
                page = docker("exec", stub, "python", "-c", FETCH, "/")
                break
            except subprocess.CalledProcessError:
                if left == 0:
                    raise
                time.sleep(0.5)
        style = docker("exec", stub, "python", "-c", FETCH, "/app.css")
        if "Hello, Mira Lumen." not in page or "missed-deadlines" in page:
            raise SystemExit("this is not the normal app as Mira sees it")
        for end, text in (("html", page), ("css", style)):
            (HERE / f"src/pages/teacher-1-normal.{end}").write_text(text, encoding="utf-8")
    finally:
        for one in (app, stub):
            docker("rm", "-f", one, check=False)
        docker("network", "rm", name, check=False)
        for one in (app, stub):
            docker("image", "rm", one, check=False)


if __name__ == "__main__":
    os.environ.setdefault("DOCKER_BUILDKIT", "1")
    main()
