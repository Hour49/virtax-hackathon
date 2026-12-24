#!/usr/bin/env bash
# Makes the image pixelfed-lab:v0.16.0-beta1-merged for the server "merged": ./image.sh <checkout of Pixelfed>, the one that
# merge.sh needs. Git stops at six conflicts, so somebody has to choose. This takes the new release's side in all six. Left
# of the wish are the files that git merged by itself. They go on top of the plain image, whose browser files still fit,
# because nothing in resources/js is changed.
set -euo pipefail

from=v0.15.2 to=v0.16.0-beta1
patch=$(cd "$(dirname "$0")/../$from" && pwd)/bakery.patch
[ $# = 1 ] || { echo "usage: image.sh <checkout of Pixelfed>" >&2; exit 1; }

# As in merge.sh: git's own defaults, whatever this computer or its user has set. But always Unix line endings, also on Windows.
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.autocrlf GIT_CONFIG_VALUE_0=input
export GIT_AUTHOR_NAME=wish GIT_AUTHOR_EMAIL=wish@example.test GIT_COMMITTER_NAME=wish GIT_COMMITTER_EMAIL=wish@example.test

work=$(mktemp -d)
trap 'git -C "$1" worktree remove --force "$work/tree"; rmdir "$work"' EXIT
git -C "$1" worktree add -q --detach "$work/tree" "$from"
merged() { git -C "$work/tree" "$@"; }
merged apply --index "$patch"
merged commit -qm 'The bakery wish'
merged merge --no-commit "$to" || true
conflicts=$(merged diff --name-only --diff-filter=U)
while read -r file; do
  merged checkout -q "$to" -- "$file" 2>/dev/null || merged rm -qf "$file" # not in the new release
done <<<"$conflicts"

[ -z "$(merged diff "$to" --name-only -- resources/js)" ] || { echo "image.sh: the browser app changed too" >&2; exit 1; }
left=$(merged diff "$to" --name-only -- . ':!tests') # Pixelfed's .dockerignore leaves its tests out
printf '\n%s conflicts, the new release wins. Left of the wish, without its tests:\n%s\n' "$(wc -l <<<"$conflicts")" "$left"
{
  echo "FROM pixelfed-lab:$to"
  while read -r file; do echo "COPY --chown=www-data:www-data $file /var/www/html/$file"; done <<<"$left"
} | docker build -q -t "pixelfed-lab:$to-merged" -f - "$work/tree"
