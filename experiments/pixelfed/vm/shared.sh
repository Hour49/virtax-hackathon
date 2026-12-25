# shellcheck shell=bash disable=SC2034
# What start.sh and try.sh share. infra/lib.sh has the rest: labels, removing, and the way to our own virtax.
cd "$(dirname "$0")" || exit
. ../../../infra/lib.sh

# The addresses only have a meaning on this computer: `vx machine tunnel` listens here and leads into the machine.
# Two names and not two ports of one name, because a browser shares the login between those. The other forks that try.sh makes
# for a user's wish are on the ports 18083 to 18085.
ADDRESS=http://pixelfed.localhost:18081
FORK_ADDRESS=http://fork.localhost:18082
PLAIN_ADDRESS=http://plain.localhost:18083 # a fork that is updated without the user's wish
MACHINE_LABEL=pixelfed=machine # what start.sh makes. try.sh has a label of its own

# Everything on the screen is also in this file, and `detail` writes only there.
RAW=results/$(basename "$0" .sh)-$(date +%Y%m%d-%H%M%S).txt
mkdir -p results
: >"$RAW"
exec > >(tee -ia "$RAW") 2>&1
detail() { { echo "=== $*"; "$@"; } >>"$RAW" 2>&1 || echo "=== failed: $*" >>"$RAW"; }

now() { date +%s%3N; }
row() { printf '%-34s %s\n' "$1" "$2"; } # one line of the table

inside() { local machine=$1; shift; vx machine exec "$machine" --no-terminal --timeout "${LIMIT:-60s}" -- pixelfed "$@"; }

# What a person sees: from this computer, through the tunnel.
tunnel() { # MACHINE PORT : it warns about every page that fails, so only its last words are kept
  vx machine tunnel "$1" 8080 --listen "$2" 2>&1 | tail -n 5 >>"$RAW" &
}
page() { curl -sf -m "${PATIENCE:-5}" -o /dev/null --connect-to "::127.0.0.1:$2" "$1/"; } # ADDRESS PORT
first_page() { # MACHINE ADDRESS PORT
  local until=$((SECONDS + 180))
  until PATIENCE=30 page "$2" "$3"; do # the first page of a cold machine is slow
    [ "$SECONDS" -lt "$until" ] || die "no page within 3 minutes"
    [ "$(vx machine get "$1" --json | jq -r .phase)" = running ] || die "the machine stopped: $(vx machine get "$1" | grep -iE 'phase|ended|called off')"
    sleep "${EVERY:-0.05}"
  done
}

# Everything that could help to understand a failure from far away.
look_into() { # MACHINE
  detail vx machine get "$1"
  detail inside "$1" state
  detail vx machine exec "$1" --no-terminal --timeout 20s -- sh -c 'uname -a; supervisorctl status; free -m; df -h / /run /tmp; ps -eo user,pid,ppid,rss,etimes,args --sort=-rss | cut -c1-150 | head -40'
  detail inside "$1" logs 40
}
look_at_server() {
  detail vx version
  detail vx cluster version
  detail vx node get worker-0
  detail vx cluster pool
}

machines=() remove_label=
# However a script ends: look into every machine that it leaves behind or removes, then close the tunnels.
at_the_end() { # [CODE]: the exit code after a signal
  local code=${1:-$?} machine
  trap '' HUP INT TERM # once it cleans up, nothing stops it
  trap - EXIT
  for machine in "${machines[@]}"; do look_into "$machine"; done
  look_at_server
  jobs -p | xargs -r kill 2>/dev/null || true
  [ -z "${remove_label:-}" ] || remove_labelled "$remove_label" || code=1
  [ "$code" = 0 ] || say "FAILED. Please send us $PWD/$RAW"
  exit "$code"
}
trap at_the_end EXIT
trap 'at_the_end 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'at_the_end 143' TERM
trap 'at_the_end 129' HUP

use_our_vm
