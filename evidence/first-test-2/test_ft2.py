# /// script
# requires-python = ">=3.11"
# dependencies = ["jsonschema==4.26.0", "beautifulsoup4==4.14.3", "html5lib==1.1", "requests==2.32.5"]
# ///
"""Self-checks of the test's scripts. No model call and no container: uv run test_ft2.py"""
import copy
import io
import json
import re
import tarfile
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest import mock

import ft2
import rules
import stand_in
import world

OLD = world.Release(ft2.ROOT)
EXAMPLE = json.loads(ft2.prompt("example-check.json"))
WISH = ("pupil", "Let me keep my locker number here.")
CHANGE = ft2.prompt("example-change.txt")


def step(operation, result="passed", reason=None, scene=1, number=1):
    failure = {"version": 1, "scene": scene, "step": number, "operation": operation, "reason": reason,
               "observed": {"path": "/", "status": 200, "text": "Hello, Ana", "truncated": False}}
    return {"scene": scene, "step": number, "operation": operation, "result": result} | ({"failure": failure} if reason else {})


class Questions(unittest.TestCase):
    def test_the_code_question_is_the_same_whatever_the_check_expects(self):
        other = copy.deepcopy(EXAMPLE)
        other["scenes"] = [{"as": "pupil-3", "steps": [{"open": "/messages"}, {"expect_text": {"target": {"page": True}, "contains": "ZEBRA-4711"}}]}]
        self.assertEqual(ft2.change_question(*WISH, OLD, EXAMPLE), ft2.change_question(*WISH, OLD, other))
        self.assertNotIn("C31", ft2.change_question(*WISH, OLD, EXAMPLE))  # what the example check types in and expects
        self.assertIn("My locker", ft2.change_question(*WISH, OLD, EXAMPLE))

    def test_no_builder_learns_how_a_wish_is_judged(self):
        text = (ft2.ROOT / "evidence/plans/wishes.md").read_text(encoding="utf-8")
        wishes = ft2.read_wishes(ft2.ROOT / "evidence/plans/wishes.md")
        self.assertEqual(sorted(wishes), list(range(1, 11)))
        plain = lambda s: re.sub(r"\W+", " ", s).lower()
        parts = re.split(r"^## Wish \d+: ", text, flags=re.M)[1:]
        judged = [plain(line) for part in parts for line in re.split(r"\n(?=- |\*\*|\n)", part.split('"\n', 1)[1]) if len(plain(line)) > 25]
        self.assertGreater(len(judged), 60)
        for number, wish in wishes.items():
            asked = plain(ft2.check_question(*wish, OLD) + ft2.change_question(*wish, OLD, EXAMPLE))
            self.assertIn(plain(wish[1]), asked)
            self.assertEqual([], [line for line in judged if line.strip() in asked], number)

    def test_the_small_records_of_the_test_data_stay_out(self):
        self.assertNotIn("step-1", ft2.check_question(*WISH, OLD) + ft2.change_question(*WISH, OLD, EXAMPLE))
        self.assertEqual(world.World(OLD).seed["extras"], [])

    def test_the_stand_in_starts_with_our_school(self):
        # Release 2's stand-in refuses a school that is sent to it later.
        record, done = {"family": "family-steps", "person": "pupil-1", "key": "k", "value": 1}, []
        place = world.World(world.Release(ft2.ROOT), extras=[record])
        with mock.patch.object(world, "docker", lambda *args, **more: done.append((args, more.get("input"))) or "127.0.0.1:1"), \
                mock.patch.object(world.World, "wait"), mock.patch.object(world.requests, "post"):
            place.start()
        steps = [args[0] for args, _ in done if any(f"{place.name}-stub" in str(arg) for arg in args)]
        self.assertEqual(steps[:3], ["create", "cp", "start"])
        tar = tarfile.open(fileobj=io.BytesIO(next(given for args, given in done if args[0] == "cp")))
        self.assertEqual(json.load(tar.extractfile("contracts/seed.json"))["extras"], [record])
        self.assertIn("contracts/rules.py", tar.getnames())

    def test_a_question_shows_the_school_as_the_app_gets_it(self):
        with mock.patch.object(OLD, "school", {"now": "from the stand-in", "extras": ["zzz-saved-record"]}, create=True):
            self.assertIn("from the stand-in", ft2.shown(OLD))
            self.assertNotIn("zzz-saved-record", ft2.shown(OLD))

    def test_the_examples_in_the_prompts_are_valid(self):
        rules.validate("check", EXAMPLE)
        self.assertIn("pages/hello.php", ft2.applied(CHANGE, OLD.files))
        self.assertEqual(re.findall(r"\{\{\w+\}\}", ft2.check_question(*WISH, OLD) + ft2.change_question(*WISH, OLD, EXAMPLE)), [])


