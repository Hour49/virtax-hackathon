# 05. Update tester

**Job:** move every version to a new release, or keep its user safe, without anyone seeing a broken page.
**Code:** `crates/updates`. **Needs:** 01, 02, 04. This is the hardest part, so its rules are written and tested on fakes first.

## What a release contains

1. The new app code or image
2. The database changes, in order
3. The data contract, if it changed
4. The owner's own checks for the main app

## The update as a whole

```text
 planned -> copied -> migrated -> versions tested -> ready -> switching -> done
     \________\__________\______________\______________\________\-> stopped, nothing changed
```

Until `switching`, live users are not touched, apart from the short pause for the copy. If the plain new app fails the owner's own checks, the update stops there.

## 1. Copy

1. Pause saves. Requests that save wait, reads continue. Pause limit: 5 seconds (starting value), otherwise resume and try later.
2. Take a point of the database machine and note the last request ID.
3. Resume.
4. Start one database machine per test world from that point.

A copy starts with the memory of the live database, including its open connections. Nothing may use those: the data service always opens new ones to the copy's own address.

## 2. Build every version again

Parents first. For each version:

1. Start from the new parent's clean point.
2. Apply the saved patch with a normal three-way merge.
3. If that fails, or the check fails, ask the AI to build the wish again. It gets the user's words, the old patch, the locked check and the reason for the failure.
4. At most three tries, each from a new fork.

The AI may not change the check. If the check itself no longer fits, for example because the page moved, that is a decision for a person.

## 3. Four-way check

Worlds: **A** (old), **A2** (old again), **A+** (old with the wish), **B** (new), **B+** (new with the wish). Each has its own database copy. We send all of them the same journeys, one step at a time, and record two things: the page, and the list of data operations. The second comes from our own data service, so the version cannot fake it.

**Compare in this order:**

1. **Clean the pages.** Parse the HTML into a tree and ignore spaces and attribute order.
2. **Remove noise.** Whatever differs between A and A2 is ignored everywhere.
3. **Sort the pages.** If A and A+ are the same on a page, the wish did not touch it.
4. **Untouched pages:** B+ must equal B, in content and in data operations.
5. **Touched pages:** the locked check must pass on B+, and the difference between B and B+ must match the one between A and A+.

| Result | Meaning |
|---|---|
| Same | Passed |
| An untouched page differs | Failed. The reason goes to the AI for the next try |
| A touched page has a different difference, but the check passes | **A person decides**, looking at both side by side |
| Different data operations | Failed, always |

**Limits:** we only find what the journeys reach. The journeys come from test users and from the checks. We report which pages no journey opened.

## 4. Is the old version still safe?

Run the old version, A+, against the **new** data, and compare it with A+ on the old data. It counts as safe only if:

- the data service can still answer every operation it uses, under today's rules
- its pages and saves are the same as before
- after its saves, the new app still works on the same data

Anything else counts as not safe.

## 5. Decide

A pure function, for each version:

| New version | Old version safe? | Tries left? | Next step |
|---|---|---|---|
| Passed | any | any | Switch |
| Failed | yes | yes | Stay on the old one, try again |
| Failed | no | yes | Main app, try again |
| Failed | yes | no | Stay on the old one, tell the owner |
| Failed | no | no | Main app, keep the wish, tell the owner and the user |
| Needs a person | yes / no | any | Old version or main app, until someone decides |
| Parent failed | yes / no | any | Old version or main app, wait for the parent |

## 6. Switch

1. Pause saves and wait for running ones.
2. Take a point of the live database: the way back.
3. Run the database changes. If one fails, start the database from that point, resume, and stop the update.
4. In **one** transaction: set the new release, and the version of each person who moves, with the next epoch.
5. Resume. From now on, old forks can no longer save.
6. Start new forks when people come back, and retire the old ones. People who stay on their old version keep their epoch and their fork.

**After saves have resumed we never go back to that point,** because newer saves would be lost. From then on, problems are fixed forward.

## Done when

- [ ] A patch that still fits is carried over without any AI call.
- [ ] A patch that breaks is rebuilt, and passes the same locked check.
- [ ] Each planted fault in [09-evidence.md](09-evidence.md) is caught, or published as missed.
- [ ] The class app's real second release changes the data format, and one old version is correctly found to be unsafe.
- [ ] Killing `control` after every step ends in exactly one of: old state, or new state. No save is lost or doubled.
- [ ] A failing database change leaves the live app as it was.
