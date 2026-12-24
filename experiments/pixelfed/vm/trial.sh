#!/usr/bin/env bash
# Tries the image in ordinary containers with 2 processors, before anyone tries it on virtax. Nothing in them reaches the
# internet. See README.md, "In a container".
#   ./trial.sh 2g              all parts, about a minute for each. Needs the image pixelfed-vm and what ../base needs for pages.mjs
#   ./trial.sh 2g use update   only these
# IMAGE=... takes another image. One with a user's wish also gets the locked check of ../wish, which needs "npm ci" there, and jq.
# AT_ONCE=4 runs that many parts at the same time. Each has one machine.
set -euo pipefail
cd "$(dirname "$0")"
export MSYS_NO_PATHCONV=1 # Git Bash on Windows would rewrite paths that belong to the container
MEMORY=${1:?the memory of a container is missing, such as 2g}
LABEL=pixelfed-trial
IMAGE=${IMAGE:-pixelfed-vm}
OUT=$(mktemp -d)

die() { echo "FAILED: $*" >&2; exit 1; }
remove_part() { docker ps -aq --filter "label=$LABEL=$1" | xargs -r docker rm -f >/dev/null; }
remove() {
  docker ps -aq --filter "label=$LABEL" | xargs -r docker rm -f >/dev/null
  docker network ls -q --filter "label=$LABEL" | xargs -r docker network rm >/dev/null
  docker image rm "$LABEL-copy" >/dev/null 2>&1 || true
}
trap 'remove; rm -r "$OUT"' EXIT
remove

WISH=$(docker run --rm --network none "$IMAGE" wish)
. ./bakery.sh
T=$(cygpath -m "$OUT" 2>/dev/null || echo "$OUT") # for Node on Windows

machine() { # NAME IMAGE [FLAG...] : /run and /tmp are in memory, as in a virtax machine
  docker run -d --name "$LABEL-$1" --label "$LABEL=$part" --network "$LABEL" --cpus 2 --memory "$MEMORY" --memory-swap "$MEMORY" \
    --tmpfs /run --tmpfs /tmp "${@:3}" "$2" >/dev/null
}
inside() { local name=$1; shift; docker exec "$LABEL-$name" pixelfed "$@"; }
first_page() { # NAME TIMES : waits for that many starts and prints the last one
  local lines
  for _ in {1..40}; do
    lines=$(docker logs "$LABEL-$1" 2>&1 | grep 'first page after') || true
    [ "$(grep -c . <<<"$lines")" -lt "$2" ] || { sed -n '$s/pixelfed: //p' <<<"$lines"; return; }
    [ "$(docker inspect -f '{{.State.Running}}' "$LABEL-$1")" = true ] || break
    sleep 5
  done
  docker logs --tail 60 "$LABEL-$1" >&2
  die "$1 gave no page"
}
# Memory that can't be dropped, and whether the kernel had to kill something.
memory() { # NAME TEXT
  local used
  used=$(docker stats --no-stream --format '{{.MemUsage}}' "$LABEL-$1")
  echo "memory $2: ${used%% *}, killed for memory: $(docker exec "$LABEL-$1" sed -n 's/^oom_kill //p' /sys/fs/cgroup/memory.events)"
}
healthy() { # NAME RELEASE
  local state
  state=$(inside "$1" state)
  [ "$(grep -cxE "release $2|running 5|deaths 0" <<<"$state")" = 3 ] || die "$1: $state"
}
# A way in from this PC for the browser: a second container on both networks. The machine itself has no way out.
door() { # NAME PORT
  docker run -d --name "$LABEL-door-$2" --label "$LABEL=$part" -p "127.0.0.1:$2:8080" --entrypoint frankenphp "$IMAGE" \
    reverse-proxy --from http://:8080 --to "$LABEL-$1:8080" >/dev/null
  docker network connect "$LABEL" "$LABEL-door-$2"
}
browse() { # NAME ADDRESS
  LAB_PASSWORD=$(docker exec "$LABEL-$1" sed -n 's/^LAB_PASSWORD=//p' /var/lib/pixelfed/settings.env) node ../base/pages.mjs "$2" 50
}

