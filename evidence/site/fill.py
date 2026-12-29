#!/usr/bin/env python3
"""Fills the page at the domain from one stored live run of golden path 2. Nothing in it is typed by hand.

    fill.py --run RESULT.txt --break-it PAGE.html --template index.template.html --out index.html [--shown FOLDER] [--draft]

RESULT.txt is the kept file of apps/control/tests/golden-2-live.sh (evidence/golden-2/results/golden-2-<time>.txt).
Every count and what became of each person is taken from its lines by the rules below. No time of a run is shown:
the runs are made in a nested VM on a busy computer, and their own head says that their times are not for publishing. The template
has a mark {{name}} for each of them. PAGE.html is the page "Try to break it" as evidence/break-it/page made it: its
cards are counted by their marks, and each card that the template shows must be on it in the same state.

The page also says how often the whole update has passed. That is counted from the stored runs that lie in the
folder of RESULT.txt and are not newer than it (golden-2-DATE-TIME.txt): a run passed if it says "N checks, 0 failed"
and "ended with: 0". Newer runs that did not pass are named apart, and with a newer run that passed nothing is written,
because the page is made from the last run that passed. Runs with planted mistakes are counted in the whole folder.

The page also says whether our server can build a new wish. Without --wish-run it says that it can't yet. With
--wish-run FILE, a stored result of evidence/golden-1/live.sh (golden-1-DATE-TIME.txt, with its -wishes.json beside
it), it tells all stored runs in the folder of FILE: what those that passed did (the sentence, who kept it and who
said no), and how many did not pass. If a run in that folder went on through an update after the wish
(wish-update-DATE-TIME.txt), it tells that one too, in a paragraph of its own, and shows each machine of it: the numbers
beside that figure are counted by evidence/every-machine/count.py from virtax's events of the same run.

The tree of the page is that of another run, always the same one (TREE_RUN), and the page says so. What stands at its red crosses is
read from what that run stored.

It ends with
    0  the page is written
    2  nothing is written: a line that a rule needs is missing or can't be read, the run has not passed, one of
       the four people of the page is not in it, or the pages for the pictures are not the ones that this run kept

--draft writes a page to look at: with the yellow bar, with the marks that still wait, and also for a run that has
not passed or lacks a person. The bar says why, and a person who is not in the run has a card that says so. A
missing line is still an error.

The template: {{name}} is a value, {{#draft}}...{{/draft}} stays only in a draft, {{^draft}}...{{/draft}} only in the
real page, and {{#machines}}...{{/machines}} only if there is a run whose machines are shown. The real page may have no mark that waits for something (class="wait").

The pictures are not made here: pictures.sh beside this file makes them from the pages that a run stored. The real
page says that they are those pages, so it is refused unless the run's file says that it kept them, and FOLDER is
the folder beside that file (RESULT-shown) and has <person>-before.html and <person>-after.html for each of the four.

Beside the page goes a copy of 404.html. Without that file in its folder, Cloudflare Pages answers every unknown address with the front page and 200.
"""
import argparse
import datetime
import html
import importlib.util
import json
import pathlib
import re
import sys

# The four people of the page. The run may have more.
PEOPLE = ("pupil-3", "teacher-1", "parent-2", "teacher-2")
# Their names on the page, as the template has them.
NAMES = dict(zip(PEOPLE, ("Élia", "Mira", "Cai", "Toma")))
MONTHS = ("January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
          "November", "December")


# Who pressed "Begin" and said the owner's yes: the two lines of the run for each way. A test program does both, by
# a call in the owner's place, through the owner's own pages, or with a pointer in a browser that shows them. The page has a sentence for each.
BY_CALL = ("it has begun", "the owner says yes to each question")
BY_PAGES = ('the owner presses "Begin" on their page', "the owner looks at the pages of each question and says yes there")
# Since run 13. This line doesn't say what the answer was: the line of each wish does.
BY_PAGES_ANSWERS = (BY_PAGES[0], "the owner opens each question, with its pairs of pages if it has any, and answers there")
# A filmed run: a script moves the pointer (apps/control/tests/take-hooks.sh). It says the yes of each wish in a line of its own.
BY_POINTER = ('the owner has pressed "Begin" on their page, with the pointer of the take, and typed', BY_PAGES_ANSWERS[1])
POINTERS_YES = "the owner has said yes on their page, with the pointer of the take"

# Since run 13 a check that is ok also says what it got.
GOT = r"(?:: wanted and got .*)?$"
# How a stored run is named. The names of one day sort by their time.
STORED = re.compile(r"golden-2-\d{4}-\d\d-\d\d-\d{6}\.txt")
# Runs that failed between two that passed, and whose cause is written down as a mistake of ours: the run, and where
# it says so. The page says "by a mistake of ours" of them, so a failed run that is not here writes nothing.
OURS = {"golden-2-2026-12-24-160230": "evidence/golden-2/README.md, run 9"}
# The same for a run that failed by something else, with its cause. We have repaired it (311ef5a2, #319), and each run that
# passed after it had the repair: evidence/golden-2/README.md, runs 12 and 13.
REPAIRED = {"golden-2-2026-12-24-181506": "our server waited for a busy disk"}
# Its ledger was in /tmp, on the main disk. A run whose head has this line had it on another one.
OTHER_DISK = re.compile(r"^folder: .* with the ledger, was in /data/", re.M)
# What became of these wishes when they met the same release in an earlier test, in containers and without our server:
# evidence/first-test-2/run/wish-01, wish-03 and evidence/fourth-wish/run/wish-11, each in move/result.json ("moved_by").
KNOWN = {"missed-deadlines": "rebuilt", "this-week": "kept", "handed-in": "carried_over"}
# The wish that we chose with the release known, so that one comes along by itself (evidence/fourth-wish/README.md).
CHOSEN = "handed-in"
# Steps of a wish's frozen check that a right version can't pass, because the release renamed what they look for: the wish, the
# scene and the step, and what the page says of it (evidence/golden-2/README.md, run 8).
OUR_CHECK = {("this-week", 4, 2): "it typed into “Deadline”, a field that the release had renamed"}
# Git's version of that wish, by its build: a page of it answers 502. Runs 8, 10 and 11 say so of this build. Later runs name only
# the step above, because our server passes over a 502 when a later step really fails (evidence/golden-2/README.md, run 14).
GITS_VERSION_BROKE = {"b0109ef38eebb95f582673e883dd4aee94b86e57c94900d2213966e9b98c7fbc"}
# A run says in its own file which wishes got an answer that we made wrong on purpose. Such a run is no normal update:
# the page names it apart, and never counts it as one that passed or did not pass.
PLANTED = re.compile(r"wishes with a planted mistake: (?!none\b)\S")
# The owner's page could not say which of the two it was. The update's record says "looks_different" for both (H11, #260).
IN_PIECES = re.compile(r"^ +(\S+): LOOKS DIFFERENT OR READS A LIST IN SMALLER PIECES\b", re.M)
# What a run with planted mistakes says of each of them when the build that had it never got to the owner.
NEVER_ASKED = "the owner was never asked about the build with the planted mistake"
# How a stored run of golden path 1 is named: a wish from its sentence to the yes, through our server on virtax.
WISH_RUN = re.compile(r"golden-1-\d{4}-\d\d-\d\d-\d{6}\.txt")
# The same script with UPDATE=yes: the wish of that run then goes through an update in the same installation.
WISH_UPDATE = re.compile(r"wish-update-\d{4}-\d\d-\d\d-\d{6}\.txt")
COUNTS = ("no", "one", "two", "three", "four", "five", "six")

