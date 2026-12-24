"""What does `control` wait for? `control_waits.py PID LEDGER FILE [COMMAND...]`, until PID is gone or FILE.stop is there.

Ten times a second it looks at the process, and it writes a line only if something waited:

    MS disk     the thread that owns the ledger waits for the disk (state D). A long wait is many lines
    MS cpu N    all threads together were ready for N ms more than before, and got no processor
    MS late N   this program itself came N ms too late, so the whole computer was busy
    MS asked N  COMMAND, once a second, took N ms. It asks the database in its machine, so it goes through virtax
    MS commit N a write into the ledger took N ms, up to its commit

Nobody may open the ledger of a running `control`: a reader and a commit stand in each other's way. So the commits are
measured from outside: SQLite makes a journal beside the file when a write begins, and the commit is its removal. The
last flush of the folder comes after that and is not in the number.

What is slow while none of the first three is there was waiting for somebody else: the database or virtax.
"""
import ctypes
import os
import struct
import subprocess
import sys
import threading
import time

EVERY = 0.1
IN_CREATE, IN_DELETE = 0x100, 0x200


def ledger(pid):
    """Of the threads with this name, the oldest is the one of `control`. The others belong to who looks on."""
    for task in sorted(os.listdir(f"/proc/{pid}/task"), key=int):
        with open(f"/proc/{pid}/task/{task}/comm") as name:
            if name.read() == "ledger\n":
                return task
    return None


def state(pid, task):
    with open(f"/proc/{pid}/task/{task}/stat") as stat:
        return stat.read().rpartition(") ")[2][0]


def waited_for_cpu(pid):
    """In ms, since they began, for each thread that is there."""
    waited = {}
    for task in os.listdir(f"/proc/{pid}/task"):
        try:
            with open(f"/proc/{pid}/task/{task}/schedstat") as stat:
                waited[task] = int(stat.read().split()[1]) / 1e6
        except FileNotFoundError:
            pass  # it ended just now
    return waited


def journals(ledger):
    """Yields when a journal of this ledger came (True) or went (False). Without the right to look it is an error."""
    folder, name = os.path.split(os.path.abspath(ledger))
    libc = ctypes.CDLL(None, use_errno=True)
    watch = libc.inotify_init1(os.O_CLOEXEC)
    if watch < 0 or libc.inotify_add_watch(watch, folder.encode(), IN_CREATE | IN_DELETE) < 0:
        raise OSError(ctypes.get_errno(), "inotify")
    while True:
        events, at = os.read(watch, 65536), 0
        while at < len(events):
            _, mask, _, length = struct.unpack_from("iIII", events, at)
            if events[at + 16:at + 16 + length].rstrip(b"\0") == f"{name}-journal".encode():
                yield bool(mask & IN_CREATE)
            at += 16 + length


def main(pid, ledger_file, file, command):
    is_over = threading.Event()
    with open(file, "a", buffering=1) as log:
        def say(*words):
            log.write(f"{int(time.time() * 1000)} {' '.join(map(str, words))}\n")

        def ask():
            while not is_over.wait(1):
                since = time.monotonic()
                worked = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True).returncode == 0
                say("asked", int((time.monotonic() - since) * 1000), *([] if worked else ["no-answer"]))

        def commits():
            since = None
            for came in journals(ledger_file):
                if came:
                    since = time.monotonic()
                elif since is not None:
                    say("commit", int((time.monotonic() - since) * 1000))

        threading.Thread(target=commits, daemon=True).start()
        if command:
            asks = threading.Thread(target=ask)
            asks.start()
        before, due = {}, time.monotonic()
        try:
            while not os.path.exists(f"{file}.stop"):
                task = ledger(pid)
                if task and state(pid, task) == "D":
                    say("disk")
                now = waited_for_cpu(pid)
                more = sum(ms - before.get(task, 0) for task, ms in now.items()) if before else 0
                before = now
                if more >= 50:
                    say("cpu", int(more))
                due += EVERY
                late = time.monotonic() - due
                if late > EVERY:
                    say("late", int(late * 1000))
                    due = time.monotonic()
                time.sleep(max(0, due - time.monotonic()))
        except (FileNotFoundError, ProcessLookupError):
            pass  # `control` is gone
        is_over.set()
        if command:
            asks.join()


if __name__ == "__main__":
    main(int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:])
