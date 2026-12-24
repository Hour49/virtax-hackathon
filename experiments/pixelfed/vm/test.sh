#!/usr/bin/env bash
# Tries start.sh and try.sh without virtax, against a vx that is faked with Docker (test-fake-vx.py). First everything has to
# pass, with and without a user's wish. Then something is broken, and they have to fail and to leave nothing behind. Each case
# runs in a container of its own and has two machines of 1 GB. Three cases at the same time take about 6 minutes with a build.
#   ./test.sh                 all cases. AT_ONCE=1 ./test.sh needs less memory
#   ./test.sh fine open       only these
#   ./test.sh fine            only this one, with its whole output and what it wrote to results/
set -uo pipefail
cd "$(dirname "$0")" || exit
export MSYS_NO_PATHCONV=1
REPO=$(cd ../../.. && { pwd -W 2>/dev/null || pwd; }) # -W: Git Bash on Windows
LABEL=pixelfed-vm-test
REGISTRY=15099 # not the port of our VM's registry
OUT=$(mktemp -d)
remove() {
  docker ps -aq --filter "label=$LABEL" | xargs -r docker rm -f >/dev/null
  docker image ls --format '{{.Repository}}:{{.Tag}}' "127.0.0.1:$REGISTRY/pixelfed-vm" | xargs -r docker image rm >/dev/null
}
trap 'remove; rm -r "$OUT"' EXIT
remove

docker build -q -t "$LABEL" - >/dev/null <<'IMAGE' || exit
FROM docker:cli
RUN apk add --no-cache bash coreutils curl gawk jq python3 socat
IMAGE
docker run -d --name "$LABEL-registry" --label "$LABEL" -p "127.0.0.1:$REGISTRY:5000" registry:3 >/dev/null || exit

