#!/usr/bin/env bash
# The README's commands that need no virtax, in an empty ubuntu:24.04, with nothing but git, curl and what the README names for each.
#
#     evidence/empty-container/run.sh            the last commit of this checkout. About 15 minutes with four processors
#     CPUS=8 MEMORY=12g evidence/empty-container/run.sh
#
# Needs Linux, Docker, git and about 40 GB of free disk. The container has a Docker of its own inside, so it runs with --privileged: only
# for code that you trust. It opens no port. However it ends, it removes the container and its disk. What it says goes into results/ too.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
NAME=empty-container-$$-$RANDOM
IMAGE=ubuntu:24.04
work=$(mktemp -d)
clean() { # [CODE]: the exit code after a signal
    local code=${1:-$?}
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    docker rm -f -v "$NAME" >/dev/null 2>&1 || true
    rm -f "${work:?}/repository.bundle"
    rmdir "${work:?}"
    exit "$code"
}
trap clean EXIT
trap 'clean 130' INT # not `exit 130`: a second ctrl+c just after the first would end it without a cleanup
trap 'clean 143' TERM
trap 'clean 129' HUP

commit=$(git -C "$ROOT" rev-parse HEAD)
# Before the result file is there. The container gets the commit only.
changed=$(git -C "$ROOT" status --porcelain | head -1)
git -C "$ROOT" bundle create -q "$work/repository.bundle" HEAD
file=$HERE/results/$(date -u +%F-%H%M%S).txt
as_root() { docker exec -e DEBIAN_FRONTEND=noninteractive "$NAME" bash -c "$1"; }
as_judge() { docker exec -u judge -e STEP="$1" "$NAME" bash /inside.sh; }

{
    echo "commit $commit${changed:+, without the changes in this checkout that are not committed}"
    docker pull -q "$IMAGE"
    docker image inspect "$IMAGE" --format '{{index .RepoDigests 0}}'
    docker run -d --init --privileged --name "$NAME" --cpus "${CPUS:-4}" --memory "${MEMORY:-5g}" -v /var/lib/docker "$IMAGE" sleep infinity >/dev/null
    docker cp -q "$work/repository.bundle" "$NAME:/repository.bundle"
    docker cp -q "$HERE/inside.sh" "$NAME:/inside.sh"
    as_root 'apt-get -qq update && apt-get -qq install -y git curl ca-certificates >/dev/null 2>&1; useradd -m -s /bin/bash judge; chmod a+r /repository.bundle /inside.sh'
    as_judge clone

    echo; echo "== Docker, Rust and a C compiler: demo/start"
    as_root 'apt-get -qq install -y gcc >/dev/null 2>&1; curl -fsSL https://get.docker.com | sh >/dev/null 2>&1; usermod -aG docker judge'
    # Nothing starts services in here, so Docker is started by hand, as the image docker:dind does it.
    as_root 'mkdir -p /sys/fs/cgroup/init
        until xargs -rn1 </sys/fs/cgroup/cgroup.procs >/sys/fs/cgroup/init/cgroup.procs 2>/dev/null || :
            sed "s/ / +/g; s/^/+/" /sys/fs/cgroup/cgroup.controllers >/sys/fs/cgroup/cgroup.subtree_control 2>/dev/null; do sleep 0.1; done
        mount --make-rshared /'
    docker exec -d "$NAME" bash -c 'dockerd >/var/log/dockerd.log 2>&1'
    as_root 'for _ in $(seq 100); do docker version >/dev/null 2>&1 && exit; sleep 0.2; done; tail /var/log/dockerd.log; exit 1'
    as_judge demo

    echo; echo "== Python 3 too: cargo test, the offline program, check-readme"
    as_root 'apt-get -qq install -y python3 >/dev/null 2>&1'
    as_judge tests

    echo; echo "== uv and jq too: the planted fault"
    as_root 'apt-get -qq install -y jq >/dev/null 2>&1'
    as_judge faults

    echo; echo "== Node and the browsers too: the attacks"
    # The long-term release from nodejs.org.
    as_root 'apt-get -qq install -y xz-utils >/dev/null 2>&1; v=$(curl -fsSL https://nodejs.org/dist/index.json | jq -r "[.[] | select(.lts)][0].version")
        curl -fsSL "https://nodejs.org/dist/$v/node-$v-linux-x64.tar.xz" | tar -xJ -C /usr/local --strip-components 1'
    as_judge browsers
    # The libraries of the system that a browser misses. evidence/attacks/run.sh says this command when one doesn't start.
    as_root 'cd /home/judge/virtax-hackathon/evidence/browser && npx playwright-core install-deps chromium firefox >/dev/null 2>&1'
    as_judge attacks
    echo; echo "all steps are over"
} 2>&1 | tee "$file"
echo "${file#"$ROOT"/}"
