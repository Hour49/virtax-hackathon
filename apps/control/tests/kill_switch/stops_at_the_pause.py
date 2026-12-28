"""Stops `control` in the moment in which virtax says that a machine stands still.

    vx cluster events --json | stops_at_the_pause.py PID MACHINE EVENTS STOPPED

A machine stands still for less than a tenth of a second in a switch, so no script comes in time that asks where it is. This hears it, and
sends SIGSTOP to PID, once. Then it writes the line that it heard to STOPPED, and it goes on writing everything it hears to EVENTS.
Whether the stop came in time is not known here: kill.sh looks.
"""
import json
import os
import signal
import sys


def stands_still(line, machine):
    try:
        event = json.loads(line)
    except ValueError:
        return False  # virtax's own words on an error. They stand in EVENTS
    return isinstance(event, dict) and [event.get(name) for name in ("what", "machine", "to")] == ["machine-phase", machine, "paused"]


pid, machine, events, stopped = int(sys.argv[1]), *sys.argv[2:]
waits = True
with open(events, "w", buffering=1) as heard:
    for line in sys.stdin:
        if waits and stands_still(line, machine):
            os.kill(pid, signal.SIGSTOP)
            waits = False
            with open(f"{stopped}.new", "w") as file:
                file.write(line)
            os.rename(f"{stopped}.new", stopped)
        heard.write(line)