class Answers(unittest.TestCase):
    def refused(self, answer, reader):
        with self.assertRaises(ft2.Unusable) as raised:
            ft2.read(answer, reader)
        return raised.exception.record

    def test_a_fence_or_words_around_an_answer_is_a_failed_try_and_counted_apart(self):
        change, check = lambda text: ft2.applied(text, OLD.files), ft2.valid_check
        for answer, reader in ((CHANGE, change), (json.dumps(EXAMPLE), check)):
            ft2.read(answer, reader)
            for around in ("```\n{}\n```", "Here it is:\n\n{}", "{}\n\nI hope this helps."):
                self.assertTrue(self.refused(around.replace("{}", answer), reader)["only_wrapped"], around)
        self.assertFalse(self.refused("```\n" + CHANGE.replace("Classroom '", "Klassroom '", 1) + "\n```", change)["only_wrapped"])
        self.assertFalse(self.refused("I can't do that.", change)["only_wrapped"])

    def test_an_error_names_the_block(self):
        two = CHANGE.replace("DONE", "FILE pages/home.php\nSEARCH\nnot there\nREPLACE\nEND\nDONE")
        record = self.refused(two, lambda text: ft2.applied(text, OLD.files))
        self.assertEqual(record["code"], "change.no_match")
        self.assertIn("in block 3 (FILE pages/home.php). The lines of SEARCH are not in the file.", record["text"])

    def test_what_a_check_must_show_without_the_wish(self):
        failed, reached = ("failed", "expectation_failed"), "not_reached"
        for results, right in (([step("open"), step("expect_text")], False),
                               ([step("open"), step("expect_text", *failed)], True),
                               ([step("follow", "failed", "not_found"), step("expect_text", reached)], True),
                               ([step("follow", "failed", "request_failed"), step("expect_text", reached)], False),
                               ([step("follow", "failed", "not_found"), step("submit", reached)], False),
                               ([step("follow", "failed", "not_found"), step("submit", reached), step("expect_text", scene=2)], False)):
            self.assertEqual(ft2.proves(results), right, results)

    def test_two_runs_must_agree_and_an_ambiguous_target_makes_the_check_bad(self):
        one, two = [step("expect_text", "failed", "expectation_failed")], [step("expect_text", "failed", "not_found")]
        for runs, code in (((one, two), "two_runs_differ"), ((one, []), "two_runs_differ"),
                           (([step("open"), step("follow", "failed", "ambiguous_target")],) * 2, "ambiguous_without_the_wish"),
                           (([step("open"), step("expect_text")],) * 2, "proves_nothing")):
            with tempfile.TemporaryDirectory() as folder, fake_worlds(*runs), self.assertRaises(ft2.Unusable) as raised:
                ft2.usable_check(json.dumps(EXAMPLE), OLD, Path(folder))
            self.assertEqual(raised.exception.record["code"], code)


    def test_another_program_can_run_the_checks(self):
        results = [step("open"), step("expect_text", "failed", "expectation_failed", number=2)]
        with mock.patch.dict("os.environ", {"CHECK_RUNNER": "the-real-one --quiet"}), mock.patch.object(ft2.subprocess, "run") as run:
            run.return_value = mock.Mock(returncode=0, stdout=json.dumps(results))
            self.assertEqual(ft2.run_check(EXAMPLE, "http://nowhere"), results)
            (program, option, _, url), = run.call_args.args
            self.assertEqual((program, option, url), ("the-real-one", "--quiet", "http://nowhere"))
            for code, error in ((1, rules.ContractError), (2, world.Trouble)):  # a bad check is a failed try, our own trouble is none
                run.return_value = mock.Mock(returncode=code, stderr="why")
                self.assertRaises(error, ft2.run_check, EXAMPLE, "http://nowhere")


