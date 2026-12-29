# shellcheck shell=bash
# The copy of the live system. copy-switch-live.sh runs it. The parts keep the numbers of the list
# from which they were made, so they are not in order.
inside() { local machine=$1; shift; vx machine exec "$machine" --no-terminal --timeout 12s -- "$@" 2>/dev/null; }
# The machine itself has to say "reached" or "blocked". A question that never got there says neither, and a machine
# without the tool for it neither.
vm_port() { in_vm "if nc -z -w 3 $1 $2 2>/dev/null; then echo reached; else echo blocked; fi"; }            # ADDRESS PORT
database_port() { inside "$1" sh -c "command -v nc >/dev/null && if nc -z -w 3 $2 $3; then echo reached; else echo blocked; fi"; }      # MACHINE ADDRESS PORT
database_name() { inside "$1" sh -c "command -v nslookup >/dev/null && if timeout 6 nslookup $2 >/dev/null 2>&1; then echo reached; else echo blocked; fi"; } # MACHINE NAME
# The image of the app has no `nc`, but PHP.
app_port() { inside "$1" php -r "echo @fsockopen('$2', $3, \$n, \$t, 3) ? 'reached' : 'blocked';"; }         # MACHINE ADDRESS PORT
app_name() { inside "$1" php -r "echo gethostbyname('$2') === '$2' ? 'blocked' : 'reached';"; }             # MACHINE NAME
# What the doorman answers to this pass, from inside the machine of an app.
with_pass() { inside "$1" curl -s -m 8 -o /dev/null -w '%{http_code}' -H "X-App-Pass: $(<"$2")" "http://$AT/v1/messages"; } # MACHINE FILE

part "4. a copy while three people save"
start_desk
start_savers
some_saves 12
database=$(live_database)
app=$(our_ids machine "$RUN" | grep -v "$database")
before=$(things "$RUN")
clients="SELECT pid, backend_start FROM pg_stat_activity WHERE backend_type = 'client backend' AND pid <> pg_backend_pid() ORDER BY pid"
# On a busy computer the point can take too long. Then nobody waits any more, and it is tried again.
since=$(ms)
for try in 1 2 3 4; do
    sql "$database" "$clients" >"$work/old"
    begun=$(ms)
    does take update-1 "copy-1-$try"
    ended=$(ms)
    [[ "$heard" == *GivenUp* ]] || break
