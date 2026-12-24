#!/usr/bin/env bash
# Runs unmodified Pixelfed releases on 127.0.0.1, each with its own database, files and network. See README.md.
set -euo pipefail
cd "$(dirname "$0")"

LAB=${PIXELFED_LAB:-data}  # Pixelfed's source and the generated passwords. Never in git.
export MSYS_NO_PATHCONV=1  # Git Bash on Windows would rewrite paths that belong to the container.

die() { echo "lab.sh: $*" >&2; exit 1; }
now() { date +%s%3N; }

use() {
  export STACK=$1
  case $STACK in
    old) export TAG=v0.15.2 PORT=8091 ;;
    new) export TAG=v0.16.0-beta1 PORT=8092 ;;
    # old's data after the update. It needs old's address too, because Pixelfed caches full addresses of pictures.
    # So old and updated can't run at the same time.
    updated) export TAG=v0.16.0-beta1 PORT=8091 ;;
    # old's release with a wish built in. The image comes from ../wish/build.sh.
    bakery) export TAG=v0.15.2-bakery PORT=8093 ;;
    # new's release with the same wish built in again.
    rebuilt) export TAG=v0.16.0-beta1-bakery PORT=8094 ;;
    # bakery's data after the update to that version, at bakery's address.
    bakery-updated) export TAG=v0.16.0-beta1-bakery PORT=8093 ;;
    # new's release with what a plain git merge leaves of the wish. The image comes from ../wish/merge/image.sh.
    merged) export TAG=v0.16.0-beta1-merged PORT=8095 ;;
    *) die "unknown stack '$STACK', use old, new, updated, bakery, rebuilt, bakery-updated or merged" ;;
  esac
  [ -f "$LAB/secrets.env" ] || {
    mkdir -p "$LAB"
    printf 'APP_KEY=base64:%s\nDB_PASSWORD=%s\nLAB_PASSWORD=%s\n' \
      "$(openssl rand -base64 32)" "$(openssl rand -hex 16)" "$(openssl rand -hex 8)" >"$LAB/secrets.env"
  }
}

dc() { docker compose --progress quiet -p "pixelfed-$STACK" --env-file "$LAB/secrets.env" "$@"; }

# One command in a container of its own, before or beside the running app.
artisan() { dc run --rm -T -e AUTORUN_ENABLED=false app php artisan "$@"; }

build() {
  [[ $TAG != *-bakery ]] || die "$STACK is built with ../wish/build.sh ${TAG%-bakery}"
  local src=$LAB/pixelfed-$TAG
  [ -d "$src" ] || git clone -c advice.detachedHead=false --depth 1 --branch "$TAG" https://github.com/pixelfed/pixelfed "$src"
  # Compiling ffmpeg takes every processor it can get, so the build has its own container with limits.
  docker buildx inspect pixelfed-lab >/dev/null 2>&1 || docker buildx create --name pixelfed-lab --driver docker-container \
    --driver-opt "memory=4g,memory-swap=4g,cpu-shares=256,cpuset-cpus=0-$((($(docker info -f '{{.NCPU}}') - 1) / 2)),restart-policy=no"
  # From the tag and not from the folder: a Windows checkout has other line endings, and a folder can hold leftovers.
  git -C "$src" -c core.autocrlf=input archive "$TAG" |
    docker buildx build --builder pixelfed-lab --load --progress plain -t "pixelfed-lab:$TAG" -
  docker buildx stop pixelfed-lab
}

# Milliseconds from $1 until a visitor gets the page.
first_page() {
  until curl -sf -m 5 "http://127.0.0.1:$PORT/" >/dev/null; do
    [ $(($(now) - $1)) -lt 180000 ] || die "$STACK gave no page within 3 minutes, see: docker compose -p pixelfed-$STACK logs app"
    sleep 0.1
  done
  echo $(($(now) - $1))
}

start() {
  local from took
  from=$(now)
  dc up -d
  took=$(first_page "$from") # inside the echo its failure would be lost
  echo "$STACK ($TAG): first page after $took ms on http://127.0.0.1:$PORT"
}

# From empty volumes to a running server, in the order of Pixelfed's DOCKER_COMPOSE_SETUP.md.
setup() {
  dc up -d --wait db redis
  artisan migrate --force
  artisan instance:actor
  artisan import:cities
  artisan passport:keys
  artisan passport:client --personal --name=lab --provider=users
  start
}

seed() { dc exec -T app php <seed.php; }

stop() { dc down --remove-orphans; }       # keeps the data
destroy() { dc down -v --remove-orphans; } # deletes the data