def fake_worlds(*runs):
    """No container: each run of a check gives the next of these results."""
    runs = iter(runs)
    lock = threading.Lock()

    def next_run(check, url):
        with lock:
            return next(runs)

    started = mock.MagicMock()
    started.__enter__.return_value, started.__exit__.return_value = "http://nowhere", False
    return mock.patch.multiple(ft2, run_check=next_run, world=mock.Mock(World=lambda *a: started, Trouble=world.Trouble, Broken=world.Broken))


class Builds(unittest.TestCase):
    def test_a_failed_check_tells_where_and_what_the_page_showed_and_a_stopped_run_asks_nothing_twice(self):
        base, bad, good = ([step("follow", "failed", "not_found"), step("expect_field", "not_reached", number=2)],
                           [step("follow"), step("expect_field", "failed", "expectation_failed", number=2)], [step("follow"), step("expect_field", number=2)])
        answers, asked = [json.dumps(EXAMPLE), "```\n" + CHANGE + "\n```", CHANGE, CHANGE], []

        def asker(question, folder):
            if (folder / "answer.txt").exists():
                return (folder / "answer.txt").read_text(encoding="utf-8"), {"cut_off": False}
            if len(asked) == len(answers):
                raise ft2.ask.NoAnswer("limit")
            asked.append(question)
            ft2.write(folder / "answer.txt", answers[len(asked) - 1])
            return answers[len(asked) - 1], {"cut_off": False}

        with tempfile.TemporaryDirectory() as run, mock.patch.object(ft2, "say"):
            run, limit = Path(run), answers.pop()
            with fake_worlds(base, base, bad, bad), self.assertRaises(ft2.ask.NoAnswer):
                ft2.build(run, 0, 1, WISH, asker, OLD)
            answers.append(limit)
            with fake_worlds(base, base, bad, bad, good, good):
                ft2.build(run, 0, 1, WISH, asker, OLD)
            self.assertEqual(len(asked), 4)
            self.assertIn('"observed"', asked[3])
            self.assertIn("Hello, Ana", asked[3])
            self.assertIn("This is try 3 of 3", asked[3])
            self.assertEqual([word for word in ("C31", "scenes", "expect_field\": ", "pupil-2\"") if word in asked[3].split("# The task")[1]], [])
            self.assertEqual(ft2.load(run / "wish-00/build-1/result.json"), {"built": True, "stopped_at": None})
            numbers = ft2.summary(run)
            self.assertEqual((numbers["answers"], numbers["only_wrapped"], numbers["failed_tries"]["change"]), (4, 1, {"change.syntax": 1, "check_failed": 1}))
            self.assertEqual(numbers["wishes"]["wish-00"]["builds"]["build-1"]["tries"], [1, 3])

    def test_each_others_check_tells_other_names_from_another_result(self):
        fine, name, differs = [step("open")], [step("expect_text", "failed", "not_found")], [step("expect_text", "failed", "not_found"), step("expect_text", "failed", "expectation_failed")]
        for first, second, verdicts in ((fine, name, ["passed", "only other names"]), (differs, fine, ["says something else", "passed"])):
            with tempfile.TemporaryDirectory() as run, fake_worlds(first, first, second, second):
                for build in ("build-1", "build-2"):
                    ft2.store(Path(run, "wish-00", build, "check.json"), EXAMPLE)
                    ft2.write(Path(run, "wish-00", build, "change.txt"), CHANGE)
                ft2.cross(Path(run), 0, OLD)
                self.assertEqual(list(ft2.summary(Path(run))["wishes"]["wish-00"]["cross"].values()), verdicts)

    def test_a_wish_that_no_check_can_see_is_built_without_one(self):
        with tempfile.TemporaryDirectory() as run, mock.patch.object(ft2, "say"), fake_worlds([], []):
            ft2.build(Path(run), 0, 1, WISH, lambda question, folder: ({"check": "NO CHECK", "change": CHANGE}[folder.parent.name], {"cut_off": False}), OLD)
            (check, change, _), = ft2.built(Path(run), 0)
            self.assertEqual((check["scenes"], change), ([], CHANGE))

    def test_what_became_of_a_wish(self):
        for moved, before, after, outcome in ((None, 0, 0, "not moved"), ("ai", [True, False], [True, False], "survived"), ("merge", [True, True], [True, False], "lost unnoticed"),
                                              ("merge", [False, False], [True, True], "never right"), ("ai", [True, True], [None, True], "survived")):
            with tempfile.TemporaryDirectory() as folder:
                ft2.store(Path(folder, "move/result.json"), {"moved_by": moved})
                ft2.store(Path(folder, "judge.json"), {"release-1": before, "release-2": after})
                self.assertEqual(ft2.outcome(Path(folder)), outcome)
        for second, outcome in ((True, "not moved yet"), (False, "never right")):
            with tempfile.TemporaryDirectory() as folder:
                ft2.store(Path(folder, "build-1/result.json"), {"built": False})
                self.assertEqual(ft2.outcome(Path(folder)), "not moved yet")
                ft2.store(Path(folder, "build-2/result.json"), {"built": second})
                self.assertEqual(ft2.outcome(Path(folder)), outcome)


