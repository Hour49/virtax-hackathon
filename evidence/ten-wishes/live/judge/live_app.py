"""One of the ten wishes that were built on virtax, in a browser, for a judge: `with app(4) as a: print(a.text("pupil-1", "/assignments"))`.

The app and its development stand-in for router and data run in containers without a way out, as on 24 December (../../judge/app.py), with exactly the files
that stored.py gives. Pictures go into the folder of the judge, JUDGE. `change` gets the test school before the app starts, for a case that nobody can make in the app."""
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "judge")]
import app as before  # noqa: E402
import stored  # noqa: E402

TITLES, main = before.TITLES, before.main


def app(wish, plain=False, change=None):
    before.files, before.HERE = stored.files, Path(os.environ["JUDGE"]).resolve()
    return before.app(wish, plain, change)
