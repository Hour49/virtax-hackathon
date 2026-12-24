#!/usr/bin/env bash
# Takes a point of the machine that start.sh made, forks it, runs the real update in the fork, and checks both, while people
# go on using the original. See README.md.
#   ./try.sh             the fork and the point are removed at the end, the original stays
#   KEEP=1 ./try.sh      they stay, to look at both. ./try.sh remove removes them later
set -euo pipefail
. "$(dirname "$0")/shared.sh"
LABEL=pixelfed=try
RUN=$(random)
T=$(mktemp -d)

took() { # NAME COMMAND... : runs it and keeps how long it took in the file NAME
  local name=$1 from; shift
  from=$(now)
  "$@"
  echo $(($(now) - from)) >"$T/$name"
  printf '%8d ms  %s\n' "$(cat "$T/$name")" "$name" >&2
}
failed=0
check() { # TEXT COMMAND... : what the command says is only shown when it fails
  if "${@:2}" >"$T/said" 2>&1; then echo "      ok  $1"; else echo "  FAILED  $1"; cat "$T/said"; failed=1; fi
}

# Asks for a page about ten times a second and writes down when each answer came. An address of the fork changes in the
# middle, so it can have two.
ask() { # FILE PORT ADDRESS...
  local file=$1 port=$2 address answer
  shift 2
  while :; do
    answer=none
    for address in "$@"; do if page "$address" "$port"; then answer=page; break; fi; done
    echo "$(now) $answer" >>"$file"
    sleep 0.1
  done
}
# "PAGES FAILURES LONGEST", the last one in ms from one page to the next.
sum_up() { # FILE
  awk '$2 == "page" {if (last && $1 - last > longest) longest = $1 - last; last = $1; pages++; next} {failures++}
    END {print pages + 0, failures + 0, longest + 0}' "$1"
}

state_is() { # MACHINE RELEASE ADDRESS : all five programs run and none ever ended by itself
  local state
  state=$(inside "$1" state) && echo "$state" && [ "$(grep -cxE "release $2|address $3|running 5|deaths 0" <<<"$state")" = 4 ]
}
same_facts() { inside "$1" facts >"$T/facts" && diff "$T/before" "$T/facts"; } # MACHINE
has() { grep -qxF "comment $RUN $2" "$T/$1"; }      # FILE TEXT
has_not() { [ -s "$T/$1" ] && ! has "$1" "$2"; }    # FILE TEXT
blocked() { # MACHINE : the machine itself has to say so
  local said
  said=$(vx machine exec "$1" --no-terminal --timeout 20s -- sh -c 'curl -s -m 3 -o /dev/null http://1.1.1.1/ && echo reached || echo blocked') && echo "$said" && [ "$said" = blocked ]
}

capture() { # virtax can refuse one for a moment, and then it says so with code 4
  local try code
  for try in 1 2 3 4 5; do
    code=0
    vx machine capture "$original" --name "pixelfed-$RUN" --label "$LABEL" --json || code=$?
    [ "$code" = 4 ] && [ "$try" -lt 5 ] || return "$code"
    sleep 1
  done
}

