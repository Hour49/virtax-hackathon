#!/usr/bin/env bash
# One step of run.sh, in the container and as a user without rights. It goes on after a command that failed, and says each exit code.
set -u
failed=0
run() {
    local began=$SECONDS code
    printf '\n[%s] $ %s\n' "$(date -u +%T)" "$1"
    bash -c "$1"
    code=$?
    echo "[exit $code, $((SECONDS - began)) s]"
    [ "$code" = 0 ] || failed=1
}
has() { for one in git curl gcc python3 docker cargo uv jq node; do command -v "$one" >/dev/null && printf '%s ' "$one"; done; echo; }
disk() { echo "disk: target/ has $(du -s --block-size=1M target | cut -f1) MiB"; }

cd ~
if [ "$STEP" != clone ]; then
    cd virtax-hackathon
    [ ! -e ~/.cargo/env ] || . ~/.cargo/env
    export PATH="$HOME/.local/bin:$PATH"
fi
case $STEP in
clone)
    echo "computer: $(sed -n 's/^model name\t: //p' /proc/cpuinfo | head -1), $(awk '{print $1 / $2}' /sys/fs/cgroup/cpu.max) of $(nproc) processors, $(($(cat /sys/fs/cgroup/memory.max) >> 20)) MiB of memory, $(. /etc/os-release && echo "$PRETTY_NAME"), $(uname -sr)"
    echo "here before: $(has)"
    run 'git clone -q /repository.bundle virtax-hackathon'
    ;;
demo)
    run 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y -q >/dev/null 2>&1'
    . ~/.cargo/env
    echo "here now: $(has)"
    run 'demo/start --check 2>&1 | grep -vE "^ *(Compiling|Downloaded|Downloading)"; exit ${PIPESTATUS[0]}'
    disk
    echo "containers left: $(docker ps -aq | wc -l)"
    ;;
tests)
    # From an empty folder again, so that this is a first build too. The libraries are downloaded already.
    cargo clean 2>&1
    echo "here now: $(has)"
    run 'cargo test 2>&1 | tee ~/cargo-test.txt | grep -E "FAILED|panicked|^error|Finished"; exit ${PIPESTATUS[0]}'
    awk '/^test result/ {n++; p += $4; f += $6; i += $8} END {print n " test programs, " p " passed, " f " failed, " i " ignored"}' ~/cargo-test.txt
    disk
    run 'cargo run -p control --features offline -- apps/control/profiles/offline.json >~/control.txt 2>&1 & server=$!
        for _ in $(seq 1200); do curl -s -o /dev/null http://app.localhost:8080 && break; kill -0 $server || exit 1; sleep 0.5; done
        curl -s http://app.localhost:8080/ | grep -o "Mira Lumen" | head -1; kill -INT $server; wait $server'
    run 'evidence/check-readme | tail -1'
    ;;
faults)
    run 'curl -LsSf https://astral.sh/uv/install.sh | sh >/dev/null 2>&1'
    run 'evidence/faults/run.sh F01 H03'
    run 'python3 evidence/faults/show.py "$(git ls-files -o --exclude-standard evidence/faults/results | head -1)" | head -4'
    ;;
browsers)
    run 'cd evidence/browser && npm ci --ignore-scripts >/dev/null 2>&1 && npx playwright-core install chromium firefox >/dev/null 2>&1'
    ;;
attacks)
    run 'evidence/attacks/run.sh'
    disk
    ;;
esac
exit "$failed"