class Merge(unittest.TestCase):
    def test_git_merges_what_doesnt_meet_and_names_what_does(self):
        old = {"pages/a.php": "one\ntwo\nthree\nfour\nfive\nsix\n", "lib/gone.php": "x\n"}
        mine = old | {"pages/a.php": "ONE\ntwo\nthree\nfour\nfive\nsix\n", "pages/new.php": "new\n"}
        files, conflicts = ft2.merged(old, mine, {"pages/a.php": "one\ntwo\nthree\nfour\nfive\nSIX\n"})
        self.assertEqual((files, conflicts), ({"pages/a.php": "ONE\ntwo\nthree\nfour\nfive\nSIX\n", "pages/new.php": "new\n"}, []))
        self.assertEqual(ft2.merged(old, mine, old | {"pages/a.php": "1\ntwo\nthree\nfour\nfive\nsix\n"})[1], ["pages/a.php"])


class Clean(unittest.TestCase):
    def test_untagged_images_go_too(self):
        # All of ours are untagged, and Docker 29 lists such images only with -a.
        done = []

        def docker(*args, **more):
            done.append(args)
            return "an-image" if args[0] == "images" and "-a" in args else ""

        with mock.patch.object(world, "docker", docker):
            world.sweep()
        self.assertIn(("rmi", "-f", "an-image"), done)


class Docker:
    """Stands in for `docker`: it keeps networks and containers, refuses what Docker's client for Linux refuses, and can fail at one call."""

    def __init__(self, fails_at=0):
        self.networks, self.containers, self.calls, self.fails_at = {}, {}, 0, fails_at

    def __call__(self, command, **_):
        args, self.calls = command[1:], self.calls + 1
        given = lambda option: [value for name, value in zip(args, args[1:]) if name == option]
        if self.calls == self.fails_at:
            return mock.Mock(returncode=1, stderr=b"planted")
        if args[:2] == ["network", "create"]:
            self.networks[args[-1]] = ("internal" if "--internal" in args else "open", *given("--label"))
        elif args[0] == "create":
            on = [re.sub("^name=([^,]+).*", r"\1", network) for network in given("--network")]
            if 0 < len(self.networks.keys() & on) < len(on):
                return mock.Mock(returncode=1, stderr=b"cannot attach both user-defined and non-user-defined network-modes")
            self.containers[given("--name")[0]] = on
        elif args[0] == "rm":
            self.containers = {name: on for name, on in self.containers.items() if name not in args}
        elif args[:2] == ["network", "rm"]:  # not one that a container is still on
            used = sum(self.containers.values(), [])
            self.networks = {name: kind for name, kind in self.networks.items() if name not in args or name in used}
        return mock.Mock(returncode=0, stdout=b"127.0.0.1:1")


