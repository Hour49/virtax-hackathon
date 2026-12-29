# 08. Pixelfed

**Job:** show that this works on a real app that we did not write.
**Code:** `experiments/pixelfed`, a small adapter. **Needs:** 01, 04, 05. **Cutoff: 27 December 2026, 23:59 CET.**

## What is different from the class app

| | Class app | Pixelfed |
|---|---|---|
| Data | Through our data service | Its own MariaDB and Redis |
| Where they run | Database in its own VM | App, database and Redis **in one VM** |
| Live copy | A point of the database VM | A point of the whole VM |
| What we show | Everything | A wish and a real update |
| What we do not claim | | Protection between its users |

One VM is a deliberate choice: virtax captures one machine at a time, so one point then holds the whole system at one moment.

It is shown at its own address and **not** through our router: the router drops the cookies an app sets, and Pixelfed needs them to log in. The router's browser protection therefore does not cover it either.

## The machine

- One image with the web server and PHP, MariaDB, Redis, one queue worker and the scheduler, started in that order by a small supervisor. MariaDB and not MySQL 9: a failing database change is [reported there](https://github.com/pixelfed/pixelfed/issues/7640).
- Start with 2 GiB of memory, then try 1 GiB. Others recommend 2 to 4 GB, and nobody has measured the least it needs. It counts in full against the server's limit ([01](01-fleet.md), "Room").
- The browser files are built **outside** the VM. The new version needs Node 24, and building needs much memory.
- No federation, no outside storage. Outgoing mail is recorded and not sent.
- The new version changes its database by itself when it starts. We turn that off in the test and run the changes as a step of our own.

## The test

From v0.15.2 to v0.16.0-beta1: a real release of 17 December 2026 with 1,402 commits, 3,107 changed files and 65 added database changes.

1. Start v0.15.2 in one VM, with invented people and pictures.
2. Build one wish: **"Turn my profile into a shop window for my bakery, with pickup times."** It means a photo grid with a panel for pickup days and times, which the owner can edit and visitors can see. No orders and no payments. The times are kept in the user's existing settings, so the wish needs no database change of its own.
3. Backup wish, if that one is too tangled: **"Stop my feed after 20 posts and tell me I'm done."** It means 20 visible posts per visit, counted again after a reload.
4. Let running jobs finish, take a point, fork it, and run the real update in the fork.
5. Try to carry the change over, and build the wish again on v0.16.0-beta1 when that fails. We expect it to fail: the profile and home pages were rewritten and are in other files. Then run its check, and check that saved pickup times and another person's profile are unchanged.
6. Compare with plain `git merge`.

The new version already has its own portfolio and profile layouts. So we check first whether the update does part of the wish by itself. If it does, we say so.

## Decision on 27 December

| Result | What we do |
|---|---|
| The wish works on v0.15.2 and on the new version | It is in the demo |
| It works on v0.15.2 but does not survive | In the demo only as an honest failure, if it is instructive |
| No wish works | Class app only, and the README says so |

**Comparing the four copies is weaker here than on the class app.** The update replaces the whole browser part and moves the profile page to another address, so the two rows can't be compared page by page. Instead, one check in a real browser runs on all four copies: it must fail on A and B, and pass on A+ and B+. Then we compare only the parts that the wish should not touch. The video says so.

If the update fails, we go back to the **whole** old VM. The old code on the new data is not an option: it does not know the new "local only" posts.

At most one person works on this before the cutoff. It never delays the class app.

## Publishing

- Our changes to Pixelfed are published under its licence, AGPL-3.0-only, and so is all of `experiments/pixelfed`.
- **The running app has no link to our source yet.** The licence asks for one as soon as other people use a changed Pixelfed over a network. So nobody else gets access to ours before it has the link.
- We say "Instagram-style" and use no logo of Instagram or Pixelfed as ours. Pixelfed's own logo is in our screenshots of it.