# What a look can show that is neither the app nor an error: the kind in the run's file, and the words of the page.
NOTES = {"told-of-the-update": "showed the note that the app is newer now", "asked-to-wait": "asked the person to wait",
         "asked-to-open-again": "asked the person to open the page again"}


class Missing(Exception):
    """A line that a rule needs is not in the file, or does not have the form that the rule knows."""


def one(text, pattern, what):
    found = re.findall(pattern, text, re.M)
    if len(found) != 1:
        raise Missing(f"{what}: wanted one line like /{pattern}/, found {len(found)}")
    return found[0]


def thousands(number):
    return f"{number:,}"


def read(text):
    """Everything the page says about the run, as the run's own file says it."""
    run = {}
    for name in ("command", "commit", "date", "virtax"):
        run[name] = one(text, rf"^{name}:\s+(.+)$", f"the head's {name}").strip()
    try:
        day = datetime.datetime.strptime(run["date"], "%Y-%m-%dT%H:%M:%SZ")
    except ValueError as error:
        raise Missing(f"the head's date: {error}") from error
    run["day"] = f"{day.day} {MONTHS[day.month - 1]} {day.year}"
    run["virtax_version"] = one(run["virtax"], r"^vx (\d+\.\d+\.\d+)\b", "the version in the head's virtax")
    run["changed"] = "with changes that are not committed" in run["commit"]
    computer = one(text, r"^computer:\s+(.+)$", "the head's computer")
    if "in a VM" not in computer or "desktop PC" not in computer:
        raise Missing(f"the head's computer is not the VM on a desktop PC that the page names: {computer}")
    run["busy"] = "busy desktop PC" in computer
    run["ai"] = one(text, r"^\s+the AI: (\w+), wishes that have to come along: ", "which AI wrote")

    checks, failed, _ = one(text, r"^(\d+) checks, (\d+) failed, (\d+) s$", "the count of checks")
    run["checks"], run["failed"] = int(checks), int(failed)
    run["failed_checks"] = re.findall(r"^FAILED  (.+?): wanted ", text, re.M)
    if len(run["failed_checks"]) != run["failed"]:
        raise Missing(f"the failed checks: the count says {run['failed']}, and {len(run['failed_checks'])} lines begin with FAILED")
    lines = len(re.findall(r"^(?:    ok|FAILED)  \S", text, re.M))
    if lines != run["checks"]:
        raise Missing(f"a check: the sum says {run['checks']} checks, and there are {lines} lines of checks")
    run["ended"] = int(one(text, r"^ended with: (\d+)$", "how the script ended"))

    # A save that got the answer "saved" during the update, and is there afterwards, once.
    how, saves = one(text, r"^(    ok|FAILED)  at the end: each of (\d+) answered saves is there once", "the saves at the end")
    run["saves"], run["saves_there"] = int(saves), how.strip() == "ok"

    # Every look of the watcher at somebody's page, by what it saw. "broken ..." is an error that a person saw. The
    # other kinds are pages of ours: the app itself, or a note that the app shows on purpose (NOTES).
    kinds = one(text, r"^\s+in the whole run: (.+)$", "the looks of the whole run")
    looks = re.findall(r"(?:^|, )([a-z-]+) ([^:,]+): (\d+)", kinds)
    if not looks or ", ".join(f"{kind} {what}: {count}" for kind, what, count in looks) != kinds:
        raise Missing(f"the looks of the whole run can't be read: {kinds}")
    unknown = sorted({kind for kind, _, _ in looks} - {"page", "broken", *NOTES})
    if unknown:
        raise Missing(f"the page has no words for these kinds of looks: {', '.join(unknown)}")
    run["looks"] = sum(int(count) for _, _, count in looks)
    run["broken"] = sum(int(count) for kind, _, count in looks if kind == "broken")
    run["broken_as"] = [what for kind, what, _ in looks if kind == "broken"]
    run["notes"] = {kind: sum(int(count) for one_kind, _, count in looks if one_kind == kind) for kind in NOTES}

    saved, back, refused, unknown = one(
        text, r"^\s+a save during the switch waited \d+ ms at most, saved (\d+), given back (\d+), refused (\d+), unknown (\d+)$",
        "the saves during the switch")
    run["switch_saves"] = int(saved)
    run["switch_not_saved"] = int(back) + int(refused) + int(unknown)

    # The update has to say that it is over. Its length is a time, and no time of a run is shown.
    one(text, r"^\s*\d+ ms  Done over Switched$", "the end of the update")
    # "never", or the state of the update with the wishes that the owner was asked about.
    asked = one(text, r"^\s+the owner was asked: (.+)$", "whether the owner was asked").strip()
    if asked == "never":
        run["asked"] = []
    else:
        found = re.fullmatch(r"\w+ asks-the-owner ((?:[a-z0-9-]+ ?)+)", asked)
        if not found:
            raise Missing(f"what the owner was asked about can't be read: {asked}")
        run["asked"] = found.group(1).split()
    if in_pieces := IN_PIECES.findall(text):
        raise Missing(f"{', '.join(in_pieces)} may only have read a list in smaller pieces, and the page would say that it looked different")
    # Who said "Begin" and "yes": in this script a test program does, in the owner's place, and the page says so.
    if run["command"].split()[0].removeprefix("./") != "apps/control/tests/golden-2-live.sh":
        raise Missing(f"the page says that a test program pressed the owner's buttons, and knows that only of golden-2-live.sh: {run['command']}")
    begun = re.findall((r"^    ok  (%s)" + GOT) % "|".join(re.escape(way[0]) for way in (BY_CALL, BY_PAGES, BY_POINTER)), text, re.M)
    answered = re.findall((r"^    ok  (%s)" + GOT) % "|".join(re.escape(way[1]) for way in (BY_CALL, BY_PAGES, BY_PAGES_ANSWERS)), text, re.M)
    pointer = begun == [BY_POINTER[0]]
    # No page of these looked different: the owner had to read that nobody could do the whole check with live data.
    run["only_read"] = sorted(re.findall(r"^ +(\S+): ASKED TO READ ", text, re.M))
    yes = re.findall(rf"^    ok  {re.escape(POINTERS_YES)}: (\S+): wanted and got '.* true'$" if pointer
                     else r"^ +(\S+): (?:asked \".*\", \d+ pairs of pages with content, said yes,|ASKED TO READ .*, pressed \"I have read this\" \d+ times$)", text, re.M)
    if answered == [BY_PAGES_ANSWERS[1]] and sorted(yes) != sorted(run["asked"]):
        raise Missing(f"the owner was asked about {', '.join(run['asked'])}, and said yes to: {', '.join(yes) or 'none'}")
    for name, (begin, answers) in (("call", BY_CALL), ("pages", BY_PAGES), ("pages", BY_PAGES_ANSWERS), ("pointer", BY_POINTER)):
        if begun == [begin] and answered == ([answers] if run["asked"] else []):
            run["owner_by"] = name
            break
    else:
        raise Missing(f"how the owner's buttons were pressed can't be read: begun by {begun}, answered by {answered}")
    # Whether the run says that it kept each person's page, before the update and after it.
    run["kept_pages"] = sorted(re.findall(r"^    ok  the page and the style sheet of each person are kept, (before|after) the update" + GOT, text, re.M))

    record = one(text, r'^(\{"id":.*"versions":.*\})$', "the update's record")
    try:
        record = json.loads(record)
        versions, used = record["versions"], record["used_before"]
    except (ValueError, KeyError) as error:
        raise Missing(f"the update's record can't be read: {error!r}") from error
    if record.get("state") != "done":
        raise Missing(f"the update's record is not done: {record.get('state')}")
    run["from"], run["to"] = record["from"], record["to"]
    if (read := sorted(wish for wish, version in versions.items() if was_only_read(version))) != run["only_read"]:
        raise Missing(f"by its record the owner had to read about {', '.join(read) or 'no wish'}, and by its lines about {', '.join(run['only_read']) or 'no wish'}")
    # The owner is asked about these too, although no page looked different. The page has no words for it, and says of its wishes that their checks passed.
    if nothing := sorted(wish for wish, version in versions.items() if last_built(version).get("found", {}).get("own_check") == "looks_different"):
        raise Missing(f"the check of {', '.join(nothing)} proves nothing, and nobody has written how the page tells that")
    run["asked_and_unseen"] = sorted(wish for wish, version in versions.items() if looked_different(last_built(version)) and check_unseen(last_built(version)))

    # Where each person is at the end: the machines that the ledger has, as the run printed them.
    private = {}
    for line in re.findall(r'^\s+"live" (\{"app":\{"kind":"private".*\})$', text, re.M):
        app = json.loads(line)["app"]
        private[app["person"]] = app["version"]
    on_main = set(re.findall(r"^    ok  (\S+) is on the main app" + GOT, text, re.M))

    run["people"] = {}
    for person in sorted(set(used) | on_main):
        if person in on_main and person not in used:
            run["people"][person] = {"wish": None, "became": "main"}
            continue
        wish = used[person]["version"]
        try:
            version = versions[wish]
            last = version["tries"]["last"]["built"]
            tries = version["tries"]["number"]
        except (KeyError, TypeError) as error:
            raise Missing(f"the record of {wish} can't be read: {error!r}") from error
        now = private.get(person)
        if now == last["version"]:
            became = last["how"]
            if became not in ("carried_over", "rebuilt"):
                raise Missing(f"{wish}: nobody knows the way '{became}'")
        elif now == wish:
            became = "kept"
        elif now is None:
            became = "left"
        else:
            raise Missing(f"{person} is on {now}, which is neither the old version nor the new one of {wish}")
        failures = version.get("failures") or {}
        failed = [((way or {}).get("check_failed") or {}) for way in failures.values()]
        first = (((failures.get("1") or {}).get("check_failed") or {}).get("observed") or {}).get("status")
        # How often each new version was tested. The old one is tested too, and that is no try.
        rounds = {build: count for build, count in (version.get("rounds") or {}).items() if build != (version.get("old_version") or {}).get("build")}
        renamed = [OUR_CHECK.get((wish, step.get("scene"), step.get("step"))) for step in failed if step.get("reason") == "not_found"]
        run["people"][person] = {
            "our_check": [words for words in renamed if words],
            "gits_broke": "this run" if first == 502 else "earlier runs" if GITS_VERSION_BROKE & rounds.keys() else "",
            # One answer can be tested in two rounds. If there were as many rounds as tries, each round was a try.
            "same_twice": last.get("how") == "rebuilt" and rounds.get(last.get("build")) == 2 and sum(rounds.values()) == tries,
            "wish": wish, "became": became, "tries": tries,
            "looked_different": looked_different(last), "old": (version.get("old_version") or {}).get("safety"),
        }
    return run