done
expect "it is a point" yes "$([[ "$heard" == *"Ok(Point("* ]] && echo yes)"
some_saves 6
echo "            a save during the copy waited $(longest "$since")"
expect "the router held the saves meanwhile: each one is saved, nobody was refused" 0 "$(not_saved "$since")"

part "3. what a copy begins with, and what the data service makes of it"
point=$(ours point "$RUN" | cut -d ' ' -f 1 | while read -r one; do
    if [ "$(vx point get "$one" --json | jq -r '.labels["yours-operation"]')" = "copy-1-$try" ]; then echo "$one"; fi; done)
frozen=$(vx point get "$point" --json | jq -er '.disks[] | select(.name == "boot") | .disk')
network=$(vx network create --name "$RUN" --label "yours=$RUN" --json | made)
copy=$(vx disk copy "$frozen" --name "$RUN" --label "yours=$RUN" --json 2>/dev/null | made)
vx disk wait "$copy" >/dev/null 2>&1
raw=$(timeout 60 vx machine create "$copy" --point "$point" --name "$RUN" --label "yours=$RUN" \
    --net "eth0=$network" --egress eth0=none --wait --json 2>/dev/null | made)
# How many of them are left in it differs: mostly none after a second. Postgres did not start anew then, so
# probably virtax ends them, because the other end is not there. Our program must not count on that.
left() { sql "$raw" "$clients" >"$work/left"; }
soon 20 left
echo "            an untouched copy had $(wc -l <"$work/left") of the $(wc -l <"$work/old") connections of the live database at its first answer"
does world update-1
read -r _ _ world test_app test_database <<<"$heard"
sql "$test_database" "$clients" >"$work/new"
expect "the live database has connections, none of them is left in a test world, and we are connected" "yes 0 yes" \
    "$([ -s "$work/old" ] && echo yes) $(sort "$work/old" "$work/new" | uniq -d | wc -l) $([ -s "$work/new" ] && echo yes)"
does gate "$world"
expect "its gate opens, closes and opens" "Ok(()) Ok(()) Ok(())" "${heard#* ms }"

in_database "$test_database" >"$work/copied"
wrong() { awk -F '[ |]' -v begun="$begun" -v ended="$ended" "rows { there[\$1] = \$2; next } $1 { n++ } END { print n + 0 }" rows=1 "$work/copied" rows=0 "$work/saves"; }
expect "every save that was answered before the copy began is in it" 0 "$(wrong '$4 == "saved" && $2 < begun && !($3 in there)')"
expect "none that was sent after it ended is" 0 "$(wrong '$1 > ended && ($3 in there)')"
echo "            $(wc -l <"$work/copied") saves are in the copy, $(saved) were answered by now"

part "1. and 2. what a test world can reach"
at=$(address "$database")
expect "the VM reaches the live database at its address, so it listens there" reached "$(vm_port "$at" 5432)"
expect "the app of the test world does not" blocked "$(app_port "$test_app" "$at" 5432)"
expect "its database does not" blocked "$(database_port "$test_database" "$at" 5432)"
does pass live "$app" "$work/live.pass"
does pass "$world" "$test_app" "$work/test.pass"
expect "the live app gets its data from the doorman" 200 "$(with_pass "$app" "$work/live.pass")"
expect "with the same pass, the app of the test world is refused" 403 "$(with_pass "$test_app" "$work/live.pass")"
expect "with its own one, it gets the data of its world" 200 "$(with_pass "$test_app" "$work/test.pass")"
# The same image, with a way out: this shows that the questions can be answered at all.
open=$(vx disk from-image "$app_image" --name "$RUN-open" --label "yours=$RUN" --json 2>/dev/null | made)
vx disk wait "$open" >/dev/null 2>&1
open=$(timeout 60 vx machine create "$open" --name "$RUN-open" --label "yours=$RUN" --cpus 1 --memory 256M \
    --net "eth0=$network" --wait --json 2>/dev/null | made)
gets_out() { [ "$(app_port "$open" 1.1.1.1 443)" = reached ]; }
soon 20 gets_out
expect "a machine with a way out reaches the internet and finds a name" "reached reached" \
    "$(app_port "$open" 1.1.1.1 443) $(app_name "$open" example.com)"
expect "the app of the test world does neither" "blocked blocked" "$(app_port "$test_app" 1.1.1.1 443) $(app_name "$test_app" example.com)"
expect "its database does neither" "blocked blocked" "$(database_port "$test_database" 1.1.1.1 443) $(database_name "$test_database" example.com)"
remove_labelled "yours=$RUN"

part "9. the machine of a test world goes away under a query"
does read "$world"
expect "the data service gets its rows from there" yes "$([[ "$heard" == *rows ]] && echo yes)"
vx machine exec "$test_database" --no-terminal --timeout 40s -- su postgres -c \
    'psql -qc "BEGIN; LOCK TABLE messages; SELECT pg_sleep(30)"' >/dev/null 2>&1 &
holds() { [ "$(sql "$test_database" "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'")" = 1 ]; }
soon 20 holds
does read "$world"
expect "while somebody holds the table, the same question waits" yes "$([[ "$heard" == *"still waits" ]] && echo yes)"
does lose "$world"
expect "disconnect ends at once" yes "$([[ "$heard" =~ took\ [0-9]{1,3}\ ms:\ Ok ]] && echo yes)"
expect "and the query has an error" yes "$([[ "$heard" == *"the query: error"* ]] && echo yes)"

part "7. everything of the update goes"
does clear update-1
expect "the same machines, disks, networks and points as before the copy" "$before" "$(things "$RUN")"

part "5. a point that takes too long"
begun=$(ms)
does take-slowly update-2 copy-2
expect "it is given up after about 5 seconds" yes "$([[ "$heard" == *GivenUp* ]] && [ "${heard%% *}" -ge 5000 ] && [ "${heard%% *}" -lt 7000 ] && echo yes)"
some_saves 6
echo "            a save meanwhile waited $(longest "$begun")"
# Without the router, nobody waited for more than 1.6 s in any run.
expect "somebody waited for a good part of that time" yes "$([ "$(waited "$begun")" -ge 2000 ] && echo yes)"
expect "each save is saved, nobody was refused" 0 "$(not_saved "$begun")"
expect "nothing is left of it" "$before" "$(things "$RUN")"

part "8. an address that belongs to another machine now"
# How often somebody was refused there. Every database writes something, so an empty log is no answer.
asked_in() { local log; log=$(vx machine logs "$1" 2>&1) && [ -n "$log" ] || { echo no-answer; return 0; }; grep -c 'password authentication failed' <<<"$log" || true; } # MACHINE
# One of ours that is gone, and another one with its address. Both have the whole mark of this ledger,
# because the adapter refuses all others: so nothing but the ID tells them apart.
mark=$(ours machine "$RUN" | awk 'NR == 1 { print $NF }')
one_more() { # prints the machine and its address
    local disk network machine
    disk=$(vx disk from-image "$database_image" --name "$RUN-8" --label "yours=$mark" --label "part=$RUN" --json 2>/dev/null | made)
    vx disk wait "$disk" >/dev/null 2>&1
    network=$(vx network create --name "$RUN-8" --label "yours=$mark" --label "part=$RUN" --json | made)
    machine=$(timeout 60 vx machine create "$disk" --name "$RUN-8" --label "yours=$mark" --label "part=$RUN" --cpus 1 --memory 512M \
        --net "eth0=$network" --egress eth0=none --wait --json 2>/dev/null | made)
    echo "$machine $(address "$machine")"
}
read -r gone at <<<"$(one_more)"
soon 20 answers "$gone"
does connect "$gone"
expect "with the ID, somebody asks for a password there" yes "$([[ "$heard" == *"28P01"* ]] && echo yes)"
expect "and that is in its log" yes "$(vx machine logs "$gone" 2>&1 | grep -q 'password authentication failed' && echo yes)"
remove_labelled "part=$RUN"
for _ in 1 2 3 4; do
    read -r other its <<<"$(one_more)"
    if [ "$its" = "$at" ]; then break; fi
done
expect "the next machine has the same address" "${at:-an address}" "${its:-none}"
soon 20 answers "$other"
does connect "$gone"
# Only virtax's own answer counts. After any other error, nobody knows who would have been reached.
expect "with the old ID, nobody is reached: there is no such machine" yes "$([[ "$heard" == *'"the machine could not be reached: it does not exist"'* ]] && echo yes)"
expect "and nobody asked the other machine" 0 "$(asked_in "$other")"
does connect "$other"
expect "and the way was open: with its own ID, the other machine asks for a password" yes "$([[ "$heard" == *"28P01"* ]] && echo yes)"
remove_labelled "part=$RUN"

part "and the live system"
stop_savers
end_desk
nothing_lost "$database" "at the end"
nobody_sent_too_much "$database"
