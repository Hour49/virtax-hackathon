#!/usr/bin/env bash
# Takes a point of the machine that start.sh made, forks it, runs the real update in the fork, and checks both, while people
# go on using the original. If the machine has a user's wish, a fork without it comes first, where the check from outside has to
# say no, and the check of the good fork runs in a copy that is thrown away. See README.md.
#   ./try.sh             the forks and the points are removed at the end, the original stays
#   KEEP=1 ./try.sh      the fork stays, to look at both. ./try.sh remove removes it later
#   BROWSER=1 ./try.sh   with a wish: also its locked check, in a real browser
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
    sleep "${EVERY:-0.1}"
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

# virtax can refuse something for a moment: with code 4, or because a machine that was just removed still takes the room.
patiently() { # COMMAND... : asks up to ten times
  local try code
  for try in {1..10}; do
    code=0
    "$@" 2>"$T/refused" || code=$?
    cat "$T/refused" >&2
    [ "$code" != 0 ] && [ "$try" -lt 10 ] && { [ "$code" = 4 ] || grep -q 'no worker has room' "$T/refused"; } || return "$code"
    sleep 2
  done
}

take_point() { # MACHINE NAME : $point, and $frozen, the disk in it
  point=$(took "$2-taken" patiently vx machine capture "$1" --name "pixelfed-$2-$RUN" --label "$LABEL" --json | made)
  took "$2-ready" vx point wait "$point" >/dev/null
  frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
}
make_fork() { # NAME PORT ADDRESS : the machine $fork, from the point. It answers under the address that the point has
  local copy from
  copy=$(patiently vx disk copy "$frozen" --name "pixelfed-$1-$RUN" --label "$LABEL" --json | made)
  vx disk wait "$copy" >/dev/null
  from=$(now)
  fork=$(took "$1-running" patiently vx machine create "$copy" --point "$point" --name "pixelfed-$1" --label "$LABEL" \
    --net "eth0=$net" --egress eth0=none --wait --json | made)
  machines+=("$fork")
  tunnel "$fork" "$2"
  first_page "$fork" "$3" "$2"
  echo $(($(now) - from)) >"$T/$1-page"
}
drop() { # the machine $fork, before the next one starts
  look_into "$fork"
  machines=("$original")
  remove_machine "$fork"
}
update_fork() { # NAME ADDRESS [WISH]
  LIMIT=900s inside "$fork" update "${@:2}" >"$T/$1-update" || { cat "$T/$1-update"; die "the update failed in the fork"; }
}

# The same update without the wish. Nothing is lost there, but the user doesn't get the wish any more, and the check has to notice.
try_without_wish() {
  make_fork plain 18083 "$ADDRESS"
  check "without the wish: before the update, this fork shows the pickup times too" shows "$ADDRESS" 18083 "$week"
  update_fork plain "$PLAIN_ADDRESS"
  detail cat "$T/plain-update"
  check "without the wish: the fork runs v0.16.0-beta.1" state_is "$fork" 0.16.0-beta.1 "$PLAIN_ADDRESS"
  check "without the wish: it has the same people, posts and pictures" same_facts "$fork"
  check "without the wish: the check from outside says no" shows "$PLAIN_ADDRESS" 18083 nothing
  without=$got
  [ -z "${BROWSER:-}" ] || { check "without the wish: the locked check in a browser says no" locked_says_no plain; detail cat "$T/said"; }
  check "without the wish: no way to the internet" blocked "$fork"
  drop
}

