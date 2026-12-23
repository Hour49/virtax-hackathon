# 08. Pixelfed

**Job:** show that this works on a real app that we did not write.
**Code:** `guests/pixelfed`, a small adapter. **Needs:** 01, 04, 05. **Cutoff: 27 December 2026, 23:59 CET.**

## What is different from the class app

| | Class app | Pixelfed |
|---|---|---|
| Data | Through our data service | Its own MariaDB and Redis |
| Where they run | Database in its own VM | App, database and Redis **in one VM** |
| Live copy | A point of the database VM | A point of the whole VM |
| What we show | Everything | A wish and a real update |
| What we do not claim | | Protection between its users |

One VM is a deliberate choice: virtax captures one machine at a time, so one point then holds the whole system at one moment.

## The test

From v0.15.2 to v0.16.0-beta1: a real release of 17 December 2026 with 1,402 commits, 3,107 changed files and 65 added database changes.

1. Start v0.15.2 in one VM, with invented people and pictures.
2. Build one wish: **"Turn my profile into a shop window for my bakery, with pickup times."** Backup wish, if that one is too tangled: **"Stop my feed after 20 posts and tell me I'm done."**
3. Take a point, fork it, and run the real update in the fork.
4. Build the wish again on v0.16.0-beta1 and run its check.
5. Compare with plain `git merge`.

The new version already has its own portfolio and profile layouts. So we check first whether the update does part of the wish by itself. If it does, we say so.

## Decision on 27 December

| Result | What we do |
|---|---|
| The wish works on v0.15.2 and on the new version | It is in the demo |
| It works on v0.15.2 but does not survive | In the demo only as an honest failure, if it is instructive |
| No wish works | Class app only, and the README says so |

At most one person works on this before the cutoff. It never delays the class app.

## Publishing

- Our changes to Pixelfed are published under AGPL, with a link to the source in the running app.
- We say "Instagram-style" and use no real logos.
