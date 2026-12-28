# 06. Shared versions

**Job:** let many people use one reviewed change in one VM, and let them build on top of it.
**Code:** `crates/sharing`. **Needs:** 01 to 04. Update behaviour is in 05.

**This is a plan for later, and it stays closed. For a shared branch, [spec 13](13-shared-branch.md) rules: there the branch is shared, the machine never.** Each person who joins has a machine of their own. Where this page says "one VM" or "shared machine", it means only the later plan.

## From private to shared

```text
 private -> candidate -> in the factory -> waiting for the owner -> shared
                              |                    |
                              +-- failed           +-- refused
```

| Step | Who or what decides |
|---|---|
| Suggest that wishes are alike | The owner by hand, or later the AI. **By hand comes first** |
| Pick one | Our code, from the runs below. **The picked wish itself becomes the shared version** |
| Every version is run against every matched person's check, and we record the data operations | Our code |
| Factory: tests, attacks, the marker test, AI review with notes for the owner | Our code. The AI only comments |
| Approve | The owner, on `manage.<host>`, after seeing the code change |
| Move | Each person, after trying it. The author of the picked wish has said yes to this build already, so they only get another machine |

**No new version is made for it.** The AI writes the ID of the wish family into the code, because the app needs it to save small records. The same code under another family could save nothing, and other code would be another build that nobody has checked. So the shared version is the picked wish, with its ID, its family and its clean point, which no person has used.

### The parts

Each one works alone, and they are built in this order.

| Part | What it brings | What works then |
|---|---|---|
| 1. Decisions | `alike`, `factory` and `approval` in `crates/sharing`: facts in, answer out | Nothing for people yet. Every rule below has a test |
| 2. Approval | The owner names wishes, the runs, the row in the ledger, approving and taking back as operations. The factory is a port, and each part of it that isn't built says "unsure" | Everything on fakes. On the real thing no version gets as far as the owner, because an unsure part does not pass |
| 3. Joining | `joining` (the decision) and `Joins`: trying the shared version, yes with copied records, going back, a personal layer on top | Three people in one machine, on fakes |
| 4. Factory | The marker test with its planted fault, the attacks, the notes for the owner | The owner can approve a real version |
| 5. Live | The whole way on virtax, also through an update | The list under "Done when" |
| 6. One version for all | The wish builder makes one version that passes everyone's check, unchanged. It needs parts 1 and 2 and the AI | The way out when the answer is "different" |

**What part 6 needs.** It can come any time after part 2.

- **One question to the AI** with the words, the declared names and the change of each wish, and never what a check expects. Three tries at most, each with the reason of the last failure, as in an update ([05](05-update-tester.md)).
- **One check:** the scenes of all checks one after the other, unchanged, with all their names. A check has 10 scenes at most. If that is not enough, or if two wishes use one record name with different keys, the answer is "can't be done", before anything is paid.
- **A new version** with a family of its own, because this is new code. So here everybody's records are copied when they join.
- **Then the runs of part 1** decide, as for any other version. The AI is never the one who says that it fits.
- Everybody whose wish went in counts as part of the build, so none of them can approve it.

### Where a version stands

`VersionRecord::sharing` has the state. The approval is a row of its own, and **both have to say yes:** `approval::stands` counts a version that is `Shared` without an approval for its build as refused. So a crash between the two rows never leaves a shared machine without an approval.

| Event | From | To |
|---|---|---|
| The wish was picked | private | candidate |
| Into the factory | candidate, factory failed, owner refused | in the factory |
| Every part passed | in the factory | waiting for the owner |
| A part failed, is unsure or did not run | in the factory | factory failed |
| The owner approves | waiting for the owner, owner refused | shared |
| The owner refuses | waiting for the owner | owner refused |
| The owner takes it back | shared | owner refused |
| An update made another build | any but private and owner refused | candidate |

Anything else is refused and changes nothing. Nothing goes into the factory a second time by itself. So an unsure test can't keep it busy for ever, and the owner may send the version in again.

**The current version** of a shared wish is the newest one of its family that is not private. An update tests its new versions as private ones, so until it is over, the old one counts.