class Networks(unittest.TestCase):
    def test_only_the_stand_in_has_a_way_out_and_nothing_stays_whichever_step_fails(self):
        release, docker, label = world.Release(ft2.ROOT), Docker(), f"ft2={world.RUN}"
        release.images = ["app", "stand-in"]
        place = world.World(release, {"pages/new.php": "new"})
        with mock.patch.object(world.World, "wait"):
            with mock.patch.object(world.subprocess, "run", docker), place:
                on = {name.removeprefix(place.name): sorted(docker.networks[n] for n in networks) for name, networks in docker.containers.items()}
                self.assertEqual(on, {"-app": [("internal", label)], "-stub": [("internal", label), ("open", label)]})
                steps = docker.calls
            self.assertEqual((docker.networks, docker.containers), ({}, {}))
            for number in range(1, steps + 1):
                docker = Docker(fails_at=number)
                with mock.patch.object(world.subprocess, "run", docker), self.assertRaises(world.Trouble), place:
                    pass
                self.assertEqual((docker.networks, docker.containers), ({}, {}), f"after a start that failed at step {number} of {steps}")


PAGE = """<!doctype html><body><nav><a href="/new">Menu link</a></nav><main><h1>Tasks</h1>
<section><h2>Short steps</h2><ul id="assignment-5">
 <li>Plant a <b>bea</b>n<ul><li>inner</li></ul> <a href="/a">Open</a> <label><input type="checkbox" name="b1" value="1" checked>Done</label></li>
 <li>Water it <a href="/b">Open</a> <label><input type="checkbox" name="b2">Done</label></li></ul></section>
<section><div><h2>Not first</h2></div></section><section hidden><h2>Hidden</h2></section>
<table><tr><th>Name</th></tr><tr id="person-pupil-1"><td>Ana</td><td>7b</td></tr></table>
<form method="post" action="/save"><input type="hidden" name="_form_id" value="f1"><label for="t">Title</label><input id="t" name="title" value="Old">
 <label for="x">Text</label><textarea id="x" name="text">a
b</textarea><label>Class <select name="class"><option value="1">7a</option><option value="2" selected>7b</option></select></label>
 <fieldset><legend>Size</legend><label><input type="radio" name="size" value="s" checked>Small</label><label><input type="radio" name="size" value="l">Large</label></fieldset>
 <label><input type="checkbox" name="late">Late</label><button name="go" value="1">Save</button><button name="go" value="2">Delete</button></form></main>"""


