# shellcheck shell=bash
# What the live run and its rehearsal share: `control` that answers from its ledger, and the people in their browsers.
# Source it after infra/lib.sh, with HERE, ROOT and `work` (an own folder) set.

control='' people=''
# `timeout` gives each a group of its own, so ctrl+c reaches only the script. A TERM goes through it, and whoever is still
# there so many seconds later is killed with the whole group.

start_program() { # COMMAND...: `golden-1-live` or what stands for it
    mkfifo "$work/ask" "$work/answer"
    timeout -k 60 0 "$@" <"$work/ask" >"$work/answer" 2>"$work/control.said" &
    control=$!
    exec {ask}>"$work/ask" {answer}<"$work/answer"
}
heard=''
hears() { # SECONDS: its next line
    IFS= read -r -t "$1" heard <&"$answer" ||
        die "no line from control: it ended, or needs more than $1 s. Its last words: $(tail -n 3 "$work/control.said")"
}
look() {
    echo ledger >&"$ask"
    hears 60
    printf '%s\n' "$heard" >"$work/ledger.json"
}
# The latest wish of this person, and something of it.
of_wish() { jq -r --arg who "$1" "[.versions[] | select(.author == \$who)] | last | $2" "$work/ledger.json"; } # PERSON FILTER
# Words that only the wish puts on a page: the links and headings in the names of its test, without those that the app has (NAMES).
marks_of() { # PERSON
    of_wish "$1" '.build.check.names | .links + .headings' | jq -c --slurpfile known "${NAMES:-$ROOT/contracts/check/app-names.json}" \
        '. - $known[0].links - $known[0].headings | unique'
}

# What the wish's own test said in its last try with the whole change: "true true" if it ran twice and passed. No row keeps
# that, so the builder says it in the log. After trouble of ours it runs again with the same number, so the last two runs count.
own_test() { green_with "$(of_wish "$1" .id)"; } # PERSON
green_with() { # VERSION
    sed -n "s/.* a test ran with the change wish=$1 try_number=\([0-9]*\) own=true steps=[1-9][0-9]* passed=\([a-z]*\)\$/\1 \2/p" \
        "$work/control.said" | awk '$1 != try { try = $1; before = said = "" } { before = said; said = $2 } END { print before (before ? " " : "") said }'
}
# Was the wish's own test red without the change? `control` keeps a test as `frozen` only after two runs on the app without the
# wish, in which an expectation failed, both times in the same way (crates/wishes/src/build/frozen.rs). `look_at` is a link
# that was not on the first page then. What else those two runs said is stored nowhere. Ask when `control` has ended.
red_without() { # LEDGER-FILE VERSION
    python3 - "$1" "$2" <<'EOF' || echo "nobody knows"
import json, sqlite3, sys
base = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
for (rest,) in base.execute("SELECT rest FROM operations WHERE kind = 'build-wish'"):
    work = json.loads(rest)
    if work["input"]["wish"]["version"] != sys.argv[2]:
        continue
    for state in (step["state"] for step in work["steps"]):
        done = state.get("done") if isinstance(state, dict) else None
        if isinstance(done, dict) and "frozen" in done:
            link = done["frozen"]["look_at"]
            print(f'red, and there was no link "{link}"' if link else "red")
            sys.exit()
sys.exit(1)
EOF
}

# Why our AI has stopped this wish (spec 11), as the ledger writes the reason. The builder says it in the log. An empty line: it has not.
why_stopped() { # VERSION
    local why
    why=$(sed -n "s/.* a wish is not okay wish=$1 why=\([A-Za-z]*\)\$/\1/p" "$work/control.said" | tail -n 1)
    sed 's/\(.\)\([A-Z]\)/\1_\2/g' <<<"$why" | tr '[:upper:]' '[:lower:]'
}
# The same from the ledger, and how many test worlds were begun since this wish was sent. The one machine from which the app's files are read before
# the question is none: it has no database and runs no test. Ask when `control` has ended.
stopped_in() { # LEDGER-FILE VERSION
    python3 - "$1" "$2" <<'EOF' || echo "nobody knows"
import json, sqlite3, sys
base = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
for place, rest in base.execute("SELECT place, rest FROM operations WHERE kind = 'build-wish'"):
    work = json.loads(rest)
    if work["input"]["wish"]["version"] != sys.argv[2]:
        continue
    done = [step["state"]["done"] for step in work["steps"] if step["name"].startswith("okay-") and isinstance(step["state"], dict) and "done" in step["state"]]
    [why] = [one["no"]["not_okay"]["why"] for one in done if isinstance(one, dict) and "not_okay" in one.get("no", {})]
    [worlds] = base.execute("SELECT count(*) FROM operations WHERE kind = 'fleet/world' AND place > ?", (place,)).fetchone()
    print(f"{why}, and {worlds} test worlds")
    sys.exit()
sys.exit(1)
EOF
}

