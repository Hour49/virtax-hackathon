"""Can a Postgres machine be copied while clients save?

    postgres.py free RUNS   the point is taken while saves go on
    postgres.py single RUNS the same, but each save is one statement and no transaction
    postgres.py gate RUNS   as spec 05 says: close the gate, take the point, wait
                            until it is ready, open the gate

Four clients save one row after the other and write down when each save was
confirmed. Without the gate, a fifth is always in the middle of a save: it holds the
shared lock of the gate (spec 02) and never finishes. Each run takes a point,
starts two copies on networks of their own, and looks at both.
"""
import multiprocessing, psycopg
from lib import *

IMAGE = "docker.io/library/postgres:17"
CLIENTS = 4
GATE = 1
multiprocessing.set_start_method("fork")  # the script has no main guard


def connect(where, **more):
    return psycopg.connect(host=where, user="postgres", password="spike", dbname="postgres", connect_timeout=2, **more)


def saver(where, client, stop, path):
    """Rows of (number, sent, confirmed), by the server's one steady clock."""
    rows, failure = [], None
    try:
        with connect(where, autocommit=True) as db:
            while not stop.is_set():
                sent = time.monotonic()
                save = "INSERT INTO saves (client, n) VALUES (%s, %s)", (client, len(rows) + 1)
                if sys.argv[1] == "single":
                    db.execute(*save)
                else:
                    with db.transaction():
                        db.execute("SELECT pg_advisory_xact_lock_shared(%s)", (GATE,))
                        db.execute(*save)
                rows.append((len(rows) + 1, sent, time.monotonic()))
    except psycopg.Error as error:
        failure = str(error)
    pathlib.Path(path).write_text(json.dumps({"rows": rows, "failure": failure}))


def look(where, started):
    """What one copy holds, and what its old connections do."""
    seen = {}

    def answers():
        try:
            return connect(where, autocommit=True)
        except psycopg.OperationalError:
            return None
    with until(answers) as db:
        one = lambda query, *values: db.execute(query, values).fetchone()[0]
        seen["ms until the first answer"] = (time.monotonic() - started) * 1000
        before = time.time()
        clock = one("SELECT extract(epoch FROM clock_timestamp())::float8")
        seen["clock is off by ms"] = (clock - (before + time.time()) / 2) * 1000
        others = ("FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()")
        seen["old connections"] = one(f"SELECT count(*) {others}")
        seen["old connections in a transaction"] = one(f"SELECT count(*) {others} AND xact_start IS NOT NULL")
        seen["the gate can be closed"] = one("SELECT pg_try_advisory_xact_lock(%s)", GATE)
        time.sleep(1)
        seen["old connections a second later"] = one(f"SELECT count(*) {others}")
        seen["the gate can be closed a second later"] = one("SELECT pg_try_advisory_xact_lock(%s)", GATE)
        db.execute(f"SELECT pg_terminate_backend(pid) {others}")
        until(lambda: one(f"SELECT count(*) {others}") == 0)
        seen["the gate can be closed after ending them"] = one("SELECT pg_try_advisory_xact_lock(%s)", GATE)
        seen["last"] = dict(db.execute("SELECT client, max(n) FROM saves GROUP BY client").fetchall())
        seen["rows"] = one("SELECT count(*) FROM saves")
        seen["no gaps"] = seen["rows"] == sum(seen["last"].values())
        everything = "SELECT md5(string_agg({}, ',' ORDER BY client, n)) FROM saves"
        seen["contents"] = one(everything.format("client || ':' || n || ':' || at"))
        seen["contents without the time stamp"] = one(everything.format("client || ':' || n"))
        seen["contents without each client's last row"] = one(
            everything.format("client || ':' || n || ':' || at") + " s WHERE n < (SELECT max(n) FROM saves WHERE client = s.client)")
        db.execute("SELECT bt_index_check('saves_pkey', true)")  # an error if index and table disagree
        db.execute("INSERT INTO saves (client, n) VALUES (99, 1)")
        seen["saves again"] = True
    return seen


