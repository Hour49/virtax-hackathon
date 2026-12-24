"""The app of one finished wish in a browser, for the judge. The app and its development stand-in for router and data run in containers
without a way out, as in evidence/first-test-2/world.py. The files are the ones that the product's builder wrote (`run/wish-NN/files`)."""
import contextlib
import json
import re
import sys
from pathlib import Path

from playwright.sync_api import Error, sync_playwright

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "evidence/first-test-2"))
import world  # noqa: E402

SEED = json.loads((ROOT / "contracts/seed.json").read_text(encoding="utf-8"))
TITLES = {a["id"]: a["title"] for a in SEED["assignments"]}


def files(number):
    folder = HERE.parent / f"run/wish-{number:02}/files"
    return {f.relative_to(folder).as_posix(): f.read_text(encoding="utf-8") for f in sorted(folder.rglob("*")) if f.is_file()}


class App:
    def __init__(self, browser, url, number, plain):
        self.browser, self.url, self.number, self.plain, self.people = browser, url, number, plain, {}

    def person(self, who, width=1280):
        """A browser window of this person, without scripts. The same one if it was asked for before."""
        if (who, width) not in self.people:
            context = self.browser.new_context(viewport={"width": width, "height": 900}, java_script_enabled=False)
            page = context.new_page()
            page.set_default_timeout(5000)
            page.goto(f"{self.url}/__dev/as/{who}")
            self.people[who, width] = page
        return self.people[who, width]

    def open(self, who, path, width=1280):
        page = self.person(who, width)
        for _ in range(5):
            try:
                page.goto(self.url + path)
                break
            except Error as error:  # another container's network came or went on this computer
                if "ERR_NETWORK_CHANGED" not in str(error) and "chrome-error://" not in str(error):
                    raise
                page.wait_for_timeout(300)
        return page

    def text(self, who, path):
        return main(self.open(who, path))

    def picture(self, page, name):
        kind = "plain-" if self.plain else ""
        page.screenshot(path=HERE / f"wish-{self.number:02}-{kind}{name}.png", full_page=True)

    def set_task(self, title, deadline, school_class="7a", instructions="Do it.", who="teacher-1"):
        """In the app without help from the wish: a title, its text, a class and a deadline."""
        page = self.open(who, "/new-assignment")
        page.get_by_label("Class", exact=True).select_option(label=school_class)
        page.get_by_label("Title", exact=True).fill(title)
        page.get_by_label("Instructions", exact=True).fill(instructions)
        page.get_by_label("Deadline", exact=True).fill(deadline)
        page.get_by_role("button", name="Set assignment").click()
        return page

    def hand_in(self, who, assignment, work="My work."):
        page = self.open(who, f"/assignment?id={assignment}")
        page.get_by_label("Work", exact=True).fill(work)
        page.get_by_role("button", name="Hand in", exact=True).click()
        return page

    def write(self, who, to, pupil, text):
        page = self.open(who, "/messages")
        page.get_by_label("Recipient", exact=True).select_option(value=to)
        page.get_by_label("Pupil", exact=True).select_option(value=pupil)
        page.get_by_label("Message", exact=True).fill(text)
        page.get_by_role("button", name="Send message").click()
        return page


def main(page):
    """What stands in the main part, one line for each block."""
    return re.sub(r"\n\s*\n+", "\n", page.locator("main").inner_text()).strip()


@contextlib.contextmanager
def app(number, plain=False, change=None):
    """`change` gets the test school before the app starts, for a case that nobody can make in the app."""
    release = world.Release(ROOT)
    if change:
        change(release.seed)
    shells = sorted(Path.home().glob(".cache/ms-playwright/chromium_headless_shell-*/*/*headless*shell*"))
    with world.World(release, {} if plain else files(number)) as url, sync_playwright() as tools:
        browser = tools.chromium.launch(executable_path=str(shells[-1]) if shells else None)
        yield App(browser, url, number, plain)
        browser.close()
