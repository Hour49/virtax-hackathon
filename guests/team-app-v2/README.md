# Tidewater, release 2

What the owner of [Tidewater](../team-app/README.md) changes for everybody. It is there so that an update of the second app means something.

**State, 28 December 2026.** The app runs with its stand-in, and its tests pass. **An update to it has passed on Wishtree in containers, and not on virtax** ([the runs](../../evidence/team-app-update/README.md)). How a package gets its second contract is in [spec 10](../../docs/specs/10-contract-format.md), "The next contract".

## What changes

- **A new page, "This week":** Monday to Sunday, with what is planned and what is due on each day in my teams, and who owns each task. Links go to the week before and the week after.
- **A field has another name:** `assignee` of a task is `owner` now, in the table, in the list and in both saves. `package/contract.json` says it with `"was": "assignee"`. People see the same words as before: "Who does it".

## What it does to three wishes

The code that the AI wrote for three wishes on release 1 ([`evidence/team-app-wishes`](../../evidence/team-app-wishes/README.md)) fits into the files of release 2 without a conflict. That says nothing about whether it still works. We put each one in and played the checks, on 28 December 2026, with the stand-in and PHP's own server. **The owner's checks had other texts then:** later that day they got texts of their own, because both releases had added a task with the same name. We didn't play this table again.

| Wish | The owner's four checks | The wish's own check |
|---|---|---|
| `waiting-for` | passed | passed |
| `busy-people` | 1 of 4 failed: the page People is an error | failed |
| `paste-a-list` | passed | **failed:** the page looks right, and no task is saved |

So an update can carry the first one over, and has to have the other two built again. For the third one, only its own check notices it: the owner's four pass. We chose the field with that in mind.

**The update did that,** in the two runs that passed, in containers ([runs 6 and 7](../../evidence/team-app-update/README.md), with the checks as they are now). The five runs before them were red.

| Wish | With the stored answers of the AI | When the AI gives no answer for the rebuilding |
|---|---|---|
| `waiting-for` | Came along, after the owner's yes | The same |
| `busy-people` | Built again, at the second try | Its person got the main app. The old version works, but it counted as unsafe: the wish's check wants exact numbers |
| `paste-a-list` | Built again, at the second try, after the owner's yes. It takes 20 lines at a time now, and not 200 | Its person stayed on the old version, on the new tables |

A test program gave the owner's yes. An agent had chosen the answers before, from the pages of an earlier run.

The raw output of the first table is in [`on-release-2`](../../evidence/team-app-wishes/on-release-2). It is from a second time with the same result, by the reviewer of this change, with the stand-in and the app in containers.

## What is where

The app, and what differs in the package: the contract, the names, the text for the AI and the owner's checks. `package/releases/release-2.facts.json` is new: a day of each of the 60 people, for the comparison of an update, written by `make_facts.py`. The data are those of release 1, because an update keeps them. Only the field has its new name in them. The stand-in and the tests are those of release 1 too:

```sh
guests/team-app-v2/test           # the tests, in containers
guests/team-app-v2/test --serve   # to click through it: choose a person on /__dev
```