# Runs in the container: a copy of the scripts, our VM's settings with the fake as vx, and then start.sh and try.sh.
# shellcheck disable=SC2016 # for the shell in the container
inside='
set -u
mkdir -p /vm/bin /work/experiments && echo key >/vm/api-key && cp /repo/experiments/pixelfed/vm/test-fake-vx.py /vm/bin/vx && chmod +x /vm/bin/vx
cp -r /repo/infra /work/ && mkdir /work/experiments/pixelfed && cp -r /repo/experiments/pixelfed/vm /work/experiments/pixelfed/
cd /repo/experiments/pixelfed && cp -r --parents base/pixelfed.env base/seed.php wish/v0.15.2 wish/v0.16.0-beta1 /work/experiments/pixelfed/
chmod -R 755 /work/experiments/pixelfed # as in a build on Windows, so that Docker knows these files already
cd /work/experiments/pixelfed/vm && rm -rf results
# Docker holds a machine still for seconds while it copies the files, so a page has to wait for that.
export VIRTAX_VM_DIR=/vm FAKE=/vm MEMORY=1G PATIENCE=60 EVERY=1
(eval "$START" ./start.sh); echo "start.sh ended with $?"
if [ -n "$TRY" ]; then (eval "$TRY" ./try.sh); echo "try.sh ended with $?"; fi
[ -z "${ALONE:-}" ] || tail -n +1 results/*
echo "left: $(jq -r "[.[] | .kind + \" \" + (.label // \"none\")] | sort | join(\", \")" /vm/state.json)"
unset BREAK SPOIL; ./start.sh remove >/dev/null 2>&1; echo "removed, left: $(jq length /vm/state.json)"
'
run() { # NAME START TRY : what is set for start.sh and for try.sh. Without the last, try.sh doesn't run
  docker run --rm --name "$LABEL-$1" --label "$LABEL" -v /var/run/docker.sock:/var/run/docker.sock -v "$REPO:/repo:ro" \
    -e VIRTAX_VM_REGISTRY_PORT="$REGISTRY" -e START="$2" -e TRY="${3-}" -e ALONE="${ALONE:-}" "$LABEL" bash -c "$inside" >"$OUT/$1" 2>&1
}
expect() { # NAME TEXT... : every text has to be in the output
  local name=$1 text wrong=; shift
  for text in "$@"; do [[ $(<"$OUT/$name") == *"$text"* ]] || wrong="$wrong | $text"; done
  if [ -z "$wrong" ]; then echo "ok     $name"; else echo "WRONG  $name, missing:$wrong"; sed 's/^/       | /' "$OUT/$name"; fi
}
MACHINE='left: disk pixelfed=machine, machine pixelfed=machine, network pixelfed=machine'
declare -A cases=(
  [fine]='has not let the disk go yet|all checks passed|start.sh ended with 0|try.sh ended with 0|'"$MACHINE"'|removed, left: 0'
  [no-disk]='start.sh ended with 1|FAILED. Please send us|left: 
|removed, left: 0'
  [no-point]='start.sh ended with 0|try.sh ended with 1|FAILED. Please send us|'"$MACHINE"
  [no-update]='the update failed in the fork|try.sh ended with 1|'"$MACHINE"
  [lost-post]='FAILED  the fork has the same people, posts and pictures|try.sh ended with 1|'"$MACHINE"
  [standstill]='FAILED  the original answered every time|try.sh ended with 1|'"$MACHINE"
  [open]='FAILED  no way to the internet|try.sh ended with 1|'"$MACHINE"
  [wish]='another worker has not let the disk go yet|no worker has room for the machine|ok  without the wish: the check from outside says no|ok  the wish, in a copy: a visitor without a login sees them|ok  the wish: the fork shows the times that were saved before the update|ok  the wish: the original still shows its own times|seen after the update without it   NO, nothing|seen after the update with it      YES, |all checks passed|try.sh ended with 0|'"$MACHINE"'|removed, left: 0'
  [bad-wish]='FAILED  without the wish: the check from outside says no|FAILED  the wish: the fork shows the times that were saved before the update|FAILED  the wish: the original still shows its own times|seen after the update without it   YES, |seen after the update with it      NO, nothing|try.sh ended with 1|'"$MACHINE"
)
# Faults for the wish: a wish that shows although nobody added it, times that the update loses, and times of the original that
# change with the fork.
BAD_WISH='exec .* update http://plain=>cp -a /var/www/wishes/bakery/* /var/www/new/ && supervisorctl restart web && until pixelfed state; do sleep 1; done
exec .* update http://fork=>mariadb pixelfed -e \"UPDATE user_settings SET other = NULL\"
exec .* at the end=>mariadb pixelfed -e \"UPDATE user_settings SET other = NULL\" && cd /var/lib/pixelfed/release && php artisan cache:clear'
start() {
  case $1 in
    fine) run fine env 'REFUSE="machine capture"' ;;
    no-disk) run no-disk 'BREAK="disk wait"' ;;
    no-point) run no-point env 'BREAK="point wait"' ;;
    no-update) run no-update env 'BREAK="exec .* update"' ;;
    lost-post) run lost-post env 'SPOIL="exec .* update=>mariadb pixelfed -e \"DELETE FROM statuses ORDER BY id LIMIT 1\""' ;;
    standstill) run standstill env 'PATIENCE=1' ;;
    open) run open 'OPEN=1' env ;;
    wish) run wish 'WISH=bakery' 'REFUSE="name pixelfed-(updated|copy)"' ;;
    bad-wish) run bad-wish 'WISH=bakery' "SPOIL=\"$BAD_WISH\"" ;;
  esac
}
{ # read as a whole, so that editing this file can't disturb a run that is still going
names=("$@")
[ $# -gt 0 ] || for name in fine "${!cases[@]}"; do [[ " ${names[*]} " == *" $name "* ]] || names+=("$name"); done
if [ $# = 1 ]; then ALONE=1; fi
start "${names[0]}" # alone, because it builds the image that the others then find
for name in "${names[@]:1}"; do
  while [ "$(jobs -rp | wc -l)" -ge "${AT_ONCE:-3}" ]; do wait -n; done
  start "$name" &
done
wait
[ $# != 1 ] || cat "$OUT/$1"
for name in "${names[@]}"; do IFS='|' read -r -d '' -a texts <<<"${cases[$name]}"; expect "$name" "${texts[@]%$'\n'}"; done | tee "$OUT/all"
[ "$(grep -c '^ok ' "$OUT/all")" = "${#names[@]}" ] && echo "all ${#names[@]} as expected"
exit
}