# A check that saves something must not do so in the fork that people get. So the updated fork is frozen in a second point. One
# fork of that is checked and thrown away, and people get another one.
check_in_a_copy() {
  take_point "$fork" updated
  drop
  make_fork copy 18085 "$FORK_ADDRESS"
  check "the wish, in a copy: the baker saves other times: $other" save_week "$FORK_ADDRESS" 18085 "$other"
  check "the wish, in a copy: a visitor without a login sees them" shows "$FORK_ADDRESS" 18085 "$other"
  check "the wish, in a copy: a visitor saves a comment, and every picture loads" inside "$fork" visit "$RUN in the fork"
  [ -z "${BROWSER:-}" ] || { check "the wish, in a copy: the locked check in a browser passes" locked fork 18085; detail cat "$T/said"; }
  drop
  make_fork people 18082 "$FORK_ADDRESS"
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
wish=$(inside "$original" wish)
if [ -n "$wish" ]; then
  [ "$wish" = bakery ] || die "there is no check here for the wish $wish"
  . ./bakery.sh
  password=$(inside "$original" login | awk 'NR == 1 {print $2}')
  week=$(some_week) other=$week
  while [ "$other" = "$week" ]; do other=$(some_week); done
  check "the baker saves pickup times on the original: $week" save_week "$ADDRESS" 18081 "$week"
  check "the original shows them to a visitor without a login" shows "$ADDRESS" 18081 "$week"
fi
ask "$T/original-pages" 18081 "$ADDRESS" &

# The point and the forks.
take_point "$original" point
[ -z "$wish" ] || try_without_wish
port=18082
[ -z "$wish" ] || port=18084 # there it is only the fork that is updated
make_fork fork "$port" "$ADDRESS"
check "the fork starts as v0.15.2, with what the original had" same_facts "$fork"
ask "$T/fork-pages" "$port" "$FORK_ADDRESS" "$ADDRESS" &
sleep 1

# The update, only in the fork. Somebody saves on the original meanwhile.
update_fork fork "$FORK_ADDRESS" ${wish:+"$wish"} &
update=$!
inside "$original" visit "$RUN after the point" >/dev/null
wait "$update"
cat "$T/fork-update"
sleep 1

echo
[ -z "$wish" ] || check_in_a_copy
check "the fork runs v0.16.0-beta.1 under its own address" state_is "$fork" 0.16.0-beta.1 "$FORK_ADDRESS"
check "the fork has the same people, posts and pictures" same_facts "$fork"
if [ -z "$wish" ]; then
  check "the fork saves, and every picture loads from its own address" inside "$fork" visit "$RUN in the fork"
else
  check "every picture in the fork loads from its own address" inside "$fork" visit
fi
cp "$T/said" "$T/fork-visit"
check "the original still runs v0.15.2" state_is "$original" 0.15.2 "$ADDRESS"
check "the original has the same people, posts and pictures" same_facts "$original"
check "the original still saves, and every picture loads" inside "$original" visit "$RUN at the end"
cp "$T/said" "$T/original-visit"
check "the fork has the comment from before the point" has fork-visit "before the point"
check "the fork has no comment from after the point" has_not fork-visit "after the point"
check "the original has all three of its comments" eval 'has original-visit "before the point" && has original-visit "after the point" && has original-visit "at the end"'
check "the original doesn't have the comment of the fork" has_not original-visit "in the fork"
if [ -n "$wish" ]; then
  check "the wish: the fork shows the times that were saved before the update" shows "$FORK_ADDRESS" 18082 "$week"
  with=$got
  check "the wish: the check left no comment in the fork" has_not fork-visit "in the fork"
  check "the wish: the original still shows its own times" shows "$ADDRESS" 18081 "$week"
fi
read -r pages failures longest < <(sum_up "$T/original-pages")
check "the original answered every time" [ "$pages" -gt 0 -a "$failures" = 0 ]
for machine in "$original" "$fork"; do check "no way to the internet" blocked "$machine"; done

memory() { inside "$1" state | sed -n 's/^memory //p'; }
yes_or_no() { if [ "$1" = "$week" ]; then echo "YES, $1"; else echo "NO, $1"; fi; } # could the baker be sent there?
read -r _ _ gap < <(sum_up "$T/fork-pages")
{ echo "=== answers of the original"; cat "$T/original-pages"; echo "=== answers of the fork"; cat "$T/fork-pages"; } >>"$RAW"
start=$(grep -hE '^(running|first page) after' results/start-*.txt | tail -n 2 | awk '{printf "%s%s %s", sep, $(NF - 1), $NF; sep = ", "}') || start="not known"
echo
row "machine running, first page after" "$start (from start.sh)"
row "point taken, then ready after" "$(cat "$T/point-taken") ms, $(cat "$T/point-ready") ms"
row "fork running, first page after" "$(cat "$T/fork-running") ms, $(cat "$T/fork-page") ms"
row "original meanwhile" "$pages pages, $failures failures, at most $longest ms from one page to the next"
row "fork without a page" "$gap ms, of which: $(sed -n '/no page/d; s/^update: \(.*[0-9] ms\)$/\1/p' "$T/fork-update" | tr -s ' ' | paste -sd ',' | sed 's/,/, /g')"
row "in both, unchanged" "$(cut -f1 "$T/before" | cut -d' ' -f1 | sort | uniq -c | awk '{printf "%s%s %s", sep, $1, $2; sep = ", "}')"
if [ -n "$wish" ]; then
  row "copy for the check, for people" "first page after $(cat "$T/copy-page") ms, $(cat "$T/people-page") ms"
  row "pickup times saved before" "$week"
  row "seen after the update without it" "$(yes_or_no "$without")"
  row "seen after the update with it" "$(yes_or_no "$with")"
fi
row "memory in use" "original $(memory "$original") MiB, fork $(memory "$fork") MiB"
row "raw output" "$PWD/$RAW"
[ "$failed" = 0 ] || die "a check failed, see above"
echo "all checks passed"
if [ -n "${KEEP:-}" ]; then
  echo
  echo "Both stay. To look at them, each in a terminal of its own:"
  echo "  vx machine tunnel $original 8080 --listen 18081    $ADDRESS"
  echo "  vx machine tunnel $fork 8080 --listen 18082    $FORK_ADDRESS"
  echo "The login for both:  vx machine exec $original -- pixelfed login"
fi
