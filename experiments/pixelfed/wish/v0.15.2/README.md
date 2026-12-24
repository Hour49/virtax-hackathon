# The bakery wish on Pixelfed v0.15.2

`bakery.patch` changes [Pixelfed](https://github.com/pixelfed/pixelfed) and is under the same licence, AGPL-3.0-only. The full text is
in [AGPL-3.0.txt](../AGPL-3.0.txt).

The wish, in the user's words: **"Turn my profile into a shop window for my bakery, with pickup times."**

- The baker finds "Edit pickup times" on their own profile. The link opens a form with two times for every day. "Save" leads
  back to the profile, so the baker sees the new times the way customers do.
- Everyone who opens that profile sees the photos in a grid and a panel "Pickup" with the chosen days, with or without an
  account. A day without times is left out.
- No other profile says anything about pickup. There are no orders, payments or messages.

## Run it

Needs `pixelfed-lab:v0.15.2` from [../../base](../../base/README.md) (`lab.sh build old`).

```bash
../build.sh v0.15.2                 # patch, browser files, image: about 1 to 2 minutes
../../base/lab.sh setup bakery      # http://127.0.0.1:8093
../../base/lab.sh seed bakery
```

The tests are part of the patch. They need a Redis and a container of their own. **Don't run them in the server's
container:** there they would use its database and empty it.

```bash
docker run -d --rm --name pickup-redis redis:8-alpine
docker run --rm --network container:pickup-redis pixelfed-lab:v0.15.2-bakery \
  vendor/bin/pest tests/Feature/Settings/PickupTimesTest.php
docker stop pickup-redis
```

## Who is the baker?

The account named in `config/instance.php`, `morningcrust`. This version was made for one person, so it can know who that
is, and the baker has nothing to switch on. Nobody can become the baker: usernames are unique, stay taken after an account
is deleted, and only an admin can change them.

What we didn't take:

- **A switch in the settings** shows everyone something about pickup, and the baker has to find it first.
- **Words like "bakery" in a profile** also match people who write about one, and the panel would vanish when the baker
  changes their text.
- **A mark on the account** needs an admin.

## How it works

| Where | What |
|---|---|
| `Settings/PickupSettings.php`, `settings/pickup.blade.php`, `routes/web.php` | The form at `/settings/pickup`. It only ever saves to the account that is logged in, and answers 404 to everyone but the baker |
| `AccountTransformer.php` | Adds `pickup` to the baker's account in the API, and to no other. Both profile pages load that account |
| `ProfilePickup.vue` | The panel, used by the signed-in profile and the public one |
| `Profile.vue` (signed in) | A click in the app hands over the account as it was when the page was loaded, so an open feed would show old times. The bakery is loaded again |
| `ProfileFeed.vue` | The bakery is always a grid, also for visitors who chose another layout |

The times are in the `other` JSON of the baker's settings, so there is no database change. Pixelfed deletes them together
with the account.

## Good to know

- **On a server that already ran the plain release,** run `php artisan cache:clear` once. Accounts are cached for 12 hours,
  and until then the link is missing.
- **Building the browser files changes a little more than the wish.** The files that v0.15.2 ships are older than its own
  source. A build of the unchanged tag gives 69 of 81 files byte for byte. The others get axios 1.20.0 instead of 1.16.0,
  newer translations, and a fix for links in direct messages. The wish itself changes `profile.js`, the `profile.chunk`
  file and the two manifests.
- One window per day, and it can't go past midnight.
- The panel is in English in every language, and shows 24-hour times. The form follows the browser.
- If an admin renames the account, `pickup_username` has to change too.
