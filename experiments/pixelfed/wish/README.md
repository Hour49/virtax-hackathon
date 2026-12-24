# Can a change made for one user survive a big update of the app?

**Yes, in the one case that we tried:** an AI had added pickup times to a bakery's page in the photo app Pixelfed, and after the
app's next big update the page still showed the times that the bakery had saved. The new release would have dropped them, and so
did a plain `git merge`, but an AI built them again from the user's words and the old change.

The user's words were: "Turn my profile into a shop window for my bakery, with pickup times." What that means, and a check of it
in a real browser, were written down before any code: [CHECK.md](CHECK.md).

| Pixelfed | The wish | Everything else works as before | Three runs |
|---|---|---|---|
| v0.15.2, unmodified | Missing | Yes | [old](results/old.txt) |
| v0.15.2 with the wish | **Works**, on the second try | Yes | [bakery](results/bakery.txt) |
| v0.16.0-beta1, unmodified | Missing | Yes | [new](results/new.txt) |
| v0.16.0-beta1 after a plain `git merge` of the wish | Missing | Yes | [merged](results/merged.txt) |
| v0.16.0-beta1 with the wish built again | **Works**, on the first try | Yes | [rebuilt](results/rebuilt.txt) |
| **The server from row 2, with its data, updated to row 5** | **Works** | Yes | [bakery-updated](results/bakery-updated.txt) |

The three runs of a row all gave the same result. For the versions with the wish they repeat code that had already passed, so they
are not more tries. `./results.sh <server>...` runs them again, on the servers of [../base](../base/README.md).

## The real update

1. On v0.15.2, the baker saved a week in the browser: Wednesday 06:30 to 13:00, Friday 15:30 to 18:30, Saturday 07:30 to 12:00.
2. The server stopped. Its database, Redis and pictures were copied, and the copy got Pixelfed's own 65 database changes and
   the new release with the wish.
3. The baker, a visitor and someone without an account saw exactly that week. All 4 people with their avatars, 3 follows, 14
   posts and 32 picture files were unchanged. Another user's profile was the same, pixel for pixel, as after the same update
   without the wish.

| v0.15.2 with the wish | v0.16.0-beta1, unmodified | The updated server |
|---|---|---|
| ![The bakery's profile, with a panel "Pickup" and three days](pictures/old-version.jpg) | ![The same profile in the new design, without pickup times](pictures/plain-new-release.jpg) | ![The new design, with a panel "Pickup" and the same three days](pictures/updated.jpg) |

All people and photos are invented.

## What you should know

- **Three tries were allowed per release.** v0.15.2 took two. [The first version](instructions/bakery-2.md) showed the form again
  after "Save", and the check expects the times as text on the page at that moment, which is stricter than what CHECK.md says.
  The fix was one line. The new release took one try.
- **A plain `git merge` is not enough.** It stops at six conflicts. Three more parts, the panel, the form and the saving, are lost
  without one: their files are still there, but nothing uses them. For the table, the new release wins every conflict. More in
  [merge](merge/README.md).
- **AI agents did all of it, but not our product yet:** coding agents on a subscription, Claude Opus 5.6 at its highest effort in
  Claude Code. One agent wrote the meaning and the check. A second one built the wish and a third one built it again. Neither saw
  the check before its code was final: after the failed try, the second one only heard which step failed and what the page
  showed. [Their instructions](instructions).
- **One thing slipped through.** Before the third agent wrote any code, its shell showed it the title of a commit that it was not
  meant to see: "Merge the bakery wish into v0.16.0-beta1 with plain git".
- **The third agent had the old change to look at,** next to the user's words. Our product would give the AI the same.
- **It is one wish, one app and one update,** in containers on one PC, and then in forks on virtax. There too the saved times were
  gone after the plain update, and still there after the one with the wish: [../vm](../vm/README.md).
- **Don't send the patches to Pixelfed.** The project does not accept contributions written by AI. We use them only in our own
  copy, under Pixelfed's licence, AGPL-3.0-only, like everything in [experiments/pixelfed](../LICENSE). Its full text is in [AGPL-3.0.txt](AGPL-3.0.txt), the `LICENSE` file of
  [v0.16.0-beta1](https://github.com/pixelfed/pixelfed/blob/v0.16.0-beta1/LICENSE).