def passed(text):
    """Whether a stored run got to its end by itself with every check ok."""
    return bool(re.search(r"^\d+ checks, 0 failed, \d+ s$", text, re.M) and re.search(r"^ended with: 0$", text, re.M))


def stopped_in(name, text):
    """How many mistakes a run that passed had planted, if it says of each that its build never got to the owner."""
    wishes = one(text, r"wishes with a planted mistake: (.+)$", "the wishes with a planted mistake").split()
    silent = [wish for wish in wishes if not re.search(rf"^    ok  {re.escape(wish)}: {NEVER_ASKED}\b", text, re.M)]
    if silent:
        raise Missing(f"{name} passed with planted mistakes, and does not say that the owner was never asked about: {', '.join(silent)}")
    return len(wishes)


def why_not(text):
    """Half a sentence about a run that got to its end and did not pass, from its own lines. Only if its one failed
    check is the one about broken pages and every answered save was there: of any other run the page says no more
    than that it did not pass."""
    failed = re.findall(r"^FAILED  (\S.*)$", text, re.M)
    if len(failed) != 1 or not failed[0].startswith("nobody saw a broken page"):
        return ""
    try:
        saves = one(text, r"^(    ok|FAILED)  at the end: each of \d+ answered saves is there once", "the saves at the end")
        kinds = one(text, r"^\s+in the whole run: (.+)$", "the looks of the whole run")
    except Missing:
        return ""
    looks = re.findall(r"(?:^|, )([a-z-]+) [^:,]+: (\d+)", kinds)
    # The live script gave our own 503 a name of its own after run 16. It is the same page as the "broken 503" of run 12.
    broken = sum(int(count) for kind, count in looks if kind in ("broken", "told-it-is-slow"))
    if not broken or saves.strip() != "ok":
        return ""
    return f": {broken} of its {thousands(sum(int(count) for _, count in looks))} looks at a page showed an error page, and every answered save was there"


def history(file):
    """The stored runs in the folder of this one. Up to it: how many passed, how many failed between the first and
    the last of those, how many came before the first, and whether this one passed. After it: how many did not pass.
    Runs with a planted mistake are none of these, whenever they ran: they are counted by themselves, with the
    mistakes of each one that passed."""
    if not STORED.fullmatch(file.name):
        raise Missing(f"the run's file is not named like a stored run (golden-2-DATE-TIME.txt), so the runs before it can't be counted: {file.name}")
    said = [(other.stem, other.read_text(encoding="utf-8")) for other in sorted(file.parent.iterdir()) if STORED.fullmatch(other.name)]
    planted = [(name, text) for name, text in said if PLANTED.search(text)]
    if file.stem in dict(planted):
        raise Missing("this run had a planted mistake, so it is no normal update: the page is not made from it")
    normal = [(name, passed(text)) for name, text in said if name not in dict(planted)]
    went = [run for run in normal if run[0] <= file.stem]
    later = [run for run in normal if run[0] > file.stem]
    why = why_not(dict(said)[later[0][0]]) if len(later) == 1 else ""
    if any(ok for _, ok in later):
        raise Missing("a newer run of the update passed, and the page is made from the last one that passed: " + ", ".join(name for name, ok in later if ok))
    apart = {"planted": len(planted), "stopped": [stopped_in(name, text) for name, text in planted if passed(text)], "later": len(later), "later_why": why}
    good = [at for at, (_, ok) in enumerate(went) if ok]
    if not good:
        return apart | {"passes": 0, "between": 0, "earlier": len(went), "this": False}
    between = [name for name, ok in went[good[0]:good[-1]] if not ok]
    unknown = [name for name in between if name not in OURS and name not in REPAIRED]
    if unknown:
        raise Missing("a run failed between two that passed, and fill.py does not know whose mistake it was (OURS): " + ", ".join(unknown))
    repaired = [name for name in between if name in REPAIRED]
    if len(repaired) > 1:
        raise Missing("the page has no words for more than one run that failed by a cause like this (REPAIRED): " + ", ".join(repaired))
    return apart | {"passes": len(good), "between": between_words(len(between), {name: dict(said)[name] for name in repaired},
                                                                 [dict(said)[name] for name, ok in went if ok and repaired and name > repaired[0]]),
                    "earlier": good[0], "this": went[-1][1]}