# What people would miss, one line each: who they are, their avatar, whom they follow, their posts, and a checksum of every
# picture. Both releases hide rows with a deleted_at, so those count as lost.
facts() {
  dc exec -T db sh -c 'mariadb -NB -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"' <<'SQL'
SELECT 'person', u.username, u.name, p.bio FROM users u JOIN profiles p ON p.user_id = u.id
  WHERE u.deleted_at IS NULL AND p.deleted_at IS NULL ORDER BY u.id;
-- the columns that decide which picture people see: Profile::avatarUrl(), the same in both releases
SELECT 'avatar', p.username, a.media_path, a.cdn_url, a.is_remote, a.remote_url FROM profiles p
  LEFT JOIN avatars a ON a.profile_id = p.id AND a.deleted_at IS NULL ORDER BY p.username;
SELECT 'follow', a.username, b.username FROM followers f JOIN profiles a ON a.id = f.profile_id
  JOIN profiles b ON b.id = f.following_id ORDER BY a.username, b.username;
SELECT 'post', p.username, s.id, s.scope, s.caption, m.caption, m.media_path, m.thumbnail_path FROM statuses s
  JOIN profiles p ON p.id = s.profile_id JOIN media m ON m.status_id = s.id
  WHERE s.deleted_at IS NULL AND m.deleted_at IS NULL ORDER BY s.id, m.id;
SQL
  dc exec -T app sh -c 'cd storage/app/public && find m avatars -type f ! -name .gitignore -exec sha256sum {} +' |
    sort -k 2 | sed 's/^/file /' # out here, because a pipe inside the container loses a failure
}

lap() { # Prints how long the step took that ends here.
  local t
  t=$(now)
  printf 'update: %-34s %6d ms\n' "$1" $((t - LAP))
  LAP=$t
}

# The plain update, tried on a copy. old's database, Redis and files go to the server "updated", the new release changes
# that database, and then it starts. old's own data stays as it was, and old is stopped at the end. "bakery" is updated in
# the same way, to "bakery-updated".
update() {
  local source=$STACK copy
  case $source in
    old) copy=updated ;;
    bakery) copy=bakery-updated ;;
    *) die "the update starts from old or bakery" ;;
  esac
  (use "$copy" && destroy && dc create)
  start
  facts >"$LAB/facts-before.txt"
  grep -q '^post' "$LAB/facts-before.txt" || die "$source has no posts that could get lost, run: ./lab.sh seed $source"

  local from volume jobs changes
  LAP=$(now) from=$LAP
  dc stop app scheduler # from here on nobody can save
  while jobs=$(dc exec -T redis redis-cli --scan --pattern '*queues:*') || die "$source's Redis doesn't answer"
    grep -qvE '^$|:(notify|delayed)$' <<<"$jobs"; do
    [ $(($(now) - from)) -lt 60000 ] || die "$source still has jobs after a minute"
    sleep 0.2
  done
  stop
  lap "$source finished its jobs and stopped"
  for volume in db redis storage; do
    docker run --rm -v "pixelfed-${source}_$volume:/from:ro" -v "pixelfed-${copy}_$volume:/to" redis:8-alpine cp -a /from/. /to/
  done
  lap "database, Redis and files copied"
  use "$copy"
  dc up -d --wait db redis
  lap "database started"
  artisan migrate --force >"$LAB/update-changes.txt" || die "database changes failed, see $LAB/update-changes.txt"
  changes=$(grep -c ' DONE$' "$LAB/update-changes.txt") || die "the update made no database changes, see $LAB/update-changes.txt"
  lap "$changes database changes"
  dc up -d
  first_page "$LAP" >/dev/null
  lap "new release started"
  echo "update: no server answered for $((LAP - from)) ms"

  facts >"$LAB/facts-after.txt"
  cut -f1 "$LAB/facts-before.txt" | cut -d' ' -f1 | sort | uniq -c | tr -s ' \n' ' '
  diff "$LAB/facts-before.txt" "$LAB/facts-after.txt" && echo "before the update, and all unchanged after it"
}

# One line per container. docker stats leaves out file cache that can be dropped. All five or nothing: without the one that
# died, the sum would look better than it is.
memory() {
  dc stats --no-stream --format '{{.Name}} {{.MemUsage}}' | sort | sed "s/^pixelfed-$STACK-//; s/-1 / /; s| / .*||" |
    awk -v at="$1" '$2 ~ /^[0-9.]+[MG]iB$/ { v = $2; if (v ~ /GiB/) v *= 1024; n++; sum += v
        lines = lines sprintf("%s %s %s %.0f MiB\n", ENVIRON["STACK"], at, $1, v) }
      END { if (n != 5) exit 1; printf "%s%s %s all %.0f MiB\n", lines, ENVIRON["STACK"], at, sum }' ||
    die "$STACK doesn't have 5 running containers, see: docker compose -p pixelfed-$STACK ps -a"
}

# One run: a cold start with the data in place, memory when idle, and memory after 50 pages (or $1) in a real browser.
measure() {
  local pages=${1:-50}
  stop
  start
  sleep 15 # it no longer changes after that
  memory idle
  [ "$pages" -gt 0 ] || return 0
  LAB_PASSWORD=$(sed -n 's/^LAB_PASSWORD=//p' "$LAB/secrets.env") node pages.mjs "http://127.0.0.1:$PORT" "$pages"
  memory "after-$pages-pages"
}

[ $# -ge 2 ] || die "usage: lab.sh <command> <old|new|updated|bakery|rebuilt|bakery-updated|merged>"
command=$1
use "$2"
shift 2
case $command in
  build | setup | seed | start | stop | destroy | facts | update | measure) "$command" "$@" ;;
  *) die "unknown command '$command'" ;;
esac; exit # on one line, so that editing this file can't disturb a run that is still going
