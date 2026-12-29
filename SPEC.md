# Wishtree: apps that become yours

Spec v2.1, 2026-12-24. For the virtax hackathon, due 2 January 2027, 23:59 CET.

**The aim in one line:** an app that adapts to its users, and keeps working when it's updated.

You ask for a change in plain words and get your own version of the app. Changes that many people want become shared. When the app is updated, every version is tested on a copy of the live system before anyone is switched.

This is the plan as we wrote it. Where something turned out otherwise, a sentence with its date stands beside it.

**Status, 28 December 2026:** on virtax ran: telling forks apart, a hostile version, the attacks that need virtax, one wish and one update on Pixelfed, and a whole update of the class app. Nineteen runs of that update are stored: six passed (runs 8, 10, 13, 14, 15 and 16), runs 9 and 12 between them failed, run 17 after them failed too, run 18 on 28 December passed and is counted apart from the six, seven earlier runs did not pass, and two runs with planted mistakes stand apart, of which the second passed ([runs](evidence/golden-2/README.md)). Two sentences have gone the whole way to an app of somebody's own there, in five runs, with a real AI and with test programs in the place of the people ([runs](evidence/golden-1/README.md)), and one more with our second app, in the second of two runs ([both](evidence/team-app-wishes/README.md#on-virtax)). Mira's sentence went the whole way twice more on 28 December, and through an update each time, counted apart ([runs](evidence/golden-1/README.md#the-second-film-run-of-28-december)). In three runs without an AI our script killed our own server in its switch and started it again, at moments that we chose and helped to hit ([runs](evidence/kill-switch/README.md)). An update of our second app has passed in containers only, after five runs that didn't ([runs](evidence/team-app-update/README.md)). One machine for several people is not built to the end and not open; others can use a change in machines of their own, which ran on virtax once, with one who joined ([Part 2](#part-2-shared-vms)). The final measurements are missing. [KNOWN.md](docs/KNOWN.md) has the limits. Other statements about virtax come from its docs and source code. What is still undecided is listed under [Still open](#still-open).

**How we build it:** [roadmap](docs/ROADMAP.md), [work packages](docs/WORK_PACKAGES.md), [architecture](docs/ARCHITECTURE.md), [engineering standards](docs/ENGINEERING.md), and one [detailed spec](docs/specs/) for each part.

## Why

Everyone gets the same app, but people need different things. A teacher wants to see who is falling behind. A pupil finds long texts hard to read. A bakery and a garage use the same booking app in different ways. Today they wait for a feature, pay for custom work, or leave.

AI can now write these changes. Three hard problems remain:

1. **Safety:** nobody has reviewed the code, so we treat it as hostile.
2. **Cost:** a full copy of the app for every person is too expensive.
3. **Updates:** a changed version breaks when the app underneath it changes.

This project solves the three together, in one working app.

## Words we use

| Word | Meaning |
|---|---|
| **Wish** | A change a user asks for, in their own words |
| **Version** | The app with one or more wishes built in |
| **Owner** | The company or person who runs the app |
| **Point** | A virtax snapshot of a running machine: its memory and its disks |
| **Fork** | A new machine started from a point. It continues from that moment, already warmed up |
| **Clean point** | A point of a version that has never served a real user |
| **Check** | An automatic test that shows a wish works |

## The whole system

```text
                 people
                   |
                router          who are you, which version do you use?
                   |
     +-------------+--------------+
     |             |              |
 1. main app   2. shared VM   3. private fork
 unchanged     popular,       new or personal,
               reviewed       one person each
     |             |              |
     +-------------+--------------+
                   |
             data service       which VM is asking, for which person?
                   |
            live database  ---- copy ---->  4. update tester
```

**Three places where the app runs, and one system that tests updates:**

| | Part | Who it is for | Grows with |
|---|---|---|---|
| **1** | Main app | Everyone who changed nothing | Normal traffic |
| **2** | Shared VM | People using a popular change that was reviewed | Shared versions, plus copies when busy |
| **3** | Private fork | One person with a new or personal change | People active on such a version |
| **4** | Update tester | Every version, each time the app is updated | Versions to test; removed afterwards |

Around them are three supporting systems: the **wish builder**, which makes versions, the **router**, which sends people to them, and the **data service**, which protects everyone's data. A **controller** creates, tracks and removes all machines.

**How a change moves up:**

```text
wish -> private fork -> many people want it, owner approves -> shared VM -> owner may merge it -> main app
```

## Part 1: the main app

The normal app, run by its owner. People who change nothing use it and cost nothing extra. It is also:

- **the parent of every version:** each version starts from the main app's clean point
- **the safe place to return to:** if a version cannot be used, its user comes back here

## Part 2: shared VMs

**State, 28 December 2026: a plan, and nothing of it is open.** What is built is a smaller way ([spec 13](docs/specs/13-shared-branch.md)): up to five other people with the same role use one person's change, each in a machine of their own, after an owner was shown its code and said yes. The code is shared and the machine never. It has run on virtax once, with one person who joined, and passed ([the run, and what it does not show](evidence/shared-branch/README.md)).

For changes that many people want. One VM serves everyone on that version, with more copies if it gets busy. Forty people with the same change then need one VM, one rebuild and one update test, instead of forty.

**The danger:** people share the VM's memory. Hostile code could keep Alice's data and show it to Bob. So a version becomes shared only in this order:

1. The AI suggests wishes that look alike. Each version must also pass the other's check.
2. We pick one version and run every matched person's check on it.
3. The **factory** runs the tests, the attack tests and an AI review of the code.
4. **The owner approves it.** The AI cannot, and neither can the person who made the wish.
5. The shared VM starts from the version's clean point, never from a fork someone has used.
6. Each person tries it and says yes before moving. Anyone else keeps their own version.

- **Approval covers that exact code.** If the AI has to rebuild the version, it runs in private forks again until the owner approves the new code.
- **Shared is not merged.** The main app stays as it is. The owner can merge the change later.
- **People can build on top.** Carol can add her own change to a shared version. Hers runs in a private fork.

```text
main app
 ├─ "shop window"  (shared, many people)
 │    ├─ Carol: + pickup times   (private fork)
 │    └─ Dan: + a price list     (private fork)
 └─ Eve: weekly summary          (private fork)
```

We allow two levels: a shared version, and one personal layer on top.

**Known limit:** a review can miss something. An owner with sensitive data can turn sharing off.

## Part 3: private forks

For new and personal changes, whose code nobody has reviewed.

- We build a version once, warm it up and take its clean point. Each person on it gets their own fork of that point.
- **One fork, one person, for its whole life.** A used fork is never given to someone else and never becomes a clean point.
- Each fork has **its own private network**, because machines on one virtax network can reach each other.
- Outgoing traffic is set to `Egress::Nothing`. virtax allows everything by default, and a "deny all" rule still lets DNS lookups out.
- Nothing that must last lives in a fork. Data, login sessions and waiting jobs are kept outside it.

**Why this can be affordable:** forks of the same point share its memory and store only what they change. In our first measurement, with a stand-in app, one more fork cost 22 MiB, one more whole machine 175 and one more container 14 (middle of three runs, virtax 0.1.19 in a VM on a desktop PC, [raw files](spikes/live/README.md)). So a fork costs about an eighth of a whole machine, but more than a container. How much a real app changes is not measured yet.

**What limits it:** virtax starts a machine only if its *declared* size fits beside the memory in use now, and if the declared sizes of all running machines together stay under a limit. A machine counts there with its whole size, however little it really uses. So our machines are small, and the number of running forks has a hard limit. Sleeping forks don't count there. **24 and 25 December:** but each sleep of a fork took room in virtax's storage, and only removing the fork gave back all. Before that virtax gave back nothing in the first try, and in the second a part, twice in 12 sleeps and both times while the fork was awake (one run each, on a computer in use: [both tries](evidence/machines/tries/README.md)).

### Smart forks: keep, sleep or delete

Most people are idle most of the time. When a fork is idle, a rule decides what happens to it:

| Situation | Action |
|---|---|
| Clicking often, or waiting for a page that is still being answered | Keep it running |
| Quiet for a while | Put it to sleep (**hibernate**) and wake it on the next visit |
| Gone for long | Delete it. The next visit starts a new fork from the clean point |

- **The rule:** keep an idle fork until the memory it has used costs as much as bringing it back, then let it go. It needs no usage data to start with. What a second of waiting is worth is our choice: as much as 1 GiB of memory for one minute.
- **An open page or an unsaved draft does not keep a fork awake.** Nobody can see an open tab. The draft is in the browser, so nothing is lost when the fork sleeps. The next click only waits a little longer.
- **Later:** learn when each version is busy and have forks ready in time. We keep this only if it beats the simple rule on the same recorded clicks.
- **The rule decides cost, never safety.** It cannot move anyone from a private fork to a shared VM.
- **It has run on virtax once** (25 December 2026, test programs as four people): all four machines slept by this rule, and each person came back to their wish and the last save. **It saved little memory there:** machines and points held 365 MiB awake, 322 asleep and 402 when all were back. virtax's storage rose from 3,264 to 4,032 MiB and stayed so until the end of the run ([the run](evidence/everybody-home/README.md)).

This is close to what serverless platforms do, and we say so. What is different is what runs on it: many versions of one app that must all survive its updates.

## Part 4: the update tester

The app gets a new release. Every version must keep its wish and get the update, and nobody may see a broken page.

### Step 1: copy the live system

1. The data service pauses new saves and lets running ones finish.
2. We take a point of the database's machine. All lasting state is there: data, sessions and waiting jobs.
3. Saves continue. Only this short pause touches real users.
4. We start copies of the database from that point, and copies of the app versions from their clean points.

The copy holds everyone's real data, so it is sealed: no outgoing traffic, and emails and other messages are recorded instead of sent. Versions still get data only through the data service, which connects a test copy to its own test database and never to the live one.

virtax captures one machine at a time. Keeping all lasting state in one machine is what makes one point enough.

### Step 2: update the copy

We run the release's real database changes on the copy, then build every version again, parents before children:

1. Start from the new main app and apply the saved code change.
2. If it no longer fits, the AI builds the wish again from the user's words.
3. Run the version's check. The AI cannot edit it.

If a parent fails, its children wait.

### Step 3: the four-way check

A wish can pass its own check while the update breaks another page. So we send the same requests to four copies:

| | Without the wish | With the wish |
|---|---|---|
| **Old app** | A | A+ |
| **New app** | B | B+ |

- **The wish must make the same difference in both rows.**
- **Pages the wish did not touch must match the plain new app.**
- Each copy has its own database copy, so their saves do not mix. A and A+ use the old data format, B and B+ the new one.
- Versions are tested one after the other, because all copies at once would not fit on one server.
- A second copy of A shows which differences may be noise, such as times and random IDs. Only kinds of noise that a person has approved are ignored.
- We compare pages and also what was saved.
- If the update redesigns the same page, the two rows cannot be compared, and the owner decides before the switch.

The requests come from test users. A real person's requests are only replayed in copies that belong to that person.

### Step 4: can the old version stay?

If a version fails, its user would like to keep the old one. We test that too: the old version and the new app take turns reading and saving the same updated data.

It can look safe and not be. Pixelfed v0.16.0-beta1 adds 65 database changes. We found no dropped or renamed columns in a text search, but it adds a `local_only` field to posts, and v0.15.2 has no code that reads it. Old code could show posts it should not.

### Step 5: switch

| Result | What the user gets |
|---|---|
| Everything passes | Their version, on the new release |
| Something fails, and the old version is safe with the new data | Their old version for now, while a new one is rebuilt automatically |
| Something fails, and the old version is not safe | The main app for now, with an explanation, while a new version is rebuilt automatically |

**Automatic rebuild.** Nobody has to ask for it:

1. We start a new fork from the clean point of the updated main app, with the files of the versions that this one is built on. We do not repair the failed one.
2. The AI builds the wish again from the user's words. It also gets the reason the last try failed.
3. The new version goes through the same checks. The AI cannot change them.
4. If everything passes, the user is switched to it and told. If not, we try again from a new fork, at most three times (a starting value), so that a wish that cannot work does not cost money forever.
5. If every try fails, the user stays where they are, the wish is kept, and the owner is told why. The next app update starts the tries again.

**28 December:** the tries belong to the update and end with it. Between two updates nothing is rebuilt. Whoever was left behind gets another chance with the next release, or by making the wish again in the normal app.

If the parent is a shared version that failed too, it is rebuilt first. Rebuilt shared code runs in private forks until the owner approves it again.

**The switch itself.** We hold new requests, let running ones finish, take a point of the live database, run the database changes and switch. If the database changes fail, we return to that point before anyone continues, so nothing is lost. **One database transaction decides** whether the old or the new release is live. After it, we never go back to that point.

**The switch survives a crash:**

- Each person has a current version number. The data service checks it in the same transaction as every save, so an old fork that wakes up late can no longer save.
- Every save has an ID, so a repeated save is applied once.
- A save that was waiting during the switch is not sent to new code. The person gets their text back and sends it again.
- The controller writes down every action before it does it. After a crash it finishes or undoes what it started, and removes leftover machines, points, disks and networks.

## The supporting systems

### Wish builder

1. The user says what they want.
2. If a setting already does it, we show them the setting.
3. The AI changes the code in a fork made from a clean point, using test data. The AI is called from outside; the fork holds no keys and has no internet.
4. The AI also proposes a check. It must fail on the app without the wish and pass on the app with it. It runs outside the VM.
5. The check is locked, and we take the version's clean point from a fresh build that no user has touched.
6. The user tries a fork of exactly that point and says yes or no. A trial shows their real data, but saves only the small new data of the wish itself. After a "no", nothing has changed.

**What we save for each version:** its parent, the user's words, the code change, the check, its clean point, who approved it, and whether it is private or shared.

**A passing check is evidence, not proof.** The user can always go back.

### Router

Every request goes through it. It knows who is logged in and which version they use, and it starts or wakes their fork. virtax can wake a machine by itself only behind its own ingress, at a host that was made for it (`--wakes`), so our router does it.

It also protects the browser. A hostile page could send its user's own data somewhere else. So each version is shown in a closed frame on its own random address, and may only talk to that address.

### Data service

The only way to the data. For every request it answers two questions:

- **Which VM is this?** It asks virtax with `WhoIs` and looks the VM up in our own table. An unknown VM is refused. We do not trust labels, because a fork can inherit them from its point.
- **Which person is this?** The router adds a signed pass for the current user that expires quickly. In a private fork, the pass must also match the one person that fork belongs to.

If either answer is missing, the request is refused. Otherwise it checks what that person may see or change. It runs outside the VMs. A very small virtax **host service**, the doorman, says which VM is calling. Every VM can reach it, even with outgoing traffic blocked, so it refuses by default.

**Small new data:** a wish such as "let me tick off steps" needs to save something the app has no place for. Each wish can keep a few small records per person. They survive updates, and nobody else can read them.

## What each problem gets from virtax

| Problem | virtax feature | Without it |
|---|---|---|
| A version must start fast and warm | **Points and forks** | Start the whole app each time |
| Many versions must fit in memory | **Forks** share the memory of their point | A whole machine for each one. Containers need even less memory, but share the host's kernel |
| Idle people should cost little | **Hibernate and wake** | Keep everything running, or lose its state |
| AI-written code must be contained | **A VM and a private network** each | Containers share the host's kernel |
| Data must be protected from the VM | **Host service** and `WhoIs` | Trust what the VM says about itself |
| Updates need a real rehearsal | **Points of the live database** | Test on invented data |

## What we build

**First, on the class app** (a small app with pages built on the server, where we control everything):

1. Router, data service and private forks
2. Wish builder
3. Update tester: live copy, rebuild, four-way check, switch
4. Shared VM: one version approved by the owner, several people on it, and one person building on top
5. Smart forks with the simple rule
6. The measurements

**28 December:** the final measurements (6) are not there yet.

**Then, on Pixelfed,** an open-source app in the style of Instagram: one wish and one real update, from v0.15.2 to v0.16.0-beta1. This is a real release of 17 December 2026 with 1,402 commits that we did not write. **If no wish works on it by 27 December, we show the class app only and say so.** One wish worked on 24 December, so Pixelfed stays in.

**If there is time:** suggest matching wishes automatically, more Pixelfed wishes, forks used for one request and then deleted.

**Not now:** sending only some pages to a fork, a marketplace, payments, native phone apps, support for any app, automatic approval of shared versions.

**28 December:** an app can come as a package now, with an update tried in containers only ([spec 10](docs/specs/10-app-packages.md), [limits](docs/KNOWN.md)). We have tried it with one app, which is ours too.

## Which wishes we show

At least one simple and human, the others needing changes on the server, so that nobody asks "why is this not a setting?". Candidates:

- **Pupil:** "Split long tasks into short steps and let me tick them off."
- **Teacher:** "Show me who has missed two deadlines in a row."
- **Parent:** "Show me one page with everything for this week."
- **Pixelfed:** "Turn my profile into a shop window for my bakery, with pickup times."

## Demo (3 minutes)

**28 December:** this was our first plan. The film became another one: [its plan](docs/DEMO.md#the-film-in-two-views).

| Time | What we show |
|---|---|
| 0:00 | A teacher asks for a change, tries it and gets it. Everyone else still sees the normal app |
| 0:30 | The map of the system: main app, shared VM and private forks, live |
| 0:50 | Others want the same change. The owner approves it, and they move to one shared VM |
| 1:10 | **The update:** the live system is copied, versions are rebuilt and checked, and people are switched. One passes by itself, one is decided by the owner side by side, and one fails on purpose and its user is kept safe |
| 1:55 | The same on Pixelfed, with a real release |
| 2:20 | **The attack:** a hostile version tries to read someone else's data and fails |
| 2:40 | The measurements, compared with containers |

## How we prove it

These are targets, not results.

| Claim | Test | Target |
|---|---|---|
| Wishes survive updates | 10 wishes through one hard update, compared with plain git merging | At least 9 of 10 |
| Nobody sees a broken version | Plant faults on purpose: a lost wish, a broken page, an extra save, a leaked field | 0 shown. We publish faults caught and false alarms |
| Data stays private | A hostile version tries another person's pass, a forged address, another fork, DNS, the internet and the browser | 0 succeed. Each one must succeed when its own defence is off. (Two still work, see below) |
| A crash does no harm | Stop the controller after every step of a switch | No save lost or doubled, nothing left behind |
| It is affordable | Memory for 1, 5 and 10 active people: private forks, one shared VM, one container each | Published, also if containers win |
| It is fast enough | Time to the first answer: new fork, woken fork, running fork. Length of the pause during a live copy | Published |
| Smart forks help | The same clicks with: always keep, always delete, the simple rule, and the best possible choice | The rule beats both fixed choices |

**24 December, against the targets:** 6 of 10 wishes survived ([result](evidence/first-test-2/RESULT.md)). Our tests noticed 19 of 20 planted faults, two of them by a rule that we wrote after we had seen them slip through (before it: 17 of 20), but stopped 11 of 20 harmless changes by mistake and asked a person about 8 more ([result](evidence/faults/README.md)). On 25 December it was 7 and 12: we had repaired four of these mistakes after seeing them. The price: our tests stop 18 of the 20 faulty versions and no longer 19, and only ask a person about one that forgets a piece of a list. Two attacks still work ([list](evidence/attacks/README.md)).

We measure on one desktop. Anything about larger scale is an estimate and is labelled that way.

## First tests, before building the rest

1. **Can private forks work?** Two forks call the data service, and it must tell them apart. Then measure how many forks virtax lets us start, how much memory each really uses after real page requests, and how long it takes to start, wake and delete one. **Answered on 24 December: yes,** with a stand-in for the class app ([results](spikes/live/README.md)).
2. **Do wishes survive?** Ten different wishes, then one update that breaks their code. **Answered on 24 December: 6 of 10, and our goal was 9** ([results](evidence/first-test-2/RESULT.md)). One renamed label stopped the other four. That was just enough for us to go on.
3. **Does Pixelfed work?** One wish on v0.15.2, moved to v0.16.0-beta1. Settled by 27 December. **Answered on 24 December: yes,** in a fork on virtax ([results](experiments/pixelfed/vm/README.md)).

If a result is poor, we change the design before going further.

## Main risks

- **Forks use too much memory.** Apps may change most of their memory after a few requests. Then we delete idle forks sooner and rely more on shared VMs, which only suit reviewed code.
- **The AI rebuilds a wish wrongly and the checks miss it.** The user can go back. We publish what our checks missed.
- **Two wishes conflict.** A combined version is a new version: it is built, checked and tried like any other.
- **Pixelfed is too heavy or too tangled.** The 27 December cutoff decides. **Decided on 24 December:** it stays in.
- **Too much for the time.** The build order above is also the order of importance.

## What we do not claim

- **Nothing here is a new invention on its own.** Snapshots, serverless, running old and new code side by side ([Diffy](https://github.com/twitter-archive/diffy)), comparing what they save on [copies of a database](https://mwhittaker.github.io/publications/diff_testing.pdf), trying an update on [a fork of the running process](https://www.cs.umd.edu/~mwh/papers/mvedsua.pdf), testing [all four sides of a merge](https://arxiv.org/abs/2310.02395) and forks kept up to date by AI ([forkhub](https://github.com/with-fh/forkhub)) already exist. Our work is making them hold together for many versions of one live app.
- **Attacks through shared hardware,** such as timing, are not covered.
- **Data already shown to a user** cannot be protected from everything a hostile page might do with it.
- **On Pixelfed we show wishes and updates only.** Its data does not go through our data service, so the attack test covers the class app.

## Later: bigger ideas

These need changes inside virtax and are not part of the entry unless everything else is done.

- **A VM that forgets.** After each request, the VM returns to its clean point. Unreviewed versions could then share a VM safely.
- **Copying a live system of several machines without a pause.**
- **Exact replay.** The same requests give the same memory, byte for byte, so every difference comes from the code.

## Business

The customer is a software company that already maintains custom changes for its clients. It pays per app, with a number of versions included, so that trying a wish is not punished. We expect the main cost to be people reviewing changes at each update, not memory (estimate).

## Still open

| Question | Current plan | Decided by |
|---|---|---|
| Are private forks cheap enough? | One per active person. First test 1 said yes, with a stand-in app | The measurements with the real class app |
| Should some forks serve one request and then be deleted? | No, one fork per person | First test 1, then smart fork measurements |
| How much Pixelfed? | One wish, one update. Both worked | Answered by first test 3 |
| May low-risk changes, such as layout only, be shared without the owner's click? | No | Owner |
| How does a person use two shared versions at once? | Not supported at first | Owner |

Our own code is under Apache-2.0, and everything in `experiments/pixelfed`, our scripts there too, is under Pixelfed's licence, AGPL-3.0-only (decided on 24 December 2026). We say "Instagram-style" and never use a logo of Instagram or Pixelfed as ours. Pixelfed's own logo is in our screenshots of it.
