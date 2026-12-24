#!/usr/bin/env bash
# Runs the check three times on each of these servers of ../base and keeps what it prints in results/<server>.txt:
#   ./results.sh old new merged bakery rebuilt bakery-updated
# bakery-updated is the real update. It starts from the server "bakery", where the baker saves a week first. "bakery" keeps its
# data, so all of this can be repeated. It also takes the pictures of README.md, and for a moment it starts the
# server "updated", the plain update without the wish. The path of this repository is left out of what is kept.
set -uo pipefail
cd "$(dirname "$0")" || exit
root=$(git rev-parse --show-toplevel)
mkdir -p results

run() { # Shows a command, runs it, and says how it ended.
  printf '\n$ %s\n' "$*"
  "$@"
  echo "(exit code $?)"
}

server() {
  local project=$1
  case $1 in
    old) project=old-or-updated ;;
    bakery-updated)
      project=bakery # the same address
      run ../base/lab.sh start bakery
      run npx playwright test bakery untouched --project=bakery
      run npx playwright test week -g saves --project=bakery
      run ../base/lab.sh update bakery
      run npx playwright test week -g see --project=bakery
      run ../base/lab.sh start updated
      run npx playwright test week -g plain --project=bakery
      run ../base/lab.sh stop updated
      ;;
  esac
  [ "$1" = bakery-updated ] || run ../base/lab.sh start "$1"
  for _ in 1 2 3; do run npx playwright test bakery untouched --project="$project"; done
  run ../base/lab.sh stop "$1"
}

for name in "$@"; do
  { date -u '+%d %B %Y, %H:%M UTC' && server "$name"; } 2>&1 |
    sed "s|$root/||g; s|${root//\//\\\\}\\\\||g" >"results/$name.txt"
  grep -E '^ +[0-9]+ (passed|failed)|^\(exit code [1-9]' "results/$name.txt" | sed "s/^ */$name: /"
done