GATED = sys.argv[1] == "gate"
runs, stop = [], multiprocessing.Event()
with Lab("postgres") as lab:
    net = lab.network("live")
    live = lab.machine(lab.disk(IMAGE), "postgres", net, "--memory", "512M", "--egress", "eth0=none",
                       "--env", "POSTGRES_PASSWORD=spike")
    where = address(live)

    def ready():
        # Its first start ends once by itself, so ask for what only the second has.
        if "ready for start up" not in vx("machine", "logs", live, parse=False):
            return None
        try:
            return connect(where)
        except psycopg.OperationalError:
            return None
    with until(ready, 60, 0.5) as db:
        version = db.execute("SHOW server_version").fetchone()[0]
        db.execute("CREATE EXTENSION amcheck")
        db.execute("CREATE TABLE saves (client int, n int, at timestamptz DEFAULT clock_timestamp(), PRIMARY KEY (client, n))")
    unfinished = connect(where)
    if not GATED:
        unfinished.execute("SELECT pg_advisory_xact_lock_shared(%s)", (GATE,))
        unfinished.execute("INSERT INTO saves (client, n) VALUES (98, 1)")  # never confirmed
    keeper = connect(where, autocommit=True)
    paths = [LIVE / "results" / f"saver-{n}.json" for n in range(CLIENTS)]
    savers = [multiprocessing.Process(target=saver, args=(where, n, stop, paths[n])) for n in range(CLIENTS)]
    [p.start() for p in savers]
    try:
        time.sleep(3)
        for number in range(int(sys.argv[2])):
            closing = time.monotonic()
            if GATED:
                keeper.execute("SELECT pg_advisory_lock(%s)", (GATE,))  # waits for the saves that run
            asked = time.monotonic()
            point = vx("machine", "capture", live, "--label", lab.label)["id"]
            taken = time.monotonic()
            vx("point", "wait", point, parse=False)
            kept = time.monotonic()
            if GATED:
                keeper.execute("SELECT pg_advisory_unlock(%s)", (GATE,))
            opened = time.monotonic()
            begin = time.time()
            clock = keeper.execute("SELECT extract(epoch FROM clock_timestamp())::float8").fetchone()[0]
            live_clock = (clock - (begin + time.time()) / 2) * 1000
            if number % 2:
                time.sleep(5)  # an older point: does the clock of a copy lag behind?
            copies = {}

            def start(which):
                private = lab.network(f"copy-{number}-{which}")
                begin = time.monotonic()
                machine = lab.fork(point, f"copy-{number}-{which}", private, "--egress", "eth0=none")
                copies[which] = {"machine": machine, "point is old, s": begin - taken, **look(address(machine), begin)}
            together(start, (1, 2))
            lab.remove(*(c["machine"] for c in copies.values()))
            vx("point", "remove", point, parse=False)
            runs.append({"closing": closing, "opened": opened, "live clock": live_clock, "asked": asked, "taken": taken, "kept": kept, "copies": copies})
            time.sleep(1)
    finally:
        stop.set()
        [p.join(20) for p in savers]
    unfinished.close()
    keeper.close()
    with connect(where) as db:
        numbers = "SELECT client, array_agg(n ORDER BY n) FROM saves GROUP BY client"
        at_the_end = dict(db.execute(numbers).fetchall())
        # The same without one save in the middle, to see that the check finds it. Not kept.
        db.execute("DELETE FROM saves WHERE client = 0 AND n = (SELECT max(n) / 2 FROM saves WHERE client = 0)")
        one_gone = dict(db.execute(numbers).fetchall())
        db.rollback()

logs = [json.loads(path.read_text()) for path in paths]
[path.unlink() for path in paths]


def whole(live):
    """Every confirmed save is there, once, and nothing else but one last save whose confirmation never came."""
    return all(live.get(n, []) in (list(range(1, k + 1)), list(range(1, k + 2)))
               for n, k in enumerate(len(log["rows"]) for log in logs)) and set(live) <= set(range(CLIENTS))


def longest(begin, end):
    """The longest time any one client went without a confirmed save."""
    waits = [0]
    for log in logs:
        confirmed = [c for _, _, c in log["rows"]]
        waits += [b - a for a, b in zip(confirmed, confirmed[1:]) if b >= begin and a <= end]
    return max(waits) * 1000


for run in runs:
    lost = extra = after_ready = 0
    moment = 0
    for client, log in enumerate(logs):
        before = max([n for n, _, confirmed in log["rows"] if confirmed <= run["asked"]], default=0)
        after = max([n for n, sent, _ in log["rows"] if sent <= run["taken"]], default=0)
        for copy in run["copies"].values():
            has = copy["last"].get(client, 0)
            lost += max(0, before - has)
            extra += max(0, has - after)
            after_ready += max(0, has - max([n for n, sent, _ in log["rows"] if sent <= run["kept"]], default=0))
            moment = max(moment, *(sent for n, sent, _ in log["rows"] if n == has))
    first, second = run["copies"].values()
    run["result"] = {
        "confirmed saves lost": lost, "saves sent after the capture call returned, in the copies": extra,
        "saves sent after the point was ready, in the copies": after_ready,
        "newest save in a copy, ms after the capture call returned": (moment - run["taken"]) * 1000,
        "the unfinished save is in a copy": any(98 in c["last"] for c in (first, second)),
        "both copies hold the same": first["contents"] == second["contents"],
        "both the same without the time stamp": first["contents without the time stamp"] == second["contents without the time stamp"],
        "both the same without each client's last row": first["contents without each client's last row"] == second["contents without each client's last row"],
        "live database: clock is off by ms": run["live clock"],
        "gate closed, ms": (run["opened"] - run["closing"]) * 1000,
        "longest wait of a client during the point, ms": longest(run["closing"], run["opened"]),
        "longest wait in the 0.8 s before, ms": longest(run["closing"] - 0.8, run["closing"] - 0.02),
        "ms for the capture call": (run["taken"] - run["asked"]) * 1000,
        "ms until the point is ready": (run["kept"] - run["asked"]) * 1000}

copies = [c for run in runs for c in run["copies"].values()]
count = lambda values: {str(v): values.count(v) for v in sorted(set(values), key=str)}
result = {"postgres": version, "memory": "512M", "saves": sum(len(log["rows"]) for log in logs),
          "failures of the clients": [log["failure"] for log in logs],
          "every confirmed save is in the live database": whole(at_the_end),
          "saves confirmed, and rows in the live database": [[len(log["rows"]), len(at_the_end.get(n, []))] for n, log in enumerate(logs)],
          "the check finds one save removed from the middle": not whole(one_gone)}
for key in runs[0]["result"]:
    values = [run["result"][key] for run in runs]
    result[key] = spread(values) if "ms" in key.replace(",", " ").split() else count(values)
for key in ("ms until the first answer", "clock is off by ms", "point is old, s"):
    result[f"copies: {key}"] = spread([c[key] for c in copies])
for key in ("old connections", "old connections in a transaction", "the gate can be closed", "old connections a second later",
            "the gate can be closed a second later", "the gate can be closed after ending them", "no gaps", "saves again"):
    result[f"copies: {key}"] = count([c[key] for c in copies])
keep(f"postgres-{sys.argv[1]}", {"about": about(), "result": result, "runs": runs})
print(json.dumps(result, indent=1))
