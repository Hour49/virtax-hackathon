#!/usr/bin/env bash
# Breaks one thing at a time and expects lab.sh, seed.php and pages.mjs to fail, because a broken run must never look like
# a result. Takes half a minute and starts no Pixelfed server. Needs what the README installs and "./lab.sh build old".
set -uo pipefail
cd "$(dirname "$0")" || exit
export MSYS_NO_PATHCONV=1
T=$(mktemp -d) DB=pixelfed-lab-test-$$
export T DB PIXELFED_LAB=$T
trap 'docker rm -f "$DB" >/dev/null 2>&1; rm -rf "$T"' EXIT

check() { # check <what happens> <expected status> <text in the output> <command...>
  local what=$1 status=$2 text=$3 out got
  shift 3
  out=$("$@" 2>&1)
  got=$?
  if [ "$got" -eq "$status" ] && [[ $out == *"$text"* ]]; then
    echo "ok     $what"
  else
    printf 'WRONG  %s: status %s, expected %s and "%s"\n%s\n' "$what" "$got" "$status" "$text" "       | ${out//$'\n'/$'\n'       | }"
  fi
}

sql() { command docker exec -i "$DB" sh -c 'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"'; }

# lab.sh with stand-ins for the programs it calls. The database is real, and a second lasts a millisecond.
# shellcheck disable=SC2329 # lab.sh calls them
lab() (
  docker() {
    case "$*" in
      *"stats "*) [ -z "$STATS" ] || printf '%s\n' "$STATS" ;;
      *" exec -T db "*) command docker exec -i "$DB" "${@:(-3)}" ;;
      *" exec -T app "*) (cd "$T" && "${@:(-3)}") ;;
      *" artisan migrate "*) [ -z "$CHANGES" ] || { sql <<<"$CHANGES" && echo ' DONE'; } ;;
      *" up -d"* | *" down "* | *" create" | *" stop app scheduler" | "run --rm -v "* | *" exec -T redis "*) ;;
      *) echo "test.sh: unexpected call: docker $*" >&2 && return 1 ;;
    esac
  }
  curl() { return "${CURL:-0}"; }
  date() { echo $(($(command date +%s%3N) * 1000)); }
  sleep() { :; }
  export -f docker curl date sleep sql
  bash lab.sh "$@"
)

test_measure() {
  local five=$'pixelfed-old-app-1 100MiB / 1GiB\npixelfed-old-db-1 1.5GiB / 2GiB\npixelfed-old-redis-1 9MiB / 1GiB
pixelfed-old-scheduler-1 70MiB / 1GiB\npixelfed-old-worker-1 71MiB / 1GiB'
  export STATS
  CURL=22 check 'start: the server never answers' 1 'gave no page' lab start old
  STATS=$five check 'memory: five containers' 0 'old idle all 1786 MiB' lab measure old 0
  STATS=${five%$'\n'*} check 'memory: the worker was killed' 1 '5 running containers' lab measure old 0
  STATS=${five/71MiB/--} check 'memory: a container without a figure' 1 '5 running containers' lab measure old 0
  STATS='' check 'memory: no container at all' 1 '5 running containers' lab measure old 0
}

test_update() {
  local table
  export CHANGES
  docker run -d --rm --name "$DB" --network none --memory 384m --tmpfs /var/lib/mysql -e MARIADB_DATABASE=lab -e MARIADB_USER=lab \
    -e MARIADB_PASSWORD=lab -e MARIADB_RANDOM_ROOT_PASSWORD=1 mariadb:11.8 >/dev/null
  for _ in {1..60}; do docker exec "$DB" healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 && break; sleep 0.5; done
  mkdir -p "$T"/storage/app/public/{m,avatars}
  echo loaf | tee "$T"/storage/app/public/{m,avatars}/loaf.jpg >/dev/null

  CHANGES='DO 0' check 'update: nothing is lost' 0 'all unchanged after it' update_people
  CHANGES='DELETE FROM avatars WHERE profile_id = 10' check 'update: an avatar row is gone' 1 $'> avatar\tbaker\tNULL' update_people
  for table in users profiles avatars statuses media; do
    CHANGES="UPDATE $table SET deleted_at = NOW()" check "update: all rows of $table are hidden" 1 '< ' update_people
  done
  CHANGES='' check 'update: the new release changes nothing' 1 'no database changes' update_people
  CHANGES='DO 0' check 'update: old has no posts' 1 'no posts' update_people 'DELETE FROM statuses'
  rm -r "$T/storage/app/public/m"
  CHANGES='DO 0' check "update: the pictures can't be read" 1 'No such file' update_people
}