def between_words(count, repaired, since):
    """How often the update failed between two passes and why, as the rest of the sentence about the passes. `since` is
    what the runs say that passed after the repair."""
    if not count:
        return "."
    if not repaired:
        return f", and failed {times(count)} in between by a mistake of ours."
    [(name, text)] = repaired.items()
    ours = f"{times(count - 1)} by a mistake of ours, and " if count > 1 else ""
    seen = why_not(text).removeprefix(": ")
    if not seen:
        raise Missing(f"{name} failed by a known cause (REPAIRED), and its own lines don't say what people saw")
    moved = sum(bool(OTHER_DISK.search(run)) for run in since)
    if moved not in (0, len(since)):
        raise Missing(f"{moved} of the {len(since)} runs since then had their ledger on another disk, and the page has no words for that")
    disk = ", and the ledger on another disk," if moved else ""
    runs = f"One normal run with the repair{disk} has" if len(since) == 1 else f"{len(since)} normal runs with the repair{disk} have"
    return (f", and failed {times(count)} in between: {ours}once because {REPAIRED[name]}. In that run {seen}. "
            f"{runs} passed, which does not prove that the cause is gone.")


def planted_words(runs, stopped):
    """The sentences about the runs with planted mistakes. `stopped` has the count of mistakes of each one that passed."""
    if not runs:
        return ""
    words = f" Not counted in these: {runs} run{'' if runs == 1 else 's'} with mistakes that we planted."
    if not stopped:
        return words
    if len(stopped) > 1:
        raise Missing("the page has no words for more than one run with planted mistakes that passed")
    what = {1: "its planted mistake was stopped before anybody had it", 2: "both planted mistakes were stopped before anybody had them"}.get(
        stopped[0], f"all {stopped[0]} planted mistakes were stopped before anybody had them")
    return f"{words} {'It' if runs == 1 else 'One of them'} got to its end with every check ok: {what}."


def wish_passed(text):
    """Whether a stored run of golden path 1 got to its end with every check ok. The people in the browser and the script have a sum each."""
    sums = re.findall(r"^\d+ checks(?: in \w+)?, (\d+) failed\b", text, re.M)
    return bool(sums) and not any(int(failed) for failed in sums) and not re.search(r"^FAILED", text, re.M) and bool(re.search(r"^ended with: 0$", text, re.M))


def wish_day(text):
    """The day of a stored run of evidence/golden-1/live.sh, whose head has to be whole."""
    command = one(text, r"^command:\s+(\S.*)$", "the command of the wish's run")
    if not command.startswith("evidence/golden-1/live.sh"):
        raise Missing(f"the run of a wish has to be one of golden path 1, and this is: {command.strip()}")
    one(text, r"^virtax:\s+vx (\d+\.\d+\.\d+)\b", "the version of virtax in the wish's run")
    try:
        return datetime.datetime.strptime(one(text, r"^date:\s+(\S+)$", "the date of the wish's run"), "%Y-%m-%dT%H:%M:%SZ").date()
    except ValueError as error:
        raise Missing(f"the date of the wish's run can't be read: {error}") from error


def wish_run(file, text):
    """What one stored run of golden path 1 that passed did: its day, its sentence, how many people kept the wish and
    how many said no. Each is read from the run
    or from the wishes that it stored beside it, and the two have to agree. The page has no words for one that was not built."""
    day = wish_day(text)
    try:
        wishes = [(wish["words"], wish["author"], wish["state"]) for wish in json.loads(file.with_name(f"{file.stem}-wishes.json").read_text(encoding="utf-8")) if wish["state"] != "not_built"]
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise Missing(f"the wishes of the wish's run can't be read: {type(error).__name__}: {error}") from error
    sentences, people = {words for words, _, _ in wishes}, [author for _, author, _ in wishes]
    kept, refused = ([author for _, author, state in wishes if state == wanted] for wanted in ("accepted", "refused"))
    if len(sentences) != 1 or not kept or len(kept) + len(refused) != len(people) or len(set(people)) != len(people):
        raise Missing(f"the page has no words for these wishes: {len(sentences)} sentences, and their people and states are {sorted((author, state) for _, author, state in wishes)}")
    lines = [("the AI wrote it", "")] * len(people)
    lines += [(f"after the yes: {author} has their version", r"\b") for author in kept] + [(f"after the no: {author} has the normal app", r"\b") for author in refused]
    for line in sorted(set(lines)):
        if len(re.findall(rf"^    ok  {re.escape(line[0])}{line[1] or '(?:: wanted and got .*)?$'}", text, re.M)) != lines.count(line):
            raise Missing(f'the wish\'s run does not say {lines.count(line)} times "ok  {line[0]}"')
    return day, sentences.pop(), len(kept), len(refused)


def count(number):
    return COUNTS[number] if number < len(COUNTS) else str(number)


def on(day):
    return f"{day.day} {MONTHS[day.month - 1]} {day.year}"


