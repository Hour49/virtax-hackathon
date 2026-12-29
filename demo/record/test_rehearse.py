"""Tests rehearse.sh without a screen: `python3 demo/record/test_rehearse.py` (no Xvfb, no browser, no virtax).

rehearse.sh and lib.sh are the real ones, on the fakes of test_stage.py. The pages come from a web server of the
test. A whole rehearsal waits as long as the real one does between its layouts, about a minute.

So this says nothing about what a take looks like: only that the script gets to its end from this folder, that it is
red when a take fails, and that it starts nothing while a page does not answer.
"""
import pathlib
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from test_stage import PATIENCE, RECORD, Stage, free_port, gone  # noqa: E402


class TheRehearsal(unittest.TestCase):
    """rehearse.sh from this folder, on the fakes. Its pages come from a web server of the test."""

    def rehearsal(self, pages, **env):
        stage = Stage(rehearse=[], **env)
        self.addCleanup(stage.close)
        site = stage.folder / "site"
        for page in pages:
            (site / page).parent.mkdir(parents=True, exist_ok=True)
            (site / page).write_text("<title>a page</title>")
        port = free_port()
        server = subprocess.Popen(["python3", "-m", "http.server", str(port), "--bind", "127.0.0.1", "--directory", site],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(lambda: (server.kill(), server.wait()))
        end = time.monotonic() + PATIENCE
        while socket.socket().connect_ex(("127.0.0.1", port)) != 0:
            self.assertLess(time.monotonic(), end, "the web server of the test did not start")
            time.sleep(0.05)
        app = f"http://127.0.0.1:{port}"
        stage.command += [app, app, app, app, f"{app}/owner.html", f"{app}/one.html"]
        return stage.start()

    def test_the_note_beside_the_strip_is_the_one_short_label_in_every_layout(self):
        # The note keeps its width and the strip's words give way: beside ", a draft for the owner's page" the line of
        # strip-live.sh lost its end. More words belong into the title, above the windows.
        script = (RECORD / "rehearse.sh").read_text()
        self.assertIn('NOTE="REHEARSAL without virtax"\n', script)
        layouts = re.findall(r'^back "(.*)"$', script, re.M)
        self.assertGreaterEqual(len(layouts), 4)
        for layout in layouts:
            notes = re.findall(r"note=([^&]*)", layout)
            self.assertIn(notes, ([], ["$NOTE"]), layout)

    ALL = ("__dev/as/pupil-3", "__dev/as/teacher-1", "__dev/as/parent-2", "__dev/as/teacher-2", "owner.html", "one.html")

    def test_a_whole_rehearsal_gets_to_its_end_with_its_takes_in_a_folder_of_this_run(self):
        stage = self.rehearsal(self.ALL)
        code, said = stage.ended()
        self.assertEqual(code, 0, said)
        self.assertIn("the rehearsal got to its end", said)
        takes = sorted(one.name for one in (stage.run_folder() / "takes").iterdir())
        self.assertEqual(takes, ["four-1.png", "four-2.png", "four-at-4s.png", "four.mp4", "four.txt", "kill-1.png", "kill.mp4", "kill.txt",
                                 "one-1.png", "update-1.png"])
        self.assertIn("rehearse.sh http://127.0.0.1:", (stage.run_folder() / "takes/four.txt").read_text())
        self.assertEqual(gone([*stage.started("xvfb"), *stage.started("chrome")]), [])

    def test_a_rehearsal_whose_takes_fail_is_red_also_beside_the_takes_of_an_earlier_one(self):
        # The takes of a rehearsal before, where the first form of the stage kept them.
        earlier = pathlib.Path(tempfile.mkdtemp(prefix="stage-earlier-"))
        self.addCleanup(shutil.rmtree, earlier, True)
        (earlier / "takes").mkdir()
        for name in ("four.mp4", "kill.mp4"):
            (earlier / "takes" / name).write_text("an old take")
        code, said = self.rehearsal(self.ALL, FFMPEG_ENDS="255", STAGE=str(earlier)).ended()
        self.assertEqual(code, 1, said)
        self.assertNotIn("the rehearsal got to its end", said)
        self.assertNotIn("seconds,bytes", said)

    def test_a_rehearsal_starts_nothing_while_one_of_its_pages_does_not_answer(self):
        stage = self.rehearsal([page for page in self.ALL if page != "__dev/as/parent-2"])
        code, said = stage.ended()
        self.assertEqual(code, 2, said)
        self.assertIn("no page at http://127.0.0.1:", said)
        self.assertIn("/__dev/as/parent-2", said)
        self.assertEqual((stage.started("xvfb"), stage.run_folder()), ([], None))


if __name__ == "__main__":
    unittest.main()