# An update of two people, after $1 happened to them.
update_people() {
  { cat <<'SQL' && echo "${1-}"; } | sql && lab update old
CREATE OR REPLACE TABLE users (id INT, username TEXT, name TEXT, deleted_at DATETIME);
CREATE OR REPLACE TABLE profiles (id INT, user_id INT, username TEXT, bio TEXT, deleted_at DATETIME);
CREATE OR REPLACE TABLE avatars (profile_id INT, media_path TEXT, cdn_url TEXT, is_remote INT, remote_url TEXT, deleted_at DATETIME);
CREATE OR REPLACE TABLE followers (profile_id INT, following_id INT);
CREATE OR REPLACE TABLE statuses (id INT, profile_id INT, scope TEXT, caption TEXT, deleted_at DATETIME);
CREATE OR REPLACE TABLE media (id INT, status_id INT, caption TEXT, media_path TEXT, thumbnail_path TEXT, deleted_at DATETIME);
INSERT INTO users VALUES (1, 'baker', 'Baker', NULL), (2, 'guest', 'Guest', NULL);
INSERT INTO profiles VALUES (10, 1, 'baker', 'Bread', NULL), (20, 2, 'guest', 'Hello', NULL);
INSERT INTO avatars (profile_id, media_path) VALUES (10, 'public/avatars/loaf.jpg'), (20, 'public/avatars/default.jpg');
INSERT INTO followers VALUES (20, 10);
INSERT INTO statuses VALUES (100, 10, 'public', 'A loaf', NULL);
INSERT INTO media VALUES (1000, 100, 'Round', 'public/m/loaf.jpg', 'public/m/loaf.jpg', NULL);
SQL
}

# The seed in Pixelfed's own image, on an SQLite file that $1 prepares. Only what goes to stderr counts.
seed_alone() {
  docker run --rm -i --network none --memory 512m --env-file pixelfed.env -e DB_CONNECTION=sqlite -e DB_DATABASE=/tmp/lab.sqlite \
    -e CACHE_STORE=array -e APP_KEY="base64:$(openssl rand -base64 32)" --entrypoint sh pixelfed-lab:v0.15.2 \
    -c "{ $1; } </dev/null && exec php" <seed.php >/dev/null
}

test_seed() {
  local user='CREATE TABLE users (id INTEGER, deleted_at TEXT); INSERT INTO users (id) VALUES (1)'
  check 'seed: the server already has people' 1 'seed: this server already has people' \
    seed_alone "php -r '(new PDO(\"sqlite:/tmp/lab.sqlite\"))->exec(\"$user\");'"
  check 'seed: Pixelfed throws an error' 1 'seed: SQLSTATE' seed_alone 'touch /tmp/lab.sqlite'
}

test_pages() {
  local fine error excuse bare
  # Four sites with the same login. After it, their pages are fine, a 500, an excuse with status 200, or without photos.
  # shellcheck disable=SC2016 # the dollars belong to JavaScript
  read -r fine error excuse bare < <(node --input-type=module -e '
    import { createServer } from "node:http"
    const texts = { "/": "First batch of the day", "/morningcrust": "Morning Crust Bakery", "/pia.outdoors": "Pia Outdoors" }
    const login = `<form action="/"><label>Email <input name="email"></label><label>Password <input type="password"></label><button>Log in</button></form>`
    const image = `<img src="/photo.svg">`
    const sites = [(text) => [200, text + image], (text) => [500, text + image], () => [200, "Sorry" + image], (text) => [200, text]]
    const ports = sites.map((site) => new Promise((ready) => {
      const server = createServer(({ url }, response) => {
        const [status, body] = url in texts ? site(texts[url]) : [200, url.startsWith("/?") ? texts["/"] : login]
        const photo = url === "/photo.svg"
        response.writeHead(photo ? 200 : status, { "content-type": photo ? "image/svg+xml" : "text/html" })
        response.end(photo ? `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="300"/>` : body)
      }).listen(0, "127.0.0.1", () => ready(server.address().port))
    }))
    console.log(...await Promise.all(ports))
    setTimeout(process.exit, 120_000)')
  local server=$!
  export LAB_PASSWORD=lab
  check 'pages: all fine' 0 '3 pages: median' node pages.mjs "http://127.0.0.1:$fine" 3
  check 'pages: status 500' 1 'status 500' node pages.mjs "http://127.0.0.1:$error" 3
  check 'pages: an error page with status 200' 1 'First batch of the day' node pages.mjs "http://127.0.0.1:$excuse" 3
  check 'pages: no photo' 1 '0 photos' node pages.mjs "http://127.0.0.1:$bare" 3
  kill "$server"
}

for part in measure update seed pages; do "test_$part" >"$T/$part.txt" & done
wait
check 'lab.sh is executable in git' 0 100755 git ls-files -s lab.sh >"$T/mode.txt"
cat "$T"/{measure,update,seed,pages,mode}.txt
[ "$(cat "$T"/*.txt | grep -c '^ok ')" -eq 22 ] && echo "all 22 as expected"