def wish_words(file):
    """What the page says about making a new wish. `file` is a stored result of a live run of golden path 1 (a wish
    from its sentence to the yes, through our server on virtax), or `None` while there is none. All stored runs in
    its folder are told: those that passed with what they did, and the others as runs that did not pass."""
    if file is None:
        return "Our server can't build a new wish yet: no run on virtax has gone from a sentence to the yes."
    if not WISH_RUN.fullmatch(file.name):
        raise Missing(f"the run of a wish is not named like a stored run (golden-1-DATE-TIME.txt), so the runs beside it can't be counted: {file.name}")
    stored = [(other, other.read_text(encoding="utf-8")) for other in sorted(file.parent.iterdir()) if WISH_RUN.fullmatch(other.name)]
    runs = [wish_run(other, text) for other, text in stored if wish_passed(text)]
    rest = len(stored) - len(runs)
    if not runs:
        return (f"Our server can't build a new wish yet: {count(rest)} run{'' if rest == 1 else 's'} on virtax tried to go from a sentence to the yes, "
                f"and {'it did not pass' if rest == 1 else 'none of them passed'}.")
    others = f" {count(rest).capitalize()} other run{'' if rest == 1 else 's'} did not pass." if rest else ""
    if len(runs) == 1:
        day, sentence, kept, refused = runs[0]
        asked = f"{count(kept + refused).capitalize()} {'person' if kept + refused == 1 else 'people'} asked for it"
        asked += " and kept it." if not refused else f": {count(kept)} kept it, and {count(refused)} said no and stayed on the main app."
        return (f"Our server has taken a new wish from its sentence to the yes once on virtax, on {on(day)}: "
                f"“{sentence}” An AI wrote the change. {asked} A test program made their clicks.{others} "
                "That is one run with one sentence: it is not the run of this page, and it says little about other wishes.")
    days = sorted({run[0] for run in runs})
    when = f"all on {on(days[0])}" if len(days) == 1 else f"from {on(days[0])} to {on(days[-1])}"
    sentences = [f"“{sentence}”" for sentence in dict.fromkeys(run[1] for run in runs)]
    told = f"each time with the sentence {sentences[0]}" if len(sentences) == 1 else f"with {count(len(sentences))} sentences: " + ", ".join(sentences[:-1]) + f" and {sentences[-1]}"
    shapes = {(run[2], run[3]) for run in runs}
    if len(shapes) == 1:
        kept, refused = shapes.pop()
        asked = f"In each run {count(kept + refused)} {'person' if kept + refused == 1 else 'people'} asked for the wish"
        asked += " and kept it." if not refused else f": {count(kept)} kept it, and {count(refused)} said no and stayed on the main app."
    else:
        kept, refused = (sum(run[at] for run in runs) for at in (2, 3))
        asked = f"{count(kept + refused).capitalize()} wishes were made in them: {count(kept)} {'was' if kept == 1 else 'were'} kept"
        asked += "." if not refused else f", and {count(refused)} {'was' if refused == 1 else 'were'} refused by the person who had asked, who stayed on the main app."
    return (f"Our server has taken a new wish from its sentence to the yes in {count(len(runs))} of {count(len(stored))} runs on virtax, {when}, {told} "
            f"{asked} An AI wrote each change, and test programs made the clicks. "
            f"None of them is the run of this page, and {count(len(runs))} runs say little about other wishes.")


def met_an_update(file):
    """The stored run, beside `file`, of a wish that went on through an update, or `None`. The page has words for one."""
    stored = [] if file is None else [other for other in sorted(file.parent.iterdir()) if WISH_UPDATE.fullmatch(other.name)]
    if len(stored) > 1:
        raise Missing(f"the page has words for one run of a wish with an update after it, and there are {len(stored)}: " + ", ".join(other.stem for other in stored))
    return stored[0] if stored else None


def machines(file):
    """The marks of the figure with every machine of that run. The two drawings are stored in evidence/every-machine/, so
    it has to be the run that they are drawn from. If its events, its ledger and its lists don't agree, nothing is written."""
    run = met_an_update(file)
    if run is None:
        return {"machines_made": "", "machines_left": "", "machines_words": ""}
    spec = importlib.util.spec_from_file_location("every_machine", pathlib.Path(__file__).resolve().parents[1] / "every-machine/count.py")
    every = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(every)
    if run.stem != every.RUN.name:
        raise Missing(f"the figure with every machine is drawn from {every.RUN.name}, and the page tells {run.stem}")
    try:
        found = every.numbers(run.with_suffix(""))
    except (every.CantRead, every.DoesNotFit) as error:
        raise Missing(f"the machines of {run.stem}: {error}") from error
    if not re.fullmatch(r"the database; the app of everyone, release-2; the version of \S+", "; ".join(found.names)):
        raise Missing("the drawings name other machines than those that are left: " + "; ".join(found.names))
    return {"machines_made": str(found.made), "machines_left": str(found.left), "machines_words": (
        f"Each line is a machine that virtax told us of in one run, on {on(wish_day(run.read_text(encoding='utf-8')))}. It is not the run above; its story is further down. "
        f"At “Begin” the owner starts the update. Up to {found.most_running} ran at once, and the {found.left} at the end are those of our ledger. "
        "The lines stand in order, not in time. virtax's events, which we counted, don't say what a machine was for, and can leave out one that was gone quickly.")}


def wish_update_words(file):
    """What the page says about a wish that went on through an update in the same installation. `file` is that of
    `wish_words`, and the run lies beside it. The page has words for one such run that passed and in which the AI
    wrote the wish again. With any other nothing is written, until somebody has looked."""
    run = met_an_update(file)
    if run is None:
        return ""
    text = run.read_text(encoding="utf-8")
    if not wish_passed(text):
        raise Missing(f"the page has no words for a run of a wish with an update after it that did not pass: {run.stem}")
    day = wish_day(text)
    sentence = one(text, r'^== three people, and the wish "(.+)" \(after \d+ s\)$', "the sentence of the wish that met an update")
    end = one(text, r"^== what became of the wish: (.+)$", "what became of the wish in the update")
    if end != "rebuilt by the AI":
        raise Missing(f"the page has no words for what became of the wish in the update: {end}")
    one(text, r"^\s+the update: (done), nobody stopped it, cleared up: true$", "the end of the update after the wish")
    # The conditions stand on the page in fixed words, so the run has to say each of them.
    one(text, r"^\s+(We chose the sentence ourselves, and we knew release 2 when we chose it\.)", "who chose the sentence, and what they knew")
    one(text, r"^\s+(The owner is a program\.) .* The people are programs too\.$", "who the owner and the people were")
    one(text, r"^    ok  (rule 3: \S+ opens their version, with all that was in the trial)" + GOT, "the version of its person after the update")
    # Its old code, moved by git, got an error in the place of a page. Then the AI wrote it again, at its first try. A page
    # looked different after it, so it needed the owner's yes.
    try:
        wish = json.loads(one(text, r"^\s+the wish in it: (\{.*\})$", "the wish in the update's record"))
        broke, tries, built = wish["last_failure"]["check_failed"]["observed"]["status"], wish["tries"]["number"], wish["tries"]["last"]["built"]
        how, looks, fine = built["how"], built["found"]["comparison"], built["owner"]["is_fine"]
    except (ValueError, KeyError, TypeError) as error:
        raise Missing(f"the wish in the update's record can't be read: {error!r}") from error
    if (broke, tries, how) != (502, 2, "rebuilt"):
        raise Missing(f"the page says that the code of the wish no longer worked and the AI wrote it again, and the record says: status {broke}, try {tries}, {how}")
    if looks != "looks_different" or fine is not True:
        raise Missing(f"the page says that the wish needed the owner's yes and got it, and the record says: {looks}, {fine}")
    return (f"Once, on {on(day)}, a wish that our server had built went on through an update in the same installation on virtax: “{sentence}” "
            "Its code no longer worked on the new release, so the AI wrote it again, and after the owner's yes it came along. "
            "That is one run, and not the one of this page: we chose the sentence and knew the release, and test programs were the people and the owner.")


def times(count):
    return {1: "once", 2: "twice"}.get(count, f"{count} times")


