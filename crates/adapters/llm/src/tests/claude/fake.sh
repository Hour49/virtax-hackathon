#!/bin/sh
# Plays `claude`. Each test starts it through a link in its own folder. There it writes down what it got, and
# there is the file that says what it does. Nobody writes this file while tests run: Linux doesn't start a
# program that somebody has open for writing.
here=$(dirname "$0")
number=1
while ! mkdir "$here/run-$number" 2>/dev/null; do number=$((number + 1)); done
run=$here/run-$number

cp /proc/$$/environ "$run/environment"
for word in "$@"; do printf '%s\0' "$word"; done >"$run/arguments"
pwd -P >"$run/folder"
ls -A . "$HOME" "$TMPDIR" >"$run/files" 2>&1
stat -c %a .. >"$run/mode"
while [ $# -gt 0 ]; do
    [ "$1" = --system-prompt-file ] && cp "$2" "$run/instructions"
    shift
done
[ -e "$here/deaf" ] || cat >"$run/input"

act=$here/act-$number
[ -e "$act" ] || act=$here/act
. "$act"
