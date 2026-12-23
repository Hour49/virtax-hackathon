# 06. Shared versions

**Job:** let many people use one reviewed change in one VM, and let them build on top of it.
**Code:** `crates/sharing`. **Needs:** 01 to 04. Update behaviour is in 05.

## From private to shared

```text
 private -> candidate -> in the factory -> waiting for the owner -> shared
                              |                    |
                              +-- failed           +-- refused
```

| Step | Who or what decides |
|---|---|
| Suggest that wishes are alike | The owner by hand, or later the AI. **By hand comes first** |
| Every version is run against every matched person's check, and we record the data operations | Our code |
| Factory: tests, attacks, the marker test, AI review with notes for the owner | Our code. The AI only comments |
| Approve | The owner, on `manage.<host>`, after seeing the code change |
| Move | Each person, after trying it |

## Are two wishes the same?

| What the runs show | Verdict |
|---|---|
| Both versions pass both checks | The same. One is picked |
| One version passes everyone's checks | That one covers the others and is picked |
| Neither | Different. The owner may ask the wish builder for one version that passes all checks, unchanged |

This is evidence for the owner, not proof. A check that looks for a name its own wish invented fails on every other version of the same wish. The AI is therefore told to prefer visible text and saved records over invented names. How often two builds of one wish pass each other's check is not known. We measure it in first test 2.

## What approval means

- It covers one exact build: a **build hash** over the parent's build hash, the changed files, the check, and how the VM runs the app. Any change to them gives another hash, and the approval does not count for it.
- The click carries the hash that the owner saw. If the build changed in the meantime, the click is refused.
- **Nobody approves their own wish.** That includes everyone whose wish or "yes" is part of the build. An owner who works alone needs a second person for their own wishes.
- After a rebuild, people on that version get private forks of the new build until the owner approves again. They keep their feature and only the cost changes.
- The owner can take it back at any time. The shared VM is retired, and people go to private forks.

## The shared VM

- It starts from the version's clean point, never from a used fork.
- It serves many people, so every request needs a pass for its person. The doorman's answer alone says only which VM it is.
- **It forgets as much as it can:** PHP starts clean for every request, with no worker mode, no shared data cache, no sessions and no lasting connections. The app runs as an ordinary user, and its files are read-only, `/tmp` too. The guest could lie about this, so the marker test checks it from outside.
- When it is busy, more copies start, up to a limit. Copies share no state, so any copy can answer any request.
- It is replaced by a fresh one once a day and after a number of requests (starting values).

**The marker test:** Alice's test data holds random words. We run Alice's journey, then Bob's, then both mixed, on one machine. If one of Alice's words appears in Bob's pages or saves, the version fails. A planted fault that keeps the last page in a file must be caught, otherwise the test itself is broken.

**Notes for the owner:** a text search lists everything in the change that could keep or send data, such as static variables, file writes, shared memory, sockets and `eval`.

**The remaining risk, stated openly:** while the VM answers Alice, its code can read everything Alice may read. Approved code that hides this well could still show it to another person. Review and the marker test lower this risk and do not remove it.

## Building on top

- A personal layer is a version whose parent is a shared version. It always runs in private forks.
- Two levels only: shared, then personal.
- If the shared parent changes, its layers are rebuilt and checked like any other version.
- **Small records belong to a wish family.** A rebuild keeps the family. A shared version has its own family.
- When a person joins a shared version, their records are **copied** into its family in the same transaction as their "yes". If they already have the same record there, the copy wins, because it is what they used last. The old ones stay until their private version is removed, so going back loses nothing from before.
- Copying works if both versions use the same record names and formats, or if the owner gave a list of renamed ones. Otherwise the person is told that they start empty, before they say yes.

## Done when

- [ ] Three people move from private forks to one shared VM, and the map shows one machine in place of three.
- [ ] One of them adds a personal change on top, and the others do not see it.
- [ ] Neither the AI, nor the author of the wish, nor a matched person can approve. Tested by trying.
- [ ] A click on an old build is refused.
- [ ] The marker test passes, and catches the planted fault.
- [ ] Saved ticks survive joining the shared version, and going back.
- [ ] A changed patch ends the approval, and the people go back to private forks.
- [ ] Taking back an approval moves everyone within one request each.