def attacks(page, template):
    """The counts of the page "Try to break it", by the marks of its cards."""
    card = r'<article[^>]*data-attack="([^"]+)"[^>]*data-state="([^"]+)"[^>]*>(.*?)</article>'
    cards = re.findall(card, page, re.S)
    if not cards:
        raise Missing('the page "Try to break it" has no card (data-attack, data-state)')
    known = {"stopped", "not-shown", "still-works"}
    if {state for _, state, _ in cards} - known:
        raise Missing(f"a card is in a state that nobody knows: {sorted({state for _, state, _ in cards} - known)}")
    shown = sum(1 for _, state, body in cards if state == "stopped" and "data-without" in body)
    still = sum(1 for _, state, _ in cards if state == "still-works")
    # Each group of cards says once where it was recorded.
    groups = [(re.findall(r"data-recorded><b>Recorded (on|without) virtax</b>", group), len(re.findall(card, group, re.S)))
              for group in re.split(r'<div class="group" data-source=', page)[1:]]
    if any(number and len(where) != 1 for where, number in groups) or sum(number for _, number in groups) != len(cards):
        raise Missing('a card of the page "Try to break it" does not say if it was recorded on virtax')
    on_virtax = sum(number for where, number in groups if where == ["on"])
    there = {(attack, state) for attack, state, _ in cards}
    for attack, state, _ in re.findall(card, template, re.S):
        if (attack, state) not in there:
            raise Missing(f'the template shows the card {attack} as "{state}", and the page "Try to break it" has no such card')
    return {"scenes": str(len(cards)), "stopped_shown": str(shown), "not_shown": str(len(cards) - shown - still), "still_works": str(still),
            "still_work_words": "still works" if still == 1 else "still work", "scenes_on_virtax": str(on_virtax), "scenes_without": str(len(cards) - on_virtax)}


def refusals(run, shown, beside):
    """Why this run may not fill the public page. Empty: it may. `shown` is the folder of the pages it stored, or
    `None`. `beside` is where that folder has to be: next to the run's file, under its name with "-shown"."""
    why = []
    if run["failed"] or run["ended"]:
        why.append(f"the run has not passed: {run['checks'] - run['failed']} of {run['checks']} checks")
    if run["changed"]:
        why.append("the run was made from files that were not committed")
    if run["ai"] != "claude":
        why.append(f"no AI wrote in this run (the AI: {run['ai']})")
    missing = [person for person in PEOPLE if person not in run["people"]]
    if missing:
        why.append("not in the run: " + ", ".join(missing))
    else:
        wishes = sum(1 for person in PEOPLE if run["people"][person]["wish"])
        if wishes != 3:
            why.append(f"the page says that three of its four people have a wish, and in the run {wishes} have one")
    lacks = [f"{person}-{when}.html" for person in PEOPLE for when in ("before", "after")
             if shown is None or not (shown / f"{person}-{when}.html").is_file()]
    if lacks:
        why.append("the run stored no page for the pictures" if shown is None else "the run's stored pages lack " + ", ".join(lacks))
    if shown is not None:
        # The page says that the pictures are of this run. So the run has to say that it kept them, and the folder
        # has to be the one that lies beside its file.
        if run["kept_pages"] != ["after", "before"]:
            why.append("the run's file does not say that it kept each person's page, before the update and after it")
        if shown.resolve() != beside.resolve():
            why.append(f"the stored pages are not the folder beside the run's file ({beside.name})")
    return why


def last_built(version):
    """The last build of a wish, as the update's record has it. Empty: there is none."""
    last = (version.get("tries") or {}).get("last")
    return last.get("built") or {} if isinstance(last, dict) else {}


def check_unseen(built):
    """Whether no world with live data could do the check of its wish to the end (spec 05, "What nobody saw with live data")."""
    return bool((built.get("not_seen") or {}).get("check_step"))


def looked_different(built):
    """Whether a page of it looked different, and the owner said yes to that."""
    return built.get("found", {}).get("comparison") == "looks_different" and (built.get("owner") or {}).get("is_fine") is True


def was_only_read(version):
    """Whether every test of its last build passed, but nobody could do its check to the end with live data, and the owner has read that."""
    built = last_built(version)
    return check_unseen(built) and "looks_different" not in built.get("found", {}).values() and (built.get("owner") or {}).get("is_fine") is True


# What became of a person, in the words of the page. The words are fixed, and the run chooses among them.
def outcome(person, run):
    """(class, headline, sentence) for the card after the update. `None`: the person is not in the run."""
    they = run["people"].get(person)
    if they is None:
        return None
    became = they["became"]
    if became == "main":
        return "good", "Got the new release", "On the main app, as before. Nothing of the others' wishes is there."
    asked = " It looked different from the old version, so it needed the owner's yes, and a test program gave it." if they["looked_different"] else ""
    if they["wish"] in run["asked_and_unseen"]:
        asked += " With the live data nobody could do its whole check, and the owner's page said so beside that question."
    read = " With the live data nobody could do its whole check, so the owner had to read that first, and a test program pressed the button." if they["wish"] in run["only_read"] else ""
    if became == "carried_over":
        if they["tries"] != 1:
            raise Missing(f"{person}: carried over, and {they['tries']} tries")
        chosen = " We chose this wish with the release known, so that one comes along by itself." if they["wish"] == CHOSEN else ""
        return "good", "Came along by itself", f"The change still fitted the new release. Its check passed there, and nobody asked the AI.{asked}{read}{chosen}"
    if became == "rebuilt":
        if they["tries"] == 1:
            words = "The AI wrote the change again for the new release, and its check passed at the first try."
        else:
            words = f"The AI wrote the change again for the new release. Its check passed at try {they['tries']}."
        return "good", "Written again by the AI", words + asked + read
    if became == "kept":
        if they["old"] != "safe":
            raise Missing(f"{person} keeps an old version that was not found safe: {they['old']}")
        tries = "One try" if they["tries"] == 1 else f"{they['tries']} tries"
        ours = they["our_check"]
        why = f" It would have stopped a right version too: {ours[0]}. That fault is ours." if ours else ""
        return "stay", "Keeps the old version", f"{tries} failed this wish's check.{why} The old version was tested with the new data, and it stays."
    return "stay", "Back on the main app", "No new version passed its check, and the old one was not safe with the new data. Our page says why."


def gits_words(run):
    """What the short card of a wish that stayed leaves out: our check was wrong, and yet it was not the only thing that was."""
    words = ""
    for person in PEOPLE:
        they = run["people"].get(person)
        if they and they["became"] == "kept" and they["our_check"]:
            if not they["gits_broke"]:
                raise Missing(f"{person}: nobody has written down whether git's version of {they['wish']} had a broken page (GITS_VERSION_BROKE)")
            here = [f"each try of {NAMES[person]}'s wish stopped at the field that the release renamed"] if len(they["our_check"]) == they["tries"] else []
            here += ["the AI wrote the same text twice"] if they["same_twice"] else []
            words += f" In this run {', and '.join(here)}." if here else ""
            words += {"this run": f" Git's version of {NAMES[person]}'s wish also had a page that was unavailable (502).",
                      "earlier runs": f" In earlier runs git's version of {NAMES[person]}'s wish, the same as here, also had a page that was unavailable (502)."}[they["gits_broke"]]
    return words


