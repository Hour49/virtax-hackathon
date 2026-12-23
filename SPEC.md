# Apps that become yours

Spec v1.1, 2026-12-23. Working title. For the virtax hackathon, due 2 January 2027, 23:59 CET.

**In one line:** one app, as many versions as people need, and every version still gets the updates.

## Why

Everyone gets the same app, but people need different things. A dyslexic pupil needs text that is easier to read. A parent needs Romanian. A bakery and a garage use the same booking app in different ways. Today they wait for a feature, pay for custom work, or leave.

AI can now write these changes. What is missing is a safe place to run them and a way to keep them working when the app is updated.

## Business goals

- **Customer:** the company that owns the app. Its users make the wishes.
- **What the company gets:** fewer lost customers, less custom work, and a clear view of what users want.
- **How it could earn money:** a monthly fee per active version. Users who change nothing add no VM cost.

## How it works

1. A user says what they want, in plain words. We call this a **wish**.
2. An AI agent makes the change in a test copy of the running app.
3. The user tries it and says yes or no.
4. We save the user's words, the code change, and an automatic check that proves the wish works.
5. A **router** now sends that user to their version. Everyone else stays on the main app.
6. If many users want the same thing, they share one version, and the owner gets a pull request.

**When the app is updated:** we make a new test copy and apply each wish to it. If the old code no longer fits, the AI builds the wish again from the user's words. If every check passes, the user is switched over. If not, they stay on their working version and the owner is told.

## Small apps and big apps

It is the same system. The only difference is which pages a version serves.

| | Small app (school, bakery) | Big app (millions of users) |
|---|---|---|
| A version serves | The whole app | Only the pages that were changed |
| Everything else | Shared data service | Main app, on its normal servers |
| Work for the owner | Give us the container image and data rules | Also send page requests through our router |
| Who shares a VM | People with the same wishes | People with the same wishes |

There is never a VM per user. There is a VM per **different version**, with more copies if it gets busy.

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

**If there is time:** two or three versions to choose from, "others wanted this too", automatic pull requests.

**Not now:** payments, a marketplace, native phone apps, support for any app.

## Demo (3 minutes)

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
