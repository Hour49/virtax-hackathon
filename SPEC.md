# Apps that become yours

Spec v1.1, 2026-12-23. Working title. For the virtax hackathon, due 2 January 2027, 23:59 CET.

**Not everything here is settled.** Lines marked (P1) to (P7) may change: see [Open proposals](#open-proposals-not-decided). Until a proposal is accepted, the text as written stands.

**In one line:** one app, as many versions as people need, and every version still gets the updates.

## Why

Everyone gets the same app, but people need different things. A dyslexic pupil needs text that is easier to read. A parent needs Romanian. A bakery and a garage use the same booking app in different ways. Today they wait for a feature, pay for custom work, or leave.

AI can now write these changes. What is missing is a safe place to run them and a way to keep them working when the app is updated.

## Business goals

- **Customer:** the company that owns the app. Its users make the wishes.
- **What the company gets:** fewer lost customers, less custom work, and a clear view of what users want.
- **How it could earn money:** a monthly fee per active version. Users who change nothing add no VM cost. (P7)

## How it works

1. A user says what they want, in plain words. We call this a **wish**.
2. An AI agent makes the change in a test copy of the running app.
3. The user tries it and says yes or no.
4. We save the user's words, the code change, and an automatic check that proves the wish works. (P3)
5. A **router** now sends that user to their version. Everyone else stays on the main app.
6. If many users want the same thing, they share one version, and the owner gets a pull request. (P1)

**When the app is updated:** we make a new test copy and apply each wish to it. If the old code no longer fits, the AI builds the wish again from the user's words. If every check passes, the user is switched over. If not, they stay on their working version and the owner is told. (P4)

## Small apps and big apps

It is the same system. The only difference is which pages a version serves. (P2)

| | Small app (school, bakery) | Big app (millions of users) |
|---|---|---|
| A version serves | The whole app | Only the pages that were changed |
| Everything else | Shared data service | Main app, on its normal servers |
| Work for the owner | Give us the container image and data rules | Also send page requests through our router |
| Who shares a VM | People with the same wishes | People with the same wishes |

There is never a VM per user. There is a VM per **different version**, with more copies if it gets busy. (P1)

## How we use virtax

| Need | virtax feature |
|---|---|
| Start a version from the warm, running app | **Point** (snapshot of memory and disks) |
| Keep many versions cheaply | **Forks** share memory and store only what differs |
| Test a wish or update safely | Fork the running version, test it, then switch or delete it |
| Rarely used versions cost little | **Hibernate**, then wake on the next visit |
| Keep AI-written code contained | One **VM and private network** per version, with outgoing traffic blocked |
| Protect shared data | A **host service** that sees which VM is calling |

The host service knows the VM, not the person. When people share a version, the router adds a signed, short-lived pass for the current user. The data service checks both.

## What we build

**Must have**
- One small class app, with pages built on the server
- Wishes: words, code change, check
- Router that supports both modes: whole app and changed pages only
- Updates tested on a fork before switching
- Protected data service
- Pixelfed running on the same system, with three wishes and one real update

**If there is time:** two or three versions to choose from, "others wanted this too", automatic pull requests. (P6)

**Not now:** payments, a marketplace, native phone apps, support for any app.

## Demo (3 minutes)

The choice of wishes and the size of the Pixelfed part are open. (P5, P6)

1. **Small and human.** A pupil, a parent and a teacher each change one class app by asking.
2. **"Why stop at a small app?"** The same system opens **Pixelfed**, an open-source app in the style of Instagram. Three people change it: "describe every photo aloud for me", "only my friends, newest first, and stop after 20 posts", "turn my profile into a shop window for my bakery".
3. **The real update.** We move Pixelfed from v0.15.2 to v0.16.0-beta1, a real release of 17 December 2026 with 1,402 commits that we did not write. Wishes are carried over or rebuilt, checked and switched, live on screen.
4. **The attack.** A hacked version tries to read someone's private messages and fails.
5. **The graph.** Memory grows with versions, not users.

Pixelfed is the only big app we support in depth. If time allows, Loops (short videos, also PHP and Vue) gets one wish. We say "Instagram-style", never use the real logos, and publish our changes as Pixelfed's AGPL licence requires.

## How we know it works

These are targets, not results.

| Test | Target |
|---|---|
| Wishes still working after 5 updates | At least 90%, compared with plain git merging |
| Broken versions shown to users | 0 |
| Successful reads of someone else's data in our attack tests | 0 |
| Memory | Grows with versions, not users; compared with containers |

We measure on one desktop with about 10 live versions. Anything about millions of users is an estimate and is labelled that way.

## Main risks

- **The AI rebuilds a wish wrongly.** The check may miss it, so the user can always go back.
- **Two wishes change the same page.** They must be combined and tested together.
- **Containers may be cheaper.** We measure both and publish the result.
- **Pixelfed may be too heavy or too tangled.** If one wish does not work on it by 27 December, we show the class app only, and say so.
- **Old and new pages mix during an update.** The data format must work with both versions.

## First tests, before building the rest

1. Ten different wishes, then one update that breaks their code. How many survive?
2. How much memory does each extra version really use on virtax?
3. Does one wish on Pixelfed v0.15.2 survive the move to v0.16.0-beta1?

If a result is poor, we change the design before going further.

## Open proposals (not decided)

Raised in a review on 2026-12-23. Nothing here replaces the text above until the owner accepts it. An accepted proposal is merged into the spec and removed from this list.

**P1. A tree of versions: private forks first, shared VMs once reviewed.**
- **Problem:** we treat the VM as hostile, but people with the same wish share it. It can keep what it was given for Alice and show it to Bob. The signed pass does not stop this, because the VM received Alice's data legitimately.
- **Proposal:** every version has a parent and runs in one of two modes.

| | Isolated (every new version) | Shared (after review) |
|---|---|---|
| Who uses a VM | One active user | Everyone on that version |
| Memory grows with | People active at the same moment | Versions, plus copies when busy |
| Bad code can leak | Only what that user may already see | Data of everyone using that VM |

```text
main app
 ├─ "shop window"  (shared, many people)
 │    ├─ Carol: + pickup times   (her own fork)
 │    └─ Dan: + a price list     (his own fork)
 └─ Eve: weekly summary          (her own fork)
```

- **Isolated mode:** we build the version once, warm it up and take a point. Each active user gets a fork that only ever holds that user's pass. Real data and login sessions stay outside the fork, so an idle fork can be hibernated, or deleted and started again.
- **How a version becomes shared:**
  1. The AI suggests wishes that look alike. Each version must also pass the other's check.
  2. We pick one candidate and run every matched user's check on it.
  3. The **factory** runs the tests, the attack tests and an AI review of the code.
  4. The owner gives the final approval. The AI and the user who made the wish cannot.
  5. A shared VM starts from the version's clean point, never from a fork someone has used.
  6. Each matched user tries it and says yes before moving. Anyone else keeps their own version.
- **Shared does not mean merged.** The main app stays as it is, and people can build on a shared version. The owner can still merge it later.
- **Approval covers that exact code.** If an update makes the AI rebuild the version, it goes back to isolated until it is reviewed again.
- **Updates go down the tree:** the parent is rebuilt and checked before its children. If the parent fails, its children wait. We allow two levels: a shared version and one personal layer on top.
- **Gain:** many people with the same change need one rebuild and one review.
- **Limits:** a review can miss something, and then users of that shared version could see each other's data. An owner with sensitive data can keep everything isolated. Memory is no longer tied to versions only, so the demo graph and the memory target would change.
- **Build order:** isolated mode with a parent stored for each version, then one version promoted by hand with one person building on it. Automatic matching only if there is time. No fully automatic approval.
- **Decide after:** proposed test 4 below.

**P2. The fork serves only the pages the wish changed.**
- **Proposal:** each wish lists its pages. The router sends only those to the fork and everything else to the main app. A wish that touches every page, such as the menu, gets the whole app.
- **Gain:** forks wake less often, a bad wish cannot break the code of other pages, and the pass can cover only the data those pages need.
- **Where:** the class app, where we control pages, login and data. Pixelfed would use whole-app mode only, because its pages share frontend code, sessions and background jobs.

**P3. The AI cannot approve its own work.**
- **Proposal:** the check must fail on the unchanged app and pass on the changed one. It runs outside the VM, and the AI cannot edit it once the user has accepted the wish.
- **Limit:** a passing check is evidence for what it covers, not proof that the wish is right.

**P4. An old version stays only while it is safe with the current data.**
- **Problem:** v0.16.0-beta1 of Pixelfed adds 65 database migrations. A text search found no dropped or renamed columns, but we have not run old and new code on one database. Old code can also miss new rules: the update adds a `local_only` field to posts, and v0.15.2 has no code that reads it.
- **Proposal:** if the old version is no longer safe, the user goes back to the main app, is told why, and the wish is kept for a later rebuild.

**P5. Choose wishes that need server code.**
- **Problem:** text size, Romanian and "newest first" invite the question "why is this not a setting?".
- **Proposal:** keep at least one simple, human wish, and make the others change what the server does.

**P6. A smaller build.**
- **Proposal:** finish the full loop on the class app first. Then do one wish and one real update on Pixelfed, instead of three wishes. The 27 December cutoff stays. Drop Loops and the "if there is time" list.

**P7. A narrower business case.**
- **Customer:** a software company that already maintains custom changes for its clients.
- **Price:** per app, with an allowance of supported versions, so that trying a wish is not punished.
- **Main cost (estimate):** human review at each update, more than memory.
- The judges do not score the business idea, so this stays at a few lines.

**Proposed test 4.** On one version, how much memory do 1, 5 and 10 active users' forks use after real page requests, compared with one shared VM and with one container each? How long does an idle user wait for the first answer, from a hibernated fork and from a new one? If each fork uses nearly as much memory as a full copy, isolated mode in P1 needs another design.