def known_words(run):
    """That the wishes of the page had met this release before. "The same way" only if it is so for each of them."""
    became = {they["wish"]: they["became"] for person, they in run["people"].items() if person in PEOPLE and they["wish"]}
    if not became.keys() <= KNOWN.keys():
        raise Missing("nobody has written down if these wishes had met the release before (KNOWN): " + ", ".join(sorted(became.keys() - KNOWN.keys())))
    same = ": they ended the same way" if all(KNOWN[wish] == way for wish, way in became.items()) else ""
    return f"we had tried these wishes with this release before{same}."


def marks(run, past, wish, draft_because):
    """The value of each {{mark}} of the template. `past` is what `history` counted, `wish` what `wish_words` wrote."""
    others = sum(1 for person, they in run["people"].items() if person not in PEOPLE and they["wish"])
    plain = sum(1 for person, they in run["people"].items() if person not in PEOPLE and not they["wish"])
    with_wish = [they for they in run["people"].values() if they["wish"]]
    along = sum(1 for they in with_wish if they["became"] in ("carried_over", "rebuilt"))
    kept = sum(1 for they in with_wish if they["became"] == "kept")
    left = sum(1 for they in with_wish if they["became"] == "left")
    rest = []
    if kept:
        rest.append(f"{kept} stayed on {'its' if kept == 1 else 'their'} old version, which was tested with the new data first")
    if left:
        rest.append(f"{left} went back to the main app")
    switch_all = run["switch_saves"] + run["switch_not_saved"]
    read = len(run["only_read"])
    asked = len(run["asked"]) - read
    unseen = len(run["asked_and_unseen"])
    which = "" if unseen == asked == 1 else "each " if unseen == asked else "one of them " if unseen == 1 else f"{unseen} of them "
    values = {
        "day": run["day"], "virtax": run["virtax_version"], "commit": run["commit"].split()[0][:7],
        "saves_count": f"{thousands(run['saves'])} of {thousands(run['saves'])}" if run["saves_there"] else f"Not all of {thousands(run['saves'])}",
        "class:saves": "" if run["saves_there"] else "against",
        "looks": thousands(run["looks"]), "broken": thousands(run["broken"]),
        "broken_words": (("looks at a page showed an error: " + " and ".join(f"a {what}" for what in run["broken_as"])) if run["broken"]
                         else "looks at a page showed an error, all through the update")
                        + "".join(f". {count} {words}" for kind, words in NOTES.items() if (count := run["notes"][kind])),
        "class:broken": "against" if run["broken"] else "",
        "switch_saves": f"{thousands(run['switch_saves'])} of {thousands(switch_all)}",
        "class:switch_saves": "against" if run["switch_not_saved"] else "",
        "wishes_along": f"{along} of {len(with_wish)}", "wishes_rest": (". " + ", and ".join(rest)) if rest else "",
        # Only a run that passed is told as one of those that passed. The draft of another one says nothing of them.
        "runs_words": "" if not past["this"] else (
            f"The whole update has passed {times(past['passes'])}"
            + (past["between"] or ".")
            + (f" {past['earlier']} earlier run{'' if past['earlier'] == 1 else 's'} did not pass." if past["earlier"] else "")
            + (f" {past['later']} later run{'' if past['later'] == 1 else 's'} did not pass{past['later_why']}." if past["later"] else "")
            + planted_words(past["planted"], past["stopped"])),
        "numbers_of": "the last run that passed" if past["this"] else "one run",
        "wish_words": wish, "known_words": known_words(run), "gits_words": gits_words(run),
        "owner_words": {"call": "A test program called what the owner's buttons call: “Begin”",
                        "pages": "A test program sent the clicks through the owner's real pages: “Begin”",
                        "pointer": "A test program pressed the buttons on the owner's real pages, with a pointer in a browser: “Begin”"}[run["owner_by"]]
                       + ("" if not asked else (", and the yes when the owner was asked about "
                                                + ("one version" if asked == 1 else f"{asked} versions") + " that looked different"
                                                + ("" if not unseen else f", {which}with a check that nobody could do to its end with the live data")))
                       + ("" if not read else (", and “I have read this” about " + ("one version" if read == 1 else f"{read} versions")
                                               + " whose whole check nobody could do with the live data")) + ".",
        "times_words": " We publish no time of this run: the computer was busy with other work." if run["busy"] else "",
        "ai_words": "a real AI" if run["ai"] == "claude" else "no AI",
        "others_words": ("" if not others else f" The run had {others} more {'person' if others == 1 else 'people'} with a wish, counted here and not shown.")
                        + ("" if not plain else f" {plain} more without a wish {'is' if plain == 1 else 'are'} not shown."),
        "bar": "; ".join(draft_because) or "this run may fill the page, and some parts of the page are not there yet",
    }
    for person in PEOPLE:
        became = outcome(person, run)
        if became is None:
            values[f"class:{person}"], values[f"headline:{person}"] = "stay", "Not in this run"
            values[f"words:{person}"] = "The run that this page shows did not have this person yet."
        else:
            values[f"class:{person}"], values[f"headline:{person}"], values[f"words:{person}"] = became
    return values


# The tree of the page: the update of run 8 as the owner's page draws it (evidence/golden-2/tree). Its number is the one of evidence/golden-2/README.md.
TREE_RUN, TREE_NUMBER = "golden-2-2026-12-24-150835", 8
# The branches with a red cross, by the number that the drawing gives them: the wish, and whose it is.
TREE_BRANCHES = {"1": ("missed-deadlines", "teacher-1"), "2": ("this-week", "parent-2")}
HER_OR_HIS = {"teacher-1": "her", "parent-2": "his"}
# A red cross in the drawing: its branch, where its line begins, and where it stands.
CROSS = re.compile(r'data-stopped="(\d+)"><path class="b failed" stroke-width="[\d.]+" d="M([\d.]+) ([\d.]+)L([\d.]+) ([\d.]+)"/>')