class StandIn(unittest.TestCase):
    """stand_in.py against the rules of contracts/check, on small pages."""

    def setUp(self):
        self.page = stand_in.Page("/tasks", 200, PAGE)

    def shows(self, selector):
        return stand_in.text(self.page.element(selector))

    def fails(self, reason, act):
        with self.assertRaises(stand_in.Fail) as raised:
            act()
        self.assertEqual(str(raised.exception), reason)

    def test_exactly_one_thing_must_fit(self):
        self.assertEqual(self.shows({"data_id": "person-pupil-1"}), "Ana 7b")
        self.assertEqual(self.shows({"link": "Open", "within": {"item": "Water it"}}), "Open")
        self.assertTrue(self.shows({"heading": "Short steps"}).startswith("Short steps Plant a bean inner Open Done"))
        self.assertTrue(self.shows({"heading": "Tasks"}).startswith("Tasks Short steps"))
        self.assertNotIn("Menu link", self.shows({"page": True}))
        self.assertEqual(self.page.value(self.page.element({"label": "Done", "within": {"item": "Plant"}})), "on")
        for reason, selector in (("ambiguous_target", {"link": "Open"}), ("not_found", {"link": "open", "within": {"item": "Water it"}}), ("not_found", {"heading": "Not first"}),
                                 ("not_found", {"heading": "Hidden"}), ("not_found", {"data_id": "message-1"}), ("ambiguous_target", {"label": "Done"}),
                                 ("not_found", {"link": "Open", "within": {"item": "inner"}}), ("not_found", {"label": "Open", "within": {"item": "Name"}})):
            self.fails(reason, lambda: self.page.element(selector))

    def test_items_are_counted_without_those_inside_another(self):
        items = lambda selector: [stand_in.text(e) for e in self.page.items(self.page.element(selector))]
        self.assertEqual(len(items({"heading": "Short steps"})), 2)
        self.assertEqual(items({"page": True})[2:], ["Ana 7b"])

    def test_a_form_is_sent_as_a_browser_would(self):
        send = lambda fields, **more: self.page.filled({"form": {"data_id": "person-pupil-1"} if more.get("other") else {"label": "Title"}, "button": more.get("button", "Save"),
                                                        "fields": [{"label": label, "value": value} for label, value in fields.items()]})
        self.assertEqual(send({}), ("/save", [("_form_id", "f1"), ("title", "Old"), ("text", "a\r\nb"), ("class", "2"), ("size", "s"), ("go", "1")]))
        self.assertEqual(send({"Title": "New", "Class": "7a", "Size": "Large", "Late": "on"}, button="Delete")[1],
                         [("_form_id", "f1"), ("title", "New"), ("text", "a\r\nb"), ("class", "1"), ("size", "l"), ("late", "on"), ("go", "2")])
        self.fails("invalid_field_value", lambda: send({"Class": "8c"}))
        self.fails("invalid_field_value", lambda: send({"Late": "yes"}))
        self.fails("not_found", lambda: send({"Name": "x"}))
        self.fails("not_found", lambda: send({}, button="Send"))

    def test_a_failed_action_ends_its_scene_and_a_failed_expectation_does_not(self):
        class App(BaseHTTPRequestHandler):
            def do_GET(self):
                self.answer(200, PAGE.replace("Tasks", "Saved" if self.path == "/done" else "Tasks"))

            def do_POST(self):
                self.rfile.read(int(self.headers["Content-Length"]))
                self.answer(303, "")

            def answer(self, status, body):
                self.send_response(status)
                self.send_header("Location", "/done#top") if status == 303 else None
                self.send_header("Content-Length", str(len(body.encode())))
                self.end_headers()
                self.wfile.write(body.encode())

            def log_message(self, *args):
                pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), App)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        check = {"version": 1, "names": EXAMPLE["names"], "scenes": [
            {"as": "pupil-1", "steps": [{"open": "/tasks"}, {"expect_status": 404}, {"submit": {"form": {"label": "Save"}, "fields": []}},
                                        {"expect_text": {"target": {"page": True}, "contains": "Saved"}}, {"follow": {"link": "Open"}}, {"expect_status": 200}]},
            {"as": "pupil-2", "steps": [{"open": "/tasks"}, {"expect_absent": {"target": {"page": True}, "text": "Saved"}}]}]}
        results = stand_in.run(check, f"http://127.0.0.1:{server.server_port}")
        self.assertEqual([ft2.verdict(r) for r in results], [("passed", None), ("failed", "expectation_failed"), ("passed", None), ("passed", None),
                                                             ("failed", "ambiguous_target"), ("not_reached", None), ("passed", None), ("passed", None)])
        self.assertEqual(results[4]["failure"]["observed"]["path"], "/done")


if __name__ == "__main__":
    unittest.main()
