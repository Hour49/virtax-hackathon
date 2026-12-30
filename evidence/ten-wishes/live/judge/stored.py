#!/usr/bin/env python3
"""The files of each wish as the run on virtax stored them, for the judges. Without arguments it prints which run each wish has."""
import hashlib
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import all as ten  # noqa: E402


def run_of(wish):
    """The one run that has the result of this wish, or None."""
    runs = [run for run in ten.runs_in(ten.RESULTS) if run.wish == wish and run.has_a_result]
    if len(runs) > 1:
        raise ValueError(f"wish {wish} has {len(runs)} results")
    return runs[0] if runs else None


def came_out(wish):
    run = run_of(wish)
    return run is not None and run.outcome["outcome"] != "not built"


def files(wish):
    """Path and text of each file that the wish changed. Each has to have the hash that the ledger of the run had."""
    if not came_out(wish):
        raise ValueError(f"wish {wish} was not built, so all its lines are wrong")
    run, got = run_of(wish), {}
    for path, wanted in run.outcome["files"].items():
        content = (run.folder / "files" / path).read_bytes()
        if hashlib.sha256(content).hexdigest() != wanted:
            raise ValueError(f"{run.name}: {path} is not the file that ran on virtax")
        got[path] = content.decode("utf-8")
    if not got:
        raise ValueError(f"{run.name} came out without a file")
    return got


if __name__ == "__main__":
    for number in ten.WISHES:
        print(f"wish {number}:", f"{run_of(number).name}, {', '.join(files(number))}" if came_out(number) else "no version of it was built")