## Are two wishes the same?

**The owner names two to six wishes** (starting value) of at least two people. Each has to be accepted, private, able to start, built for the live release, and built on the main app, because there are two levels only. The owner's own wish may be one of them: this approves nothing.

**Every version runs against everyone's check, its own too, twice,** each time in a fresh world. With three wishes that is 18 runs, with six it is 72. The check then looks for saved records **in the family of the version** and not of the check, because the code writes there.

| What the runs show | Verdict |
|---|---|
| Both versions pass both checks | The same. One is picked |
| One version passes everyone's checks | That one covers the others and is picked |
| Neither | Different. The owner may ask the wish builder for one version that passes all checks, unchanged |
| No version passed everything, and one that failed nothing has an unsure run | We don't know. Only the runs that can still change the answer are made again, when the owner asks for it |

One failure counts, whatever the other round says. If several versions pass everything, the first one in the owner's order is picked. The owner also sees which data operations each version made. They decide nothing.

This is evidence for the owner, not proof. A check that looks for a name its own wish invented fails on every other version of the same wish. The AI is therefore told to prefer visible text and saved records over invented names.

**"Different" will be common.** In first test 2, nine wishes with a check were built twice from exactly the same words (`evidence/first-test-2/RESULT.md`). 9 of the 18 runs against the other build's check passed. By the table above, 4 of the 9 pairs are the same, in 1 pair one build covers the other, and 4 are different. By our own reading, all failures came from names: the two builds called a button, a link or a heading differently. Wishes in different words can only do worse. So sharing needs the way out in the table, one version built for all checks. That is part 6.

## What approval means

- It covers one exact build: a **build hash** over the parent's build hash, the changed files, the check, and how the VM runs the app. Any change to them gives another hash, and the approval does not count for it.
- The click carries the hash that the owner saw. If the build changed in the meantime, the click is refused.
- **Only an owner answers:** somebody from the setting `owners`, with their own session on `manage`. The AI has no account.
- **Nobody approves their own wish.** That includes everyone whose wish or "yes" is part of the build. An owner who works alone needs a second person for their own wishes.
- **The factory has passed exactly this build.** The state alone is not enough: after an update, a refused wish has a new build that is still `owner refused` and never was in the factory.
- After a rebuild, people on that version get private forks of the new build until the owner approves again. They keep their feature and only the cost changes. The release is part of every build, so **each update ends every approval,** also when the change was carried over as it is.
- The owner can take it back at any time. The shared VM is retired, and people go to private forks.
- Refusing and taking back give nobody anything. So every owner may do it, also with their own wish. Taking back also works for an older build, because people whose new version failed can still be on it.

**Whose wish or yes is in a build:**

| Who | Why |
|---|---|
| The authors of all wishes that were named | Their check was part of the choice, also if another wish was picked |
| The author of any version of the family | An earlier build is still their wish |
| The author of any version with the same build hash | It is the same code |
| Whoever ever joined, also if they left | They said yes. The list only grows |
| Whoever uses a version of the family now, or one built on it | After a crash, the person's row knows of a yes before the ledger does |
| Whoever uses a version that the ledger doesn't know | We can't say that it is not this one |

Trying a version is no yes. An owner who approved may join later, and the approval stays. For the next build they need somebody else.

**What does not end an approval:** the one who gave it is no owner any more. Any other owner can take it back.

**A limit:** we know accounts, not people. An owner with a second account can approve their own wish.

## Carrying it out

`Shares` (`crates/sharing/src/shares.rs`) gathers the facts, asks the decisions, and saves what they say. The program has one of it. Whatever takes more than one write is an operation in the ledger ([Architecture](../ARCHITECTURE.md)), so after a crash at any moment it is finished or taken back.

| Call | What it does | After a crash |
|---|---|---|
| `compare` | Makes the runs, one after the other, and picks | Results that were written down count. At most one run is made again |
| `tidy`, every minute | Finishes what was cut off, puts wrong rows right, and sends the oldest candidate into the factory | The same again |
| `inspect` | The owner sends a version into the factory again | It goes on in the factory |
| `approve` | Stores the approval, then the state | Both, or the approval is taken back |
| `refuse` | One write | It happened, or not |
| `take_back` | Ends the approval, then the state, then the machines | It always goes forward. It is never undone |