def tree(golden=pathlib.Path(__file__).resolve().parents[1] / "golden-2"):
    """The marks of the tree and of the reasons at its red crosses, from what the run of the tree stored. `golden` is evidence/golden-2.

    The drawing knows how many tries of a wish failed, and not which cross is which. So the page gives each cross a letter, and says beside
    the letter which try it is."""
    stored, drawing = golden / "results" / TREE_RUN, (golden / "tree/tree.svg").read_text(encoding="utf-8")
    text = stored.with_name(f"{TREE_RUN}.txt").read_text(encoding="utf-8")
    run = read(text)
    if refused := [why for why in (run["failed"] and "it has a failed check", run["ended"] and "it did not end with 0") if why]:
        raise Missing(f"the run of the tree, {TREE_RUN}: {', '.join(refused)}")
    versions = json.loads(one(text, r'^(\{"id":.*"versions":.*\})$', "the update's record of the tree's run"))["versions"]
    now = {json.loads(line)["app"].get("version") for line in re.findall(r'^\s+"live" (\{"app":.*\})$', text, re.M)}
    # How each try was made, and which version it gave: only the steps of the run still say it of a try that failed.
    made = {}
    for line in stored.with_name(f"{TREE_RUN}-steps.txt").read_text(encoding="utf-8").splitlines():
        _, wish, step = line.split(" ", 2)
        tries = json.loads(step)["tries"]
        if isinstance(tries["last"], dict):
            made[wish, tries["number"]] = tries["last"]["built"]

    wanted = {wish: len(version.get("failures") or {}) for wish, version in versions.items() if version.get("failures")}
    drawn = [found for found in CROSS.findall(drawing)]
    if sorted(TREE_BRANCHES[branch][0] if branch in TREE_BRANCHES else branch for branch, *_ in drawn) != sorted(wish for wish, count in wanted.items() for _ in range(count)):
        raise Missing(f"the tree has its red crosses at the branches {', '.join(branch for branch, *_ in drawn)}, and the run stored these failed tries: {wanted}")
    left, _, width, height = map(float, one(drawing, r'viewBox="([^"]+)"', "the size of the tree").split())

    values, letters = {}, iter("abcdefgh")
    for branch, (wish, person) in TREE_BRANCHES.items():
        crosses = sorted((tuple(map(float, place)) for number, *place in drawn if number == branch), key=lambda place: place[2])  # the letters read from left to right
        for number, place in zip(sorted(versions[wish]["failures"], key=int), crosses, strict=True):
            letter, built = next(letters), made.get((wish, int(number)))
            if built is None:
                raise Missing(f"the steps of {TREE_RUN} don't say how try {number} of {wish} was made")
            if built["version"] in now:
                raise Missing(f"the page says that nobody was moved to a try that failed, and somebody is on try {number} of {wish}")
            # The letter stands a bit behind the cross, on the same line.
            from_x, from_y, x, y = place
            far = 1 + 27 / ((x - from_x) ** 2 + (y - from_y) ** 2) ** 0.5
            x, y = from_x + (x - from_x) * far, from_y + (y - from_y) * far
            what, words, kept = why_it_failed(wish, int(number), versions[wish], built["how"], run["people"][person], person)
            values |= {f"cross:{letter}:at": f"left:{(x - left) / width:.2%};top:{y / height:.2%}", f"cross:{letter}:name": f"{NAMES[person]}'s wish, try {number}: {what}",
                       f"cross:{letter}:words": words, f"cross:{letter}:stored": kept}
    return values | {
        "crosses": count(len(drawn)).capitalize(),
        "tree_words": f"Run {TREE_NUMBER}, {run['day']}: the first whole update that passed, and not the run of the four people above. The owner's page of our server drew the tree afterwards, from what the server had stored. "
                      "Each branch is a wish, each half circle a release. The number in a box is the try that passed, a blue leaf a machine that people could use. The letters are ours: the drawing doesn't say which cross is which try. "
                      "We had tried these wishes with this release before, and a test program began the update and gave the owner's yes, not through the owner's pages.",
    }


def why_it_failed(wish, number, version, how, they, person):
    """(what, sentences, the stored reason) for one try that failed, in fixed words. A reason that has none writes nothing."""
    reason = version["failures"][str(number)].get("check_failed") or {}
    try:
        kept = {name: reason[name] for name in ("scene", "step", "operation", "reason")} | {"status": reason["observed"]["status"]}
    except (KeyError, TypeError) as error:
        raise Missing(f"the reason of try {number} of {wish} can't be read: {error!r}") from error
    ours = OUR_CHECK.get((wish, kept["scene"], kept["step"])) if kept["reason"] == "not_found" else None
    if kept["status"] == 502 and how == "carried_over":
        what = "a page was unavailable"
        words = f"Git moved {HER_OR_HIS[person]} change to the new release without a conflict. Then the wish's own check opened {HER_OR_HIS[person]} page, and the answer was an error (502): the change still asked for a field that the release had renamed."
    elif ours and how == "rebuilt" and kept["status"] == 200:
        what = "our check looked for an old name"
        words = f"The AI had written the change again. The wish's own check stopped it: {ours}. It would have stopped a right version too. That fault is ours."
    else:
        raise Missing(f"nobody has written how the page tells why try {number} of {wish} failed: {how}, {json.dumps(kept)}")
    if number < they["tries"]:
        words += " The AI was told which step had failed and how the page had answered, and nothing that stood on it."
        words += " Its next try passed." if they["became"] == "rebuilt" and number + 1 == they["tries"] else " Its next try failed too."
    elif they["became"] == "kept" and they["old"] == "safe":
        words += f" After {count(number)} tries our server stops trying. The old version was tested with the new data, and {NAMES[person]} keeps it."
    else:
        raise Missing(f"nobody has written how the page tells the end of {wish}: {they['became']}, {they['old']}")
    return what, words, json.dumps(kept)


def fill(template, values, draft):
    """The page, and the values that the template did not use."""
    def block(match):
        keep = (match.group(1) == "#") == {"draft": draft, "machines": bool(values.get("machines_made"))}[match.group(2)]
        return match.group(3) if keep else ""

    template, blocks = re.subn(r"\{\{([#^])(draft|machines)\}\}(.*?)\{\{/\2\}\}", block, template, flags=re.S)
    used = set()

    def put(match):
        name = match.group(1)
        if name not in values:
            raise Missing(f"the template has a mark that no rule fills: {{{{{name}}}}}")
        used.add(name)
        return html.escape(values[name], quote=True)

    page = re.sub(r"\{\{([a-z_:0-9-]+)\}\}", put, template)
    left = re.search(r"\{\{.*?\}\}", page, re.S)
    if left:
        raise Missing(f"the template has a mark that can't be read: {left.group(0)[:40]}")
    if not draft and 'class="wait"' in page:
        raise Missing("the page still has a mark that waits for something (class=\"wait\"), so it can only be a draft")
    return page, sorted(set(values) - used)


LOST = "404.html"  # Cloudflare Pages looks for this name


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--run", required=True, type=pathlib.Path)
    parser.add_argument("--break-it", required=True, type=pathlib.Path)
    parser.add_argument("--template", required=True, type=pathlib.Path)
    parser.add_argument("--out", required=True, type=pathlib.Path)
    parser.add_argument("--shown", type=pathlib.Path)
    parser.add_argument("--wish-run", type=pathlib.Path)
    parser.add_argument("--draft", action="store_true")
    options = parser.parse_args(arguments)
    try:
        run = read(options.run.read_text(encoding="utf-8"))
        why = refusals(run, options.shown, options.run.with_name(options.run.stem + "-shown"))
        if why and not options.draft:
            print("fill: nothing written: " + "; ".join(why), file=sys.stderr)
            return 2
        template = options.template.read_text(encoding="utf-8")
        values = (marks(run, history(options.run), wish_words(options.wish_run), why) | {"wish_update_words": wish_update_words(options.wish_run)}
                  | machines(options.wish_run) | tree() | attacks(options.break_it.read_text(encoding="utf-8"), template))
        page, unused = fill(template, values, options.draft)
        lost = (pathlib.Path(__file__).parent / LOST).read_text(encoding="utf-8")
    except (Missing, OSError) as error:
        print(f"fill: nothing written: {error}", file=sys.stderr)
        return 2
    options.out.write_text(page, encoding="utf-8")
    options.out.with_name(LOST).write_text(lost, encoding="utf-8")
    print(f"fill: {options.out} from the run of {run['date']}" + (f", as a draft ({'; '.join(why) or 'asked for'})" if options.draft else "")
          + (f". Not used by the template: {', '.join(unused)}" if unused else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
