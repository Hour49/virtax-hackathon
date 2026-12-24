# shellcheck shell=bash disable=SC2154
# The bakery wish of ../wish, tried from outside: curl does what the browser of the baker and of a visitor does. For try.sh.
# It can't see whether a page is drawn. The locked check does that. try.sh sets $T, a folder, and $password.

through() { curl -sSfL -m 30 --connect-to "::127.0.0.1:$1" "${@:2}"; } # PORT ARGUMENT...

# Two days with other times in every run, such as "Tuesday 07:30-14:00, Sunday 08:00-15:30", so that nothing old and nothing
# fixed can pass for them.
some_time() { printf '%02d:%02d' $(($1 + RANDOM % 4)) $((RANDOM % 2 * 30)); } # HOUR
some_week() {
  printf '%s %s-%s, %s %s-%s' "$(shuf -n 1 -e Monday Tuesday Wednesday)" "$(some_time 6)" "$(some_time 13)" \
    "$(shuf -n 1 -e Thursday Friday Saturday Sunday)" "$(some_time 6)" "$(some_time 13)"
}

# The baker logs in and saves a week. v0.15.2 has a form for it, and v0.16 a program in the browser that asks the API.
save_week() { # ADDRESS PORT WEEK
  local as_baker=(through "$2" -b "$T/cookies" -c "$T/cookies" -o "$T/page") times=() day from to
  local token='s/.*<meta name="csrf-token" content="\([^"]*\)".*/\1/p' # finds the token that has to go back with a form
  rm -f "$T/cookies"
  while read -r day from to; do times+=(-d "${day}_from=$from" -d "${day}_to=$to"); done < <(tr ',-' '\n ' <<<"$3")
  "${as_baker[@]}" "$1/login" || return
  "${as_baker[@]}" -d "_token=$(sed -n "$token" "$T/page")" -d email=morningcrust@example.test -d "password=$password" "$1/login" || return
  "${as_baker[@]}" "$1/settings/pickup" || return
  if grep -q 'name="Monday_from"' "$T/page"; then
    "${as_baker[@]}" -d "_token=$(sed -n "$token" "$T/page")" "${times[@]}" "$1/settings/pickup"
  else
    "${as_baker[@]}" -X PUT -H "X-CSRF-TOKEN: $(sed -n "$token" "$T/page")" "${times[@]}" "$1/api/v1.2/settings/pickup"
  fi
}

# The pickup times that somebody without a login gets, or "nothing". It asks for what the profile page asks for: v0.15.2 for the
# account whose number is in the page, v0.16 for the whole profile. Without the bakery and its nine posts it fails, so a broken
# server is never taken for one without the wish.
shown() { # ADDRESS PORT
  local id data
  through "$2" -o "$T/page" "$1/morningcrust" || return
  id=$(sed -n 's/.*<profile profile-id="\([0-9]*\)".*/\1/p' "$T/page")
  data=$(through "$2" "$1/api/$([ -n "$id" ] && echo "pixelfed/v1/accounts/$id" || echo v1.2/profiles/morningcrust)") || return
  jq -er '(.account // .) as $who
    | if $who.username != "morningcrust" or $who.statuses_count != 9 then error("not the bakery with its nine posts") else . end
    | [.pickup[]? | "\(.day) \(.from)-\(.to)"] | join(", ") | if . == "" then "nothing" else . end' <<<"$data"
}
shows() { # ADDRESS PORT TEXT : what it got stays in $got
  got=$(shown "$1" "$2") || got="no profile"
  echo "a visitor without a login gets: $got"
  [ "$got" = "$3" ]
}

# The locked check of ../wish, in a real browser. It needs Node, and "npm ci && npx playwright install chromium" in ../wish. It
# saves pickup times itself, so it never runs in a machine that people use.
locked() { # PROJECT [PORT] : see locked.config.mjs
  echo "LAB_PASSWORD=$password" >"$T/secrets.env"
  (cd ../wish && PIXELFED_LAB=$T COPY_PORT=${2:-} npx playwright test bakery untouched -c ../vm/locked.config.mjs \
    --project "$1" --output "test-results/$1")
}
# Without the wish it has to say no, and only because of the wish.
locked_says_no() { # PROJECT
  if locked "$1" >"$T/no" 2>&1; then echo "it passed without the wish"; return 1; fi
  cat "$T/no"
  grep -q 'THE WISH IS MISSING' "$T/no" && grep -q '^ *1 passed' "$T/no"
}
