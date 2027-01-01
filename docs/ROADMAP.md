# Roadmap

From an empty repo to the submission, and on to everything in the spec. Dates are plans, not promises. Each step ends in something that runs.

**This is the plan of 24 December 2026.** What came of each step stands in the last column of the first table, as of 28 December. The days for making the repo public and for the first hand-in were changed on 28 December.

**Fixed dates:** Pixelfed decision 27 December, submission 2 January 2027, 23:59 CET.

## The order, and why

```text
 M0 ground ---> M1 one request ---> M2 a wish ---> M3 an update ---> M4 sharing ---> M5 proof ---> submit
    |                                  ^               ^
    +--> first tests 1, 2, 3 ----------+---------------+     may change the design
```

The risky questions come first. If private forks cost too much memory, we want to know on day two and not on day eight.

## Until 2 January

| Step | Until | At the end, this works | Packages | What came of it |
|---|---|---|---|---|
| **M0 Ground** | Fri 25 Dec | virtax runs. The Rust workspace, CI, core types and fakes are merged. The class app shows its pages. **First test 1 is answered** | W0-1 to W0-9 | Done, 24 Dec |
| **First test 2** | Sat 26 Dec | We know how many of ten wishes survive a hard update | W0-10, W0-11 | 24 Dec: 6 of 10 ([result](../evidence/first-test-2/RESULT.md)) |
| **Pixelfed decision** | Sun 27 Dec | One wish on v0.15.2 and after the update, or it is cut | W0-8, W1-14 | 24 Dec: one wish works, so it stays in |
| **M1 One request** | Sun 27 Dec | Two people open the same address and get two different versions, from two forks on virtax, with their own data. **Golden path 3:** a hostile version gets nothing | W2-1 | Done, 24 Dec ([golden path 3](../evidence/golden-3/README.md)) |
| **M2 A wish** | Mon 28 Dec | **Golden path 1:** from a sentence to an accepted version, others see the normal app | W2-12 | Done, 24 Dec ([golden path 1](../evidence/golden-1/README.md)) |
| **M3 An update** | Wed 30 Dec | **Golden path 2:** the class app's second release: copy, rebuild, compare, switch. One version fails and its user is safe | W2-14, W2-11 | Done, 24 Dec: run 8 was the first that passed ([golden path 2](../evidence/golden-2/README.md)) |
| **M4 Sharing** | Thu 31 Dec, noon | One version is approved and shared, one person builds on top. Smart forks use the simple rule | W3-1, W3-3 | Reduced on 28 December: others can use one person's change, each in a machine of their own ([spec 13](specs/13-shared-branch.md)). It has run on virtax once, on 28 December, and passed ([the run, and what it does not show](../evidence/shared-branch/README.md)). No shared machine, and nobody builds on top |
| **Freeze** | Thu 31 Dec, 20:00 | No new features after this | | |
| **M5 Proof** | Fri 1 Jan | All measurements and attacks are run and stored. README and video are finished. The repo is checked | W2-2, W3-4 to W3-10 | The attacks and golden path 3 are run and stored. The final measurements are open |
| **Submit** | Sat 2 Jan, morning | The repo becomes public, and right after it a first complete hand-in. We may hand in again until the deadline, and the last one counts | | |
| **Reserve** | Sat 2 Jan | Only fixes. The last hand-in by 18:00 | | |

## Can this work in ten days?

Two outside reviews of the first draft said no. We changed the plan because of them: the risky live questions come first, every piece of work has an owner, and the update tester handles one version at a time.

[WORK_PACKAGES.md](WORK_PACKAGES.md) holds every package with what it needs, and a guessed size. With those guesses:

| | Days |
|---|---|
| All work added up | about 31 |
| The longest chain, where each step needs the one before | about 6 |
| With 8 agents, and **two** live packages at a time on the virtax server | about 7 |
| With 8 agents, and only **one** live package at a time | **about 10: too late** |

The sizes are guesses, so this shows where it is tight and not when we finish. **More than 8 agents hardly helps. A second place to run virtax helps more.** If M1 is later than 27 December, we start cutting (see below) and do not wait for the freeze.

## Who does what

Up to 8 agents build at the same time, next to one **integrator**, who merges, and one **live operator**, who runs the virtax server. **Each person on the team takes some of the packages with their agents,** by claiming the issues. Each of the two roles has one holder at a time.

