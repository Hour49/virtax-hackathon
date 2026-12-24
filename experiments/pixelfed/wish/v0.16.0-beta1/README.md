# The bakery wish on Pixelfed v0.16.0-beta1

`bakery.patch` changes [Pixelfed](https://github.com/pixelfed/pixelfed) and is under the same licence, AGPL-3.0-only. The full text is
in [AGPL-3.0.txt](../AGPL-3.0.txt).

The wish, in the user's words: **"Turn my profile into a shop window for my bakery, with pickup times."**

It is the wish from [v0.15.2](../v0.15.2/README.md), built again because v0.16 has a new browser app. For the baker and
their customers it works the same. Times saved on v0.15.2 show without any step, which we tried with a real update of the
same data.

## Run it

Needs `pixelfed-lab:v0.16.0-beta1` from [../../base](../../base/README.md) (`lab.sh build new`).

```bash
../build.sh v0.16.0-beta1           # patch, type check, browser files, image: 1 to 1.5 minutes
../../base/lab.sh setup rebuilt     # http://127.0.0.1:8094
../../base/lab.sh seed rebuilt
```

The tests are part of the patch. Those in PHP need a Redis, keys for the API and a container of their own. **Don't run
them in the server's container:** there they would use its database and empty it.

```bash
docker run -d --rm --name pickup-redis redis:8-alpine
docker run --rm --network container:pickup-redis pixelfed-lab:v0.16.0-beta1-bakery sh -c \
  'APP_ENV=testing php artisan passport:keys -q && vendor/bin/pest tests/Feature/Settings/PickupTimesTest.php'
docker stop pickup-redis
```

Those for the browser app are in `resources/js/__tests__/pickup.test.ts`. They run with `npm ci && npm test` in
Pixelfed's source with the patch, on Node 24 or later.

## How it works

| Where | What |
|---|---|
| `Settings/PickupController.php`, `routes/api.php` | `PUT /api/v1.2/settings/pickup` saves the week. It only ever saves to the account that is logged in, and answers 404 to everyone but the baker |
| `Api/V1Dot2/ProfileController.php` | Adds `pickup` to the baker's profile page in the API, and to no other. It is read from the database each time |
| `ProfilePickup.vue`, `profile/show.vue` | The panel, above the photos in every header layout, with or without an account |
| `settings/pickup.vue`, `router/index.ts` | The form at `/settings/pickup`. "Save" leads back to the profile |
| `WebUiController.php`, `routes/web.php` | The address of the form answers 404 to everyone but the baker |
| `useAccount.ts` | The app keeps a profile for a minute. The bakery is read again each time it is opened, so an open app doesn't show old times |

## What came from the old change

- **Kept:** the baker is the account named in `config/instance.php`, for the reasons in the old README. The times stay in
  the `other` JSON of the baker's settings, in the same format. The rules for times and most of the tests are the same.
- **Built again:** the panel, and the form, which was a page from the server and is now part of the browser app.
- **No longer needed:** v0.16 shows photos in a grid by default, and the owner chooses the layout. A visitor can only
  switch to "Feed" and back. One gap was left: who picked "Feed" on another profile took it along to the bakery. Now the
  bakery opens as a grid. The times also no longer travel with every copy of the account, so no cache has to be cleared.

## Good to know

- **Don't send this patch to Pixelfed.** Its README says that contributions written by AI are not accepted.
- The baker can choose another layout for the photos under "Profile layout". That is theirs to decide.
- One window per day, and it can't go past midnight.
- The panel and the form are in English, like the rest of the new browser app. The panel shows 24-hour times, the form
  follows the browser.
