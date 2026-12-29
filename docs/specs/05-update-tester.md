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

A switch whose point takes too long goes from `switching` back to `ready`, and comes again later (see "Switch").

Until `switching`, live users are not touched, apart from the short pause for the copy. If the plain new app fails the owner's own checks, the update stops there.

## The run

`updates::run` ties the parts together. It is a function over the ports, and its only state is the update's row in the ledger. `Updates::go_on` does **one piece of work** and says how it stands, and the owner can answer an open question meanwhile ("The owner is asked first"). Work on different versions side by side is planned and not built ("What runs side by side"). The program calls it again until the update is over. Every call first ends what was cut off: `Copier::recover`, then `Switcher::recover`, then it removes the test worlds that a crash left behind.

| Piece | Written down before it acts | What a restart finds |
|---|---|---|
| Begin | nothing. It is refused while another update is not cleared up, and if there is no room for it ("Is there room for it?") | the row, `planned`, or none |
| Copy | the copier's own operation | the point, or nothing. It takes another one then |
| New main app: base, database changes on a copy, the owner's checks, and a comparison with itself | nothing. All of it can be repeated | `copied`: the same base, and a fresh world |
| One try of a version | `TryBegins` with its number, and `GoBegins`, because one try can begin up to three times. The build of the try before is removed first, because the row forgets it now | the same try again. The go that was cut off is used up. The new version's ID follows from the update, the old version, the parent's build and the number, so whatever the first one left is found and removed first |
| One round of tests | `TestsBegin` with its number, and the two pages before "a person decides" | the answers so far. What is missing comes in the next round. The one that was cut off is used up |
| The question to the owner | nothing. It follows from the answer of the comparison | the same question. No answer never switches |
| Who has saved something since the copy? | who is tested again, in the same step as the number of the new copy. The copy is taken after that | the same people without an answer. If the copy with this number is not there, it is taken first |
| Go to the switch | who uses which version now | `ready` |
| Switch | the switch's own operation | see "Switch". **Before it, the run asks the live database whether the old release is really live.** If not, the update stops, and nobody's pages are held. If the new main app can't be had, or the point takes too long, the answer is "not now", and the switch comes again after the usual pause. The owner sees why and can stop the update |
| Clear up | nothing. All of it can be repeated | `done` or `stopped`, not cleared up: it does all of it again, and `cleared_up` comes last |

**The worlds.** Each world of an update is a fresh copy, nearly always of the live data. Only checks have the invented school, those of wishes and those of the owner ("Which data a test has"). In a world with the live data and the new app, the run changes the database and makes the new release live there, while its gate is still closed. The switch in that world also gives the test people of the check the version that runs there, and then the gate opens. In a world with the old app nothing is switched. There the gate opens first, because nobody can be moved while it is closed, and then the test people are moved. No world is used for two versions, and none is there when the piece is over.

**Which versions come along.** The ledger says who may return to a version, and not the person's row. Whoever said yes to a version can go back to it, also when they use the main app or another wish today. So an update carries over:

- every version that is `accepted` and has a build, unless a newer one of the same wish family is accepted and its build is for the live release. While an update is tested, its own new versions replace nothing yet
- every version that somebody uses, whatever the ledger says
- the versions that these are built on

**Somebody can be on a version that has no build any more:** they went back to it just while an update was clearing up. Nothing can be carried over for them, and they must not hold up everybody else. So the update leaves that version out, and at the switch this person gets the main app and is told, like everybody whose version could not come along. A version that has a build and is built on one without a build is something else: that can't happen, so the ledger is damaged, and the update waits.

**`accepted` alone gives nobody a version.** A new version has the state of the old one from its first moment, before any test, and one that failed is there until the update is cleared up. So whoever lets a person go back to a version asks `choice::may_return` right before the move. It says no to a new version until its update is cleared up, and to every version between the switch and then. It asks `choice::works_with` too, because `may_return` says nothing about the release: the build has to be made for the live one, or the finished update to it has found exactly this build safe.

**The author of an accepted version is one of its real people**, if they are still in the school, so their records are looked for too. After the switch, whoever was on the main app stays there and hears nothing about a version, because it was their own choice. They can return to the new version. This has a price: each accepted wish is tested in every update, also when nobody uses it now.

**One round of tests** of a new build, for whatever has no answer yet: its own check, the checks of its parents, and the owner's checks; then the comparison, in five worlds; then the records of each real person, in two worlds for each of them. A world that was not ready in time goes on starting and takes up room, so the run removes it too. It ends at the first failure, because the next try is new code. Whatever people save after the copy was taken is not in these tests. That is looked for at the end of them ("Whoever saves during the tests").

**A check leaves nothing behind for the next one.** Each check of a wish, its own and those of its parents, has a fresh world to itself, one after the other. A wish that puts a message away passes its own check by doing that, and an owner's check that looks for this message afterwards would fail, although the wish works (found on virtax, 24 December 2026). Another order would only turn it round. The owner's checks share one world: they are written to leave room for each other, and the plain new app has passed them like that. This costs time and no more memory, because one round never has two of these worlds at once. Other versions can have theirs meanwhile ("What runs side by side").

**Which data a test has.** The check of a wish was written and frozen on the invented school ([04](04-wish-builder.md)). It may count a whole page, or say in which order the tasks stand. On live data that is wrong as soon as somebody else sets a task or writes a message, although the version is right. So other people's data could keep somebody's version from coming along (found by reading, 25 December 2026; three of our ten wishes have such a check). Every release has an invented school of its own, because its base is made with it, and its data have the shape of the new release. The checks of wishes run there:

| Test of a new version | Data |
|---|---|
| Its own check, the same check without the wish, the checks of its parents | The invented school of the new release |
| The owner's checks, all of them, on the plain new app and on each version | The invented school of the new release |
| Those of the owner's checks that only read, once more | The copy of the live data |
| The comparison, the new app next to itself, people's saved records | The copy of the live data |

