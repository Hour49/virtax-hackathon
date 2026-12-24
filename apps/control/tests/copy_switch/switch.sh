# shellcheck shell=bash
# The switch and the way back. copy-switch-live.sh runs it.
vm_port() { in_vm "if nc -z -w 3 $1 $2 2>/dev/null; then echo reached; else echo blocked; fi"; } # ADDRESS PORT
row() { sql "$1" "SELECT concat_ws(' ', (SELECT release FROM release), (SELECT open FROM gate),
    (SELECT count(*) FROM information_schema.columns WHERE column_name = 'invented'))"; } # MACHINE
# After an update: what the database says, what people heard, and what is on virtax. A main app and a
# database are two machines. Each release that can be started has two points.
#
# The switch starts the new main app first. If it goes back, that app and its release stay until the update is
# cleared up, and that removes the release. The test program can't do it: the real `control` does it by itself after
# its next start, for one update. The product begins no update before the last one is cleared up, so this waits for it
# after each one (`clears_up`), and each update has a release of its own. test_switch_clears_up.py watches over that.
#
# Without a save that came while the switch kept everybody out, "nothing is lost" says little about it. The test program
# writes down a moment in that time. The file goes away, so the next switch has to write its own.
somebody_waited() { # TEXT
    local at n
    at=$(cat "$work/saves.stopped") || at=0
    rm -f "$work/saves.stopped"
    n=$(awk -v at="$at" '$1 <= at && $2 >= at { n++ } END { print n + 0 }' "$work/saves")
    echo "            $n saves were under way when the switch began to change the database"
    expect "$1: somebody had sent a save while the switch kept everybody out" yes "$([ "$n" -gt 0 ] && echo yes)"
}
stands() { # TEXT "RELEASE OPEN COLUMNS" RELEASES [MACHINES]
    local machines=${4:-2} wanted
    wanted="$machines $machines $machines $((2 * $3))"
    rm -f "$work/saves.quick"
    some_saves 6
    somebody_waited "$1"
    database=$(live_database)
    expect "$1: the release, the gate, and the change of the database" "$2" "$(row "$database")"
    nothing_lost "$database" "$1"
    for _ in {1..60}; do
        if [ "$(things "$RUN")" = "$wanted" ]; then break; fi
        sleep 0.5
    done
    expect "$1: one database and $((machines - 1)) app(s), and nothing else is left" "$wanted" "$(things "$RUN")"
}
# A list that fails says nothing.
is_there() { local all; all=$(our_ids machine "$RUN") || return 1; if [[ "$all" == *"$1"* ]]; then echo there; else echo gone; fi; } # MACHINE
# `control` runs. It says this after the update is written down as cleared up.
is_cleared_up() { grep -q "the update is over update=$1 " "$work/control.said"; } # UPDATE
clears_up() { soon 60 is_cleared_up "$1"; stop_control; }
title() { "$program" looks "$PUBLIC"; }
# 0 or 1. Without a page nobody knows.
sees_the_next() { local page; page=$(title) && [ -n "$page" ] || { echo no-answer; return 0; }; grep -c 'the next one' <<<"$page" || true; }

part "five later releases: the same app with another title, and one invented database change"
printf 'FROM %s\nRUN sed -i "s/ Classroom/ Classroom, the next one/" /var/www/html/lib/html.php\n' \
    "$VIRTAX_REGISTRY_PUSH/class-app:start" | docker build -q -t "$VIRTAX_REGISTRY_PUSH/class-app:next" - >/dev/null
VX_NEXT_APP=$(push class-app:next)
export VX_NEXT_APP
"$program" "$work/live.json" bases release-2 release-3 release-4 release-5 release-6
start_desk
start_savers 5000 # test_savers_last.py works out how long they last
some_saves 12
expect "people see the old app" 0 "$(sees_the_next)"

part "a database change that fails in the middle"
database=$(live_database)
at=$(address "$database")
expect "the VM reaches the live database at its address" reached "$(vm_port "$at" 5432)"
begun=$(ms)
does switch update-1 switch-1 release-2 bad never
expect "it stays the old release" yes "$([[ "$heard" == *"Ok(OldRelease"* ]] && echo yes)"
new=$(live_database)
now=$(address "$new")
expect "it is another machine now" yes "$([ -n "$new" ] && [ "$new" != "$database" ] && echo yes)"
expect "and the old one does not exist any more" gone "$(is_there "$database")"
# virtax gives addresses out again, so the new one may have it.
echo "            the old address was $at, the new one is $now"
if [ "$now" != "$at" ]; then expect "and nobody answers at the old address" blocked "$(vm_port "$at" 5432)"; fi
# The app of the new release is still there.
stands "after the failure" "release-1 t 0" 6 3
echo "            a save meanwhile waited $(longest "$begun")"
end_desk
start_control
ready
clears_up update-1

part "kill -9 before the switch, with the database changed already"
start_desk
some_saves 3
begun=$(ms)
desk switch update-2 switch-2 release-3 good before
hears "stands still"
expect "the change is in the live database" "release-1 f 1" "$(row "$(live_database)")"
kill_desk
start_control
ready
took "$since" "the real control has gone back and is ready"
stands "after going back" "release-1 t 0" 4
echo "            a save meanwhile waited $(longest "$begun")"
clears_up update-2

part "the same, and kill -9 again in the middle of going back"
start_desk
some_saves 6
database=$(live_database)
desk switch update-3 switch-3 release-4 good before
hears "stands still"
kill_desk
start_control
is_gone() { [ "$(is_there "$database")" = gone ]; }
soon 30 is_gone
kill_control
echo "            there is no live database now (machines, disks, networks, points: $(things "$RUN"))"
expect "control had not got ready" 0 "$(grep -c ^ready "$work/control.out" || true)"
start_control
ready
took "$since" "control has gone back at the second try"
stands "after two kills" "release-1 t 0" 3
clears_up update-3

part "an update that works, while people save"
start_desk
some_saves 6
begun=$(ms)
does switch update-4 switch-4 release-5 good never
expect "it is the new release" yes "$([[ "$heard" == *"Ok(NewRelease)"* ]] && echo yes)"
stands "after the switch" "release-5 t 1" 2
echo "            a save meanwhile waited $(longest "$begun")"
expect "people see the new app" 1 "$(sees_the_next)"
end_desk
start_control
ready
clears_up update-4

part "kill -9 right after the next switch, before anybody wrote it down"
start_desk
some_saves 3
desk switch update-5 switch-5 release-6 none after
hears "stands still"
expect "the live database has it, and its gate is closed" "release-6 f 1" "$(row "$(live_database)")"
database=$(live_database)
kill_desk
start_control
ready
took "$since" "the real control has gone forward and is ready"
expect "it is the same database machine" "$database" "$(live_database)"
stands "after going forward" "release-6 t 1" 1

part "at the end"
stop_savers
nothing_lost "$(live_database)" "at the end"
nobody_sent_too_much "$(live_database)"
clears_up update-5
