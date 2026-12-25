"""What the ledger of a `control` that has ended says. Never of one that runs: whoever opens the file holds up its commits.

    ledger.py FILE step        the last step of the last switch that had begun, and its state
    ledger.py FILE machines    how many machines are not gone
    ledger.py FILE old WISH    whether the old build of this wish works with the new release: safe, unsafe or not tested
"""
import json
import sqlite3
import sys


def rest(on, table, where=""):
    row = on.execute(f"SELECT rest FROM {table} {where} ORDER BY place DESC LIMIT 1").fetchone()
    if row is None:
        sys.exit(f"the ledger has none: {table} {where}")
    return json.loads(row[0])


file, what, *words = sys.argv[1:]
ledger = sqlite3.connect(file)
if what == "step":
    begun = [one for one in rest(ledger, "operations", "WHERE kind = 'updates/switch'")["steps"] if one["state"] != "waiting"]
    state = begun[-1]["state"]
    print(f"{begun[-1]['name']}: {state if isinstance(state, str) else next(iter(state))}")
elif what == "machines":
    print(ledger.execute("SELECT count(*) FROM machines WHERE state <> 'gone'").fetchone()[0])
elif what == "old":
    print((rest(ledger, "updates")["versions"][words[0]]["old_version"] or {}).get("safety", "not tested"))
else:
    sys.exit(__doc__)
