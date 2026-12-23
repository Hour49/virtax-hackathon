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
| Suggest that wishes are alike | AI, or the owner by hand. **By hand comes first** |
| Each version passes the other's check | Our code |
| One version passes the checks of everyone matched | Our code |
| Factory: tests, attacks, AI review with notes for the owner | Our code. The AI only comments |
| Approve | The owner, on `manage.<host>`, after seeing the code change |
| Move | Each person, after trying it |

## What approval means

- It covers one exact build: the hash of the parent, the patch, the image and the check. Any change to them ends it.
- When it ends, for example after a rebuild, people on that version get private forks of the new build until the owner approves again. They keep their feature and only the cost changes.
- The owner can take it back at any time. The shared VM is retired, and people go to private forks.

## The shared VM

- It starts from the version's clean point, never from a used fork.
- It serves many people, so every request needs a pass for its person. The doorman's answer alone says only which VM it is.
- When it is busy, more copies start, up to a limit. Copies share no state, so any copy can answer any request.
- It is replaced by a fresh one regularly (once a day as a starting value). This limits how long anything can stay in its memory.

**The remaining risk, stated openly:** approved code that nevertheless keeps data in memory could show it to another person. Review lowers this risk and does not remove it.

## Building on top

- A personal layer is a version whose parent is a shared version. It always runs in private forks.
- Two levels only: shared, then personal.
- If the shared parent changes, its layers are rebuilt and checked like any other version.
- Extras belong to the wish, so nothing a person saved is lost when they move from a private to a shared version. When two people's wishes are merged into one, each person's extras are copied over only if both use the same format. Otherwise they are told before they say yes.

## Done when

- [ ] Three people move from private forks to one shared VM, and the map shows one machine in place of three.
- [ ] One of them adds a personal change on top, and the others do not see it.
- [ ] Neither the AI nor the author of the wish can approve. Tested by trying.
- [ ] A changed patch ends the approval, and the people go back to private forks.
- [ ] Taking back an approval moves everyone within one request each.