# The locked check of the wish, with the functions that try.sh uses, and one line for each test.
browser() { # NAME COMMAND...
  local password failed=0
  password=$(inside "$1" login | awk 'NR == 1 {print $2}')
  "${@:2}" >"$OUT/$1-said" 2>&1 || failed=1
  grep -oE '(✓|ok|✘|x) .*|^ +[0-9]+ (passed|failed).*' "$OUT/$1-said" | sed 's/^ */locked check: /'
  [ "$failed" = 0 ] || die "$(cat "$OUT/$1-said")"
}

# The old release: idle, 50 pages in a browser, a stop and a second start.
use() {
  machine use "$IMAGE"
  first_page use 1
  door use 18081
  sleep 15
  memory use idle
  browse use http://pixelfed.localhost:18081
  memory use 'after 50 pages'
  [ -z "$WISH" ] || browser use locked original
  healthy use 0.15.2
  docker exec "$LABEL-use" curl -s -m 3 http://1.1.1.1/ >/dev/null && die "it reaches the internet"
  docker stop -t 60 "$LABEL-use" >/dev/null
  [ "$(docker inspect -f '{{.State.ExitCode}}' "$LABEL-use")" = 0 ] || die "it didn't stop cleanly"
  if docker logs "$LABEL-use" 2>&1 | grep SIGKILL; then die "a program had to be killed"; fi
  docker start "$LABEL-use" >/dev/null
  echo "again: $(first_page use 2)"
  healthy use 0.15.2
}

# The update to the new release, under a new address, as in a fork. With the user's wish, if there is one.
update() {
  machine update "$IMAGE"
  first_page update 1
  inside update facts >"$OUT/before"
  inside update visit 'before the update' >/dev/null
  echo "the old address is in: $(inside update holds pixelfed.localhost:18081)"
  inside update update http://fork.localhost:18082 ${WISH:+"$WISH"}
  inside update facts >"$OUT/after"
  diff "$OUT/before" "$OUT/after" || die "the update changed people, posts or pictures"
  echo "unchanged: $(cut -f1 "$OUT/after" | cut -d' ' -f1 | sort | uniq -c | tr -s ' \n' ' ')"
  inside update visit 'after the update' >"$OUT/visit"
  [ "$(grep -c '^comment' "$OUT/visit")" = 2 ] || die "a comment is missing: $(cat "$OUT/visit")"
  echo "pictures loaded under the new address: $(grep -c '^picture http://fork.localhost:18082/' "$OUT/visit")"
  door update 18082
  browse update http://fork.localhost:18082
  memory update 'after the update and 50 pages'
  [ -z "$WISH" ] || { door update 18085; browser update locked fork 18085; } # behind another port, as the copy in try.sh
  healthy update 0.16.0-beta.1
}

# The same update without the wish: the locked check has to say no.
refused() {
  machine refused "$IMAGE"
  first_page refused 1
  inside refused update http://plain.localhost:18083
  door refused 18083
  browser refused locked_says_no plain
  grep -oE -m 1 'THE WISH IS MISSING.*' "$OUT/refused-said"
  healthy refused 0.16.0-beta.1
}

# The update as a real switch needs it: the machine keeps its address, and what the old release has put into Redis for hours.
in_place() {
  local site=http://pixelfed.localhost:18081 password week got cached
  machine place "$IMAGE"
  door place 18081
  first_page place 1
  password=$(inside place login | awk 'NR == 1 {print $2}')
  week=$(some_week)
  save_week "$site" 18081 "$week"
  shows "$site" 18081 "$week"
  inside place facts >"$OUT/old"
  inside place update "$WISH"
  cached=$(inside place holds 's:6:"pickup"')
  echo "the baker's account as the old release cached it is still in: $cached"
  [[ $cached != 'redis 0 '* ]] || die "Redis is empty, so this part shows nothing"
  shows "$site" 18081 "$week"
  inside place facts | diff "$OUT/old" - || die "the update changed people, posts or pictures"
  browser place locked original
  healthy place 0.16.0-beta.1
}

