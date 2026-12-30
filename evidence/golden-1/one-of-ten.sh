# shellcheck shell=bash
# What live.sh with WISH=N does besides golden path 1: one of the ten wishes of evidence/plans/wishes.md, with any role and any end (one-of-ten.js).
# The result of the wish goes into a folder of its own at the moment when it is known, before any check, so nothing that fails afterwards can take it away:
#   outcome.json   how far it came ("not built", "ready" or "kept"), the words, the role, the files with their hashes, and what the AI had cost until then
#   files/         each changed file as it lies in the machine of the trial, from the moment when its first page is there. evidence/ten-wishes/live says who judges them
# Source it after behind.sh, with ROOT, WISH and OUT (that folder) set, and SPENT, the file with the AI's costs. Then call who_asks. Without
# virtax, whoever sources it replaces `file_in` afterwards.

# Who makes this wish, and with which words. Only these two are read: the lines about when it is done are for the judges.
who_asks() {
    local found
    found=$(python3 - "$ROOT/evidence/plans/wishes.md" "$WISH" <<'EOF'
import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
[(role, words)] = re.findall(rf'^## Wish {int(sys.argv[2])}: (teacher|pupil|parent),.*\n\n> "(.+)"$', text, re.M)
print(role, words)
EOF
    ) || { echo "there is no wish $WISH" >&2; return 1; }
    ROLE=${found%% *} WORDS=${found#* }
    # The second one has the same role, and never makes a wish.
    case $ROLE in teacher) AUTHOR=teacher-1 STAYS=teacher-2 ;; pupil) AUTHOR=pupil-1 STAYS=pupil-3 ;; parent) AUTHOR=parent-1 STAYS=parent-2 ;; esac
}

file_in() { vx machine exec "$1" --no-terminal --timeout 30s -- cat "$FOLDER/$2"; } # MACHINE PATH
# What the answers cost until now, and for a question without an answer all that was set aside for it.
spent_until_now() {
    [ -e "$1" ] || { echo 0; return; }
    jq -rs '[group_by(.call)[] | select(.[0].call) | ([.[].cost // empty] | last) // .[0].reserved] | add // 0' "$1"
} # SPENT
its_outcome() { # OUTCOME TEXT CHANGED: the line for outcome.json
    jq --arg wish "$WISH" --arg role "$ROLE" --arg words "$WORDS" --arg who "$AUTHOR" --arg outcome "$1" --arg told "$2" --argjson changed "$3" \
        --argjson spent "$(spent_until_now "$SPENT")" '[.versions[] | select(.author == $who)] | last | {wish: ($wish | tonumber), role: $role, words: $words,
            outcome: $outcome, told: $told, version: .id, state, files: (.build.files // {}), model: .build.made_by.model,
            a_program_saw_it_on: $changed, spent_micro_dollars: $spent}' "$work/ledger.json"
}
keep_the_outcome() { its_outcome "$@" >"$OUT/outcome.new" && mv "$OUT/outcome.new" "$OUT/outcome.json"; }

is_not_built() { # PERSON TEXT-OF-THE-PAGE
    look
    keep_the_outcome 'not built' "$2" null
    echo "== the wish was not built, and the page says: $2"
    expect "all rows are as before the wish" "$before" "$(rows)"
    expect "the ledger says that it was not built, and it has no build" "not_built null" "$(of_wish "$1" '"\(.state) \(.build)"')"
}
# At "@ ready", before anybody opens the trial. From here on the wish has a result, also if its trial breaks.
is_ready_to_try() { keep_the_outcome ready '' null; }
# At "@ opened": `control` starts the machine of the trial when its person opens it. Later `is_tried` compares the hashes of all its files with the ledger. This looks at our copies.
keeps_the_files() { # PERSON
    local version epoch trial trial_epoch machine path hash same=yes
    read -r version epoch trial trial_epoch <<<"$(row "$1")"
    machine=$(machine_of "$1" "$trial" "$trial_epoch")
    while read -r hash path; do
        [ -n "$path" ] || { same='no files in the ledger'; break; }
        mkdir -p "$OUT/files/$(dirname "$path")"
        file_in "$machine" "$path" >"$OUT/files/$path"
        [ "$(sha256sum <"$OUT/files/$path")" = "$hash  -" ] || same="$path is another file"
    done <<<"$(of_wish "$1" '.build.files | to_entries[] | "\(.value) \(.key)"')"
    expect "each changed file is stored as it lies in the machine of the trial, with the hash of the ledger" yes "$same"
}
is_kept() { # PERSON CHANGED
    look
    keep_the_outcome kept '' "$2"
    echo "== the wish is kept: $(jq -r '.files | keys | join(", ")' "$OUT/outcome.json")"
}
# At the end, when `control` has stopped: what the AI was asked, and if each answer has a cost.
the_ai_was_asked() { # NAME...
    expect "the AI was asked for all of these, and an answer has a cost: $*" "" "$(jq -rs --arg all "$*" '
        [.[] | select(.cost > 0).call] as $paid | [.[] | select(.prompt and (.call | IN($paid[]))).prompt] as $asked
        | [$all | split(" ")[] | select(IN($asked[]) | not)] | join(", ")' "$SPENT")"
}
