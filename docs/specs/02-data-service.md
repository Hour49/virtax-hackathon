# 02. Data service: doorman, passes and permissions

**Job:** be the only way to the data, and give each caller only what its person may see.
**Code:** `apps/doorman`, `crates/access`, `crates/adapters/postgres`. **Needs:** 01 for the machine table.

## The two parts

**Doorman** runs as a virtax host service, at one fixed address that every VM can reach.

1. It accepts a request and takes the caller's address from the connection itself, never from a header.
2. It asks the worker `WhoIs`. No answer means that the request is never passed on. If the worker says that nobody has this address, or fails, the caller hears "refused" (403). If it only takes too long, nobody has said no, so the caller hears 504 without a text: the app then says "we don't know" and not "you may not", and one slow moment of ours does not count against a version ([05](05-update-tester.md), "An error page can be our own silence"). The answer is never kept for the next connection, because addresses are used again. It asks **twice:** when the connection is accepted, and again before it passes the request on. If the two answers differ, it refuses. Otherwise a fork could send half a request, be removed, and have the rest counted as the next fork on its address. The pass names its machine too, so this is a second lock.
3. It removes any identity headers the caller sent, adds the VM's ID, and forwards the request to `control` on the server's local address with a shared key.

It has no other logic, so it rarely changes. **To confirm live:** that a host service can open a local connection to `control`. virtax documents it as [a normal process on the worker](https://docs.virtax.dev/setup/services).

**Access** lives in `control` and decides.

## The pass

The router signs it when it **forwards** a page request, not when the request arrives. A request that waited during an update therefore gets a fresh pass. The signer and the checker are the same process, so the key is random, made at start and kept in memory only.

| Field | Meaning |
|---|---|
| person, version, epoch | Who, on what, as of when |
| release | Which release of the app this was signed for |
| machine | The only VM that may use it |
| action | Which user action this is. See "Repeated saves" |
| expires | 60 seconds after signing (starting value) |

A pass also dies when its page request is finished. The 60 seconds are only the backstop.

## Who may use which version: one row per person

| Field | Meaning |
|---|---|
| version, epoch | What the person uses now |
| trial_version, trial_epoch, trial_until | What they are trying, if anything |
| trial_copies_from, trial_copies_to | For a trial of a shared version: the wish families whose records it reads, and where the "yes" copies them |
| last_epoch | The highest number ever given out. It never goes down |

Everyone has a row, also people on the main app.

| Event | One transaction on that row |
|---|---|
| Start a trial | Raise `last_epoch` and give it to the trial. The current version keeps working |
| Yes | Raise `last_epoch`. The trial version becomes the current one |
| No, or time is up | Clear the trial fields. An old trial pass can never fit a later trial |

**What a trial may save:** it reads the person's real data and saves the small records of the *new* wish. Every other save is refused with a clear notice. A "no" can then be undone completely. The router shows the notice, because the app hears only "refused".

The person may already have records of that wish, for example when they try a rebuilt version. So a trial keeps its own copy:

- **Reading:** the trial's own record if there is one, otherwise the accepted one. Old ticks are visible in the trial.
- **Deleting** is remembered as "deleted", so the accepted record does not show up again.
- **The current version** sees only the accepted records, all the time.
- **"Yes"** makes the trial's records and deletions the accepted ones. **"No"** throws them away.
- **A trial of a shared version** also reads the person's records of their old wish, as they are at that moment, and only the "yes" copies them ([06](06-sharing.md), "Joining").

**One trial at a time:** while a trial of another version runs, a new one is refused in the same transaction. A new trial of the same version takes the place of the old one.

## The decision

Every line must hold, in this order. The first that fails ends the request, and its name goes into the log. A repeated save gets its old answer only after all these checks.

1. The VM is in the ledger, and it is running, not retiring.
2. The pass has a valid signature and has not expired.
3. The pass names this VM, and the VM runs the version in the pass. The main app has the reserved name `main`.
4. In a private fork, the person is the one the fork belongs to.
5. The release is the current one. The version and epoch match the person's current pair, or their trial pair before it runs out. On the main app, the epoch of the person's current version is right too, because everyone may fall back to it. **For a save, this is checked in the same database transaction.**
6. The operation is one the app is allowed to use.
7. The app's own rules allow it for this person.

The VM only ever learns "refused", never why.

**At most 4 data requests of one page run at once** (starting value). One more is refused at once. Otherwise a hostile page could answer one click with thousands of saves and hold all connections of the database, and everyone else would wait.

## A read has 1.5 seconds

The doorman waits 2 seconds for `control`. If `control` does not know that, a stall ends in the doorman: `control` sees only a connection that closes, and nobody learns what the request waited for. So `control` gives up first.

- **1.5 seconds in all for a read** (starting value), from the moment when the whole request is here: the ledger, the connection to the database and the statements together. After that the read is given up, and the machine hears "refused", as always.
- **Never for a save.** Cut off, nobody would know whether it was done. So `control` never gives a save up. **The doorman still can:** its 2 seconds hold for every request, and when it hangs up, `control` drops the save where it is. What the person reads then depends on how far the save got. **As soon as the ledger has answered,** the page counts it as uncertain, and the person reads "Was it saved?" with what they typed, whatever the app says. They read that too if the save was still waiting for a connection and nothing was saved. **While it still waits for the ledger,** nothing is saved, and the page counts nothing: if the app answers with a status from 500 on, as the class app does, the person reads the same page of ours, and otherwise they see what the app says. In a test world, a save that has no answer yet after 1.5 seconds is our failure as long as it has none, so it costs a version no try. One that got as far as the store stays uncertain, which costs no try either.
- **An answer that is there when the time ends counts.**
- **The page remembers it,** and the router asks when the page ends ([03](03-router.md), "When the data takes too long"). Only what counts as a request of this page is remembered: its pass, from its machine. A call with a strange, changed or old pass can't mark somebody's page.
- **Only our own limit counts as "too long".** If the caller closes the connection, nothing is remembered, because a version can do that itself.
- **One line in the log for each read that was given up,** with the machine, the operation, what it waited for in that moment (`ledger`, `connection` or `statement`), and how many milliseconds it spent in the ledger and in the database. It has no key, no pass and nothing that somebody wrote.
- **For a page in a test world,** it is a failure of ours and never the version's.

Only the store knows whether it waits for a connection or for a statement. `Access` opens a `tracing` span for each read, with an empty field `waits_for`, and the store fills it in. So no port changes for it, and a store that says nothing leaves `database`.

**A read that is given up keeps its connection until the database has answered,** or for 15 seconds at most. Then the connection is closed, and never used again. So there are never more than 16 connections, also in a stall. The other side of it: if 16 reads were given up and the database still stands still, nobody gets a connection. A new read waits for one and is given up after its 1.5 seconds. A save waits in the same line, first come, first served, and after 2 seconds the doorman ends it, as above.

### Rows of the ledger from memory

A data request reads one machine and each version in the chain. Every call to the ledger stands in one line, also behind the commits of others. In run 12 of golden path 2, on 24 December, a page got our error for it: a read had waited 1.5 seconds in that line. So the SQLite adapter answers these reads from memory (`crates/adapters/sqlite/src/memory.rs`). The rules:

1. **Only `machine`, `version`, `approval`, and the lists of all versions and all updates.** Everything else stands in the line, also the list of machines. A list is remembered only as the whole table that was read, and never put together from rows.
2. **The memory knows an answer or says "not known".** Whoever finds "not known" stands in the line, and then reads the file. That a row does not exist is never remembered.
3. **From the call of a write until its end, its row and the list of its table are "not known".** That holds for each write of its own when two of them wait, and also when nobody waits for the write any more. Whoever asks stands in the line, behind the commit.
4. **A write never puts a row into the memory. It only makes it forget,** after the commit and before its caller hears the answer, and also after an error or `Changed`. The next read brings the row from the file. If that fails, whoever asks hears that the ledger is unavailable, and is refused.
5. **After a start the memory is empty.** A crash between the commit and the memory therefore leaves nothing old.
6. **Only the thread that has the file fills the memory.** If it breaks, nothing is answered from memory any more. No file may have two open ledgers in one program: each would miss what the other one writes. `crates/layers/tests/one_ledger.rs` looks where we open it.

What it must never do: let an old epoch or a machine that is gone pass, not for one moment.

**The tests:** `crates/adapters/sqlite/tests/same_program.rs` runs on a real file, with every write of the port except the journal of operations. The ledger's thread is stopped in the commit, after it, and in the middle of the answer, and each time another caller reads the row and its lists. The same with a write that nobody waits for any more, with an answer that is lost, and with a thread that breaks. `apps/control/tests/shell/held_commit.rs` asks for data through `control` while the commit of somebody else stands still. **Two things have no test:** a file that can't be read any more after a lost answer, and the time on a slow disk. **Two rules have none either, because nobody can see them from outside while a file has one ledger:** that "does not exist" is never remembered (rule 2), and that the row is forgotten after the commit and not before it (rule 4).

**What still waits:** a page that wakes or starts a machine, because that writes, and the first read of a row after a start and after each write of it.

## One save, one transaction

1. **The gate.** Take a shared lock, then read the `gate` row: is saving open? A pause takes the same lock alone, so it waits for running saves by itself. The gate is stored in the database, so a pause survives a crash.
2. **The person's row** is read and locked. Version and epoch must fit.
3. **Rules about rights:** may this person do this at all? The rows these rules depend on are locked.
4. **The repeat record** is written. If it already exists with the same content, the stored answer is returned. If the content is different, the save is refused.
5. **Rules about content,** such as one hand-in per task, the limit for a sender ([Long lists](#long-lists)), or a limit on small records. They come after the repeat record, because otherwise a second click on "Hand in" would be refused although the work was saved.
6. The change and its answer are saved together.

We tried this order in a throwaway Postgres 16 container on 23 December 2026. Two lessons: the pause needs an *advisory* lock, because busy savers kept an ordinary row lock away from it for more than 10 seconds. And the person's row needs `FOR SHARE`, because with a plain read a late save slipped through. This has not been tried on virtax.

## Repeated saves

One page can save several times, and a person can click twice. So a save is known by **person + action + step**:

- **action:** the router computes it from the form's random ID, the address and the content. **The router makes that ID** and hands it to the page. Forks of one point can repeat "random" numbers, and two equal IDs would swallow a real save. The same form sent twice is one action. Edited and sent again, it is a new one.
- **step:** the app's data client numbers its saves 1, 2, 3 within a page request.

We keep these records for 24 hours (starting value), and for the 60 seconds that a pass can live: a form that is sent in its last second can still save then. After that, each save deletes up to 20 old records of the same person. There is no job that goes through all of them.

**One person saves at most 5,000 times in 24 hours through one version** (starting value), because each save leaves a record and a version decides how often it saves. The count is for the person *and* the version, so a hostile version can't use up what the person may save in the normal app. Saves in test worlds don't count, because their database goes with them. It is taken before the database is asked, and lives in memory: a restart begins again. A repeated save doesn't count and still gets its old answer at the limit. The machine hears the same refusal as always, and the person sees our page in place of the app's answer.

## Operations, not SQL

Each app brings a **data contract**: a list of typed operations and the rules on them. For the class app, for example:

| Operation | Rule |
|---|---|
| `GET /v1/me` | The person themself, and `now`: the time the app must use |
| `GET /v1/assignments` | Classes the person belongs to |
| `GET /v1/submissions` | A pupil sees their own, a teacher their class's, a parent their child's |
| `POST /v1/submissions` | Pupils, for themselves |
| `GET`, `POST /v1/messages` | The person is a sender or a receiver |
| `GET`, `PUT`, `DELETE /v1/extras/{family}/{key}` | See below. Refused if this wish family is not in the version of the pass |

**Contracts have versions.** When an update changes the data format, the contract gets a `v2`, and `v1` is kept for old versions if it can still be answered correctly. Rules belong to the data, not to the contract's version. A new privacy rule therefore also protects against old code.

## Long lists

Nobody can delete a message. If a list that is too long were refused, one hostile version could make the teacher's list unreadable for good (#111). So a list of messages or assignments always has an answer, and nobody can fill the list of somebody else quickly. All numbers are starting values.

1. **Size is counted on the stored text that a person typed,** in bytes of UTF-8: the text of a message, or the title and the instructions of an assignment. It is not counted on the JSON, so every contract cuts a list at the same item.
2. **A list of messages or assignments has the newest items within 1,000 items and 400 KiB.** It starts with the newest and ends before the first item that doesn't fit; an older and shorter one behind it stays out. "Newest" goes by `created_at` or `sent_at` and then by `id`, which we set. It never goes by a deadline, because its author chooses that. The list is then sorted as always.
3. **A sender may save 50 messages and 72 KiB of them in 24 hours,** and a teacher as many assignments. Each kind has a count of its own. It has the sender's items to everybody and through every contract. The 24 hours go back from the save, and an item that is exactly 24 hours old doesn't count any more. **An item from after the save doesn't count either.** That happens in a test world: it has the fixed time of the invented school, and a copy of the live data in it was written later. Otherwise whoever has sent 50 messages since that time could send none in any test. Over a limit, the save is refused and nothing is saved. 72 KiB, because the longest assignment that the contract allows has 66 KiB and has to stay possible.
4. **Hand-ins are never cut.** The page of hand-ins takes a missing one for "not handed in", so a shorter list would say something false about a pupil. Over 1,000 items or 5 MiB, the list is refused. Hand-ins don't count for a sender's limit, because there is only one for each task and pupil.
5. **What this person may not see is left out first** and doesn't count, and neither does what a filter leaves out.
6. **The limit for a sender comes after the repeat record.** A repeated save gets its old answer and doesn't count. Two saves of one sender in the same second can't both be the last one that is allowed. The time of a save is taken before its turn comes, so if two of them, a second or more apart, are done in the other order, the later one is not counted for the earlier one. That is one item too many, and it can only happen to saves that run at the same time.

The app hears only "refused", as always. The form for a message and the one for an assignment will name the limit, and the list will say that it shows the newest ones. Both come after the result of first test 2 is published.

## An older contract on newer data

After an update some people still use a version that was made for `v1`, while the data is already in the new format. There is one database and one set of rules. A contract only says how a row is written down.

1. **The store looks at the data, not at the release.** In the same transaction it finds out which format the data has. This also works in the time between the change and the switch.
   - `v1` works on the old and on the new data.
   - `v2` on data that has not been changed is refused like an address that we don't have.
2. **Rights and privacy first, then the shape.** The store first leaves out the rows that this person may not see. Only then does it filter, count, apply the limits of a list ([Long lists](#long-lists)) and give the fields the names of the contract. Something hidden leaves no empty place, no number and no error of its own.
3. **An answer in `v1` is complete and right, or refused.** There is one exception, and it is the same in every contract: a long list of messages or assignments has only the newest ones ([Long lists](#long-lists)). What `v1` has no field for is left out if the answer is still true without it. If not, the operation is refused in `v1`. A save in `v1` never gets a guessed value: either there is one that is right for every `v1` save, and the contract says which, or it is refused.
4. **A contract takes only its own fields.** A field of the other contract is refused, also when we could translate it.
5. **Repeated saves are known across contracts.** Person, action and step name one save, whichever contract it comes through. The contract is part of the content. So the same save sent again through the other contract is refused and changes nothing: its old answer would have the wrong fields.
6. **Small records are the same in both,** with one limit.

**The change itself** is SQL that is part of our program, and a release names it by its hash. It runs with the gate closed, in one transaction together with its line in `migrations`. A crash at any place leaves the old data whole, and the change can be made again. A second run after a successful one is an error and changes nothing. A read that meets the change in this moment gets the right answer or a typed failure. If the answer to the change is lost, nobody repeats it: the update goes back to its point ([05](05-update-tester.md)).

**A new name for an operation** is written down with the reason why it is the same operation. The list is a proposal until the owner has read it.

For the class app, `guests/class-app-v2/CONTRACT.md` says what differs.

## Extras: small new data for wishes

"Let me tick off steps" needs to save ticks, and the app has no place for them. A wish may therefore keep small records of its own:

- Each record belongs to **one wish family and one person**. A family is one wish with all its rebuilds. Nobody else can read it, not even in a shared VM.
- At most 1,000 records of 4 KB per wish and person (starting values).
- The limit also holds for the result of a "yes" or of joining a shared version. If that would go over it, the "yes" is refused with a clear message and nothing changes, so the person can delete something and try again. Records are never dropped silently. Someone who is over the limit can still change and delete records; only a save that adds one is refused.
- They do not belong to the machine or the version. They survive rebuilds and updates. Moving to a shared VM is in [06](06-sharing.md).
- They cannot change the app's real data or anyone's rights.

Wishes that need more, such as data shared between people or work at a set time, are not supported at first. We tell the user so.

## Done when

- [ ] Two forks call the doorman and are told apart, on real virtax. **This is the first live test of the project.**
- [ ] A fork is removed and another gets its address. The first person's pass, replayed from there, is refused.
- [ ] A fork sends half of its headers and is removed, and another gets its address. The request is refused.
- [ ] Every line of the decision has a test that fails when that line is removed.
- [ ] A hostile version runs every attack in [09-evidence.md](09-evidence.md) and gets nothing.
- [ ] A save with an old epoch is refused, also when the switch happens at the same moment.
- [ ] A pupil hands in, and the same form is sent again: they get the first answer, not a refusal.
- [ ] The same save sent twice is applied once. Two different saves of one page are both applied.
- [ ] Tick 1 is accepted. In a trial the person unticks 1 and ticks 2. The current version still shows only 1. After "no" it shows only 1, after "yes" only 2.
- [ ] A "yes" that would end with more than 1,000 records is refused, and nothing has changed.
- [ ] A trial works before the person says yes. After a "no", its pass is refused.
- [ ] A read that takes longer than 1.5 seconds is given up, its page knows it, and one line in the log says what it waited for. A save is never given up.
- [ ] There are never more than 16 connections, also when reads are given up while the database stands still. When it goes on, or never does, the places are free again.
- [ ] A page view can't save, with any operation of any contract and whatever the app sends.
- [ ] A pause waits for running saves, also under constant load, and is still in force after a crash. Tested on real Postgres.
- [ ] A test world cannot read or write the live database.
- [ ] After a change of the data, every operation of the older contract gives a right answer or is refused, and what is private stays private through each contract. Same tests on the fake and on real Postgres.
- [ ] A person who sends as much as they may doesn't make anybody's list unreadable. A list over a limit has the newest items, hand-ins are never cut, and two saves at once can't both be the last one that is allowed. Same tests on the fake and on real Postgres.
- [ ] The change runs on a filled database, crashes at each step, and loses nothing.