- **How such a world is made.** From the school's point (`Base::school`) in place of the update's point. It is on the new release already, so the run changes no data there and switches nothing. It opens the gate, moves the test people of the check to the version that runs there, and the check begins. It belongs to the update like every other world, so the same calls remove it, also after a crash.
- **Its gate is open from the start.** Nobody paused that school before its point was taken (`schema.sql` opens the gate). "Saving is not paused in the copy" (`NotPaused`) is a rule for the copy of the live data only: there it proves that no save was cut in half. A world of the invented school must not ask for it: the fakes keep that gate open too, because a fake that closes it would hide this until the first run on virtax.
- **Why the owner's checks too:** anybody who can write a message could stop every update for everybody (found by reading, 25 December 2026). Our check for messages expects that one sentence is not there, and the repository is public. And a test world has the fixed time of the invented school, so whoever has sent 50 messages since then can send none in a copy of the live data, and the check that sends one failed. That needs no bad intent.
- **Which of the owner's checks run on both.** The code decides it from the steps, and nobody sets a mark. A check that types something, counts, says an order or expects that something is not there runs in the invented school only. So does one that finds a link, a heading or a row by its text: the title of a task is a link and a heading, so a second one can fit. A label is the app's own, and a number (`data_id`) is there once. One without any such step only reads what was there before, and nobody can change or delete that in the app. It runs in both, first in the invented school, and has to pass in both. In each of the two, the owner's checks share one world, and the first world is gone before the second is made.
- **Why a reading check stays on the live data:** nothing else notices a database change that spoils old rows. The plain new app shows the damage as well, so the comparison takes it for what the release does, and the new app next to itself shows it twice. So a release needs a check that only reads old rows, by their numbers. Ours is `pages.json`.
- **It opens addresses, and follows no link by its text.** The list of tasks has a link with the title of each task, so a task called "Messages" made two links fit. The links of the menu are followed in the checks that type.
- **If the plain new app fails one of them, the update stops,** and the owner reads which one: its number in the release, scene and step, the page that it opened last, and on which data. "check 2, scene 1, step 9, on /messages, in the copy of the live data". After a link or a form nobody knows the address, so the page is left out.
- **An old row can fall out of its list** when 1,000 newer ones or 400 KiB of newer text are there ([02](02-data-service.md), "Long lists"). A reading check that looks for it there fails on the live data then, and the update stops. On the page that looks the same as a row that the database change has lost. So the owner looks. If the row is only too old, the release gets a check that no longer looks into the full list, but where nothing falls out: another invented person can have a shorter list. The hand-ins of one task are never cut either, but their page also looks for the task in the list of tasks. A check that names newer rows doesn't help, because it also runs in the invented school, and that has only the rows of `contracts/seed.json`. One person needs six days for it, and with six days of long messages they can stop an update anyway (`docs/KNOWN.md`). **Later:** compare the old rows in the database itself, before and after the change, without the app.
- **A check on live data opens no page that loads all hand-ins of a person** (found by reading, 25 December 2026). That list is refused over 1,000 items or 5 MiB, and nobody can delete a hand-in, so every update from then on would stop. Two classes of 25 pupils are there after 21 tasks. In our app these pages are "Assignments", "Upcoming work" and "Submissions". `pages.json` reads the same old rows on the pages of single tasks (`/assignment?id=N`), which load the hand-ins of one task. `work.json` opens the three pages in the invented school. **The price:** nobody notices if one of the three breaks only with live data.
- **What is lost for the owner's checks:** a page that works with invented data and breaks with live data only when somebody types there. The comparison plays the same steps for each wish and for the new app next to itself, but it does not know what is right.
- **The look at the plain new app** ("Whose fault is it?") runs the owner's checks by the same rule. Otherwise the same message would turn each trouble into a "not now" without end.
- **The proof for a new label** (#144) asks the check with its old labels on the app that the new version is built on, like the check without the wish. So it runs in the invented school too, and has the 120 seconds.
- **If a page breaks only on live data,** the check does not see it. The comparison does: it plays the steps of the same check in the copy of the live data, in all five worlds, and an error page or another text in place of the right one is a failure there. It sees less than the check did in one case: a step that needs something of the invented school, such as the title of a task, can't be done in a school without it. Then no world does it, and the page that it leads to is not compared. That is no difference, but nobody has seen this part of the wish with live data ("What nobody saw with live data"). And what a check saves in that copy has the fixed time of the invented school. In a list that is full it is older than all the rest, so no world shows it, and nobody reads that.
- **Both versions wrong in the same way** is no difference, so nobody notices it. That is so today for every page that the check does not look at.
- **What the next try hears** stays as it is: the step, the reason and the page, and no text of a page. With invented data the text could be told, as when a wish is built. That is a change of its own.
- **Somebody of the check is not in the live school.** The check itself no longer needs them. The comparison and the test of the old version do, and they stay unsure without them. The owner's checks need theirs even before that. So a school without our invented people still can't be updated with these checks.
- **The old version** ("Is the old version still safe?") is still tested on the copy of the live data only, with its own check and with the owner's checks of both releases. A check that counts can fail there and call a safe version unsafe. Then its people get the main app, which is the harmless mistake. In the invented school nobody would notice that the old code can't read somebody's real data after the change, because this test has no comparison.
  The price: the same message makes every old version unsafe or unknown. Then everybody whose new version did not pass gets the main app until it does. No update stops for it, and nobody loses a wish.
- **What it costs:** for the checks of wishes as many worlds as before, one after the other. For the owner's checks one world more, on the plain new app, in each round of a version and in each look. The worlds of the invented school save the database change and the switch. No new point is made.

**What nobody saw with live data** (decided 25 December 2026, with both sides). If no world could do a step of the wish's own check, all tests can pass, and still nobody has opened that page of the wish with live data. The verdict of the comparison stays "the same", because nothing is different. But the version goes live only after the owner has read it:

- **The recorder names the first such step** of the journey `check`, in our own words: "journey check, step 2, on /assignments" (`NotSeen::check_step`). The steps behind it can't be done because of it, so they are not named. Steps of the owner's journeys never are: they are about the app, and not about this wish.
- **The version waits, as with a question.** Its result is "needs a person" until the owner has read it, so its people, its old version, a restart and "go on without an answer" are as with every question. The answer is stored with the build. There is no "no", and the run refuses one: another try would have the same check. Whoever does not want it goes on without an answer or stops the update.
- **The owner reads one list.** The page of the update names each such wish with its step, and has one button for all of them, "I have read this". It is no question for each wish: whoever answers ten times "I can't see anything wrong" soon reads none of them. The button counts for the list that was shown, so the form says which builds were on it. A wish that has joined it meanwhile still waits, and the owner reads the new list. A wish that is built on one of them is tested after the yes, so it can come in a second list.
- **If a page looks different too,** or the check proves nothing, the owner is asked about that as always, and reads the step there as well.

**An error page can be our own silence.** The class app says 502 when it gets no answer from our data service, and also when the code of a wish breaks. If our doorman gave up before `control` had the request, `control` knows nothing about it, so nobody can tell the two apart (found on 24 December 2026). So a page with one of these three statuses counts like no answer: the first one proves nothing, and a second round that ends at the same place counts.

- **In a check:** a step that fails on such a page is a silent one, whatever the step looked for. The reason and the page stay as they are, so the next try still hears that the page was broken. If another step fails on any other page, the check has failed at once. A check that expects one of these statuses passes as before.
- **In the check without the wish** (below): such a step is no answer, whatever failed after it. Otherwise our own silence would look like the proof that the check needs the wish.
- **In the comparison:** a world that shows such a page is silent from this step of the journey on, if the status isn't as the five worlds should have it. If the old app has such an error there both times, only the version can be silent: a version that hides an error of the app has still failed at once.
- **While somebody looks around:** we did not see all of this app. The other pages are still opened. In the plain new app it means that our server can't give a fair test now, so the round is given back. Only the test of people's saved records looks a second time at once ("Extras of real people").
- **The price:** a version whose code breaks a page needs one more round in each try before it has failed. And if the plain new app always shows such an error on a page that it links to, the update says "not now" again and again, until the owner stops it. The owner reads that a page of the plain new app gave no answer. And a wish that repairs such a page of the app stays unsure, because its check without the wish ends on the error each time.
- **Only pages of an app.** Our own pages never count here, also not "The app is starting" (503): a test visit goes to the machine and not through the router. A machine that does not run yet is not reached, which is the first row of the table.

**A whole check has 120 seconds** (the number of the first build, [04](04-wish-builder.md)). A version can answer each page just before the limit for one page, and a check has up to 200 steps. That would be 97 minutes for one check, and everybody would wait for their version. So every check that an update runs ends after 120 seconds. The clock is asked whenever the check goes on, so it is at most one page late.

| Where the time is over | Then |
|---|---|
| Its own check, one of its parents or the owner's, on the new version | As no answer in time: unsure the first time, if our server is quick enough. The second round fails this part, and the next try hears that the pages are too slow |
| The check without the wish | Unsure |
| The check with its old labels, before a try that gets a new label | No clear answer ("The proof") |
| On the old version | Nobody knows if it is safe |
| The owner's checks on the plain new app | "Not now". One that can't be used there is something else: the update stops, and the owner reads why |

**Does the check still prove something?** The check of a wish was frozen because it failed on the app without the wish ([04](04-wish-builder.md)). A new release can change that: it does the thing by itself now, or it shows the words that the check looks for. Then the check passes on every rebuilt version, also on one that has lost the wish. So after its own check has passed, the run asks the same check once more **without the wish**: in a fresh world with the invented school and the app that the new version is built on, which is the plain new app or the new version of its parent. Only both answers together are "its own check has passed", and only then it is stored.

| The check without the wish | Then |
|---|---|
| Fails, by the rule of the first build (`CheckRun::without_the_wish`) | Its own check has passed |
| Passes, or fails only where that rule says that it proves nothing | **A person decides.** The other tests go on, so the owner is asked once, about everything. Nobody is switched before a yes. After a no there is no other try, because each one has the same check. Without a yes, its people keep the old version if it is safe, otherwise they get the main app. The wish is kept |
| No clear answer: a step without an answer, whatever failed after it, a run that was cut off, a check that can't be used | Unsure. It uses up the round and costs no try, also if the same step is silent twice: it was not the version that said nothing. After the third round the version stays unsure |
| A failure of our own | The round is given back ("Whose fault is it?"). If the wish is built on another one, that one ran there too, so the plain new app is looked at first |

- **Stored as** `OwnCheck: LooksDifferent`. The owner reads why ([03](03-router.md), "Two pages side by side"). The person hears that we could not test the new version completely (`NotSure`), or that it came along.
- **Not in the comparison's world of the new app.** The comparison plays the steps of this check there, but looks at no expectation. A check leaves something behind, so if it ran there before, the comparison would find a difference that is none, and after it, the check would find what the journeys saved.
- **What it costs:** one more world with two machines, and one run of the check, for each build that has passed its own check. On virtax, a check that passed took 3.0 to 17.3 s with its world (six in three live runs of 24 December 2026, nested VM on a busy desktop, not for publishing). It comes between two other worlds of the same version, so it needs no more memory.
- **How often it will ask:** none of the checks of first test 2 passes on the plain release 2 (`evidence/first-test-2/RESULT.md`). So there the owner hears nothing new.
- **Limits.** It is asked after the build. If the release does the thing by itself, the change often fits nowhere, and the AI has had its three tries before anybody could ask. And a check with several expectations counts as useful when one of them fails, as at the first build.

**A label that the release calls something else.** A release can bring a list that a person has read: "Colour" is now "Shade" (`label_renames` in [contracts/release](../../contracts/release/README.md)). The check of a wish finds a field, a form or a button by its label. With the old text it would fail on every new version, also on a right one. The frozen check never changes. What runs is made from it and from the labels that were put in, and these stay with the build (`SavedCheck`). So each build is tested by the check that fits its own release:

| Where | Which check |
|---|---|
| A try | The check of the old build, with the labels of the list put in. It goes into the new build and into its hash |
| A round of tests: its own check, also without the wish, and the checks of the versions that it is built on | Those of the **new** builds |
| The comparison | In A, A2 and A+ that of the old build, in B and B+ that of the new one. Only labels differ, so a step is the same step everywhere |
| The test of the old version | Those of the old builds |
| The owner's checks and journeys, in every world | As they are written. They belong to the release that the update goes to, so the list changes nothing in them |

With the old check in all five worlds, neither B nor B+ could send a form with such a field, and **that would count as "the same"** although nothing was saved.

**The list counts only for the release before.** A version that is still on an older release keeps its check as it is.

**The proof.** The list can be wrong: the new app still has the old label on another page. So before every try whose check gets a new label, the run asks the check **with its old labels**, in the app that the new version will be built on and without the wish ("Which data a test has"). At each step that gets a new label it has to find nothing (`not_found`), if it comes that far.

**A form says only what is wrong first,** and that can be something else: a choice or a field that only the wish has. So in front of each form that gets a new label stands the same form with this one label alone, and only this copy answers for the label. It looks only into that form, so the old text elsewhere on the page doesn't count. The whole form still comes after it, because a later step can follow a link by a text that was typed there. A copy that finds nothing ends its scene, so of two new labels in one form only the first one is asked.

**A row or a form that is there twice says nothing about the label** (`ambiguous_target`), because a step looks for them first. So "twice" means the old label only if a form is found by this same label, without a `within` there, or if a step that only looks has no `within`. A label that has found the form is there, also if the row of a field in it is there twice.

| The old check, at the steps that get a new label | Then |
|---|---|
| Finds nothing at each of them, finds something twice that need not be the label, or never comes that far | The try goes on. The new version still has to pass its check with the new text |
| Anything else at one of them: the label is there, or it is there twice | The old label is still there, so the list fits only half. The try is used up, and no AI is asked |
| No clear answer: a step got none, or an error page that can be our own silence, or the run was cut off, or its 120 seconds were over, or the check can't be used there | Nobody knows. **If the plain new app ran there:** "not now", and we look at it ("Whose fault is it?"). If it has no trouble, the go counts, so after three goes the version stays "unsure". **If a wish ran there:** the try is used up, if our server is quick enough |
| A failure of our own | The go is given back ("Whose fault is it?"). If a wish ran there, the plain new app is looked at first |

- **A wish that brought the new text itself** can't get the label: its page would have the label twice, and nobody could say which one a step means. The try is used up. Nothing has to run for that.
- **No build is ever tested with two lists.** A try reads the list from the release, and a release never changes: with another list it has another ID. A round of tests takes the check from the row of the new version, also after a crash. If a build comes back with another check than the one that was ordered, that is a failure of our own, and nothing of it is stored.
- **The AI never hears of the list.** Its question has the names as they were frozen. If the last try was used up because of a label, the owner reads which one, and the next question names neither text.
- **Why an unclear answer of the plain new app has a limit:** the steps come from the wish, and some end in the same way each time, such as a link that leads out of the app. Without a limit, one wish could hold up the update for everybody.
- **What it costs:** one more world with two machines for each go at such a try.
- **What it can't see:** a wrong pair, where the old text is really gone and the new one belongs to another field. Only the person who reads the entry can. What stands behind the wish's own link, because the proof runs without the wish. And an old label if something else in the step is there twice, such as two rows with the same words, two forms, or two buttons in a form that is found by its heading or its ID.

| The owner reads on the line of the version | When |
|---|---|
| Its check looked for "Shade" in place of "Colour". | Its last build has a label that was put in, one such sentence for each |
| Try 1 did not pass: the new app still has the label "Colour" where its check needs it | The proof found the old label |
| Try 1 did not pass: the new release has a label that this wish brought itself: "Shade" | The wish declares the new text |

**"We don't know" has a limit.** It costs no try, so a hostile version could keep an update busy for ever: it switches its machine off in another place each time. So each build gets three rounds (starting value). After that it stays "unsure": its people go to the old version if that is safe, otherwise to the main app. An old version that is still unknown after three rounds counts as unsafe.

**"Not now" has a limit too, for each version.** A version can end its own machine while it is built again, or keep our database busy during a visit. To us that looks like a failure of the platform. If it cost nothing, one hostile version could hold up the update for everybody, for ever. So each try begins three times at most (starting value, `MOST_GOES`). Each go is stored before it begins, like a round. When the third one comes to no end either, the version stays "unsure", and the update goes on without it. This costs no try, and no later try begins.

| What went wrong | It counts as |
|---|---|
| Nobody knows which app gave no answer or too large a page; a machine could not start, was not ready in time or was gone during a visit; the check can't be used | Unsure, **if our server was quick enough** (below). The round goes on with the next part, and it is used up |
| **Only the tested version gave no answer in time**, in a check or in the comparison | Unsure the first time. If a second round, in new worlds, ends in the same place, this part has failed, and the next try hears where (`VersionEvent::Silent`). The place is stored, so it counts after a restart too |
| **Only the tested version showed a page with the status 502, 503 or 504**, and the check did not ask for that status | The same as no answer in time (below) |
| Only the tested version gave an answer that the router would show to nobody (`NotShown`), or too large a page | It is the version's fault. In the comparison this try has failed at once. A check says `page_too_large` or `request_failed`. It counts there like no answer, so it takes the second round |
| The plain new app gave no answer, also when it is compared with itself | "Not now", as often as it happens. The owner can stop the update |
| The plain new app shows a page in the owner's check that is too large for our tests (`page_too_large`) | The update stops, and the owner reads which page. Asking again would not change it |
| The plain new app differs from itself | The update stops, and the owner hears where |
| The check has to type into a field, and in this app it is a list or a box (`CheckError::NotTyped`) | The code is at fault. This try has failed, and the next one hears that such a field has to be a text field, in the words that the first build has for it (`TEXT_FIELD`). What the check runner says tells what the check does, so it goes only into the log. In the plain new app it stops the update, and the owner reads it |
| Postgres refuses a database change of the release (`StoreError::Refused`: severity ERROR, and a code that is about the change), or the release names a change that this program does not have | For the plain new app the update stops, and the owner reads the code. In a later world it is "not now", because it has worked before |
| The database could not be reached during a change, or said nothing about the change: a lost connection, a time limit, no room, a lock that somebody else holds (classes 08, 40, 53, 57, 58, F0 and XX, and 55006 and 55P03) | "Not now". The world is thrown away, and the same comes again in a new one. A moment without a connection says nothing about the release |
| Anything else: the database, the ledger, the fleet, the platform, no room | The call ends with "not now". Whether the round or the go counts is decided below |
| The program ended | The round or the go is used up, because the version could be what ended it |

**Whose fault is it?** After "not now", the run gives the round or the go back (`RoundGivenBack`, `GoGivenBack`) if the failure was ours. What a round had found out stays in any case.

| What failed | Whose it is |
|---|---|
| The ledger; reading the release; no room; removing something; the world of a main app; the database in a world before anybody opened a page there, so its changes, its switch and its gate, and the question who is in the school; `NoBuild::Ours` (below) | Ours, for certain. Given back at once |
| Building the version (`NoBuild::NotNow`); starting its machine in a test world; the database during a visit; the test of the old version; a check of a wish that gets no clear answer in the plain new app before a try ("The proof") | The version can cause it. **We look at the plain new app** |

**While a version is built again,** `NoBuild` says which of the two it is. No code of a wish runs in the machine of a main app, so trouble with it is ours if it can be over a moment later. What stays the same however often we ask keeps the limit of three goes. Otherwise the update would wait for it for ever. The question who is in the school has no limit, although a damaged row stays damaged. It is the same for every version, so a limit would leave all of them behind, and only the owner can repair it.

| Where | `Ours`: given back at once, without a limit | `NotNow`: we look at the plain new app |
|---|---|---|
| Asking the AI | It is busy, the money for it is used up, or nobody can ask it now (`Unavailable`) | It refuses the question. What is in the version can be why |
| Reading a main app: the new one, the old one for the merge, and the one that `Rebuild` reads | The ledger, no room, still starting. Virtax says "not now", has no room or gives no answer, or the machine is gone | It has no clean point (without the old one, the same try asks the AI) or another base, it can't start, or virtax refuses |
| Publishing the new version. The change runs there, and the wish below it too | The ledger, and no room in the fleet | Everything else that costs no try, also "still starting" |
| Removing what a go has left | Always | |

**The look at the plain new app** asks for the same without the version. If that works now, the failure counts against the version. If anything in it fails, it was ours:

1. Everything of this version is gone first: its test worlds, and what the go has built. Otherwise its machines could take the room that the look needs.
2. The fleet makes a clean point from the new main app, without any change (`Fleet::publish`). It is what `one_try` does last, and what a hostile version can disturb.
3. A test world with the new data starts, with the plain new app in it.
4. The owner's checks pass in it.
5. Everybody of these checks looks around in it, and that is quick enough ("Is our server quick enough?").

The look decides nothing else. If the new app fails a check here, the update does not stop: it passed the same checks before any version was built, so we don't know. Its clean point has an ID of its own that follows from the update, so the next look and the clearing up find what a crash left.

**So a failure of our own, also slowness, costs nobody their version, as long as it lasts until we look.** While it lasts, the update waits and answers "not now" each time. That has no limit, and the owner can stop the update. The price: if one version is hit three times by failures of ours that are over a moment later, it is left behind, although nothing may be wrong with it. Its people are safe, and the next update tries again.

**Is our server quick enough?** Every limit in time is measured with our clock: 2 minutes to look around, 10 minutes for the comparison, the time for one page and for the start of a machine. A slow server reaches them too, and to us that looks like a slow version. But a version can be slow on purpose. So before the first "we don't know" of a round is written down, for a new version and for an old one, before somebody's saved records count as lost, and before a try is used up because another wish gave the proof no clear answer, we ask the plain new app in the same way:

1. Everything of this version is gone first, because its machines could be what makes the server slow.
2. A fresh test world with the new data starts, with the plain new app in it, and nothing else of the update runs.
3. Each person of the owner's checks looks around in it, one after the other.

| What we see | Then |
|---|---|
| Each of them was done in a quarter of the time that a version has: 30 seconds (starting value) | The server is quick enough, so it was the version. The round counts, as before |
| Somebody took longer, or a page gave no answer | The server is too slow. The round is given back, and nothing about this part is stored: a silence here is neither the first nor the second one |
| The world did not start, or anything else in the look failed | The same, because nobody knows how quick the server is |
| More addresses than we open, in good time | Quick enough. Many pages are no slowness |

A quarter, because a wish adds pages, and two people look at the same machine at once in the test of an old version. On virtax in a nested VM, one app took everybody of the checks together about 25 seconds at most (24 December 2026, an upper limit worked out from the time of a whole test, not for publishing).

One look is enough for a round. After it, the other parts that say nothing count without another one. If every answer is clear, nobody looks. So a hostile version costs us one more world for each of its rounds, and its rounds have their limit as before.

The owner reads: "Our server is too slow for a fair test now: the plain new app took 41 seconds for one person, and 30 is the most." No person and no page is named.

**What we can't tell apart:**

- **The server was slow, and is quick again when we look.** This counts against the version, like every short failure of ours. One such round is no harm, three are.
- **The new app beside the old version was slow at the same moment.** That proves nothing, because both use one database, and the old version can keep it busy. If we believed it, a hostile version could hold up the update for ever.
- **Something outside of the update makes the server slow,** also a private machine that somebody uses just now. While that lasts, the update waits. We chose this, because a limit here would cost everybody their version at once, and a waiting update harms nobody. The owner sees why it waits, and can stop it.

To give something back, the run reads the row again, because the failure may have been a save whose answer got lost. If that fails too, the round or the go stays used, like after a crash.

**Is there room for it?** The comparison has five test worlds at the same time, and no piece of an update needs more. If they don't fit, the answer would be "no room" each time, for ever. So `Updates::begin` asks the fleet first (`Fleet::free_room`), and refuses. Nothing is written down then, and nobody's saves are held.

- **What it needs** comes from the sizes in the settings of the fleet: five times an app machine and a database machine. With the starting values that is 5 x (256 + 512) = 3,840 MiB. How many worlds there are stands beside the comparison, in one place.
- **What is there** follows both rules of [01](01-fleet.md), "Room". Forks that are idle count as room, because the fleet puts them to sleep, or removes them, when it makes a world. Asking puts nobody to sleep and keeps nothing free.
- It is always five, also when nobody has a version yet: somebody can say yes to a wish a moment later.
- If the platform can't say how much room there is, no update begins.

The owner reads: "An update needs 3840 MiB of memory at the same time, and the server has 2304 MiB. So no update has begun."

**Does the release have more steps than we play?** The checks of its owner and all journeys are counted when the owner presses "Begin" (`WithFacts`), and a release with more than 2,000 is refused with both numbers. Until 28 December 2026 nobody counted before the copy. The first update of the second app had 1,066 steps where 400 were allowed, and it tried again and again without an end. The recorder still counts, as a second wall.

The room can still go away later, when many people come. Then the update waits as before, and the owner can stop it.

**When it is over**, also when it was stopped:

1. After a switch, `cannot_start` is set for each old version that has no new one that passed and is not known to be safe. That includes one that was accepted in the last moment and is in no test. This comes first, so that nobody can go back to it while the rest is cleared up.
2. A new version that passed becomes a candidate for sharing again, if the old one was shared.
3. The test worlds, the point of the copy and the pages that were kept for the owner go away.
4. The clean points of versions that nobody uses go away. **These count as used:** the version of everybody's row, also of a running trial; every accepted version, until a newer one of its family is accepted and works with the live release; and every version that one of these is built on. The next update still needs such a one: the files of the versions on top are made from its change, and they are compared with it. The row of a version stays, without its build.
5. If the update stopped, all new versions and the new release go away, unless that release is live.

The tries end with the update. The wish itself is always kept.

**What the people see.** Everybody hears in one sentence what the update did with their app, and why their version did not come along, if it didn't ([03](03-router.md), "What a person hears after an update"). The run stores who used what just before the switch (`used_before`), and the router compares it with the person's epoch. The reason follows from what the row of the update has about the tests, so nothing more is stored for it. Somebody who took up a version in the last moment before the gate closed goes to the right place too, but hears only that the app was updated. Whoever was on a version that has no build any more hears that we could not test it completely (`NotSure`), like everybody whose version was in no test.

### What runs side by side

**Built today:** the worlds of the test of one old version run side by side, and the owner is asked first. **Not built:** work on different versions side by side, and the records of several people side by side. What this part says about them is the plan.

In the fifth live run (24 December 2026, nested VM, one run), an update with three wishes took about 30 minutes, and at most 5,376 of the 7,934 MiB of the server were declared (counted from the sizes). The three wishes took 1,748 s one after the other, 1,412 s of that for the tests of their old versions. Most of this doesn't need each other.

**The rule:** what doesn't need each other runs side by side, as far as there is room. Everybody gets the same result as one after the other, with the same reason, whatever is finished first.

| Side by side | One after the other |
|---|---|
| The work on different versions | The work on one version: a try, its round of tests, the test of the old version. The next step follows from the answer |
| The worlds of the test of one old version | A version and what it is built on: the child waits until its parent has a build that passed |
| | The new main app, and the look at it when something is unclear ("Whose fault is it?"): nothing else runs then |

**When something ends, the next work begins at once,** and does not wait for the slowest. A call of `go_on` ends when nothing runs any more. So with only one version, it still does one piece. If the work on one version has to wait, for example because the AI is busy, the others go on, and only then the answer is "not now". `go_on` says "it waits for the owner" when everything else is done, as before. The question itself is open earlier ("The owner is asked first").

**The answers of one old version count in the order of its worlds,** and not in the order in which they come. If the first world says "we don't know" and the third says "unsafe", the answer is "we don't know", because one after the other the third world would never have been made.

**Room.** The sizes that virtax counts decide, not the memory that is really used ([01](01-fleet.md), "Room").

- **A step takes the room for all its worlds at once, or waits.** The comparison needs five. If two comparisons had three worlds each and waited for more, both would wait for ever.
- **The worlds of an old version need each other less:** each of them comes to its end by itself. So that test takes as many at once as fit, at least one, and the others follow when one is gone.
- **First asked, first served,** and what is asked at the same time goes in the order of the versions. Nobody overtakes, also not with a small world: otherwise a comparison could wait as long as small ones come.
- **People come first.** Only a step that runs alone may put an idle fork to sleep for its worlds, as before. Every other one takes only what is free, and leaves room for one app machine for each person who uses or tries a version and has none awake, and for one more. So test worlds that are there side by side never keep somebody out of their app.
- With little room, everything goes one after the other, as before. "No room" is an answer only for a step that is alone. Beside others it waits until one of them has ended.

**Trouble beside others counts against nobody.** A version can be slow, end its machine or bring down our program, and then we don't know whose fault it is that something next to it did not come to its end. So:

- **A clear answer counts,** wherever it was given: passed, failed at a step, not usable, looks different, safe, unsafe.
- **An unclear one counts only if the version ran alone:** no answer, a machine that did not start, a failure of ours, or the end of our program. What ran beside something else is given back, its go or its round, and nothing is asked again beside others: from then on this version goes **alone**, for the rest of the update. This is stored together with what is given back.
- Whatever goes alone comes last, when the others are done, one version after the other, and also the worlds of its old version one after the other. There, the limits count as before: three goes and three rounds.
- **If the program ends,** everything that ran side by side is given back at the next start, and goes alone. If only one was running, its go or round is used up, as before. So the row says what runs side by side before it begins. A version that ends our program each time does it once beside others and three times alone. Then the update goes on without it, and the others have lost nothing.
- The worlds of one old version run beside each other, too. If one of them gives no clear answer, the same round does all of them again, one after the other, and only that counts.

**After a stop or a crash no world is left,** however many there were: all of them are made for the update, and the next call removes them first.

**What remains.** All worlds share the processors and the disk of one server. A hostile version can make everything beside it slower, as much as one machine of its size can. An app that then shows an error page of its own has failed its check, and we can't see that it was only slow. It costs a try, of three. The look at the plain new app does not run beside others, so it can't tell. How much faster an update gets is not measured yet: the processors are shared, so it will be less than the room allows.

**Order of building:** first the worlds of one old version side by side, because that saves most and changes no row. Then the owner is asked first (the next part). Then the versions side by side, with the room and the rule about trouble. Then the records of several people, two worlds for each: they took 30 s in the live run, but a wish that thirty people use needs thirty times two worlds.

### The owner is asked first

In the fifth live run, 335 and 479 s went into the tests of two old versions whose new builds only waited for the owner, who then said yes. After a yes, nobody needs the old version. So the owner is asked first, and the old version is tested meanwhile (owner's decision, 24 December 2026).

- **The question is open as soon as the comparison says "a person decides"** and nothing else of this round failed. `Updates::results` has it (`Stands::asks`), also while something runs. The owner can answer at once, whatever runs then.
- **The test of an old version that a yes would make needless comes last,** after all other work: that of the version itself, and that of each version built on it, because those wait for the same answer. So it takes no time from anybody, and often it is not needed at all.
- **A yes ends this test at once.** It also ends the look at our server's speed that belongs to it. Its worlds are removed before the call of `go_on` ends, and its round is given back, because we ended it and not the version. If the parent is built again later, the version may need a new test.
- **A no waits for it.** The answer is stored at once. The test goes on where it is and does not begin again, and the next try begins after it, because the work on one version is one after the other.
- **Until we know it, the owner reads that we are still checking whether the old version can stay,** and never a guess. That is so until the test gave an answer or its last round is over. Then the owner reads what happens without an answer: the people keep the old version, or they get the normal app.
- **Nothing switches while an old version that somebody would stay on is not tested.** "Go on without an answer" is refused until then. A no, too, leads to the switch only after the test.

**Both write into the same row.** So whatever is stored, by the run or by the owner, reads the row again just before and changes only what it is about. One store works at a time. After each one, the run looks whether the people of the old version that is being tested can go to a new one now, or whether a new one can be built for them. Then the test ends. `plan::work` can't say that: in the last round it names the test no more, although it is running. For the same reason, the run itself knows whether a round is going on, and the owner reads "still checking" in the last one too. The other calls stay as they were: while a piece is running, nobody can begin an update or go on without an answer.

**After a crash** the answer is there or not, as it was stored. A yes that is stored keeps the test from beginning again, and the worlds are removed at the start, as always.

### Whoever saves during the tests

The tests of a version can take many minutes, and the owner can take hours to answer. People go on saving meanwhile. After the switch all of it is there, but nobody has looked whether the new version still shows it. So we know least about those who use their wish most.

**Before the tests are over, the run asks the live database who has other small records now than in the copy that they were tested in.** Only these people are tested again, in a new copy.

- **When:** nothing is left to build or to test, and no question is open. So it comes after the owner's answer, and also after "go on without an answer".
- **Who:** each real person of a version whose people would go to the new one. We compare all their accepted small records of this wish, the keys and the values: in the live database now, and in the copy, before anybody opened a page there. A record that is new, changed or gone counts.
- **Never by the time of a save.** A yes makes records count that were saved in the trial, perhaps long before the copy. And our clock can be set back.
- **What is stored** is one SHA-256 for each person and build, in the update's row. No key and no value, because a key can say something about a person.
- **Nobody has other records:** the tests are over, as before. No second copy is taken.
- **Somebody has:** their answers are taken back, and a new copy takes the place of the old one. That holds saves once more, for as short a time as the first copy. Then they are tested as before ("Extras of real people"): both worlds are made from the new copy, and nobody else is tested again. All other answers stay: the checks, the comparison, what the owner said.
- **The rounds of this build begin again,** because it had passed. Otherwise a version that needed all three would be left behind only because somebody saved.
- **What comes of it counts as always.** If the new version doesn't find a record, this try has failed for everybody who uses it, and the next one begins. If that one looks different, the owner is asked. Whoever said "go on without an answer" is not asked again in this update.
- **Then the run asks again,** because people save during this test too. **At most three copies are taken in one update** (starting value). Otherwise somebody who saves all the time could hold up the update for everybody.

**It never happens during the switch.** While pages are held, nothing is tested and nothing is compared.

**What remains.** Three times somebody comes along although their last saves are in no test:

- They save after the last look. That is the time of one last question to the database, and then until the pages are held. If the switch is put off, it is longer: from `ready` on, nobody looks again.
- They save during each of the three looks.
- They save something that no page of either version shows. That is no loss that anybody sees, as in the first test.

**After a crash** the row says which copy is the newest one. If it is not there yet, it is taken before anything is tested. A world is never made from an older one, and the old one goes away as soon as the new one is ready.

### Who calls the run

`OwnersUpdate` (`apps/control/src/updates/`) is background work that calls `go_on` until the update is over. The owner begins an update, answers, or stops it, and everything else goes on by itself, also after a restart: the ledger has the update, so nobody has to begin it again.

| `go_on` says | Then |
|---|---|
| Go on | The next piece comes at once |
| Not now | The next piece comes after a pause: 5 seconds, then twice as long each time, 5 minutes at most (starting values). It is the same piece again, unless that one has reached its limit. A piece that worked sets the pause back. The owner sees why, and when it is tried again. If our clock is set back meanwhile, the pause does not get longer. **While a copy or a switch is not over, people may wait, and only the next piece lets them in:** then the pause begins anew with 5 seconds, however long the update had waited before, and it is 10 seconds at most, as long as the router holds a page. If the ledger can't say whether one is open, it counts as open |
| It waits for the owner | Nothing happens until the owner answers, goes on without answering, or stops |
| Over, or no update | Nothing happens until the owner begins one. The owner's page says how the last one ended, from its row in the ledger |

**Each turn is one line in the log:** an update begins, waits (for the next try or for the owner), goes on after a wait, and is over. A line has IDs, the state and numbers, and never a reason: a reason can repeat what a guest or the AI said, so only the owner's page shows it. If the ledger gives no answer, the line has no ID, and nobody waits for it. If the owner's page is closed before "begin" has its answer, the line about the beginning is missing.

**A piece that panics counts as "not now".** Background work that fails too often is given up, and an update that nobody goes on with would stay open for ever.

**Stop does not wait for a test.** One piece can take many minutes, and nobody else can change the update meanwhile.

- While versions are built or tested (`copied`, `migrated`), the piece is dropped. For the run this is the same as a crash, and it is made for that. Then the update is stopped, and the run clears up. **A new copy may be taken in this time too ("Whoever saves during the tests"), and people wait for it.** So that copy ends first, and the piece is dropped right after it.
- In every other state, the piece ends first. It takes seconds, and in the copy and the switch people are waiting. If the switch has begun, the stop comes too late, and the owner is told so. We do the same if we can't read the state.
- **Once it was asked for, it is done,** also if the owner closes the page before the answer. Otherwise an update that somebody stopped could still switch everybody.
- If the ledger fails and nobody waits for the answer any more, the stop is tried again after the same pauses, and no piece begins before it is done. An owner who is still there sees the failure and can press the button again.

While a piece is running, the owner can't begin an update or go on without an answer: the run says "busy", and nothing has changed. An open question can be answered ("The owner is asked first").

**If the answer to "begin" got lost,** the update may be in the ledger all the same. So the work looks there again after every failure of the ledger or the database, for "begin", an answer and "go on without an answer". Otherwise such an update would stand still until the next start.

**When the program ends,** the piece that is running may finish, within the time that a clean stop has. No other piece begins. A stop that the owner asked for before is still done.

## 1. Copy

1. The **router** holds new requests that save, and gives running ones 1 second to finish ([03](03-router.md), "The gate"). Reads continue. Then close the gate for saves in the **database** (see [02](02-data-service.md)). It is the last line of defence: whoever still saves is refused. Pause limit: 5 seconds for all of it (starting value), counted from the moment the router holds the first save. Otherwise open both again and try later.
2. Take a point of the database machine, and **wait until it is ready.** The capture call returns before the memory is taken: in our live test, saves sent up to 127 ms after it returned were in the copies. "Ready" is the only signal virtax gives. It took 0.2 to 2.1 s in 33 runs (seen in a nested VM, no measure of virtax's speed).
3. Open the database's gate, and only then let the held saves go. If the gate does not open, they stay held, and people get their text back after 10 seconds.
4. Start the test databases from that point, and **end all old connections in each copy first.** They hold their locks: in 60 of 60 copies the gate could not be closed until they were ended (we held a lock on purpose in every run).
5. The copies start with a closed gate, and only the update tester opens it. Whether saving is open is read from the `gate` row, never from the lock.

A copy starts with the memory of the live database, including its open connections. Nothing may use those: the data service always opens new ones to the copy's own address.

**One version at a time.** Every machine counts with its full declared size ([01](01-fleet.md), "Room"), so testing all versions at once would not fit. A, A2 and B are kept for all versions. Only A+ and B+ change. Before each version, the test databases start fresh from the same point.

## 2. Build every version again

Parents first. For each version:

1. Start from the clean point of the new main app, also for a wish on another wish. The new machine gets the files of all wishes on the way and of the new change in one go, each file once, as it is at the end. So nothing is built on the machine of another wish, and nothing of its memory comes along.
2. Carry the saved change over with a normal three-way merge: old app, changed app, new app. The files of all three come from the main apps and the ledger, and never from the machine of a wish (below).
3. If that fails, or the check fails, ask the AI to build the wish again. It gets the user's words, the old patch, the check's names, which step failed and what the page showed. It never gets the expectations.
4. At most three tries, each from a new fork.
5. A merge without conflicts is not enough. The version must still pass its check, which has to fail without the wish, the checks of its parent, and the owner's checks for the new release.

**Who does what.** The run of the update asks for **one try at a time** (`BuildAgain::one_try` in `crates/core/src/ports/updates.rs`). `updates::rebuild` does this one try: the merge, or else the question to the AI, and the clean point. The run does the rest:

| | One try (`updates::rebuild`) | The run |
|---|---|---|
| Counting to three | no | yes, written down before the try begins. A try can still fail long after it was built, for example in the comparison |
| Counting how often one try begins | no | yes, the same way |
| Checks | no | yes. They need a world with the new data, and the comparison uses the same one |
| The reason for the next try | gets it | keeps it in the ledger, so that it is there after a restart. **Without the text of a page and without what stands after the `?` of its address,** because the tests run in a copy of the live data. The address itself stays only if it is on the owner's list of pages. For every other one it says `/a-page-that-is-not-in-the-owners-list`, because a version chooses its own addresses and could write a word of a page there |
| After a crash | gets the same order again, and does not pay twice for the same question | retires what the first one left, then asks again |

**Where the files come from** (`crates/core/src/files.rs`). Whoever made a wish decides what its machine says about its files. So only a fresh machine from the clean point of a release's main app is asked for them: that of the new release in every try, and that of the old one in try 1. No person has ever used such a machine, and only the owner's code ran in it. The files of a wish are **made**: those of the main app, then the change of each build on the way up to it, from the ledger. Each build has to give exactly the files that it names, with the same hashes. The run looks up the way (`made_of`), and the try makes the files (`files_of`). **There are two lists.** The build names only the files that its own change makes (`Build::files`), so the next update can make them again. The fleet gets these and the ones of every build on the way (`NewBuild::files`), because it starts from the main app.

| | Something of it is gone | The files are not as they were built | The main app gives no files |
|---|---|---|---|
| The old side, for the merge | The same try asks the AI | The same try asks the AI | Ours or not now ("Whose fault is it?") |
| The new side, to build on | The update waits | Not usable, in each try, and no question is paid | Ours or not now ("Whose fault is it?") |

"Not as built" never means "later", because the ledger says the same tomorrow. The log names the version, the build and the file, and no line of anybody's code.

Try 1 is the merge. If it does not fit, the same try asks the AI. It also does so when the old side can't be made any more. The last step of a switch removes the clean point of the release before, so **that is so for every version that an update has left behind,** also for one on another wish: the next update can only ask the AI. Tries 2 and 3 always ask the AI. The answer is one of these:

| Answer | Then |
|---|---|
| Carried over, or rebuilt | The run tests this build. The ledger keeps which of the two it was, beside the number of the try (`Candidate::how`). If it fails, the next try gets the reason |
| Not usable | It costs a try. After the third one the version has failed. The owner sees the reason of each |
| No answer: the AI was asked, and nothing came back that we can use | It costs a try, because it may have been paid. It says nothing about the change, so the next question still names what went wrong before. The owner reads that there was no answer, and the log says for which version, in which try and of which kind. An answer that was cut off is "not usable": the next question says that it was too long |
| Not now: something could not be reached, and we don't know why, or it stays the same however often we ask | It costs no try. The same one comes again later, three times at most if the version can be the reason ("Whose fault is it?") |
| Ours: nobody can ask the AI now, a main app can't be read for a moment, or our own side has trouble ("Whose fault is it?") | It costs no try. The same one comes again later, without a limit |

The AI may not change the check. If the check itself no longer fits, for example because the page moved, that is a decision for a person.

## 3. Four-way check

Worlds: **A** (old), **A2** (old again), **A+** (old with the wish), **B** (new), **B+** (new with the wish). Each has its own database copy. We send all of them the same journeys, one step at a time, and record two things: the page, and the list of data operations. The second comes from our own data service, so the version cannot fake it.

**Compare in this order:**

1. **Clean the pages.** Parse the HTML into a tree and ignore attribute order and meaningless spaces.
2. **Find the noise.** What differs between A and A2 is a *candidate* for noise, on that page and in that place only. The kinds of noise we ignore, such as times and random IDs, are a short list that a person has read. **Never ignored:** rights, names, numbers that mean something, and how many saves were made. Noise that is not on the list makes the result "a person decides". **If the old app differs from itself where nobody can see it** (saves, reads, status, headers, whether a step is possible), the result is "unsure", because the owner can't judge that on a page. **A page that only the tested version makes too large or unreadable is "failed",** because testing again would end the same way. If it can't be read in another world either, it is "unsure".
3. **Sort the pages.** If A and A+ are the same on a page, the wish did not touch it.
4. **Untouched pages:** B+ must equal B, in content and in data operations. **The menu and the other parts that every page shares are compared on their own.** Otherwise a wish that adds a page would "touch" every page through the menu, and this strict rule would never apply. **Style files are compared too,** because a wish may change nothing else.
5. **Touched pages:** the locked check must pass on B+, and the wish must make the same difference: B to B+ like A to A+. If B+ runs, loads or opens something by itself that B doesn't have on that page, such as a script, a picture or a refresh, a person decides, because nobody recorded what it shows. **A mark of the wish has to stay at its record and in its column.** [KNOWN.md](../KNOWN.md) has the cases in which that can fail. A row without an ID is known by its words and by where they stand in it. If the release changes that list or table too, and nobody can tell which row became which one or which of two new columns is which, a person decides. The exact rules are in the README of the tests (`crates/updates/tests/compare`).

**Operations are compared as differences too.** A wish that saves its own records makes extra operations in both rows, and that is right. **Saves** must be the same exactly: what, for whom, how often, in which order. For **reads** we compare only what kind of data and whose, because a rebuilt wish is new code and may read in another order, or once more. **It may also read a list in smaller pieces,** such as the tasks of each class and not all tasks. A piece of a list that is right there is no other data. But if the whole list is gone and only pieces are in its place, nobody knows if they are all of it, so a person decides. If nothing is in its place, the version has failed, because a wish that is gone for one person looks the same. **The work of single pupils in place of a teacher's own list is no such piece,** so it has failed: the recording says that the list is the one of whoever asks, and not who is a teacher. A pupil's page that asks for another pupil's work would look the same. The exact rule is in the README of the tests. Release 2 may rename an operation or a field, so each release brings a short, reviewed list of old and new names. That is why the recording has one hash for each field and not one for all.

| Result | Meaning |
|---|---|
| Same | Passed |
| An untouched page differs | Failed. The reason goes to the AI for the next try |
| The wish saves something else than before, or reads other data: more than before, something that is refused, or data of a person or a class that is in no list that is right there. The same if a read is missing with nothing in its place | Failed. The same |
| It reads only pieces of a list in place of the whole one | **A person decides.** The two pages can look the same then, because nobody sees a read on a page. So the owner hears it beside them ("Side by side") |
| A touched page looks different, but the check passes and the operations fit | **A person decides, before the switch,** looking at both side by side. This is normal when the release redesigns that page |
| It names somebody whom neither A+ nor B names at this step | Failed. See "Names of people" |

**Names of people.** A rebuilt page can print more than it should of data that it may read: a teacher's page about one pupil also names the others who are missing work. Our data rules allow that read, because the right version needs it. So the page is wrong, and on a page that the wish changes anyway the comparison would only ask a person, who can't see a name in the source.

- **The rule:** if B+ has the name of a person at a step where neither A+ nor B has it, the version has failed. It is no question, because only after a failure does the AI hear the reason and repair it. Everything in the answer counts: text, attributes, comments and the shared parts.
- **The names come from the copy itself.** The five worlds are copies of the live data, so the recorder asks the database of the old world (A) who is in the school: once, before the first visit, and no operation of a version can change them. It is a small port of its own, `Names`. A page can't say who is a person.
- **Without the names, nothing is compared.** If the question fails, or nobody is in the school, that is our failure (`CheckError::NotBegun`): the update says "not now", no round is used, and no version is at fault. Otherwise the rule would find nothing, and nobody would hear of it.
- **These are names of real people,** and in most schools ones that we have never seen. So no name and no ID of whoever was named gets into the reason that the AI hears, into the log or into the row of the update. The reason says only that somebody was named.
- **A name is the whole name, as it is written there,** with nothing that is a letter or a digit right before or after it. The five letters that the app itself writes as codes (`&`, `<`, `>`, `"` and the apostrophe in O'Vale) are read as letters, the apostrophe also as `&#39;`, and in a comment too, where a browser doesn't read codes. No other code is read: a version that writes a name with codes for its letters gets past this rule.
- **No fault:** a name that A+ or B has at this step, wherever it stands there (so also a new person whom the release shows); the name of the person who looks, also if somebody else has the same one or a part of it (Maria Pop, if Ana Maria Pop looks; so nobody notices if a page names Maria Pop to her); and a name that this journey typed or chose in a form. For the pages of the check, that is what the check typed. **What a version saved doesn't count,** or it could save all names first and then show them.
- **If A+ or B has no page at this step,** nobody knows whom it would name, so the rule says nothing. What is said about missing pages stays.
- **It finds mistakes and no tricks.** It doesn't see an ID, a first name alone, a name with a tag in the middle or in another code, a result without a name, or a page that names everybody anyway. It doesn't look at the first build of a wish, because the comparison runs only in updates.
- **The price:** if a release shows more people on its pages, and the wish's own page rightly does the same, the version is stopped although it is right. The same happens if A+ writes a name in a way that this rule doesn't read, such as with a tag or `&nbsp;` in the middle, and the version writes it plainly. And if the old app shows a name at one visit and not at the next, the version can get the blame for it, where the comparison alone would ask a person.
- **A name can be an ordinary word.** If somebody in the school is just called Rose or Will, a version that writes this word where nobody else does is stopped, although it is right. It costs a try, and after three of them its people get the normal app. Nothing is built for this.
- **What it does to the forty planted lines** (one run, 24 December): F13 and F14 are stopped, no fault is lost, and the same 11 harmless changes are stopped as before (`evidence/faults/README.md`).

**Extras of real people:** the check uses test users with new records. So we also open the version as each of its real users, in their own copy, and look whether their saved records are still found. Otherwise a rebuilt wish could lose ticks without failing a check. This is `RecordsOfPeople`, in `updates::records`:

1. Ask the store of each world which small records of this wish family the person has (`LiveStore::records`, keys only). If there are none in the old world, the person has nothing to lose: passed, and nothing is opened.
2. **Look around** (below) in both worlds as this person. If a page there has an error that can be our own silence, look around in this world once more, and what the second look finds counts. An address that has such an error both times is broken in the app itself, so it has been seen. An address that has it only once decides nothing. **In the old version, a page that is broken both times hides records from us:** it counts as seen only if the old version finds all records of this person without it.
3. A record is **found** if the store has it in this world, and the version asked for it (`extras.get`, with this family and this key, allowed) while it made a page with status 200. The list of operations comes from our data service, so a version can't claim it. What the page says does not count.
4. Compare the two:

| What we see | Answer |
|---|---|
| The new version finds every record that the old one finds | Passed |
| One is missing, and we saw all of the new version | Failed |
| One is missing, and we did not see all of the new version | Unsure |
| We did not see all of the old version, or a page of it is broken both times, **and it did not show every record of this person** | Unsure, unless one is missing for certain |
| We did not see all of the old version, and it has shown every record of this person | The rows above decide: there is no other record that the rest could show |
| The person has records, we saw all of the old version, and it finds none of them | Passed, and one line in the log. Old records, such as last week's ticks, are often shown nowhere any more, and nothing can be lost that nobody sees. A key that changed is caught by the wish's own check |

The reason and the log name no person, no key and no text. The log line says how many records it was, so counting the lines says how many people it was. A key can say something about a person too.

**To look around** (`updates::crawl`) is to open `/` and then every visible link of the app, nearest first, each address once. It sends no form, so it can save nothing. A redirect counts as a link. Links that lead out of the app are left alone, and so are all links of a page with a `base`.

- **We did not see all of it** when a page gave no answer in time, or a limit was reached: 200 addresses or 2 minutes for one person in one world (starting values). The run then asks whether our server was quick enough ("Whose fault is it?"). After the first page without an answer it stops, so a slow version can't use up the time of each page.
- **A page that goes on without an end is turned once.** A calendar always has a link to the next month, so nobody can ever open all of it, whatever the limit is. The owner names such pages (`endless_pages`, below). On the way to an address there may be two of them, the address itself included. So from the month that the menu links to, the one before and the one after are opened, and nothing further, also if the way to the next month goes over a day of it. An address keeps the way with the fewest, also if that one is found later: what is opened depends on the links and never on their order, because another version can have another menu. All other links are followed as always. If an old version answers with an error (500 and above, but not our own silence) on such a page, it is unsafe: otherwise a version that breaks as soon as somebody turns the page would count as safe. **What stands further away is not looked at, so "safe" and "every record is found" say less for such an app.** A page that goes on without an end and that the owner did not name uses up the 200 addresses, and the answer is "we don't know", as before.
- A page that the router would show to nobody (`NotShown`, `TooLarge`), or that is too much to read, has been seen. The person would see nothing there either.
- A failure of our own ends it with an error, never with an answer.

**Who makes the recordings.** The real side of the port `FourWay` does, and ticket #47 builds it, because it is the first to need it. It plays the journeys through `Observations`, one step at a time in all five worlds, and gives the recordings to `updates::compare`, which has no I/O. The run records nothing: it makes the five worlds with the right data and people, throws them away afterwards, and gets one verdict and the reason for the next try.

**Which journeys.** First the one from the check of the wish: its steps that open, follow or submit something, in their order, without its expectations. Its ID is `check`. If the release calls a label something else, each world gets the step with the label of its own release, and it stays the same step. Then the pages of the check, for whoever plays without being in it (below). Then the journeys that the owner wrote for the app, on the pages as all this left them. A journey with somebody in it who doesn't use the version is not played, and its pages can show up as not opened. Journeys of real people are not played here at all.

**Who uses the version** in the worlds with the wish: the test people of the check, **and whoever made the wish**. The check can be about other people, and a rebuilt version can work for them only. Then its check passes, and the person who asked for it has lost it. The run says who it is (`Worlds::people`), and the recorder goes by that. Somebody who has left the school is left out, because no version needs its author.

**The pages of the check** (`check-pages`): the author opens each page where a step of the check ended, once, in the order in which they came. The owner's journeys know nothing of the wish, so they may open none of the pages where it shows. It only opens, so it saves nothing. If somebody may not see such a page, all five worlds say so, and that is no difference. Each step of the check counts once more for the limit below, because nobody knows before how many pages it will be. Where a place is named, it says "page 2 of the check as the wish's author sees it", because nobody wrote a journey with our name for it.

**One step at a time.** A step begins when all worlds are done with the one before. Within a step the worlds may be asked side by side, but each machine gets one request at a time. Each world finds the link or the form on **its own** page, with the form ID of that page. What a step means on a page, what a form sends and which redirects are followed is as in the check runner: at most five, always with a GET, and none that wants the form again.

| What came back in a world | It is recorded as | And then |
|---|---|---|
| A page, with any status | The page where the step ended, with all operations of the step: those of the redirects, of the page and of its style files | The next step |
| `NotShown`, or a redirect that nobody follows | `NotShown`, at the address that was asked for | The next step. Nothing can be followed or submitted from here, only opened |
| `TooLarge` | A page that is over the limit of the page reader. Its status is written down as 200, because nobody knows it | The same |
| `NoAnswer` | `NoAnswer`, with the operations of the requests before it in this step | **This world gets no request any more,** in no journey: nobody knows what was saved, so any later page could differ for that reason alone. Its run is cut off, unless this was the last step. The others go on |
| The machine can't be reached, or is not the app of a test world | Nothing | Its run is cut off, or missing if nothing was recorded yet. The others go on |
| The database or the ledger failed | Nothing | It all ends at once with that error. It is our failure, so the run of the update gives the round back |

**A step that can't be done** has no link, form, field or button that fits, or several, or one that leads out of the app. First every world that can do the step does it. Then each of the others opens, with a GET, the address where the step ended in the first world that could do it, in the order A+, A, A2, B, B+, and the step is recorded as not possible. If no world can do it, nothing is sent: each world records what it has in front of it once more, as not possible and without operations.

**The form ID** is another one in each world and on each page. `Observation` says which one the app was given with this request, and the recorder puts one fixed word in its place, wherever it stands on the page. So the comparison ignores nothing. The recorder still sends the real one with a form. Every other ID stays as it is, also one from an earlier page: the router would not take it, so nobody could save anything there, and that is a difference. If a page has our fixed word in it by itself, that is a difference too.

**Style files** are recorded whole, by the address that the page or the file names: those that the page links, and those that a `style` element or another style file imports, each once. They are found as a browser finds them, also with `..` in the address, which a link may not have (`contracts/check`). They are asked for as a browser does it, so they use up no form ID. A file counts only if a browser would use it, with a status from 200 to 299 and the type `text/css`. Otherwise it is not there. If one gives no answer, the step has no answer. If one is too large, or there are more than 20, the page is too much.

**Limits (starting values):** 400 steps in all journeys together for each version, 10 minutes, and 32 MiB of pages and style files for each world. The plain new app next to itself (below) may have 2,000 steps and 64 MiB for each world, in the same 10 minutes. The numbers differ because they are about different things: a version's comparison plays only the journeys of the people in its wish, comes again for every version and every round, and a hostile version can make each step slow. How long the 1,066 steps below take on virtax is not measured. Next to itself, the journeys of **everybody** are played, once for each update, and no version runs there. The second app has 60 people with a journey each, 1,066 steps with its owner's checks, and release 2 of the class app has 143. In containers on a desktop, those 1,066 steps took 23 seconds, and their pages had 27.9 of the 32 MiB in each world (one run, 28 December 2026, `evidence/team-app-update`). Pages grow with what people save, so with 32 MiB this app could not be updated any more some weeks later. With 61 MiB in each world, the program that compares took at most 334 MiB of memory, and 655 MiB if a page can be our own silence, because then everything is copied once more (`evidence/team-app-update/memory.sh`, one run of a program that was not optimized, pages from memory). If the plain new app is over one of its limits, the update stops with that reason: for the time, the owner reads how many of the steps were done. A second try would take as long again, and nobody has lost anything at that point. With more steps nothing is sent. After the time no new request begins, and the runs are cut off. A world that sends more than its share is cut off alone. So a hostile version can make itself unsure, and no more.

**What comes out.** "The same" is passed. "A person decides" is `LooksDifferent`. A cut-off run, a silent control and everything else that nobody knows is unsure, without a reason. The silence of the tested version alone is unsure with its place. A fault is failed with its place. If our own list of renames or of shared parts is wrong, that is our failure and an error, because testing again would not help and no version is at fault.

**The comparison runs on a thread of its own**, because large pages keep it busy for a while, and everybody's pages come from the same threads as the update. This is about both parts: judging the pages, and choosing those that the owner sees. If the update is stopped meanwhile, the work goes on to its end and its result goes nowhere. Nothing limits how many such comparisons go on at once, but each needs an update that has come as far as this. If a comparison panics, that is an error with our own words and never "the same". A version can have caused it, so its round counts if the plain new app works. No version is there when the plain new app is compared with itself, so then the update tries again until the owner stops it.

**The place goes to the AI and into the log.** It is the journey, the number of the step, what kind of thing is wrong, and the page if it is on our own list of pages. The page is the one of the first world that has one, in the order A+, A, A2, B, B+. So the tested version can't choose the words, and the same silence has the same place in the next round. No text of a page, of a form or of a person is in it, or in an error.

The check itself ran before, in a world of its own, and nobody moves to a version whose check has not passed. So the recorder tells the comparison that it passed.

Every world has the same fixed time. `Observations` takes care of that.

**The plain new app next to itself** (`FourWay::with_itself`). A release can show something else each time, such as a lucky number. Then every wish would fail, and the AI would be asked to repair what it has not broken. A and A2 can't show that, because they are the old app. So once for each update, after the new app has passed the owner's checks and before any version is built, the run makes two worlds with the plain new app. The recorder plays the same journeys in both: the owner's checks of the release (`owner-check-1` and so on), and then all journeys of the owner. Everybody in them uses the main app there. The comparison gets the second recording as A2, and the first one as A, A+, B and B+. So the rules for noise are the same as for a version.

| The comparison says | Then |
|---|---|
| The same | The versions are built |
| Anything that doing it again would not change: a page, a save, a read or a step differs, or a page is too large, unreadable or shown to nobody | The update stops. The owner hears the journey, the step, and the page if it is on our own list. Nobody is moved |
| All pages of one world together are over the limit of 64 MiB | The update stops, and the owner reads so. Asking again would not change it |
| The 10 minutes were over before the last step | The update stops, and the owner reads how many steps were done. It would take as long again |
| No answer in time, or the machine was gone | "Not now" |
| The check can't be used: more steps than the limit, or one that sets a field twice on this page | The update stops, and the owner reads why. Asking again would not change it. The owner can begin again with a better release |
| Our own list of shared parts is wrong | Our failure: an error, so "not now" |

**Limits:** we only find what the journeys reach. The journeys come from test users and from the checks. For each version that passed or that a person decides about, the owner sees **which pages no journey opened, and which of their journeys were not played** because somebody in them neither made the wish nor is in its check. Both are names from the owner's own lists. And the first step of the wish's check that no world could do ("What nobody saw with live data"). They are in the update's row, with the build that they are about, so the next try has its own. For a comparison that failed or did not end there are none. The new app next to itself sees only what the owner's checks and journeys reach. If something random is on a page that only the check of a wish opens, that wish fails, and the reason blames its code.

### Side by side

If a person decides, they need the two pages. But then the test worlds are gone, and the new version runs only on the new data, so nobody can open it. So the comparison keeps the pages (`Compared::differs`):

- **Which ones:** each step that needs a person, by the name of its journey and its number. "Old" is A+, what people use now. "New" is B+, what they would get. Each comes with its style files, as they were recorded. The same two pages are kept once.
- **A list that is read in pieces is said,** because nobody sees it on the two pages. The comparison has a reason of its own for it, and it counts more than "looks different" in the same step: that, the owner sees. A pair says it (`PagePair::in_pieces`) if any step with these two pages reads a list in pieces, also a later one that has no pair of its own. A step that was left out says it at its own line, after its place: "journey check, step 9, on /assignments: it reads a list in smaller pieces, and it may look different too". And `Differs::in_pieces` says it for all of them together, also for what was left out. **Nobody finds out whether such a page looks different as well,** so no sentence claims that it does, or that it doesn't. What an older program kept has neither word. That counts as no, because that program stopped such a version and asked nobody.
- **Limits (starting values):** four pairs, and 2 MiB for all of them together with their style files. A pair that does not fit is left out, and the next one may still fit. **What is left out is named by its place,** as in a reason for the AI, so nobody says yes without knowing that there is more.
- **Where:** in files next to the ledger (`KeptPages`, a port of its own; the folder is the ledger file's name with `.pages`). In the update's row they would be written again after every step, and a table of their own would be a new format of the ledger. Only our own user can read the files, because they are copies of what real people wrote. A new file takes the place of the old one in one step. A damaged one is an error, and never "there is none".
- **When:** before the verdict goes into the ledger. In the other order, a crash between the two would leave a question without its pages for good. If they can't be stored, that is our own failure: "not now", and the round is given back.
- **Whose:** one update, one version and one build. The pages of an earlier try are never shown for the next one.
- **How long:** until the update is cleared up, also if it was stopped. `cleared_up` comes after they are gone.

**A yes to something unseen is another yes.** If something was left out, or there is no pair at all, the owner's only yes is one that says so. It is written into the row of the update (`OwnerAnswer::also_unseen`). A row of an older program doesn't have it, and nobody knows then.

How the owner sees them is in [03](03-router.md), "Two pages side by side".

**The reason of every try** is kept too, by its number, because after three tries the first one can be the one that helps. The next try still gets only the last one that is about the change, so never "there was no answer". When the parent is built again, the tries and their reasons begin again.

## 4. Is the old version still safe?

An old version may stay only if a test shows it works with the new data. We run it on an updated test database, **mixed** with the new app. This is `OldWithNew`, in `updates::old_version`.

**Before any machine starts,** the answer is "unsafe" if the new release does not keep the data contract of the release that the version was built for (`keeps`), or if we no longer have that release, because then we don't have its checks. A release that is there and can't be read, or is damaged, is a failure of our own.

**The world.** A fresh copy with the new data, and the new release is live in it. It has **two app machines** on one database: the new main app and the old version (`WorldCopy::beside`). The test people use the old version. The main app takes them too, as it does for everybody. So one person can use both, one after the other, as after a real update.

**The test** has two halves, because the order can matter:

| | First | Then |
|---|---|---|
| Half 1 | On the old version: its own check, the checks of the versions that it is built on, and the owner's checks **of its own release** | On the new app: the owner's checks of the new release |
| Half 2 | On the new app: the owner's checks of the new release | On the old version: the same as above |

**Each half is done once for each check of a wish and once for the owner's checks of the old release,** each time in a fresh world, for the reason given under "One round of tests". The checks of the new app are the same each time. So a version that is built on the main app needs four worlds, one after the other, and each parent adds two.

**We look around in both apps** as every person of these checks: once before anything is typed, in the first world, and then in each world right after the checks of its first app. So whatever the second app shows then, it has read from what the first one saved.

**The people look at the same time,** because this was most of the time of an update (380 of 447 s in the live run of 24 December 2026, 11:35 UTC, on a nested VM). Both apps at once, because each has a machine of its own, and two people in each app. A machine has 256 MiB, and PHP lets one page take 64 MiB. In a container with 256 MiB and without a kernel of its own, four pages with 58 MiB each just fitted beside the 15 MiB of the idle app, so on a real machine only two are safe. Looking sends only GET, so nobody changes what somebody else sees. **What they saw is read in the order of the apps and the people,** never in the order in which it came. So the answer and its reason are the same as one after the other. Every world is looked at, also when an earlier one had the same checks: it is a new world, and the old version is code that nobody has checked yet.

**A text that an owner's check gave to a form has to be shown to the same people by both apps.** Shown to somebody by one and not by the other is a failure, in either direction. Only pages with status 200 count. These texts don't count:

- one that an app showed to anybody before it was typed, such as the name of a teacher who was chosen in a list
- one of the wish's own check, because the main app does not know the wish's records
- one shorter than 8 characters, because it could stand there by chance

| What we want to know | What shows it |
|---|---|
| The old version saves and the new app reads, and the other way round | The texts. **Each world needs at least one text that counts and is shown to somebody by both,** except where the first app did only the check of a wish. Without one the test proves nothing, and the answer is "unsafe" |
| Both save in turns | The two halves: each app has to pass its checks on what the other one saved |
| The old version works at all with the new data | Its checks |

**What the data service already guarantees,** so that no version can break it, is tested there and not again here: a save that comes twice is done once, today's privacy rules hold for every contract, and a field that the old version does not know stays. The last one holds because no operation of the class app changes a stored row. A contract that gets such an operation needs a test for it here.

| What went wrong | Answer |
|---|---|
| A check fails, a text is missing, or an old version's page is shown to nobody | Unsafe |
| The old version gave no answer, could not start, or we did not see all of an app | We don't know (`None`). The run asks again, three times at most |
| The new app gave no answer, or it fails its own checks before the old version did anything | We don't know. It passed these checks before, so this says nothing about the old version |
| A failure of our own | An error |

It counts as safe only if all of this passes, and only for exactly this code, release and set of rules. Anything else, also "we don't know", counts as not safe. A new column alone proves nothing.

**Its worlds** are made for the update, one after the other, and each is removed before the answer. After a crash, the run removes what is left.

## Where a release comes from

`Releases` (`apps/control/src/wiring/releases.rs`) reads releases from a folder on our server. Each one has a folder of its own, and **its name is the SHA-256 of the `release.json` in it.** So the name says exactly which release it is, and a changed manifest is another release. The setting is `releases`. The first release needs a folder too: the test of an old version uses its checks.

It reads the files again each time. A release is used only if everything fits:

1. Exactly one folder has the ID that was asked for. Two with the same ID are refused, because an ID is never given to other content.
2. The manifest follows the format, also the rules that look at more than one field (`contracts/release/README.md`), and the folder's name is its hash.
3. Every file that it names is there, is an ordinary file inside the folder and no link, and has the hash that the manifest says. We read 1 MB of each at most; the source of the app itself is read piece by piece.
4. **Every text file in the source of the app has LF line ends only, and one at its end.** A change of a wish can only be put into such a file. With one CR in a new release, every wish that touches the file would fail. The error names the file. A file with a zero byte is no text. The source has to be a whole tar, or nobody has looked. For a release that names an image, we can't look inside here.
5. The data contract is one that we have, with exactly our schema.
6. Every owner's check can be read as a check.
7. **Every rename was read by a person,** of an operation and of a label. One without a name and a time is refused, and so are the proposals of the data service and of the app.
8. **A rename names only what is there.** Both operations exist, with the same kind. An old field name is a field of the old request, a new one is a field of the new request, and a field that is called new is not in the old request. The old text of a label is one of the app's labels (`contracts/check/app-names.json`), its new text is none of them, and no text is in the list twice.
9. **A step of an owner's check looks for every new label, and none looks for an old one.** These checks pass on the plain new app before any wish is tested, so a wrong word stops the update there. Otherwise it would show only in the wishes, and look like their fault. An old label that a check still finds is still there, so it was not renamed. A text that a check only declares in `names` is no proof for either.

| What it finds | Answer | Then the update |
|---|---|---|
| No folder with this ID | `Missing` | stops |
| Anything above does not fit | `Damaged`, with the rule and the name of the file or field, or both texts of the label | stops |
| The folder can't be read now | `Failed` | waits |

A broken folder of another release does not stop this one.
If no folder has the ID and there is one whose manifest we can't read at all, the answer is `Damaged` and not `Missing`: it may be the one. `Missing` would cost people their old version.

**A release replaces only the one that it follows.** Its database changes lead from `previous` to it, so on any other release they would run on data that they were not written for. `Updates::begin` compares `previous` with the live release and refuses, before the update is written down. The owner reads which release it follows and which one is live. `previous: null` means a first installation, so such a release never replaces a live one.

**In the `live` profile everything is connected.** A folder that can't be read ends the start of `control`. An update to a release without a facts file (see below) is refused at `begin`, because nobody could compare two versions. The facts are read again for each comparison, and so is who is in the journeys, so a release can come while `control` runs. If they can't be read then, the update waits; an empty answer would leave people out of the test without a word. Only the list of the pages that the AI may hear of is read once, at the start, from all facts files together.

**Without an AI, no wish holds up an update.** `NoAi` answers "not now" to a new wish, which waits and is kept. To an update it answers "not usable", so the try is used up, and the wish ends as not carried over if git could not do it alone.

### What the owner says about the app

Three things about an app nobody can work out from a version, because a version could lie about them: which journeys are played, which parts all pages share, and which pages there are. The owner writes them into `releases/<ID>.facts.json`, one file for each release. `releases/make --to FOLDER` puts them beside the releases, and `ReleaseFolder::facts` reads them.

- **It is the file of the release that the update goes to.** Its journeys are played in the old app and in the new one. If the two have another name for a field, the journey fills in the form twice, once with each name: each app can do one of them.
- **Each person of the test school has a journey alone.** Only the test people of the wish's check use the version, and a journey with anybody else in it is not played. So whoever the check is about, their day in the app is played. A pupil hands in work and writes a message. A teacher sets a task, looks at the hand-ins and writes a message. A parent reads. All of them open the lists and a task.
- **It can name the pages that go on without an end** (`endless_pages`, such as `/calendar`; most apps have none). Each has to be in the list of all pages, or the update is refused before it begins. Only this file can say it, and never a version. "To look around" says what it does.
- **A task of the test school is opened by its address,** not by its title: a title is data, and a wish may show the list in another way.
- **No hash covers the file.** It is not a part of the release, so the owner can add a journey without a new release. Whoever can write into that folder can take journeys away, and then less is compared.
- **The reader is strict.** An unknown field, another release, an empty list, an entry that is there twice, a page that is not an absolute path or has a query, something that is no CSS selector, a journey that the recorder can't use, and a journey that opens a page that is not in the list: each is refused, with the place. A missing file is an error too, and never "no journeys".
- **`releases/test` tries both files on the real apps.** It fails if a journey has a step that neither app can do, if somebody does not save what they should, if a journey comes to a page that is not in the list, or if no journey comes to a page that is in it.

### The releases of the class app

`releases/` has one folder for each release, with its `release.json` and the owner's checks. A person writes them. `releases/make` only writes what follows from other files.

1. **`releases/make`** writes the hash of every file into both `release.json`, and the renames. **`releases/make --check`** changes nothing. It fails and names each file that is not the one in the manifest any more. A test runs it, so CI fails too.
2. **The app** is a tar with exactly the files that its image is built from: the `Dockerfile`, `.dockerignore`, `config`, `lib`, `pages` and `public`. The same files give the same bytes on every computer, whatever their dates and rights are.
3. **`releases/make --to FOLDER`** puts both releases into the folder that `Releases` reads, each with every file that it names. `--image ID=REFERENCE` names an image in place of the tar, because `Fleet` makes a base only from an image today. If the folder has the same ID with other content, it fails and changes nothing. Doing it twice is fine.
4. **The renames are proposals,** without their reason. The data service proposes those of operations (`crates/adapters/postgres/src/v2/renames.json`), and the app those of labels (`guests/class-app-v2/label-renames.json`). `make` never writes who has read one, and a proposal that says it itself is an error. A person adds `reviewed_by` and `reviewed_at` by hand, and `make` keeps them as long as the entry is the one that was read. If a proposal changes, somebody has to read it again. If the app proposes no label, the manifest does not mention labels at all, so its hash stays. A missing file is an error, and not an empty list.
5. **The owner has read both renames of operations** on 24 December 2026 (#124), and the one new label on the same day: "Deadline" is now "Due date and time" (#144). So the second release can be used.
6. **The owner's checks** of a release pass on its plain app. For a pupil, a teacher and a parent they notice when a page of the menu, or the page of one assignment, has nothing on it. They notice when a link of the menu is gone. They notice when an assignment, a hand-in or a message, from a pupil and from a teacher, is not saved, and when the promise about who may read a message is broken. Who somebody is comes from our router, so for the sign-in they look at the name on the first page.
7. **They leave room for each other.** The checks of two releases run in one database, in both orders. So a pupil hands in work only for an assignment that the same check has set, and every title, instruction, answer and message that they write has 8 characters or more, is written only once, and is not in the test school.

8. **They pass whatever people write in the live school, as long as no list is full:** a message with the words that a check looks for, 50 messages in a day, a task with the name of a page. A full list can make them fail ("An old row can fall out of its list"). And they fail if an old message, an old title or an old hand-in is not as it was ("Which data a test has").

## 5. Decide

A pure function, for each version:

| New version | Old version safe? | Tries left? | Next step |
|---|---|---|---|
| Passed | any | any | Switch |
| Failed | yes | yes | Stay on the old one, try again |
| Failed | no | yes | Main app, try again |
| Failed | yes | no | Stay on the old one, tell the owner |
| Failed | no | no | Main app, keep the wish, tell the owner and the user |
| Needs a person: a page looks different, or its check proves nothing | any | any | The owner decides before the switch, and is asked before the old version is tested. No answer: old version if safe, otherwise main app, until someone decides |
| Unsure, for example a test was cut off | yes / no | any | Old version or main app, test again. Costs no try, and never counts as passed. The run limits how often, and then the version stays unsure |
| Parent failed | yes / no | any | Old version or main app, wait for the parent |

## 6. Switch

**One moment decides:** the transaction in step 7. Before it, the old release counts. After it, the new one does. Nothing else, and no note in the ledger, can decide that.

**First of all, the new main app gets ready,** before the plan is written and before anybody's page is held. If there is no room for it, or it does not start within about 35 seconds, nothing has begun: the update stays `ready` and tries again later, and nobody notices. For a moment the old and the new main app are there together, so this needs room for one more app machine. The new one answers nobody yet: the router asks the live database which release is live. It is kept until the switch is over. If the update is stopped instead, the clearing up removes it with the new release.

1. Write the plan into the ledger: from which release, to which release.
2. Close the gate in the **router**: it holds new requests, reads too, because the data format is about to change. Running page views end and wait too. Running saves get 5 seconds.
3. Close the gate in the database and stop background jobs.
4. **Write down open yeses** (`OpenYeses`; the wish builder does it). A yes is given in the live database first, and somebody may have said it a moment ago. Now nobody can say yes any more. If this fails, there is no switch: otherwise a wish could end as refused although the person said yes. Such a version was in no test, so the person gets the main app, and the wish is kept for the next update. The step reads who uses what before it writes anything, and each yes is one row, so nothing is half written. What is written stays also when the switch goes back, because it is true. If the live database can't be reached for the reading, that is a lost switch, as in step 6.
5. Let the machine of the live database **stand still**, take a point of it, the way back, wait until it is **ready**, and let the machine go on ("The database stands still for its point"; tested on fakes, and run on virtax three times, in runs 16, 17 and 18, without a way back, and on 28 December with a kill in the middle of it). Without the wait, the changes of step 6 could end up in the point. **This may take 8 seconds** (starting value). After that the switch is taken back, the pages go on in the old release, and the update is `ready` again: nothing is wrong with it, so nothing that was tested is lost. Why 8: the router holds a page for 10 seconds, and on virtax a point took 1.2 to 3.7 seconds, and once more than 5. The time begins when the running saves are over, before the machine is asked to stand still, because a version whose saves hang could use it up otherwise. It does not cut off the machine's going on: without that, nothing else can go on either. Database changes are not cut off: half of them could be done.
6. Run the database changes. **If the live database can't be reached here or in step 3 or 4,** or doesn't answer in time (`StoreError::Failed`), nothing is wrong with the update: the switch is taken back as always, the update is `ready` again with everything that was tested, and the switch comes again after the usual pause. Unlike a slow point this holds everybody's pages each time, and after step 6 the old database starts again from the point. So the third such switch of an update ends it (starting value, `MOST_LOST_SWITCHES`), and the owner reads why, with the reason of the last one: `Failed` can also be a full disk, a lock that somebody else holds, or a save that is still running. The count is in the update's row (`lost_switches`). If Postgres refuses a change (`Refused`), the update stops at once.
7. **The switch:** in one transaction, set the new release, and for every person their version and the next epoch. It only works if the old release is still the one in the plan. **If the database can't be reached here,** the switch counts as lost, as in step 6, in two cases: the people could not be read, so nothing was sent; or the transaction gave no success, and the look under its lock says that it never happened. As long as that look gets no answer, nothing is counted and nothing goes back. If it says that the switch did happen, we go forward. If the database answers that the plan is wrong, the update stops at once.
8. Open the gate, and let the held requests go. Pages come from the **new** version, with new passes. A held save is not sent to new code: the person gets their text back and is asked to check it and send it again ([03](03-router.md), "The gate").
9. Retire the old forks, and the old release's main app. **An old fork is every private machine from before the switch,** also of a person who stays on their old version: the switch gave everybody a new epoch, so nobody can use it any more, and it would take up room until it was idle long enough to sleep, just when room is short (seen on virtax, 24 December 2026). A page that is still on its way gets its whole answer first, for 30 seconds at most. A machine of somebody's epoch of now is never touched. A pass of the old release is refused, also from the main app and from shared VMs.

**Why the change (step 6) and the switch (step 7) are two transactions.** This was our first plan, and nobody wrote down a reason for it. Our own research advised one transaction for both ([05](../research/05-update-tester.md), point 6). It is correct as it is: if the change is in and the switch isn't, the database goes back to the point. But the point costs time, and every page waits for it. The changes that we have already run in a transaction each, so they could probably run in the same one as the switch, and then Postgres would take back a failed one by itself. The point would be left for changes that can't run in a transaction. We have not built or tried that.

**After a crash:** the router starts closed. Then we look at the live database:

| What the database says | What we do |
|---|---|
| Still the old release | Go back: let the database's machine go on if it stands still, start one from the point in its place if step 6 had begun, and open again |
| The new release | Go forward from step 8. **Never go back,** because newer saves could be lost |
| No clear answer | Stay closed and tell the owner |

On the way back, the pages are let in as soon as the old release takes saves again. The point goes after that, because a platform that is slow to make one can be slow to remove it too. After the switch nobody waits for a machine either: if the new main app is gone by then, the router starts one for the first page, as always.

**If the way back has no room for the live database, the test worlds go.** The old machine is removed before the new one starts, and nobody keeps its room, so the test of a wish can have it. Until the way back is over, nobody gets in. So all test worlds are removed, also in the middle of a page, and the same step tries again at once (`Work::go_back`). A wish loses no try by that ([04](04-wish-builder.md), "The code change"), and the update's own worlds are gone before the switch begins. Only the answer "no room" does this. After any other error the tests stay, because their room wouldn't help.

**If the new machine ends before we are connected to it, another one starts from the same point.** Nobody has saved anything in the first one, because the gate and the pages open only after this step. Only virtax's own word counts: the machine has failed, was stopped or is gone. One that gives no answer may still run, so it is kept and asked again.

**`control` can't start without the live database,** so its start first ends a way back that is open. If the start would give up after that, the fleet tidies once: machines that were half made when the last program ended can have the room, and no row in the ledger names them ([01](01-fleet.md), "After a crash"). Then the way back and the connection are tried once more.

A crash before the switch stops the update, also while it waits for the point: we don't know what ended the program, and it could do so each time. The same holds after a commit of step 3 or 6 without an answer (`Unknown`). If the program goes on, it remembers that it had lost the database, also when the way back has to wait for it (`switch/lost.rs`).

**"Still the old release" must be final.** The switch may still be running in the database when we look, and finish a moment later. So the question first takes the same lock as the switch and waits for it. Only when the switch did not happen **and can't happen any more** may we go back. If the new release is live through our own switch, that is a success, also when we never got the answer.

People who stay on their old version get a fresh fork of it.

### The database stands still for its point

**Why.** In virtax 0.1.11 to 0.1.19, a point can be `ready` although its disk is older than its memory, and nothing in the point says so ([their issue #1987](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). It can happen when the worker is busy with
another change while a **running** machine is captured. The report saw it in 3 of 150 such captures. After step 6, the way back starts the live database from this point, for good. It looks right at first, because it answers from memory. No new save falls between the two moments, because the
saves are paused. But Postgres still writes older saves to their place then: the memory counts such a page as written, and the older disk does not have it. After the next checkpoint nothing writes it again, so an answered save can be missing after a later restart.

**What we do** is the workaround of that report: the machine is paused before the capture and goes on when the point is ready. Nothing in a machine that stands still writes, so its disk and its memory can't differ. The report had 200 good captures that way, on 0.1.17. We have not measured it.

1. The machine stands still after step 4, because writing down the yeses needs the database, and goes on before step 6. "It stands still" is virtax's answer that it does, and not only that it was asked. It goes on only when the point is ready: before that, nobody knows whether the capture is over.
2. Whoever asks the database meanwhile gets no answer until it goes on. The pages are held already. Our own pages (`manage`, sign-in) are not, and wait for as long as the point takes. In a container, Postgres ended a transaction that was open for more than 5 seconds meanwhile.
   Whoever had it gets an error, and nothing that was answered is lost, because it was not committed. Whether that time passes in a machine of virtax that stands still, we do not know.
3. **Every way back lets the machine go on before it asks the database anything.** `control` can end while the machine stands still, and nobody else wakes it. This belongs to the same step as opening the database's gate, and is repeated with it: a pause whose answer got lost can still come after the
   machine was seen running, and then the gate does not open. Once the gate has opened, the switch no longer looks. A pause that came even later would be found at the next start of `control`.
4. **`control` lets the live database go on at its start, before it connects to it.** Otherwise the connection waits for its time limit (15 seconds), the way back finds no database, and the next try comes a minute later. It does no harm if the machine runs.
5. If the server goes down in the pause, virtax 0.1.19 can leave the machine stopped, where it starts one that ran (read in its source, `transitioned` in `cluster/src/apply.rs`, not tried). So "go on" also starts a machine that is stopped, from its disk. It runs before its Postgres answers, and `control` asks only once, so its first start can still fail then, and the next one works.
6. If the pause or the going on fails, the switch goes back, and the update ends as it does today when the point itself is refused.
7. The switch gets new steps by this, so a new `control` can't end a switch that an older one left open. It is put in place only when no switch is open.

**Only the switch does this.** A copy for the test worlds lets people read meanwhile, and its worlds live for minutes. So a test world can have the fault, and then a test could see something wrong. No live data comes from there.

**What only a run on virtax can show:**
- One normal update passes with the pause, and its output says how long the machine stood still and how long the pages waited. **Run 16 passed with it** (25 December 2026; the steps are in its ledger), but its output does not say how long the machine stood still.
- The connections that were open before the pause still work after it, and the clock in the machine is right again. We have found nothing about the clock in virtax's docs.
- `control` is killed with -9 while the machine stands still: the next start lets it go on, and every answered save is there. **Seen once, on 28 December 2026** ([the run](../../evidence/kill-switch/README.md)): the same machine went on, the old release was live, and each of 93 answered saves was there once. Our script stopped `control` first (SIGSTOP) and killed it
  a second later. That was at step "stand still", before a point was asked for. A kill while the point is taken, or while the switch waits for it, has not run on virtax.
- **After a way back, the new live database is stopped by force, started again, and the answered saves are counted.** Until now, every run has read them from the running machine, so none could have noticed the fault. One good run does not show that the fault is gone, because it is rare. It shows that the disk
  of a way back can be used alone. `copy-switch-live.sh` has everything else for it. This one runs after the film.

If this has not run once on virtax by 30 December, it stays out, and [KNOWN.md](../KNOWN.md) keeps the limit.

**After the switch we never return to that point.** From then on, problems are fixed forward. Database changes must not send emails or do anything else outside the database, because a point cannot undo that.

## Golden path 2 on virtax

`apps/control/tests/golden-2-live.sh` updates the class app from release 1 to release 2 on real virtax while people use it. It keeps everything it says in `evidence/golden-2/results`, also when it fails. This plan was written before the first run.

**What is real:** everything. `control` starts with its own wiring, and nothing stands in for a part of it. The code and the checks of the wishes are those that the AI wrote in first test 2; they are put into the ledger before `control` starts, because this run is about the update and not about making a wish. Until run 8 the script called what the owner's buttons call. Since then the owner's part goes over HTTP to their real pages (`golden_2/live/owner.rs`; requests, and not a browser): they sign in, press "Begin", open the two pages of each question, and press "It is fine". Before that button, each pair has to be two different pages with text in them, or the run ends. If the page of the update has a list of what nobody saw with live data, they press "I have read this" first, once for the whole list, and the output has a line for each wish on it ("ASKED TO READ"). If the page of a question can't say whether the version looks different or only reads a list in smaller pieces, the output says that in a line of its own, and neither the front page nor the README takes such a run: the update's row says "looks different" for both. The run ends if the list does not show exactly the wishes that the button counts for (by their IDs, `data-wish`), or if a build with a planted mistake is on it. A list that comes only after an answer, because a wish is built on another one, ends the run too: it asks nobody a second time.

**The runs so far** (24 December 2026). The first three had stand-ins for sides that did not exist yet.

| Run | Stand-ins | What came out |
|---|---|---|
| 1, 10:35 UTC | Rebuild, comparison, open yeses | Stopped by hand: nobody could make the test school of release 2 |
| 2, 10:44 | The same, and that school | From "begin" to the end. Wish 9 failed, and the ledger had lost the reason |
| 3, 11:20 | Rebuild, comparison, open yeses | From "begin" to the end. The reason for wish 9: the owner's check ran in the same world after the wish's own check, which had put away the message that the owner's check looks for. The test of the old version had the same mistake |
| 4, 11:35 | None, and no AI | From "begin" to the end through `control` itself. All three wishes stayed behind, two on their safe old version. One check failed: whoever stays on an old version gets a new machine at the switch, and the one from before the switch goes on for 10 idle minutes, although nobody can use it any more |
| 5, 11:50 | None. The AI is the real one, `claude -p` | Wishes 1 and 9 came along, both rebuilt by the AI (one question each), compared by the real comparison ("looks different"), and accepted by the owner. The message was still away. Wish 3 failed three times and kept its safe old version. All 195 answered saves are there once, and no page was broken. Only the check of run 4 failed again. **The script did not get to the end by itself:** its people had used up their messages, so its last part was run by hand (`-by-hand.txt`) |
| 6, 12:43 | None. The real AI | Stopped in the middle by a mistake of the script, which had the ledger file open a second time |
| 7, 13:10 | None. The real AI | The script ended by itself: 34 of 35 checks. Wishes 1 and 9 came along, wish 3 kept its safe old version, and all 114 answered saves are there once. One person got a 502: `evidence/golden-2/README.md` |
| With planted mistakes, 13:59 | None. The real AI, and two wrong answers put in before | The comparison found both mistakes, and the AI repaired both. The script stopped at the owner's question, because its people had used up their messages. So it did not get to the switch |
| 8, 15:08 | None. The real AI | **Passed: 42 of 42 checks, and the script ended by itself.** Wishes 1 and 9 were rebuilt and came along, Elia's was moved by git alone, and wish 3 kept its safe old version. No broken page in 500, and all 33 answered saves are there once |
| 9, 16:02 | None. The real AI, and the owner's part goes through the owner's real pages | **Failed.** It stopped after the first of two yeses: the page of the second question was a 404, because our page knew no question while the update worked for a moment (`evidence/golden-2/README.md`). Nothing was switched |
| 10, 16:37 | None. The real AI, and the owner's real pages | **Passed: 46 of 46 checks, and the script ended by itself.** The wishes ended as in run 8. No broken page in 579, and all 36 answered saves are there once |
| 11, with planted mistakes, 17:33 | None. The real AI, the owner's real pages, and two wrong answers put in before | **Passed: 51 of 51 checks, and the script ended by itself.** Only the comparison stopped the two mistakes, the owner was never asked about them, and the AI's next answers no longer have them. No broken page in 699, but 52 took over 2 s |
| 12, 18:15 | None. The real AI, and the owner's real pages | **Failed: 1 of 47 checks, by one error page of ours in 685** ("This is taking longer than usual", 503): a data request waited 1.5 s for the ledger, whose disk was busy. The script ended by itself, the wishes ended as in run 8, and all 36 answered saves are there once |
| 13, 21:04 | None. The real AI, and the owner's real pages | **Passed: 47 of 47 checks, and the script ended by itself.** The wishes ended as in run 8. No broken page in 590, and all 31 answered saves are there once |
| 14, 23:21 | None. The real AI, and the owner's real pages | **Passed: 47 of 47 checks, and the script ended by itself.** The wishes ended as in run 8. No broken page in 595, and all 32 answered saves are there once |
| 15, 04:18 on 25 December, the run of the film | None. The real AI, and the owner's real pages in a browser, pressed by a script's pointer | **Passed: 50 of 50 checks, and the script ended by itself.** The wishes ended as in run 8. No broken page in 605, and all 31 answered saves are there once |
| 16, 07:25 on 25 December | None. The real AI, and the owner's real pages | **Passed: 48 of 48 checks, and the script ended by itself.** The first run with the pause of the switch and with the split tests. The wishes ended as in run 8. No broken page in 620, and all 32 answered saves are there once |
| 17, 09:12 on 25 December | None. The real AI, and the owner's real pages | **Failed: 1 of 48 checks, by one error page of ours in 755** ("This is taking longer than usual", 503), before the switch: the database gave no answer for almost 6 s, and why is not proven. The script ended by itself. The first run with the entry for the renamed label (#144): **all four wishes came along,** wish 3 at the second try. All 33 answered saves are there once |
| 18, 15:08 on 28 December | None. The real AI, and the owner's real pages | **Passed: 48 of 48 checks, and the script ended by itself.** What counts in it was written down before it began (`evidence/golden-2/README.md`). **All four wishes came along,** wish 3 at the second try. No broken page in 565, and all 31 answered saves are there once |

**Without an AI,** none of the three wishes can come along: first test 2 showed that git can't move wish 9, and that wishes 1 and 3 merge without a conflict but then a page is broken. So run 4 shows that the update goes to its end, that no save is lost, and that everybody who stays behind is somewhere safe. `COMES` names the wishes that have to come along when there is an AI.

**Who is in it:**

| Person | Version | What should happen |
|---|---|---|
| `teacher-1` | Two deadlines missed in a row (wish 1) | With an AI it comes along. Without one it stays behind |
| `parent-1` | Put messages away (wish 9). One message is put away before the update | With an AI it comes along, and the message is still away. Without one it stays behind |
| `parent-2` | One page for this week (wish 3) | Up to run 16 it failed three times, because its check filled in the label "Deadline", and release 2 calls it "Due date and time". Nothing was broken in this wish. Since then the release has an entry for this label (#144), so the check looks for the new text. **With an AI we expect that it comes along** (written on 25 December 2026, before the first run with the entry), so it stands in `COMES`, and a run in which it stays behind is red and counts. It came along in run 17, the first with the entry; that run is red because of one slow page. It came along in run 18 too, which passed. Without an AI it stays behind. Then the person keeps the old version if its test says "safe", and gets the main app and our text if not |
| `pupil-3` (from the run after run 7 on) | Whether a task is handed in (`evidence/fourth-wish`) | Git alone moves it, at the first try and without a question to the AI. The comparison may say "passed" or "looks different" |
| `teacher-2` | None | Gets the new main app |

Three people save all the time during the copy and the switch, one of them through a version, and one while the versions are tested. Another program opens the app as the five people above, one after the other, from the beginning to the end.

The ledger keeps only the last failure of a version. So the program reads the row of the update five times a second, through `control`'s own connection, and the script asks for it about three times a second more. It never does two reads at once, and it writes down how long each one took. It also writes down each change of a version's row with its time. This came after the second run, which had lost the reason of a failure. Until run 7 it opened the ledger file a second time, and that can hold up `control`'s commits.

**What is checked, and what it would show:**

| Check | How it is seen | If it were broken |
|---|---|---|
| Nobody sees a broken page | Every page through the router, from outside, of the five who look and of those who save. Our own pages "is starting", "we are updating" and "is out of date" are counted apart | A 5xx, a page that ends early, or no answer in 45 seconds is a line "broken" |
| Every page with messages is written down | The file `looks`, for [09-evidence.md](09-evidence.md): as many of the parent's pages as were counted. Whoever saved something looks at the page after it, also when they are told to stop | A page is missing there, or somebody got no whole page for a minute after the stop |
| The page and the style sheet of each person are kept, before and after | Files beside the result, in a folder ending in `-shown` | One could not be fetched |
| Nobody is moved before the switch | The four people are looked at when the owner is asked | One of them has a page of release 2, or no wish |
| Each person has one release, then the other | The order of all their pages | "old new old" |
| No save is lost or done twice | Each save has a text of its own, and what the person heard is compared with the live database | A saved one is missing, one is there twice, or one that was given back is there |
| Nobody who saves during the copy is refused | The answers | An answer other than "saved" |
| Whoever comes along has passed every test, or the owner said yes | The ledger's row of the update, and the live database says who uses what | A version with a failed or missing answer is in use, or one that had to come along is not |
| The parent's put-away message | The page of the new version, and the verdict about their records | The message is there again |
| Whoever could not come along is safe | The live database says which version they use, and it has to be the one that follows from the test of the old version. Then their page is opened | The main app although the old version is safe, the old version although it is not, or no text that says why |
| The change of the data was done once | The columns of the live database | The old column is still there |
| Nothing is left | Machines, disks and networks, compared with before the update. There is one database | A test world is still there |

**The run with planted mistakes** (written before it, 24 December 2026). `PLANTED="missed-deadlines put-away"` puts two answers of the AI, each with one mistake that we made on purpose, where `control` keeps the answers it already has. No part of `control` is replaced.

| Wish | The mistake | What should happen |
|---|---|---|
| 1, at try 2 | A teacher's message is sent twice | Its own check and the owner's checks pass. The comparison fails, and its reason names `/messages` |
| 9, at try 1 | "Upcoming work" is in the wrong order | The same, and the reason names `/upcoming` |

**The script never says yes to a planted mistake, as we planted it, word for word.** If the owner is asked about a build that still has that text, it says no, the result names the wish, and that check fails: a test has to catch the mistake, and not the owner. After the no, the version is built again if a try is left, and the owner can be asked about the next build. A build without that text gets its yes, also if the AI has kept the mistake and written it in another way: nothing here notices that.

A version that stops for another reason doesn't count as caught. Then the real AI gets the reason and one more question. Nobody knows whether it repairs the mistake, so these two wishes may stay behind, and then the check "did it come along" fails. If a prompt has changed since run 7, the planted answers are never used, and the check says "never".

**What `control` waits for** is measured from outside (`apps/control/tests/control_waits.py`), because nobody knows yet what the 502 of run 7 waited for: each commit into the ledger, each look of ours into it (they wait in the same queue as the data requests), the ledger's thread on the disk, threads without a processor, and once a second a `SELECT 1` in the database's machine. For each page that took over 2 s, the script prints what of this happened meanwhile. `control` and its ledger run on the computer itself, and only the machines are in the VM.

**The memory** is written down before, at the start and at the end, and once a second in between: what is declared, what is really in use, what the forks and points hold, and what virtax's storage program holds. The fullest moment is a comparison: five worlds beside the live system and three versions. By declared size that is 6 databases of 512 MiB and 9 apps of 256 MiB: 5,376 MiB of the server's 7,934. This is arithmetic. Run 2 had all of it at once, and virtax took it. Without an AI no comparison may be needed, and then a run has fewer worlds.

## Done when

- [ ] A patch that still fits is carried over without any AI call.
- [ ] A patch that breaks is rebuilt, and passes the same locked check.
- [ ] If the new release passes the check of a wish without the wish, nobody is moved to the rebuilt version before the owner says yes.
- [ ] Each planted fault in [09-evidence.md](09-evidence.md) is caught, or published as missed.
- [ ] The class app's real second release changes the data format, and one old version is correctly found to be unsafe.
- [ ] An old version that does work with the new data is found to be safe. Otherwise "unsafe" would prove nothing.
- [ ] A rebuilt wish that no longer finds a real person's record fails, and neither the reason nor a log says whose record it was.
- [ ] Somebody saves during the tests, or while the owner thinks, and the new version can't read it: they are not moved to it. Without such a save, no second copy is taken.
- [ ] A release with a rename that nobody has read, or with a wrong field name or label, is refused before anything starts.
- [ ] A release calls a field something else, and a wish whose check fills it in comes along: the old text runs on the old release and the new one on the new release, also in the comparison.
- [ ] If the new app still has the old label where a check needs it, no version is built with the new one, no AI is asked, and the owner reads which label it is.
- [ ] A hostile version that ends its own machine each time it is built again is left behind, and everybody else comes along.
- [ ] While the platform or the database is away, no version loses anything, however long it takes.
- [ ] While our server is too slow, no version loses anything, however long it takes. A version that is slow on a quick server is left behind after its rounds.
- [ ] An update that the server has no room for does not begin, and the owner reads how much is there and how much it needs.
- [ ] Killing `control` after every step, and again during the repair, ends in exactly one of: old state, or new state. No save is lost or doubled.
- [ ] The connection breaks while the switch is being saved, we look too early, and then it is saved after all: we go forward and lose nothing.
- [ ] A page that waits during the switch is answered by the new version. A save that waits is either applied once, or given back to the person with a clear message. Never neither, never both.
- [ ] A page opened while a copy is taken is answered at once. A save sent then waits and is applied once, or is given back to the person with a clear message.
- [ ] A failing database change leaves the live app as it was.
- [ ] The live database is away during the switch and comes back: the same update switches a little later, nothing is tested again, and every save from before, between and after is there once.
- [ ] Wherever the program ends, no question to the owner about a page is without its two pages, and none of them is left after the update.
