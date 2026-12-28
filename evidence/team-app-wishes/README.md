# Three wishes on an app that isn't the school, with the real AI

**28 December 2026. All three wishes on [Tidewater](../../guests/team-app/README.md) came out, each at the first try:** the AI wrote a check from the words, then the code without seeing that check, and the code passed it twice.

| Wish | Who | AI, seconds | List price | What the check doesn't notice |
|---|---|---|---|---|
| [busy-people](run/busy-people): open and late tasks of each person | an admin | not kept + 8 | $0.73 | nothing |
| [paste-a-list](run/paste-a-list): a pasted list becomes tasks | a member | 22 + 25 | $0.74 | the block with the looks |
| [waiting-for](run/waiting-for): tick what I wait for, and a page with it | a guest | 29 + 21 | $0.75 | the block with the looks |

Six questions of about 78,000 tokens, $2.23 at list price together. It ran on a subscription, so nobody paid that. Three wishes are few: this shows that it works on another app, and not how often.

## What is real here, and what isn't

- **Real:** the AI (`claude-opus-5-6` through `claude -p` 2.1.358), the wish builder, the check runner, the access check, the data address with the rules of the package's contract, and the PHP of the app in one container.
- **Fakes:** the machines, forks and points of virtax, the database, the ledger and the clock. Nobody said "yes" to a version here, and it says nothing about virtax or Postgres.
- **The words are ours,** and so is the app. We chose them so that the three differ: one counts over shared data, one saves shared rows, one keeps small records. We also wrote a check and a change by hand for each, before the AI was asked. It never saw them.

## What we looked at besides

- The app's own three checks of release 1 pass on each of the three versions.
- For `busy-people`, our check by hand uses no new names, so it can be played on the AI's code: passed. The AI's check on our code: passed too. For the other two the names differ, so this isn't possible.
- Pictures before and after, from the AI's code: [pictures](pictures). The data are invented. Those of `waiting-for` show Hugo. The wish is of Ravi, who is a guest too.

## What went wrong

- **The first run stopped** after its first answer with "No route to host" to the app's container. The Docker of our test computer had been stopped by mistake at that moment, by a script of ours. The answer was stored, so the second run used it and asked only for the code: its result shows 0 seconds and no cost for the check. The ledger has the real cost, but the seconds of that answer were not kept.
- **`paste-a-list` takes up to 200 lines, but one person can add only 50 tasks in 24 hours.** The data service refuses the 51st, and the page then shows an error and the lines that are left. The AI couldn't know the limit, because we had told it nowhere. Now `about.md` says it, and the AI was not asked again. So these answers are to the text before that sentence, and before the one that forbids `@view-transition`.

## The same code on release 2

`on-release-2` has the checks of the owner and of each wish, played on [release 2](../../guests/team-app-v2/README.md) with this code in it, on 28 December 2026 with the app's stand-in. `waiting-for` still works, and the other two don't. The paths in these files are shortened, and nothing else is changed.

## The two that broke, built again by the real AI

An update asks the AI to build a wish again when its old code doesn't work on the new release. On 28 December 2026 we asked that question for the two, once each. The AI gets the files, the contract and the test data of release 2, the words of the wish, the old code, and which step of the check failed. It doesn't get the check, and not what the page showed. The answers are in [`again`](again).

| Wish | Seconds | List price | What is different from the first code | On release 2 |
|---|---|---|---|---|
| `busy-people` | 5 | $0.32 | `assignee` is `owner` | the owner's four checks and its own passed |
| `paste-a-list` | 17 | $0.35 | the same, and it takes at most 20 lines, no longer 200 | the owner's four checks and its own passed |

- **The new limit was not in the wish.** The AI took it from `about.md`: after the first run we had written there that a form that saves many rows takes at most 20. So the person gets a version that can do less than before, and its own check doesn't notice, because it pastes a short list.
- **Tried on the stand-in only.** No update of this app has run yet.
- **The question had release 2 from just before a repair:** the page transitions were still in `app.css`, and `about.md` didn't forbid them yet. We didn't ask again. The checks in the table ran on the repaired release.

## Do it again

    apps/control/tests/package-wish.sh stage           # without the AI, with our changes by hand
    apps/control/tests/package-wish.sh ai FOLDER WISH  # one real attempt
    apps/control/tests/package-wish.sh again FOLDER WISH FAILURE.json  # one question for release 2

`run/spent.jsonl` is the ledger of the six questions, and `again/spent.jsonl` the one of the two. On dev1 (16 cores, Debian), in Docker.