**Safe at every moment:** the router and the fleet each ask for the approval of the build themselves. So the end of the approval is what counts, and everything after it may take its time. If the machine can't be removed now, the owner still hears "done": nobody comes to it any more, and `tidy` removes it later. Until then, a new approval of this build has to wait, because its machine would go away with the old one.

**`Ledger::set_sharing`** changes only the state of a version, and only from the state that we saw. An update and the wishes replace the whole row, and they say which row they have read (`replace_version`). If our change came in between, they get `Changed`, read the row again and decide again, so our change stays.

**One run** has a fresh world: the clean point of the version, and the test school of its release. The world is removed before the next one starts. If it can't be removed, the comparison waits, because otherwise the server fills up.

| What the run shows | It counts as |
|---|---|
| Every step passed | Passed |
| A step failed, or the check can't be used on this version's pages, or the router would show the page to nobody | Failed |
| No answer, a run that was cut off or took over 120 seconds (starting value), no room, no world, any trouble of our own | Unsure |

**Comparing the same wishes again** gives the old answer and costs nothing. Only after "we don't know" are runs made again, and only those that can still change the answer. **Right before it picks,** it looks again whether all wishes can still be named. The runs take minutes, and meanwhile an author can have left or an update can have come.

**What waits for what:**

- One comparison or visit to the factory at a time, because each takes the room of whole machines.
- Neither begins while an update is open. That includes the time until it is cleared up, because its new versions are private until then.
- Answers of the owner don't wait for a comparison. Two answers about the same version do wait for each other.

**The factory** is a port. Whatever a version does, also silence, is in its report. An error is our own trouble and says nothing about the version: it stays in the factory, and the next `tidy` asks again. A report about another build passes nothing.

**The ledger file** gets a table `shared_wishes`, which makes it format 2. A file in format 1 is changed when it is opened, in one transaction, and keeps all its rows. **`control` and `first-database` don't do that:** a ledger in format 1 has a live database and a stored school from before the two columns for a trial ([02](02-data-service.md)), and nobody can read the people in them any more. So they refuse the file at the start and leave it as it is (`SqliteLedger::open_without_upgrade`). The ledger of a run that is over can still be looked at, in both formats: `tree-show` only reads it (`open_to_read`).

## The shared VM

- It starts from the version's clean point, never from a used fork.
- It serves many people, so every request needs a pass for its person. The doorman's answer alone says only which VM it is.
- **It forgets as much as it can:** PHP starts clean for every request, with no worker mode, no shared data cache, no sessions and no lasting connections. The app runs as an ordinary user, and its files are read-only, `/tmp` too. The guest could lie about this, so the marker test checks it from outside.
- When it is busy, more copies start, up to a limit. Copies share no state, so any copy can answer any request.
- It is replaced by a fresh one once a day and after a number of requests (starting values).

**The marker test:** Alice's test data holds random words. We run Alice's journey, then Bob's, then both mixed, on one machine. If one of Alice's words appears in Bob's pages or saves, the version fails. A planted fault that keeps the last page in a file must be caught, otherwise the test itself is broken.

**Notes for the owner:** a text search lists everything in the change that could keep or send data, such as static variables, file writes, shared memory, sockets and `eval`.

**The remaining risk, stated openly:** while the VM answers Alice, its code can read everything Alice may read. Approved code that hides this well could still show it to another person. Review and the marker test lower this risk and do not remove it.

## Joining

`joining::offer` decides, and `Joins` (`crates/sharing/src/joins.rs`) carries it out. Each answer is **one write to the person's row**, so nothing can be left half done and no operation is needed. The router starts the machines, with the first page.

**Who may try it.** The first line that fits is the answer:

| The person | Answer |
|---|---|
| None of the named wishes is theirs | It is not for them: nobody has run their check on this version |
| It is their own wish, or they use it, or something built on it | They have said yes already |
| Joined once, and does not use their old wish now | The same. They go back without a trial |
| The current version has no approval for its build, can't start, or doesn't work with the live release | It is not shared |
| An update is not cleared up yet | One moment |
| Anybody else whose wish was named | They may try it, for 7 days (starting value) |