# How many cards the wish got, and why others are missing (crates/wishes/src/build/cards.rs). A lost answer costs a wish nothing,
# so only the ledger tells it from a wish about which there was nothing to say. Ask when `control` has ended.
cards_of() { # LEDGER-FILE VERSION
    python3 - "$1" "$2" <<'EOF' || echo "nobody knows"
import json, sqlite3, sys
base = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
for (rest,) in base.execute("SELECT rest FROM operations WHERE kind = 'build-wish'"):
    work = json.loads(rest)
    if work["input"]["wish"]["version"] != sys.argv[2]:
        continue
    for state in (step["state"] for step in work["steps"] if step["name"] == "cards"):
        done = state.get("done") if isinstance(state, dict) else None
        if isinstance(done, dict) and "cards" in done:
            shown, missing = done["cards"]["shown"], done["cards"]["missing"]
            if "no_answer" in missing:
                print("no answer")
            elif "bad_answer" in missing:
                print("an answer that can't be read")
            else:
                why = [f"{kind} {number}" for one in missing for kind, number in one.items()]
                print(f"{len(shown)} shown, {len(why)} not" + (f" ({', '.join(why)})" if why else ""))
            sys.exit()
sys.exit(1)
EOF
}

# What the owner's checks of the live release said about the wish before the yes (crates/wishes/src/build/owner_checks.rs). A
# wish without a clear answer is built all the same, so nothing else would show that nobody asked. Ask when `control` has ended.
owner_checks_of() { # LEDGER-FILE VERSION
    python3 - "$1" "$2" <<'EOF' || echo "nobody knows"
import json, sqlite3, sys
base = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
for (rest,) in base.execute("SELECT rest FROM operations WHERE kind = 'build-wish'"):
    work = json.loads(rest)
    if work["input"]["wish"]["version"] != sys.argv[2]:
        continue
    for state in (step["state"] for step in work["steps"] if step["name"] == "blocks"):
        done = state.get("done") if isinstance(state, dict) else None
        said = done["missed"].get("owner_checks") if isinstance(done, dict) and "missed" in done else None
        if said == "passed":
            print("all passed")
        elif said == "not_tried":
            print("not tried")
        elif isinstance(said, dict) and "fails" in said:
            print(f"one fails, as {said['fails']['role']}: {json.dumps(said['fails']['misses'], ensure_ascii=False)}")
        else:
            continue
        sys.exit()
sys.exit(1)
EOF
}

# They don't get our end of the program's input, or it would not end with this script. Their browser puts its folder into
# ours, so it goes with it, and its command line shows whose it is.
start_people() { # SECONDS ARGUMENT...: of people.js
    mkfifo "$work/to" "$work/from"
    TMPDIR=$work timeout -k 30 "$1" node "$HERE/people.js" "${@:2}" <"$work/to" >"$work/from" 2>"$work/people.said" {ask}>&- &
    people=$!
    exec {to}>"$work/to" {from}<"$work/from"
}
# At a TERM Playwright closes its browser, and control its connections. Chromium has a group of its own, so if it is still
# there, its command line has to say that it is ours. `killed` tells whether that was needed.
killed=''
stop_both() {
    local pid
    for pid in $people $control; do
        kill -TERM "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    people='' control=''
    if pkill -KILL -f -- "${work:?}"; then
        killed=yes
        say "something of this run was still there after the stop, and was killed"
        sleep 1
    fi
}
