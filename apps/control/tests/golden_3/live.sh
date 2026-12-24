#!/usr/bin/env bash
# Golden path 3 on real virtax, in the VM of infra/:
#
#     live.sh             everything real. Nobody else may be using the VM
#     live.sh rehearse    without virtax and without the VM: about 10 seconds, needs Docker
#
# `control` (the program in live/, which has the switches) and Postgres run on this computer. The doorman
# runs in the VM as a host service, and reaches `control` at the VM's own 127.0.0.1 through an ssh tunnel.
# However it ends, it removes its machines, the host service, its secret, the tunnel and the database.
# Everything that a run on virtax says goes into a file in evidence/golden-3/results.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../../.." && pwd)
. "$ROOT/infra/lib.sh"
case "${1:-}" in
'') live=yes ;;
rehearse) live= ;;
*) die "usage: $0 [rehearse]" ;;
esac

DATA=127.0.0.1:18109
RUN=golden3-$(random)
POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
. "$HERE/../in-the-vm.sh"
[ -z "$live" ] || keep_output golden-3

work=$(mktemp -d)
clean() {
    local code=$?
    trap - EXIT
    docker rm -fv "$RUN-db" >/dev/null 2>&1 || true
    [ -z "$live" ] || clean_vm || code=1
    rm -f "${work:?}"/{doorman,Dockerfile,ledger,ledger-wal,ledger-shm,ledger-journal}
    rmdir "${work:?}" || code=1
    [ "$code" = 0 ] && say "all checks passed, everything removed" || say "FAILED, see above"
    exit "$code"
}
trap clean EXIT

if [ -n "$live" ]; then
    use_our_vm
    nobody_uses_the_vm
fi

say "== build"
build -p control --bin load-school --example golden-3-live
folder=$(target_folder)

say "== the database, with the invented school"
password=$(random)
docker run -d --rm --name "$RUN-db" --memory 512m -p 127.0.0.1::5432 -e POSTGRES_PASSWORD="$password" \
    "$POSTGRES" >/dev/null
export PGPASSWORD=$password
for _ in $(seq 100); do
    if docker exec -e PGPASSWORD "$RUN-db" psql -h 127.0.0.1 -U postgres -qAtc 'SELECT 1' >/dev/null 2>&1; then ready=yes; break; fi
    sleep 0.2
done
[ "${ready:-}" = yes ] || die "Postgres did not start"
db_port=$(docker port "$RUN-db" 5432/tcp)

key=$(random)$(random)
export GOLDEN3_DATABASE_URL="postgres://postgres:$password@127.0.0.1:${db_port##*:}/postgres"
CONTROL_DATABASE_URL=$GOLDEN3_DATABASE_URL "$folder/debug/load-school" >/dev/null
export GOLDEN3_DOORMAN_KEY=$key GOLDEN3_LEDGER=$work/ledger GOLDEN3_DATA=$DATA GOLDEN3_MARK=$RUN
program=$folder/debug/examples/golden-3-live

if [ -z "$live" ]; then
    say "== rehearsal: virtax is a fake, so this says nothing about it"
    GOLDEN3_IMAGE=class-app@sha256:$(printf 'a%.0s' {1..64}) timeout 60 "$program" rehearse
    exit
fi

say "== the image of the class app, and the doorman as a host service with its way to control"
GOLDEN3_IMAGE=$(class_app golden3:live)
export GOLDEN3_IMAGE
doorman "$key" "$DATA"

say "== golden path 3 on virtax $(vx version)"
timeout 600 "$program"