**Work before the first tests:** `CLAUDE.md` says the first tests come before the rest of the build. Waves 0 and 1 start earlier only with parts we need whatever the tests say. If private forks turn out too expensive, the doorman, access, router, wish builder and update tester all stay. Only the limits and the mix of private and shared change.

## Gates

| Gate | When | Question | If the answer is bad |
|---|---|---|---|
| **G1** | 25 Dec | Can the doorman tell two forks apart? | Stop and redesign access. Nothing else is safe without it |
| **G2** | 25 Dec | How many forks really start on our server, and does each cost clearly less memory than a full copy, after real requests? | Smaller machines, sleep and delete sooner, lead with shared VMs |
| **G3** | 26 Dec | Do at least 6 of 10 wishes survive one hard update? That is the least we need to go on. The goal in SPEC.md is 9. **6 of 10, 24 December:** just enough to go on. The four others were stopped by their checks, which still had a label that release 2 renames | Improve what we save with a wish before building M3 |
| **G4** | 27 Dec | Does one Pixelfed wish work? **Yes, 24 December:** the bakery wish passes the same check on v0.15.2 and, built again, on v0.16.0-beta1, in containers. On virtax, the same day, in two rounds: the pickup times saved on the old release are there after the real update in a fork, and the check refused the update without the wish. Pixelfed stays in the entry | Class app only |
| **G5** | 30 Dec | Does golden path 2 work, live? **Yes, 24 December:** run 8, 42 checks, 0 failed | M4 is reduced to one shared version by hand. Everyone helps on M3 |

**G1: yes. G2: yes,** both on 24 December, on virtax 0.1.19 in a nested VM and with a stand-in for the class app. 44 machines began 3,208 calls and 3,202 got an answer, none of them as another machine. One more fork added 22 MiB, one more whole machine 175. 30 forks of 256 MiB ran at once. Details: [spikes/live](../spikes/live/README.md). W1-13 measures again with the real app. **28 December:** not done yet.

G2 and G3 use our own thresholds. The team can change them, but **before** the tests run.

## If time runs out, cut in this order

1. Comparing smart fork rules (E5). The simple rule stays.
2. Finding similar wishes automatically
3. Pixelfed
4. The closed frame around the app. Then only Chrome 152 or later is protected, and we say so
5. A personal change on top of a shared version
6. Rebuilding with a second and third try

**Never cut:** the three golden paths, the switch-off tests for attacks, cleanup after a crash, and honest numbers.

## After the hackathon

The rest of the spec, in order. Each step starts only when the one before gives us a reason.

| Step | What | Start when |
|---|---|---|
| **L1 Ready for real people** | Real sign-in, backups, limits per person, alerts, an outside security review, a legal and privacy check | Someone wants to use it |
| **L2 More kinds of wishes** | Work at a set time, data shared between people, several shared versions at once | Real wishes need it |
| **L3 A second real app** | A documented way for an owner to connect their app: code, database changes, data contract, checks. **Begun, 28 December:** a second app comes [as a package](specs/10-app-packages.md). It is ours too, so a real one is still open | L1 works for one app |
| **L4 Smarter machines** | Learned timing for forks, matching wishes automatically, several servers | Measurements show a gain |
| **L5 A VM that forgets** | A reset inside virtax, so that unreviewed code can share a VM | We talk to the virtax team about it first |
| **L6 Copy without a pause** | One point over several machines | An app that does not fit in one database VM |
| **L7 Exact replay** | The same requests give the same memory, so comparing needs no noise filter | False alarms are our biggest cost |

L5 to L7 change virtax itself and are research. They may turn out not to be possible.

## Decisions

| Question | Answer for now |
|---|---|
| Who takes which packages? | Whoever claims the issue first. Integrator and live operator are proposed on the board |
| Which AI provider and model, and what is the spend limit? | `claude -p` (the owner, 24 December), behind the same port, with cache, ledger and limit. Tests use recorded answers. First test 2 was run by our coding agents |
| Which machine runs virtax? | A nested VM for development. A machine without nesting for the published numbers, if we have one |
| PHP for the class app? | Yes |
| Where do we track work? | GitHub issues, one for each package, listed on the board issue |
