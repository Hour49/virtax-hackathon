# Roadmap

From an empty repo to the submission, and on to everything in the spec. Dates are plans, not promises. Each step ends in something that runs.

**Fixed dates:** Pixelfed decision 27 December, submission 2 January 2027, 23:59 CET.

## The order, and why

```text
 M0 ground ---> M1 one request ---> M2 a wish ---> M3 an update ---> M4 sharing ---> M5 proof ---> submit
    |                                  ^               ^
    +--> first tests 1, 2, 3 ----------+---------------+     may change the design
```

The risky questions come first. If private forks cost too much memory, we want to know on day two and not on day eight.

## Until 2 January

| Step | Until | At the end, this works | Specs |
|---|---|---|---|
| **M0 Ground** | Fri 25 Dec | virtax runs. The Rust workspace, CI, core types and fakes are merged. The class app shows its pages on the fake data service. **First tests 1 and 2 are answered** | 01, 02, 07 |
| **M1 One request** | Sat 26 Dec | Two people open the same address and get two different versions, from two forks on virtax, with their own data. **Golden path 3:** a hostile version gets nothing | 01, 02, 03 |
| **Pixelfed decision** | Sun 27 Dec | One wish on v0.15.2 and after the update, or it is cut | 08 |
| **M2 A wish** | Mon 28 Dec | **Golden path 1:** from a sentence to an accepted version, others see the normal app | 04 |
| **M3 An update** | Wed 30 Dec | **Golden path 2:** the class app's second release: copy, rebuild, compare, switch. One version fails and its user is safe | 05 |
| **M4 Sharing** | Thu 31 Dec, noon | One version is approved and shared, one person builds on top. Smart forks use the simple rule | 06, 01 |
| **Freeze** | Thu 31 Dec, 20:00 | No new features after this | |
| **M5 Proof** | Fri 1 Jan | All measurements and attacks are run and stored. README and video are finished. The repo is checked and public | 09 |
| **Submit** | Fri 1 Jan, evening | A first complete hand-in. We may hand in again until the deadline, and the last one counts | |
| **Reserve** | Sat 2 Jan | Only fixes. The last hand-in by 18:00 | |

## Who does what

The work is cut into packages that about **10 agents can do at the same time**: [WORK_PACKAGES.md](WORK_PACKAGES.md). Each package owns its own folders and is built against fakes, so it does not wait for the others.

| Wave | When | Agents that have work | What comes out |
|---|---|---|---|
| **Research** | 24 Dec | 9, one for each spec | The best ideas for each part, for the code we write ourselves |
| **0 Contracts and risks** | 24 Dec | 4 at once, then 8 | Types, ports, fakes, formats, CI, virtax running, class app |
| **1 Parts** | 24 to 26 Dec | 10 or more | Every part works on fakes. The first tests are answered |
| **2 Whole paths** | 26 to 30 Dec | 10 | The three golden paths, live |
| **3 Sharing and proof** | 29 Dec to 1 Jan | 6 to 9 | Shared VM, measurements, README, video |

Among them are one **integrator**, who merges, and one **live operator**, who runs the virtax server. **Each person on the team takes some of the packages with their agents.** Names go into [HANDOFF.md](HANDOFF.md).

**Work before the first tests:** `CLAUDE.md` says the first tests come before the rest of the build. Waves 0 and 1 start earlier only with parts we need whatever the tests say. If private forks turn out too expensive, the doorman, access, router, wish builder and update tester all stay. Only the limits and the mix of private and shared change.

## Gates

| Gate | When | Question | If the answer is bad |
|---|---|---|---|
| **G1** | 25 Dec | Can the doorman tell two forks apart? | Stop and redesign access. Nothing else is safe without it |
| **G2** | 25 Dec | Does a fork cost clearly less memory than a full copy, after real requests? | Sleep and delete sooner, fewer running forks, lead with shared VMs |
| **G3** | 25 Dec | Do at least 6 of 10 wishes survive one hard update? | Improve what we save with a wish before building M3 |
| **G4** | 27 Dec | Does one Pixelfed wish work? | Class app only |
| **G5** | 30 Dec | Does golden path 2 work, live? | M4 is reduced to one shared version by hand. Everyone helps on M3 |

G2 and G3 use our own thresholds. The team can change them, but **before** the tests run.

## If time runs out, cut in this order

1. Comparing smart fork rules (E5). The simple rule stays.
2. Finding similar wishes automatically
3. Pixelfed
4. A personal change on top of a shared version
5. Rebuilding with a second and third try

**Never cut:** the three golden paths, the switch-off tests for attacks, cleanup after a crash, and honest numbers.

## After the hackathon

The rest of the spec, in order. Each step starts only when the one before gives us a reason.

| Step | What | Start when |
|---|---|---|
| **L1 Ready for real people** | Real sign-in, backups, limits per person, alerts, an outside security review, a legal and privacy check | Someone wants to use it |
| **L2 More kinds of wishes** | Work at a set time, data shared between people, several shared versions at once | Real wishes need it |
| **L3 A second real app** | A documented way for an owner to connect their app: code, database changes, data contract, checks | L1 works for one app |
| **L4 Smarter machines** | Learned timing for forks, matching wishes automatically, several servers | Measurements show a gain |
| **L5 A VM that forgets** | A reset inside virtax, so that unreviewed code can share a VM | We talk to the virtax team about it first |
| **L6 Copy without a pause** | One point over several machines | An app that does not fit in one database VM |
| **L7 Exact replay** | The same requests give the same memory, so comparing needs no noise filter | False alarms are our biggest cost |

L5 to L7 change virtax itself and are research. They may turn out not to be possible.

## Decisions we need

| Question | Needed by | Proposal |
|---|---|---|
| Who takes which packages? Who is integrator, who is live operator? | 24 Dec | See [WORK_PACKAGES.md](WORK_PACKAGES.md) |
| Which AI provider and model, and what is the spend limit? | 24 Dec | The owner decides. We state an estimate before the first paid run |
| Which machine runs virtax for the demo and the measurements? | 24 Dec | Nested VM for development. A machine without nesting for the published numbers, if we have one |
| PHP for the class app? | 24 Dec | Yes |
| Where do we track work? | 24 Dec | GitHub issues, one per work package, on one project board |
