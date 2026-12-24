#!/usr/bin/env bash
# Builds a wish into a Pixelfed release: ./build.sh v0.15.2 makes the image pixelfed-lab:v0.15.2-bakery from
# pixelfed-lab:v0.15.2 and v0.15.2/bakery.patch. See the README.md next to each patch.
set -euo pipefail
cd "$(dirname "$0")/../base"

LAB=${PIXELFED_LAB:-data} # the folder that lab.sh uses

die() { echo "build.sh: $*" >&2; exit 1; }

[ $# = 1 ] || die "usage: build.sh <release>, for example v0.15.2"
tag=$1 src=$LAB/pixelfed-$1 patch=$PWD/../wish/$1/bakery.patch
[ -f "$patch" ] || die "there is no wish for $tag"
docker image inspect "pixelfed-lab:$tag" >/dev/null 2>&1 && [ -d "$src" ] ||
  die "build the plain release first, with ../base/lab.sh build"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/src" "$work/image/files"

# A clean copy of the tag, always with Unix line endings, and our change on top. The copy is a repository of its own,
# because git apply silently skips files outside the folder of the repository it runs in.
git -C "$src" -c core.autocrlf=input archive "$tag" | tar -x -C "$work/src"
git -C "$work/src" init -q
git -C "$work/src" -c core.autocrlf=input apply "$patch"
changed=$(git -C "$work/src" apply --numstat "$patch" | cut -f3)
[ -n "$changed" ] || die "the patch changes nothing"

# v0.16 builds its browser files with Vite and doesn't ship them, v0.15 ships old ones and builds with Mix.
if [ -f "$work/src/vite.config.ts" ]; then
  node=node:26.15.1-slim script=build built=(public/build)
else
  node=node:22.24.0-bookworm-slim script=production built=(public/js public/css public/mix-manifest.json)
  rm -r "$work/src/public/js" "$work/src/public/css"
fi

# The browser files, with at most 4 GB of memory and half the processors.
tar -c -C "$work/src" --exclude=./.git . |
  MSYS_NO_PATHCONV=1 docker run -i --rm --init --memory 4g --memory-swap 4g \
    --cpuset-cpus "0-$((($(docker info -f '{{.NCPU}}') - 1) / 2))" "$node" sh -euc '
      mkdir /app
      cd /app
      tar -x --no-same-owner
      npm ci --no-audit --no-fund >&2
      npm run "$1" >&2
      shift
      tar -c "$@"' sh "$script" "${built[@]}" |
  tar -x -C "$work/src"

# The image is the plain one plus the files that changed.
printf '%s\n' "$changed" "${built[@]}" |
  tar -c -C "$work/src" -T - | tar -x -C "$work/image/files"
printf 'FROM pixelfed-lab:%s\nCOPY --chown=www-data:www-data files /var/www/html\n' "$tag" >"$work/image/Dockerfile"
tar -c -C "$work/image" . | docker build -t "pixelfed-lab:$tag-bakery" -
echo "build.sh: made pixelfed-lab:$tag-bakery in $SECONDS s"
