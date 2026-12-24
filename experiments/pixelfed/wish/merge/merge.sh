#!/usr/bin/env bash
# What a plain `git merge` of the next Pixelfed release does with the bakery wish: ./merge.sh <checkout of Pixelfed>
# The checkout needs both releases with their history, as `git clone https://github.com/pixelfed/pixelfed` makes it. It
# stays as it is, everything happens in temporary worktrees. output.txt is what this script printed. See README.md.
set -euo pipefail

from=v0.15.2 to=v0.16.0-beta1
patch=$(cd "$(dirname "$0")/../$from" && pwd)/bakery.patch

die() { echo "merge.sh: $*" >&2; exit 1; }

[ $# = 1 ] || die "usage: merge.sh <checkout of Pixelfed>"
repo=$1
git -C "$repo" merge-base --is-ancestor "$from" "$to" || die "$repo needs $from and $to with their history"

# Git's own defaults, whatever this computer or its user has set, and the same commit in every run.
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export GIT_AUTHOR_NAME=wish GIT_AUTHOR_EMAIL=wish@example.test GIT_AUTHOR_DATE=2026-12-24T00:00:00Z
export GIT_COMMITTER_NAME=wish GIT_COMMITTER_EMAIL=wish@example.test GIT_COMMITTER_DATE=2026-12-24T00:00:00Z

work=$(mktemp -d)
trap 'for tree in "$work"/*/; do [ ! -d "$tree" ] || git -C "$repo" worktree remove --force "$tree"; done; rm -rf "$work"' EXIT

# Commits the wish on top of the old release, merges the new one, and says what became of each file of the wish.
try() { # <name of the worktree> [<options for git apply>]
  local tree=$work/$1 file stages what
  shift
  git -C "$repo" worktree add -q --detach "$tree" "$from"
  git -C "$tree" apply --index "$@" "$patch"
  git -C "$tree" commit -q -m 'The bakery wish'
  echo "\$ git merge --no-commit $to"
  git -C "$tree" merge --no-commit "$to" 2>&1 || echo "(exit code $?)"
  echo
  git -C "$tree" apply --numstat "$@" "$patch" | cut -f3 | while read -r file; do
    stages=$(git -C "$tree" ls-files -u -- "$file" | awk '{ printf "%s", $3 }')
    case $stages in
      '') what="merged by itself" ;;
      12) what="CONFLICT: deleted in $to" ;;
      123) what="CONFLICT, lines of ours against theirs: $(awk '/^<<<<<<< / { a = NR } /^=======$/ { b = NR }
        /^>>>>>>> / { printf "%s%d against %d", (n++ ? ", " : ""), b - a - 1, NR - b - 1 }' "$tree/$file")" ;;
      *) what="CONFLICT of another kind, index stages $stages" ;;
    esac
    git -C "$repo" cat-file -e "$from:$file" 2>/dev/null || what="$what (new file)"
    [ -e "$tree/$file" ] || what="gone from this place"
    printf '%-64s %s\n' "$file" "$what"
  done
  echo
}

# Runs a git command in the merged tree and shows it with its answer. Exit code 1 means that git grep found nothing. Any
# other failure stops the script, because "(nothing)" is our proof that a file is no longer used.
show() {
  local answer
  printf '$ git'; printf ' %q' "$@"; echo
  answer=$(git -C "$work/whole" "$@") || [ $? = 1 ] || die "this git command failed"
  printf '%s\n\n' "${answer:-(nothing)}"
}

git --version
echo
echo "=== 1. The whole patch"
try whole
echo "=== 2. The patch without its tests"
try without-tests '--exclude=tests/*'

echo "=== 3. The four files that $to deleted: gone, or only moved?"
gone=(resources/assets/components/Profile.vue resources/assets/components/partials/profile/Profile{Feed,Sidebar}.vue
  resources/assets/js/components/Profile.vue)
for dir in resources/assets resources/js; do
  echo "$dir: $(git -C "$repo" ls-tree -r --name-only "$from" $dir/ | wc -l) files in $from, $(git -C "$repo" ls-tree -r --name-only "$to" $dir/ | wc -l) in $to"
done
show log --diff-filter=D --format='%h %cs %s' "$from..$to" -- "${gone[@]}"
echo "--- Files in resources/js that are at least 5 % like one of the four:"
show diff -M05 --diff-filter=R --name-status "$from" "$to" -- "${gone[@]}" resources/js

echo "=== 4. Who still leads to the files that merged by themselves?"
echo "--- PickupSettings.php: only SettingsController, in the conflict. No route of $to leads to that class."
show grep -nw PickupSettings -- app
show grep -cw SettingsController "$from" -- routes
show grep -nw SettingsController "$to" -- routes
echo "--- routes/web.php: the merge took the import of SettingsController away, without a conflict."
show grep -nF 'App\Http\Controllers\SettingsController;' "$from" -- routes/web.php
show grep -nF 'App\Http\Controllers\SettingsController;' -- routes/web.php
echo "--- pickup.blade.php: only PickupSettings shows it, and the page it extends is gone."
show grep -nE "settings\.(pickup'|template)" -- app resources/views
show ls-tree -r --name-only "$to" resources/views/settings/
echo "--- ProfilePickup.vue: only two files that $to deleted import it. The build starts in resources/js."
show grep -nE 'import ProfilePickup' -- .
show ls-tree -r --name-only "$to" resources/assets/
show grep -nE "'resources/.*(js|ts)'" "$to" -- vite.config.ts
show grep -nE 'resources/assets|ProfileSidebar|ProfileFeed' "$to" -- resources vite.config.ts tsconfig.json package.json
echo "--- AccountTransformer.php and config/instance.php: still used for every profile page ..."
show grep -nF "'@{username}'" "$to" -- routes/web.php
show grep -nF 'pages/profile/show.vue' "$to" -- resources/js/router
show grep -nF '/api/v1.2/profiles/${encodeURIComponent(acct)}`' "$to" -- resources/js/api
show grep -nF "'profiles/{acct}'" "$to" -- routes/api.php
show grep -nF 'AccountService::get($profile->id, true)' "$to" -- app/Http/Controllers/Api/V1Dot2/ProfileController.php
show grep -nF 'new AccountTransformer' "$to" -- app/Services/AccountService.php
echo "--- ... but nothing in $to reads or shows the times (names of emoji left out)."
show grep -ni pickup "$to" -- app resources ':!resources/js/assets/emoji'

echo "=== 5. What does $to have of the wish by itself?"
echo "--- A photo grid: yes, by default. The owner chooses the layout and can stop visitors from switching it."
show grep -nE "^        '(posts|columns|switch)' => ('grid'|3|true)," "$to" -- app/Services/ProfileDisplayService.php
show grep -nF 'Let visitors switch views' "$to" -- resources/js/pages/settings
echo "--- Days and times: no. Weekdays only occur in the pages for admins."
show grep -niE '(opening|business|store|working)[ _-]?(hours|times?)|monday|tuesday|weekday' "$to" -- \
  app config database/migrations routes resources ':!resources/js/assets/emoji'
echo "--- What the owner can write: free text, on the profile and on the portfolio page."
show grep -nE 'label="Bio"' "$to" -- resources/js/pages/settings/profile-edit.vue
show grep -nE "'(tagline|statement|cv)' => self::(text|longText)" "$to" -- app/Services/PortfolioService.php