# A copy of the files at one instant while people save, as a power cut would leave them. Then a start from that copy.
power_cut() {
  local saved uring=(--security-opt seccomp=unconfined) # MariaDB then writes with io_uring, as it can on virtax
  machine cut "$IMAGE" "${uring[@]}"
  first_page cut 1
  inside cut facts >"$OUT/uncut"
  : >"$OUT/saves"
  # shellcheck disable=SC2046 # one word for each comment
  inside cut visit $(seq -f 'save-%g' 900) >"$OUT/saves" 2>/dev/null &
  for _ in {1..40}; do if [ "$(grep -c '^saved' "$OUT/saves")" -ge 100 ]; then break; fi; sleep 5; done
  sed -n 's/^saved //p' "$OUT/saves" >"$OUT/confirmed"
  docker commit "$LABEL-cut" "$LABEL-copy" >/dev/null # it holds the whole container still while it copies
  docker rm -f "$LABEL-cut" >/dev/null
  machine copy "$LABEL-copy" "${uring[@]}"
  echo "from the copy: $(first_page copy 1)"
  inside copy facts | diff "$OUT/uncut" - || die "the copy lost people, posts or pictures"
  docker exec "$LABEL-copy" mariadb -NB pixelfed -e "SELECT caption FROM statuses WHERE caption LIKE 'save-%'" >"$OUT/kept"
  saved=$(grep -c . "$OUT/confirmed")
  [ "$saved" -ge 100 ] || die "only $saved saves were confirmed"
  [ "$(grep -cxFf "$OUT/confirmed" "$OUT/kept")" = "$saved" ] || die "a confirmed save is missing"
  docker exec "$LABEL-copy" mariadb-check --all-databases --extended >"$OUT/check"
  if grep -vE ' OK$' "$OUT/check"; then die "a table is not whole"; fi
  echo "all $saved saves that were confirmed before the cut are there, and $(grep -c . "$OUT/check") tables are whole"
  docker exec "$LABEL-copy" sh -c 'cd /var/lib/pixelfed/log && grep -hiE "crash recovery|DB loaded|truncat|corrupt|falling back" mariadb.log redis.log' | sed -E 's/^.*(Note\]|\*) //' | sort -u
  inside copy visit 'after the cut' >/dev/null
  healthy copy 0.15.2
}

# A program that is killed comes back and is counted. One that can't come back stops the machine, which says why.
deaths() {
  local state
  machine deaths "$IMAGE"
  first_page deaths 1
  docker exec "$LABEL-deaths" supervisorctl signal KILL worker >/dev/null
  sleep 3
  state=$(inside deaths state)
  [ "$(grep -cxE 'running 5|deaths 1' <<<"$state")" = 2 ] || die "a killed worker was not seen: $state"
  docker exec "$LABEL-deaths" sh -c 'mv /var/lib/pixelfed/redis /var/lib/pixelfed/gone && supervisorctl signal KILL redis' >/dev/null
  [ "$(timeout 60 docker wait "$LABEL-deaths")" = 1 ] || die "the machine went on without Redis"
  [[ $(docker logs "$LABEL-deaths" 2>&1) == *'gave up: redis'* ]] || die "the machine didn't say why it stopped"
  echo "a killed worker came back and was counted. Without Redis the machine stopped with code 1 and said why"
}

main() {
  local parts=("$@") part job failed=
  [ $# -gt 0 ] || parts=(use update power_cut deaths ${WISH:+refused in_place})
  docker network create --internal --label "$LABEL" "$LABEL" >/dev/null
  echo "$(docker version -f 'Docker {{.Server.Version}}, kernel {{.Server.KernelVersion}}'), 2 processors, $MEMORY, image $(docker image inspect -f '{{.Id}}' "$IMAGE" | cut -c8-19)${WISH:+ with the wish $WISH}"
  for part in "${parts[@]}"; do
    [ "$(jobs -rp | wc -l)" -lt "${AT_ONCE:-1}" ] || wait -n || failed=yes
    (set -e; trap 'remove_part "$part"' EXIT; "$part") >"$OUT/$part.txt" 2>&1 &
  done
  for job in $(jobs -p); do wait "$job" || failed=yes; done
  for part in "${parts[@]}"; do sed "s/^/$part: /" "$OUT/$part.txt"; done
  [ -z "$failed" ] || die "see above"
}
main "${@:2}"; exit # on one line, so that editing this file can't disturb a run that is still going