remove_labelled "$LABEL"
[ "${1:-}" != remove ] || { say "removed"; exit 0; }
[ $# = 0 ] || die "usage: try.sh [remove]"
original=$(ids machine --label "$MACHINE_LABEL" --phase running)
[ "$(wc -w <<<"$original")" = 1 ] || die "there has to be one running machine, made by ./start.sh. Found: ${original:-none}"
net=$(ids network --label "$MACHINE_LABEL")
machines=("$original")
[ -n "${KEEP:-}" ] || remove_label=$LABEL

tunnel "$original" 18081
first_page "$original" "$ADDRESS" 18081
check "the original runs v0.15.2" state_is "$original" 0.15.2 "$ADDRESS"
inside "$original" facts >"$T/before"
grep -q '^post' "$T/before" || die "the original has no posts"
inside "$original" visit "$RUN before the point" >/dev/null
ask "$T/original-pages" 18081 "$ADDRESS" &

# The fork.
point=$(took point-taken capture | made)
took point-ready vx point wait "$point" >/dev/null
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
copy=$(vx disk copy "$frozen" --name "pixelfed-fork-$RUN" --label "$LABEL" --json | made)
vx disk wait "$copy" >/dev/null
from=$(now)
fork=$(took fork-running vx machine create "$copy" --point "$point" --name pixelfed-fork --label "$LABEL" \
  --net "eth0=$net" --egress eth0=none --wait --json | made)
machines+=("$fork")
tunnel "$fork" 18082
first_page "$fork" "$ADDRESS" 18082 # until the update it only knows the address of the original
echo $(($(now) - from)) >"$T/fork-page"
check "the fork starts as v0.15.2, with what the original had" same_facts "$fork"
ask "$T/fork-pages" 18082 "$FORK_ADDRESS" "$ADDRESS" &
sleep 1

# The update, only in the fork. Somebody saves on the original meanwhile.
LIMIT=900s inside "$fork" update "$FORK_ADDRESS" >"$T/update" &
update=$!
inside "$original" visit "$RUN after the point" >/dev/null
wait "$update" || { cat "$T/update"; die "the update failed in the fork"; }
cat "$T/update"
sleep 1

echo
check "the fork runs v0.16.0-beta.1 under its own address" state_is "$fork" 0.16.0-beta.1 "$FORK_ADDRESS"
check "the fork has the same people, posts and pictures" same_facts "$fork"
check "the fork saves, and every picture loads from its own address" inside "$fork" visit "$RUN in the fork"
cp "$T/said" "$T/fork-visit"
check "the original still runs v0.15.2" state_is "$original" 0.15.2 "$ADDRESS"
check "the original has the same people, posts and pictures" same_facts "$original"
check "the original still saves, and every picture loads" inside "$original" visit "$RUN at the end"
cp "$T/said" "$T/original-visit"
check "the fork has the comment from before the point" has fork-visit "before the point"
check "the fork has no comment from after the point" has_not fork-visit "after the point"
check "the original has all three of its comments" eval 'has original-visit "before the point" && has original-visit "after the point" && has original-visit "at the end"'
check "the original doesn't have the comment of the fork" has_not original-visit "in the fork"
read -r pages failures longest < <(sum_up "$T/original-pages")
check "the original answered every time" [ "$pages" -gt 0 -a "$failures" = 0 ]
for machine in "$original" "$fork"; do check "no way to the internet" blocked "$machine"; done

memory() { inside "$1" state | sed -n 's/^memory //p'; }
read -r _ _ gap < <(sum_up "$T/fork-pages")
{ echo "=== answers of the original"; cat "$T/original-pages"; echo "=== answers of the fork"; cat "$T/fork-pages"; } >>"$RAW"
start=$(grep -hE '^(running|first page) after' results/start-*.txt | tail -n 2 | awk '{printf "%s%s %s", sep, $(NF - 1), $NF; sep = ", "}') || start="not known"
echo
row "machine running, first page after" "$start (from start.sh)"
row "point taken, then ready after" "$(cat "$T/point-taken") ms, $(cat "$T/point-ready") ms"
row "fork running, first page after" "$(cat "$T/fork-running") ms, $(cat "$T/fork-page") ms"
row "original meanwhile" "$pages pages, $failures failures, at most $longest ms from one page to the next"
row "fork without a page" "$gap ms, of which: $(sed -n '/no page/d; s/^update: \(.*[0-9] ms\)$/\1/p' "$T/update" | tr -s ' ' | paste -sd ',' | sed 's/,/, /g')"
row "in both, unchanged" "$(cut -f1 "$T/before" | cut -d' ' -f1 | sort | uniq -c | awk '{printf "%s%s %s", sep, $1, $2; sep = ", "}')"
row "memory in use" "original $(memory "$original") MiB, fork $(memory "$fork") MiB"
row "raw output" "$PWD/$RAW"
[ "$failed" = 0 ] || die "a check failed, see above"
echo "all checks passed"
if [ -n "${KEEP:-}" ]; then
  echo
  echo "Both stay. To look at them, each in a terminal of its own:"
  echo "  vx machine tunnel $original 8080 --listen 18081    $ADDRESS"
  echo "  vx machine tunnel $fork 8080 --listen 18082    $FORK_ADDRESS"
fi
