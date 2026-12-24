# What a plain `git merge` does with the bakery wish

**Would a careful person with only `git merge` have a working shop window afterwards? No: the photo grid would be there,
because the new release has its own, but no page would show the pickup times or the link to edit them, whichever side the
person chooses in the conflicts.**

We put [our patch](../v0.15.2/bakery.patch) on Pixelfed v0.15.2 as one commit and ran `git merge --no-commit v0.16.0-beta1`
with git's default settings (git 2.45.1, 24 December 2026). All of this comes from git and from reading the source. Nothing was
built, started or repaired. [output.txt](output.txt) is the raw output with the evidence. `./merge.sh <folder>` repeats it in
about 20 seconds, where the folder is a clone of https://github.com/pixelfed/pixelfed. It is left as it was.

Later we did build it, to run the check on it: `./image.sh <folder>` takes the new release's side in the six conflicts and makes
the image for the server `merged` in [../../base](../../base/README.md).

## The 12 files

Without the wish nothing would be in conflict, because v0.15.2 is an ancestor of the new release. With it, six files are in
conflict and six merge by themselves. Without our test file the result is the same, only the last row is missing.

| File | The merge | Is it still used in v0.16.0-beta1? |
|---|---|---|
| `resources/assets/components/Profile.vue` | conflict: deleted there | No. The new release has a new browser app: `resources/assets` went from 343 files to 0, `resources/js` from 0 to 784 |
| `resources/assets/components/partials/profile/ProfileSidebar.vue` | conflict: deleted there | No, the same |
| `resources/assets/components/partials/profile/ProfileFeed.vue` | conflict: deleted there | No, the same |
| `resources/assets/js/components/Profile.vue` | conflict: deleted there | No, the same |
| `app/Http/Controllers/SettingsController.php` | conflict in 2 places | No. 59 lines in `routes/` named it before, none does now |
| `routes/web.php` | conflict in 1 place: 65 old lines, 2 of them ours, against 1 new line | Yes |
| `ProfilePickup.vue` (new), the panel | by itself | **No.** Only two of the deleted files import it, and the build starts in `resources/js` |
| `settings/pickup.blade.php` (new), the form | by itself | **No.** Only `PickupSettings.php` shows it, and the page that it extends is deleted |
| `Settings/PickupSettings.php` (new), saving | by itself | **No.** Only `SettingsController` uses it |
| `AccountTransformer.php` | by itself | Yes, for every profile page (`routes/api.php:571`). **But nothing reads the times that it adds** |
| `config/instance.php` | by itself | Yes, by the transformer |
| `PickupTimesTest.php` (new) | by itself | Yes, with the other tests. We didn't run it |

No file was moved. Nothing in the new app is even 5 % like one of the four deleted files.

## What git doesn't say

- **The panel, the form and the saving are lost without a conflict.** Their files are in the merged tree, but nothing uses them.
- **The times still go out.** The server sends them to the browser with the baker's profile, and no part of the new app shows
  them.
- **An import disappears.** The merge removes `SettingsController` from the top of `routes/web.php`, outside the conflict. Our
  two routes, if kept, would point to a class that PHP can't find.
- **Our tests wouldn't notice a missing panel.** They check the form and the API. We only checked the page itself in a browser.

## What the new release has by itself

- **Photo grid: yes.** It is the default. The owner chooses the layout for everyone and can stop visitors from switching it.
- **A panel with days and times: no.** "Pickup" only occurs in the names of emoji, and weekdays only in the pages for admins.
  The closest thing is free text: the bio, and a statement and a CV on the portfolio page.
- **Editing by the owner:** the layout and these texts, yes. Times, no.

The quoted lines of Pixelfed are under its licence, AGPL-3.0-only.