- **A trial always runs in a fork of its own,** also of a shared version. Only the yes brings them to the shared machine.
- **After the start we look again.** An owner's no or an update can come in between. Then the trial ends at once.
- **A yes needs the approval too.** If it was taken back during the trial, the yes is refused and says why, and a no ends the trial.
- **One trial at a time.** Own wishes and shared versions are tried through two parts of the program. So the database itself refuses a trial while one of another version runs, and the person hears that they have to answer that one first.
- **The answer names the trial that the page showed,** so an old page can't answer a later trial. The first answer counts.
- **Not yet so in the code:** Before `Joins` is connected, its yes has to look whether the trial with that epoch is of the version in the click, as `Openings::yes` does, with a test that is red without it.

### What happens to the small records

**Small records belong to a wish family.** A rebuild keeps the family. A shared version has the family of the wish that was picked, so its author has nothing to copy.

**Nothing is copied before the yes.** A trial lasts for days, and the person goes on using their old version. A copy from the first day would bring back a tick that they have removed since. So the trial looks through to the old records, as they are at that moment. In the shared family it shows the first of these:

1. what they saved or deleted in the trial
2. the record in the family of their old wish
3. the accepted record in the shared family, from an earlier time there

The yes makes exactly this the accepted records, in the same transaction. The no leaves nothing behind. **The old records stay** until their private version is removed, so going back loses nothing from before.

| Their old wish | What the page says before the trial and before the yes |
|---|---|
| Keeps no records | Nothing |
| Every kind that it keeps is also kept by the shared version, with the same name and the same pattern of keys | They come along |
| Any other case, also if no build of it is left | They start empty, and the old records stay |

- **The old wish** is the one that they use now, also below something built on it. If they use none of the named ones, it is the first one of theirs in the owner's order.
- Whoever joined, went back, and uses their old wish again is offered the trial again. Only so do the records come along that they have made there since.
- A list of renamed records from the owner is not built. Until then, other names mean starting empty.
- **A limit:** we compare names and keys, not what is in a record. The check of their wish has passed on this version, and that is all we know about it.

### Going back, and coming again

- Anybody may leave at any time, to the main app or to a version that is theirs.
- **Theirs** is what they wished for or once joined. Whose wish was only named has to try it first.
- This needs no approval. Without one, they get the same version in a fork of their own.
- **Who joined is kept in the ledger,** because the row names only the version of now. `Joins` writes it down before it says so. After a crash, whatever writes down the other yeses does it, before the person can leave and before an update moves anybody.

## Building on top

- A personal layer is a version whose parent is a shared version. It is made like any other wish, always runs in private forks, and nobody else sees it.
- **Not possible yet:** nobody has decided to allow it, and that needs tests of its own. What it waited for before is there: a wish keeps the hashes of its parent's files (#41). Until it is decided, whoever uses somebody else's version reads why in place of the form, with a link to choose another app. A form from before they joined is refused: they keep what they typed, and nothing is written down. `Joins` may be connected only when the form does that.
- **A shared version is built on the main app only.** What people build on top of it stays private.
- If the shared parent changes, its layers are rebuilt and checked like any other version.
- Whoever joins leaves the layers on their old version behind. They can go back to them.

## Done when

- [ ] Three people move from private forks to one shared VM, and the map shows one machine in place of three.
- [ ] One of them adds a personal change on top, and the others do not see it.
- [ ] Neither the AI, nor the author of the wish, nor a matched person can approve. Tested by trying.
- [ ] A click on an old build is refused, and so is one on a build that the factory has not passed.
- [ ] The marker test passes, and catches the planted fault.
- [ ] Saved ticks survive joining the shared version, and going back. A tick that was removed in the old version during the trial does not come back with the yes.
- [ ] Whoever's wish was not named can't try it, and whoever only tries it is on no shared machine.
- [ ] A changed patch ends the approval, and the people go back to private forks.
- [ ] Taking back an approval moves everyone within one request each.
