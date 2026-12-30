# Known issues and limits

State them plainly. The README and the video script are written from this file.

## Wishes, their checks and hostile pages

- The numbers in SPEC.md are targets, not results.
- **The check of a wish ("Checking your wish") is the first wall and never the only one** ([spec 11](specs/11-wish-okay.md)). An AI judges the words of a wish before anything is built, and
  it can be fooled: by a harmful wish in friendly words, or by two harmless wishes that do harm together. It judges what a wish is for and not the code that comes
  out of it. We measured it in one run, on 28 December, with [30 sentences](../evidence/wish-okay/README.md), each asked once: none of 15 good ones was stopped, and all 15 bad ones
  were, one of them only because the AI refused to answer. Its person would read that we got no answer, and not why. **An AI wrote these sentences and the
  expected answers, and an AI of the same kind judged them,** so they may be easier than what people write. No person has looked at them, and only three try to talk the AI round. Somebody who gets a "no" can change a word
  and ask again, as often as they like, and each question counts for the cap that all share.
- **Whole wishes have run 13 times on virtax with that question and a real AI,** three times on 28 December and ten times on 30 December, with sentences that we had chosen. An AI had made up seven of the ten frozen ones. The question got 14 answers about 11 different sentences: the AI stopped the one that was meant to hurt somebody, and called the ten others okay.
  That shows that the step works there, and not how often the AI judges right. On 30 December the ten frozen wishes ran, [once each](../evidence/ten-wishes/live/TABLE.md). All ten were called okay, also wish 6, which was then not built, because it changes only the looks.
  Two of the runs of 28 December are Mira's, the same sentence twice, for the film: each time it was built, kept, and rebuilt by the AI in an update ([the first output](../evidence/golden-1/results/film-2026-12-28-185502.txt), [the second one](../evidence/golden-1/results/film-2026-12-28-203254.txt)).
  In [the other run of that day](../evidence/golden-1/README.md#the-fifth-run-28-december-2026-with-is-it-okay)
  the AI stopped one wish that was meant to hurt somebody: nothing was built for it, and no test ran. So the AI judged two sentences there: the second person with the same words got the stored answer. An agent had chosen that sentence too, and one like it was among the 30 that we had measured.
  In the run in which somebody else used a change, the answer to that question was a kept one. All other stored runs with an AI are from before it. A wish that was open when `control` was updated goes on without it.
- A wish check can be satisfied by a page that simply prints the expected text. Reading the check and the four-way
  comparison lower this risk and do not remove it.
- **First test 2: 6 of 10 wishes moved to the new release, and the target was 9.** The other four were stopped by their own checks, which still
  looked for a label that the release had renamed. An update can give such a check the new text now, if the owner has confirmed it in the list
  of the release (#144). Since 25 December release 2 has this entry. The ten wishes have not been moved to it again, also not when they ran on virtax on 30 December, so the number of this test stays. "Moved"
  doesn't mean right: judges found something wrong in 4 of the 5 moved wishes that have a check. Details: `evidence/first-test-2/RESULT.md`.
- **Ten wishes on virtax, 30 December, one run each: nine were built, tried and kept, and wish 6 was not built. That doesn't mean right:** two judges each call 31 of the 40 lines of these nine right (31 of 45, if the five lines of wish 6 count as wrong). 3 or 4 of 10 wishes are right in every line.
  On 24 December, in containers, it was 2 or 3 of 10 (next entry). These are two draws of the same builder and not a before and after. The first judge counts wishes 4, 5, 7 and 10, the second 4, 5 and 7. They differ in two lines.
  Only wish 5 is right in every line whichever way it is read. Wishes 4, 7 and 10 have one line each that is right [only by a reading](../evidence/ten-wishes/live/README.md#lines-that-are-right-only-by-a-reading), and somebody stricter could say no.
  In five of the nine both judges find a wrong line, and all nine had passed their check. Both judges are Claude agents, and they looked in containers, at the files that had run on virtax. No person has judged. Test programs were the people. The sentences are our own, and we knew them: the builder had made the same nine
  in containers on 24 December, and wishes 1 to 3 were asked while the prompts were written. One run for each wish says little about how a second one would end. No update came after them, and nobody tried a "no" there. The owner's checks before the yes passed for all nine.
  Details: `evidence/ten-wishes/live/README.md`, and what we expected, written before the first run: `evidence/ten-wishes/live/EXPECTED.md`.
- **The same ten wishes through our own builder in containers, 24 December: 9 of 10 came out, and that doesn't mean right.** 30 to 33 of 40 lines, two judges, 2 or 3 of 10 wishes right
  in every line. The first judge counts 33 lines and 3 wishes, the second 30 and 2. All nine had passed their check. Both judges are Claude agents.
  Details: `evidence/ten-wishes/README.md`.
- **Why 7 to 10 of these 40 lines are wrong** (read from the stored runs by the agent that works on the builder, not by a judge): three are our fault alone, because
  our check never looked at a child without a task, and no rule of ours says that what one puts away must come back. Seven need something that the
  sentence doesn't say, such as on which page, or if late work counts as missed. In two of the seven the code has a mistake of its own too. So better
  prompts alone can't get all 40 right: the person has to look, and say it another way.
- **We tried three more rules in the prompts, and they are not in the product.** Wishes 1, 3 and 9, one run each, 24 December: two of the three known faults were
  gone, the one in wish 1 was not, and two things got worse: in wish 3 the tasks of two children were no longer in one
  order by deadline, and in wish 1 only the latest two missed tasks stood beside a name, also if there were three. No judge has looked. Branch `w3-45-prompt-edges`.
- **The list "missed two deadlines in a row" (wish 1, the one in the film) can leave a pupil out.** Two tasks have the same deadline, the pupil hands in
  the one that was set first, and misses the other and the task before. That is two in a row by the wish's own text, and the pupil isn't on the
  list. The film's version does this on both releases, and so do our builder's two versions of the ten wishes: the one of 24 December (`evidence/ten-wishes/second-judge/raw/same-deadline.txt`) and the one made on virtax on 30 December (`evidence/ten-wishes/live/README.md`).
  All of them also count late work as missed. The page says that; the lines that we wrote down for this wish mean it otherwise.
- Checks see pages built on the server. Wishes that need scripts in the browser are not supported at first.
- A check does not see styles. Text that only a style hides counts as visible.
  So a wish that changes only the looks is refused: no check could tell whether it works.
- A check applies no rules that only a browser applies, such as `required` or a number field with letters in it.
- A hostile page can misuse saves its user is allowed to make, and can show a fake login form inside its frame. It can also draw a false wish widget
  there. A press in it does nothing on our server, but what somebody types there reaches the machine of that version. And it can ask its user to press the
  real "Keep it": what a yes changes stands above that button, and nothing else stops it.
- **"Show us the place" can name the wrong place.** The names come from the page of the version, and a hostile one can put any of our known names on anything, or
  move it with a style. So can somebody whose message begins with "Deadline: ". What goes to the AI is still only a word of our own list, and the person reads the line
  before they press "Send". Places that only a wish has added have no name there, and neither has a page that is the answer to a form.
- **While somebody points at a place, a copy of their page is in the memory of our program,** for 10 minutes at most (a starting value), one for each person. It is made
  from a page of at most 5 MiB, with at most 1 MiB of its style files. No timer throws it away: after the 10 minutes nobody gets it any more, and it goes when the next page is opened or somebody points again.
  A hostile version can write a page that takes us long to read: one of 484 KB took 0.33 to 0.36 s in three runs on a desktop PC (28 December). It is read on a thread that answers no requests, one page at a time for each person, but it still uses a processor core for that time.
- **What somebody types can still act in another person's page, if a version forgets to escape it.** Nothing in it runs as a script: the
  browser runs none in the class app (X12 in `evidence/attacks/README.md`). But the text is still markup. **A form in it that is left
  open takes the reader's next click:** a pupil's hand-in made the teacher's "Send message" set an assignment in the pupil's words, in
  Chromium and Firefox, on 25 December. It needs that click, and can only do what the teacher may do. A style in the text can hide or
  cover parts of the page. The AI is told to escape every text, and nothing of ours looks for one that a version forgot.
- **The code of a wish also runs in the machine of each wish that is built on it,** and nobody can check what it does there. Only
  its files get there: each such machine starts from the main app, and gets the files of all wishes on the way from the ledger. What
  is only in the memory of a wish's machine stays there.
- At most 32 wishes can stand on each other (a starting value). The next one ends before anybody pays for a question, and the owner
  has to look at it. An update tests each version with the checks of all that it stands on, each in a world of its own, so 32 of
  them need 528 worlds. For each new version the ledger keeps all files of the wishes below it, whole. Nobody has measured how much
  that is, nor how much memory a fork shares now that it starts from the main app and not from the wish below.
- **No update on virtax has carried over a wish that is built on another wish.** It has worked in containers, three times, by git and
  without the AI (25 December, one pair, with a stand-in for virtax, output not stored): each time the user had both wishes on release 2 (`apps/control/tests/whole-update.sh`).
  Only in the third run did the new versions start from the main app, as they do now.
- Without Chrome 152 or later, a link opened in a new tab can carry data out of a hostile page.
- On a normal domain, a hostile version could fill the browser with cookies for all our addresses and lock its user out
  until they delete them. A real installation needs a domain on the Public Suffix List.
- **A version can tell a test from real life, and behave only while it is tested.** A test gives the app a fixed time, but PHP's own clock shows
  the real one. The prompt forbids the AI to use that clock, and a search finds where it forgot that, but a version that hides its call gets
  through. Such a version still gets only what its own user may see and do. It will matter more when versions can be shared. Found by reading, not run.

## Power cuts, virtax and memory

- Our crash tests cover a crash of our controller, not a power cut. A test for power cuts of a machine ran on virtax
  once, on 24 December: 8 cuts, and no answered save was missing (`evidence/power-cuts/`). It doesn't cut the power of the server.
- **If the whole server loses its power, answered saves can be lost.** On virtax, a flush inside a machine waits for no disk: its docs say that a
  worker can lose what it hadn't pushed to its pool, at most 2 GiB of each disk ([storage](https://docs.virtax.dev/internals/storage)). Our ledger
  is on another disk, which does wait. So after such a cut it can be ahead of the database, for example say that an update is done
  while the database is back at the old release. We have neither measured how much is lost nor tried what `control` does then.
- **Four runs on virtax with `kill -9` around the switch have passed, three of one kind and one of the other, and no more** (25 and 28 December).
  *The real `control`, killed in the middle of its own switch, in three runs* (`evidence/kill-switch/`). **The newest** (53cc616b, 28 December, 48 checks, 0 failed) killed it in today's switch with twelve steps, at three moments that we chose, in three updates one after the
  other. First while the machine of the database stood still, just before a snapshot was asked for: it still stood still after the kill, the new `control` let it go on, and the old release stayed. This shows nothing about a kill during the snapshot itself. Then before the mark of the switch,
  with the database changed already: it went back. Then after the mark, before the saves were let in: it went forward. Each answered save was there once, counted again after each restart, from the beginning of the run: 93, 132 and 204 in all. 15, 108 and 150 of them had their answer before the kill.
  After the first two kills everybody had the version that they had before. After the third, when the update was through, the run asks that only for Cai, who kept the old version. **The two older runs** (9385c11c, and ed47bf6f with a film, 25 December)
  had an earlier form of the switch with ten steps, without the standstill, and killed `control` at the last two of these moments: 51 answered saves after the first kill and 98 in all after the second, in the filmed one 54 and 75.
  **We helped each kill to hit.** Our script held the database at the last two moments. At the first one it stopped `control` (SIGSTOP) before it killed it. It also started `control` again: nothing does that by itself there. No AI wrote in these runs, and test
  programs were the people and the owner. At each kill three saves were under way, which the script had made for it, and their senders never learned what became of them. None of them is there twice. So these runs say nothing about a kill at another step, and nothing about
  a power cut: only `control` was killed.
  *A test program in its place* (4100bce4, `evidence/copy-switch/`): three times a test program made of `control`'s parts was killed around the switch, and the real
  `control` did the repair: it went back after a kill before the switch, and forward after a kill right after it. In that run the real `control` itself was killed only once, while it was going back. Each of 61 answered saves was
  there once. A save that was under way at a kill ends as "unknown" for its sender: that shows that the gate held, and not that an answered save survives a kill. We did not see an answer of virtax get lost, so the
  repair for that (#364) is not proven there. The two stored runs before it (24 December) failed. The first one stopped early, by mistakes of our script. The second one got to its end, with each of 90 answered saves there
  once, but for a while the app of an update that had gone back was left over, until the next start of `control`. The run's ledger shows why: each start clears up one update, and our test program had left two. The script
  lets `control` clear up each one now. A test shows this only on a small model of `control` (`apps/control/tests/test_switch_clears_up.py`). On fakes, tests end the program at each step of the switch.
- We build and test on one virtax server. It runs in a virtual machine on a desktop PC, so times measured there are
  not for publishing without saying so.
- **We work around a mistake of virtax 0.1.19.** When two disks need the same new image at the same moment, it sometimes writes the
  image's layer twice, and then no machine can read it. So we make one disk from an image at a time (the lock `image` in
  `crates/adapters/virtax/src/lib.rs`). By its title and its code, a change in 0.1.20 (`193b39dd`) seems to repair this. We haven't
  tried it, and we stay on 0.1.19 until the event is over, because all our runs were made with it.
  If virtax never says clearly that it is done with such a disk, the lock stays: a new machine from an image waits and ends as `Unknown`, so
  no new release can be prepared, until virtax answers clearly or our program starts again. Machines that run and forks go on. We found this
  by reading and have never seen it on virtax.
- **Forks need more memory than containers.** In our first live test (virtax 0.1.19, nested VM, stand-in app), one more
  person added 22 MiB as a fork, 14 as a container and 175 as a whole machine (middle of three runs). One more run,
  which also checked every page fully, gave 25.8 for a fork and 12.9 for a container. The first fork costs
  about as much as a whole machine, because its point has to be in memory. What a fork gives for that is its own
  kernel and its own network. We never claim that forks save memory against containers.
- A new fork answers about 150 ms after virtax calls it running (middle of 40, seen in a nested VM, no measure of
  virtax's speed). A call that starts earlier can hang, because the fork still has the address of the
  machine it was copied from. We ask again instead of waiting.
- virtax's worker mostly says within a millisecond which machine is calling. While it makes and removes forks, a single
  answer took up to 0.58 s (nested VM, three runs, `apps/doorman/results/`). The doorman waits 1.5 s for its two
  questions together and then says 504. So on a very busy server an honest page can fail. Nothing is saved then, but a
  person who was saving reads "Was it saved?", because the app can't tell this from a save without an answer.
- Putting all machines to sleep before the server stops can't see a wake that is asked for at the very last moment.

## Saves and updates

- Database changes have to finish within 10 seconds, or the update fails and nothing changes.
- A person can save 5,000 times in 24 hours through one version (a starting value). After that, saving is refused until
  older saves are a day old, and the person sees our page. The count is in memory, so a restart of our server begins it again.
- The answers to saves stay for a day. 5,000 of the largest ones that we tried take 29.5 MB (output not stored). A person's next saves then
  delete them, up to 20 each. Those of people who never save again stay.
- Text with the character U+0000 can't be saved.
- A save that takes longer than 10 seconds to arrive, or is larger than 1 MB or 1,000 fields, is not read. The page says
  that nothing was saved. We don't have the text then. In Chromium, going back in the browser brings it back. **In Firefox
  it is gone:** all our pages forbid the browser to store them, and then Firefox forgets what was typed there, too (tried
  on 24 December, Firefox 162, output not stored). Our page says that only some browsers still have it, and to copy it before sending again.
- **A wish or a save of over 1 MiB mostly ends in the browser's own error, "The connection was reset", and not on our
  page.** That is about a million letters, or 175,000 like "ă". We refuse it by its size, read no more and close, and our
  answer can get lost on the way. Nothing is saved then, and nobody works on such a wish. On 24 December, with browsers on
  Windows and `control` on fakes in Docker Desktop, Chromium showed our page in 1 of 31 tries. Firefox did in 19 of 20 up
  to 1.2 million letters, and in none of 19 from 1.5 million on. A program on the same Linux as `control` got the answer
  each time (80 tries). The output of all these tries is not stored.
- An update cuts off a save that is still running after 5 seconds. The person is told that we don't know whether it was
  saved.
- **What people save in the last moment before a switch is in no test.** The search for people's saved records runs in a copy of the live data. Before the tests are over, the
  update asks once more who has other small records now, and tests only these people again in a new copy, at most three copies in one update. Whoever saves after the last
  look, or during each of the three, comes along although nobody has looked whether the new version still shows that. If a switch is put off, that time gets longer.
  All of it is still there after the switch. How long a second copy holds the saves on virtax is not measured.
- **The new split of an update's tests has run on virtax three times** (runs 16 and 17 on 25 December 2026, run 18 on 28 December; run 17 failed by one error page). The check of a wish on its new version and the owner's checks run in our invented school, on invented data, and only those of the
  owner that just read run on the copy of the live data too. The comparison runs on that copy, as before. In every earlier update that is stored from virtax, all of them ran on the
  copy. Three runs, with four wishes that had met this release before, say little about other wishes.
- **Somebody else's data can still send people to the normal app for a while.** The test of an old version runs the wish's own check and all of the owner's checks
  in the copy of the live data. One new task or message from somebody else can make one of them fail although the old version is fine. Then
  everybody whose new version did not pass gets the main app until it does.
  Three of the ten wishes have a check of their own that counts or orders a whole page or list (4, 7 and 9, `evidence/ten-wishes/run/`). A new version isn't hit: its own check, those of the
  wishes below it and the owner's checks that type, count or follow a link by its text run in our invented school. This is read in the code
  (`old_version/mod.rs` and `run/rounds.rs` in `crates/updates/src`) and not tried on virtax. In containers it happened to a wish on the second app:
  its check wants exact numbers of open tasks, somebody had added one, and the old version counted as unsafe although it works.
- **A school without our invented people can't be updated with the checks that we have.** The owner's checks and the comparison need these people.
- **One short message, or 50 of them, no longer stops an update, but long ones still can.** The owner's checks that type or expect that something is not there run only in our
  invented school now. With messages, two ways stay for one person, and both take six days of the longest messages: see "One person can still stop an update for everybody
  with long messages" and "The same six days are enough in another way". Found by reading, not tried on virtax.
- The tries to bring a wish along end with the update. Whoever is left behind gets another chance with the next release, or
  by making the wish again in the normal app. Nothing can be added to an old version, and the page says so.
- Whoever was left behind through a whole update comes along to the next release only with the AI, so that costs at least one
  question for each such wish. A merge needs the old app, and the switch has removed its clean point, the only place where its
  files come from.
- Whoever was left behind through a whole update is compared in the next one with the main app of the release in between, and not with the
  one that their version was built on. So the owner can be asked about a page that only that release has changed, although the new version
  is right. It takes a third release. Seen with the real comparison on four pages, not on virtax. Not tried: a release in between that also
  asks for its data in another way.
- Whoever was left behind keeps the labels of the old release too, because the list of a release only says what changed since the one before.
  So if a label was renamed in the update that left them behind, their check doesn't find it in the next one, and the wish stops there. If a
  later release uses the old text for something else, the check finds the wrong thing.
- **A third release can't rename a label again, and new wishes would be built with the oldest name.** The list of a release can only name labels of the
  first one, so "Due date and time" can't get another text. The questions about a new wish follow only the list of the live release: with a
  third one that says nothing about this field, they would call it "Deadline" again. And a wish that is made on release 2 and uses the
  new label counts it as its own, so no later list would change it. We have two releases, so nothing of this can happen yet.
- If the owner confirms a wrong pair of labels, and the new text belongs to another field, a check types into the wrong field. An update notices
  that only if a page or a save then differs. A step that only looks gets weaker too: if it says that a text is not in the field, it looks at
  the other field, where that text never was, and always passes. So a broken version can come through if no page and no save differs. Whether
  an entry is right, only the person who reads it can say.
- Before a wish is built with a new label, an update asks the new app whether the old one is gone there. It doesn't notice every one that is
  still there. Of two such labels in one form it asks only for the first. Once a form says that its label is gone, nothing more of that scene
  is asked, so also no later form with the same label. It can't ask a form that only something of the wish finds. And if something in the step
  is there twice that can be something else than the label, such as two rows with the same words, or two buttons in a form that is found by
  its heading or its ID, it takes the label for gone. The wish is built all the same then, fails its own check and is left behind. The tries
  are paid, and the owner doesn't read which label it was.
- If a try with a new label fails, and the next one ends because the old label is suddenly there again, the question to the AI after that
  has neither reason. It takes a wish that is built on another wish, and that one has to answer differently the second time (found by
  reading, not run).
- Asking for the old label can also use up the first try, before anything is built. Only the first try merges the old change into the new
  release, so then the AI is asked at once. That costs a question, and the person gets a rebuilt version although their old change may still
  fit. It takes an answer that is not the same each time. A wish that is built on another wish gets there if that one answers differently the
  second time, or did not start in time at first. A wish directly on the main app gets there only if the new app itself shows the old label
  one time and not the next (found by reading, not run).
- If a wish has a field on a page of its own that is called like one of the app, and a release renames the app's field, the check of the wish
  looks for the new text there too. The page of the wish still has the old one, so the wish is left behind.
- A wish that touches a file of over 2,000 lines is never merged into a new release. The AI is asked instead, so
  each update costs a question for it.
- The AI gets no app of over 200 KiB, all its files together. In a larger one nobody can make a wish. If a new release makes the
  app that large, an older wish comes along only if it can be merged. Otherwise, and always if it touches a file of over 256 KiB,
  it is left behind without a question.
- If our own program is ended three times while it tests the same version, that version is not carried over, although nothing
  may be wrong with it. We can't tell whether the version ended it. Its people stay safe.
- After a failure that a version could have caused, such as a machine that is gone, an update looks whether the plain new app
  can be built and tested now. If it can't, the failure was ours and costs the version nothing: the update waits. If it can, the
  failure counts against the version. So three short failures of ours that hit the same version, and are over a moment later,
  leave it behind for this update, although nothing may be wrong with it.
- A question to the AI can be paid without us getting the answer: the connection breaks, the service fails, or it takes over
  ten minutes. We can't tell, so it uses up one of the three tries. Three of these in one update leave a version behind,
  although nothing is wrong with it. A wish that is being built for the first time ends if the last of its three questions about
  the test, or about the code, got no answer, or one that was cut off. Its person reads that we got no answer that we could use, and
  is asked to send the wish again. If the wish is too big for one answer, that can end in the same way, and the page doesn't say so.
  A service that fails quickly can end a wish or leave a version behind within seconds. If it only says that it is busy, nothing is paid and we wait. While a wish is built for the first time, the
  question after a lost answer has neither the earlier failure nor the change so far (found by reading, not run).
- Before an update builds any version, it compares the plain new app with itself, so that something random in a release isn't
  blamed on a wish. It sees only the pages that the owner's checks and journeys open. If something random is on a page that only
  the check of a wish opens, that wish does not come along, and the reason blames its code.
- Whether a rebuilt wish still finds somebody's old records is seen only on pages that links lead to. We see that the version
  asks for the record, not that it shows it. If the old version shows none of somebody's records any more, that person's test
  passes without having compared anything. The log counts these cases.
- An old version is tested after the checks of the new app, in the same data. If one of those saves or changes something that the
  check of the wish looks at, the old version counts as unsafe although it works, and its people get the normal app.
- The comparison in an update misses a failure that looks like "nothing": if a version says "nothing this week" because it could
  not read the data, no normal journey shows it.
- When the owner compares two pages, they see them without the app's pictures and without what a script would do. At most four pairs
  and 2 MiB are kept. The others are only named. **The four are the first ones in order, not the most telling ones:** for Mira's wish, 28 steps
  looked different. Her four pairs showed two pages, and six other pages that also differ were only named, the same in runs 10 to 16
  (`evidence/golden-2/`). A yes counts for those too, and then the only yes says so: "Yes, also to what I have not seen".
- An update that is going on in the ledger of an older program is read as damaged by a newer one that stores more about it. So
  don't replace the program in the middle of an update: let it end, or stop it, first.
- A program from before renamed labels can't read the row of a version whose check got one. So after the first update with such a label,
  nobody can go back to it.
- **That comparison is strict, so it also refuses rebuilt wishes that are fine** but save or work in another way than before: all
  ticks of a task are saved in one go, old ticks are rewritten once in a new form, there are links instead of a box to choose from,
  a button has another text, a list has another order, put-away messages are in a folded part of the same page, or a warning has a page of its own.
- **The comparison does not notice what a release itself does to old data.** If a database change spoils old rows, the new app and the rebuilt version
  show the same damage, and that counts as right. What notices it today is the owner's check that reads old tasks, messages and hand-ins by their
  number, in the copy of the live data (`checks/pages.json` of a release). It sees only the rows that it names. Found by reading, not run.
- **Nobody notices if "Assignments", "Upcoming work" or the page of hand-ins breaks only with live data.** The owner's checks open these three pages only in
  our invented school. In a school with many hand-ins they don't open at all (see "A teacher loses three pages" below), and then every update would
  stop. The old rows themselves are still read in the copy of the live data, on the pages of single tasks.
  The test of an old version still opens all three with live data. In such a school no old version counts as safe, and its people get the main app until they
  have a new version. The update goes on for everybody else.
- **Of 20 planted faults, 19 are noticed by at least one of our tests, and the comparison stops 7 of 20 harmless changes by mistake** (`evidence/faults/`,
  containers, no virtax, one run on 25 December). It asks a person about 12 more, so only one goes through by itself. For two of the 19, names of other pupils on a page or
  in its source, we made a rule after we had seen that nobody notices them (17 before). Nobody notices a wrong order that shows only next to a later deadline. Of the seven false alarms,
  two come only from a page that is new in the release, and five from the change itself: other reads, other saves, another order, another button, and a menu in place of links.
  "Noticed" means that a test says something else than about the same wish without the fault, and a real update has no such second version to
  compare with. Counted without it, our tests stop 18 of the 20 faulty versions and 7 of the 20 harmless ones, and ask a person about 2 and 12 more.
- **On 24 December the comparison stopped 11 of these harmless changes and asked about 8 more.** Of the four that it no
  longer stops, three were stopped only because of one renamed label, and release 2 says now what the new one is (#144). The fourth reads a list in smaller
  pieces, and has a rule of its own now (#260). We had seen all four stopped before we made these repairs, so this is no proof for changes that we have not
  seen. **It has a price:** before, our tests stopped 19 of the 20 faulty versions. The wrong order was stopped only by accident, because of that label, and now a
  person is asked about it. The other half of the price is further down: a version that forgets a class is no longer stopped.
- **A rebuilt wish is stopped if it names a person whom neither its old version nor the new app names at that place,** and that can be wrong:
  if the old version wrote the same name in another way (only the first name, or a tag or `&nbsp;` in the middle), a right version is stopped, too.
- **That rule takes the names from the copy of the live data that the test runs in,** so it knows whoever is in the school. If somebody
  there has an ordinary word as a name, a version that writes this word is stopped although it is right. If the names can't be read, the
  update says "not now". Nobody notices if a page names somebody whose name is a part of the reader's own (Maria Pop, if Ana Maria Pop reads). It looks for mistakes: whoever wants to hide a name can. This ran on fakes only: our own test school and the one of the demo have the same ten people.
- **A rebuilt wish that reads a teacher's whole list pupil by pupil is stopped by mistake.** Our data service writes such a list down as the one of whoever
  asks, and the comparison doesn't know who is a teacher. A pupil's page that asks for another pupil's work would look the same, and that has to be stopped.
- If a rebuilt wish reads all tasks class by class, a person is asked, and often no page looks different. The page of the question says why. But the
  list of the update, the map and what people hear after it still say that a page looks different. And if the kept pages can't be read, the question
  can only say that it is one of the two.
- **If a rebuilt wish forgets a class on a page that it changes, the comparison no longer stops it and only asks a person.** It can't tell such a version from one
  that reads all classes one by one. So the owner has to notice what is missing. None of the faults that we planted forgets a class, so we don't know how often
  somebody would.
- In the comparison, whoever made a wish opens its pages, but saves nothing there. If a rebuilt version shows everything and saves wrongly for its
  author alone, we may not notice it. Other people who use a shared version, and are neither its author nor in its check, are not looked at in the comparison.
- **A rebuilt wish that is right is stopped if a page that is new in the release looks different with it,** because the old app has no such page to compare with.
  That happens if the wish covers this page too, or if the page lists something that the check of the wish has saved. Two of the seven false alarms come only from this
  (H07 and H18). A rule that asks a person there is written with its tests (#266), and its code (#272) has not been tested. It is not in: about 160 lines in the most
  delicate part, a week before the freeze, for two false alarms. And a mistake that shows only on such a page would be asked about in some cases, and no longer stopped.
- **Whether a new wish will come along at the next update is only a guess.** Before the yes, the owner's checks of today's release run on it, and
  if one fails, its person reads that the version will probably not come along. The next release brings its own checks, so a wish without a
  warning can still be refused, and a warning can be wrong. An update also compares pages and looks at people's saved records, and that isn't
  tried before the yes. If one of our own parts is in trouble, the page says that we couldn't find out. The owner hears nothing of it.
  The pages for wishes have run these checks since [the fourth run of golden path 1](../evidence/golden-1/README.md#the-fourth-run-25-december-2026-with-cards-and-with-the-owners-checks-before-the-yes), on 25 December. On virtax that was before each yes since then, on 18 wishes in 15 runs, and they passed each time, so nobody has seen the warning there. It was tested on fakes only, and we give no number for how much longer a wish takes with it.
- If a rebuilt wish has its style rules at another place in the style file, a person is asked about every page with that file, for this one cause.
- An update asks whether the check of a wish also passes in the new app without the wish, but only after a build. If the release does the
  thing by itself, the change often fits nowhere, and the AI has had its three tries before a person is asked.
- If a new release does by itself what a wish did, the wish never counts as "the same". On a page a person decides. If both save
  the same, the version is not carried over, because it could send a message twice.
- If a wish adds something, and a new release takes away or moves what stood right beside it, nobody knows if the two belonged
  together. On a page a person decides. If it is a save, the version is not carried over, although it may be right.
- Which row of a list became which one is known by its ID, or else by its words. If a release sorts a list anew and changes each
  row, a person often decides. But in three cases a mark of the wish can stand at another record, and nobody is asked: the new app
  shows another record in the place of the old one, and it is the only row that changed or has the same words, such as the same
  date; the mark is a row of its own and the new app shows a new record right beside it, as another row; or the names stand in one
  list and the marks in another one, as in the columns of a table, and only the names are sorted anew. The first case is there for
  saves too: then the wrong message could be the urgent one.
- **A fourth such case:** the number in a title is a day too ("Homework 7" and "7 January"), and a new release moves every day by one.
  If the title and the day stand in one text, or in two elements of one name (two `span`, for example), the mark of "Homework 7" can
  stand at "Homework 6", and nobody is asked. In a table we compare column by column, so there the two are told apart. Where a cell
  spans several rows, it can still happen, but rarely.
- **A fifth one:** a new release doesn't show the titles any more, and one new line or column names the next task. Then the mark of that
  task can stand in the row before it. The same can happen in a table if the titles have another word now ("Chapter 2" for "Unit 2") and
  a new column names the next task by its old title. And if every day moves by one, and the titles are gone, or they move into another
  element and a new line in front names another task, the mark can stand at a task whose new day is the old day of the right one.
  Nobody is asked in any of these. Only an ID in each row rules all this out. In our random tables (`evidence/random-tables/`) without the titles and with a new
  column that names the next task, a mark at a wrong row was "the same" in 26 of 339, and in 24 before we compared column by column.
  With another word in the titles it was so in 8 of 224, and in none before.
- **A sixth one is about the column:** if two cells of one row both move, such as a start and an end that are a day apart and move by
  one day, the mark of one can stand at the other, because that one has the text now that the marked one had. Nobody is asked, and an
  ID in the row doesn't help. In our random tables (`evidence/random-tables/`) this was so for 24 of 25,019 marks in a wrong column, and for 25 before we compared
  column by column.
- If a new release moves words from one row to another one, for example because every date moves by a day, if it changes the
  elements of the rows in more than one place, or if it adds a column with the same words as another one, it is often not clear which
  row is which, unless the rows have an ID. On a page a person decides about the wish's change there. If words move between the saves
  of one step, the version is not carried over, although it may be right.
- If a wish and a new release both add something at the same place of a page, and not the same kind of element (as two links in
  the menu), a person decides. Otherwise a mark of the wish could stand at a new record, and nobody would know. If one of the two
  adds only a style or a script, that is no question: the wish's has to come last.
- If both add a column to a table at the same place, a person always decides, because a mark could stand below the wrong title. If
  the table is made of other elements, such as `div`, nobody is asked, and that can happen.
- If a wish and a new release both change a page with very many or very deep lists, the comparison stops after a fixed amount of work,
  so that no page takes minutes. Then a person decides about that page, also if the version is right. A list of 1,000 messages that both
  have changed needs 4 % of that amount, a table with 98 columns and 30 rows 6 %, and none of our 376 recorded pages a tenth of a percent
  (`evidence/random-tables/`).
- If a page of a version runs, loads or opens something by itself (a script, a picture, a film, the next page) and the new app
  doesn't do that on this page, a person decides, because nobody recorded what it shows. If the new app does it too, nobody is
  asked: we see that the page loads it, and not whether the version has put something else behind that address.
- The comparison takes any 32 digits in a form for the form's ID, also those that the router never gave. A version that makes them
  up passes, and then nothing can be saved on that page.
- If a wish and a new release both add a page title or a base address at the same place, the browser takes the first one. We don't
  check which one that is.
- The list of new names in a release can't say that a field is gone. A wish that saved such a field is not carried over.
- The comparison doesn't see spaces that only a style shows, such as line breaks in a message. Style files are compared line by
  line, so we see that a wish's lines are all there and not that they still do something. A new release can bring a stronger rule,
  or put a comment around their place. Then the wish has lost its look, and nobody is asked.
- The test of an old version has its worlds side by side since 24 December, as many as there is room for. On virtax it ran in
  run 8 and runs 10 to 18 (`evidence/golden-2/`). How many worlds were there at once, we have not looked up, and how much time it saves there, where all
  worlds share the processors, is not measured.
- **Many wishes make every update long.** Each wish that somebody said yes to is tested, also if nobody uses it now, and nobody is switched before the
  last one is done. Four wishes took 4.6 to 12.8 minutes on virtax (runs 8, 10 and 11). Nobody has tried many more.
- The versions of one update are tested one after the other. Side by side would save minutes but cost memory, so it is not built. The text
  is in spec 05 ("What runs side by side"), and tests for it are on the branch `w2-15-versions-side-by-side`.
- The owner is asked about a page before the old version is tested, and a yes ends that test. On virtax the questions came first in runs
  10 to 16, but each time the yes came when the tests were over. So a yes that ends a test ran on fakes only. If the owner
  changes a no into a yes after the next try has begun, the yes comes too late: that build is removed already, and the page says so.
- The test of an old version with the new data finds only what the owner's checks save. If they save nothing, no old version
  counts as safe. The same happens if the checks of the two releases get in each other's way, for example when both hand in
  the same assignment as the same pupil: that works only once. It happened to our second app: both releases added a task with the same
  name, and then no old version was safe (`evidence/team-app-update`, run 4 and 5). So whoever writes a release gives its checks other texts.
- While the live system is copied for an update, new saves wait (planned: at most 5 seconds) and then go on, each one once. After
  10 seconds, or when 200 requests wait already, the person gets their text back instead. A save that was already running and is
  slower than 1 second is refused; nothing of it is stored, and it can be sent again.
- When a test of a version ends without a result, the update looks whether our server is quick enough: the plain new app has to show its
  pages to one person in 30 seconds. If it can't, the test doesn't count, and the update waits as long as that lasts, until the owner stops
  it. If the server was slow only for a moment, the test counts against the version; after three of them, its people get the normal app
  although nothing may be wrong with it. The 30 seconds are a starting value, tested on fakes only.
  That look uses the copy of the live data. So in a school with many tasks and long hand-ins it can take over 30 seconds on a good server, and then each
  update with one such test waits until the owner stops it. That is a calculation, not a run.
- An error page with the status 502, 503 or 504 can be our own silence, or broken code, and nobody can tell which. So the first one proves
  nothing, and a second round that ends at the same place counts against the version. If our doorman gives up twice in the same place, a good
  version loses a try. That includes a doorman that doesn't hear in time which machine is calling. If virtax's worker fails outright, the
  doorman says 403, and that still counts against the version the first time.
- The test of people's saved records looks a second time at once after such a page, not in a second round. The two looks are only seconds
  apart, so a longer slow spell of ours can hit the same page twice and cost a good version one try, if the server is quick again when we ask.
  If a page of the old version is broken both times and not all of somebody's records were found, nobody knows what was behind it. If that
  page is really broken, the version stays unsure, and nobody is moved to it.
- One page of an old version that always says 502, 503 or 504 makes its test with the new data end without an answer, so it doesn't count
  as safe, and its people get the normal app until they have a new version.
- While an update switches, every page waits. If the way back takes over 8 seconds to make, the switch is put off and comes again later.
  Then people have waited for nothing, and it can happen more than once. After 10 seconds they see "one moment, we are updating". The new order (the
  new app runs before anybody waits) has run on virtax in runs 7, 8 and 10 to 18 (`evidence/golden-2/`). The limit was not reached there, so it was tested on fakes only.
  We could probably do without the wait for the way back, and have not tried it: [spec 05](specs/05-update-tester.md#6-switch), "Why the change (step 6) and the switch (step 7) are two transactions".
- If the live database can't be reached while an update switches, the switch goes back and comes again later, twice at most. Each time every
  page waits, and the old database may have to start again. The third time the update stops, although nothing is wrong with the release. This
  was tested on fakes only, not on virtax. If the pause or the database change gets no answer at all, so that nobody knows whether it
  happened, the update still stops the first time.
- **If nobody finishes a way back of the live database, the disk of the old one stays.** The program repeats such a way back until it is through,
  and removes the old disk only then. But if somebody ends that switch by hand in the ledger, the disk stays until the next way back removes it,
  and until then the log warns every minute with the ID of the old machine: "not done, the next pass tries again". The disk stays on purpose:
  until the new database runs, it is the only place beside the snapshot that has what people saved. Tested on fakes only.
- **If the live database has no room on its way back, the tests of the wishes are cut off for it.** Such a wish is tested again a little later. It
  loses no try, and nobody pays again. But if it had passed its own test already, some of what is shown before the yes can be missing: what the AI
  decided, which parts nobody has tested, and what the owner's checks say. And the room can be taken again, if another test begins in that moment or
  if a machine has it that is no test, such as the one from which a version is just being made. Then everybody waits for the next try, 5 to 10
  seconds later, and that can happen several times in a row. Tested on fakes only, not on virtax, so nobody knows how long virtax takes to remove
  a test.
- **On virtax 0.1.19 a snapshot can have a disk that is older than its memory,** and nothing in it says so
  ([their issue #1987](https://github.com/boxd-sh/virtax/issues/1987), repaired in 0.1.20). When a switch goes back after the database was
  changed, the live database goes on from a snapshot, and with the fault an older save could be missing after a later restart. So a switch lets
  the machine of the live database stand still while the snapshot is taken, as their issue advises. Updates on virtax have done that since
  25 December 2026 (run 16 of golden path 2 was the first), and on 28 December one went back with it, after a kill: the live database went on from its snapshot, with each of the 108 saves answered before the kill there once (`evidence/kill-switch/`). It shows that the way works, and not that the pause was needed: nobody stopped that machine hard afterwards, which is when the fault would show. The snapshot for the test worlds is taken of a machine that runs, so a test could still see such a fault. No live data comes from there.
- **If somebody's app has over 200 addresses, an update can't finish the search for the records that their version saved.** It opens at most 200,
  and each task of a pupil has an address of its own. A teacher may set 50 tasks a day. The answer is then "we don't know", and after three rounds
  the new version isn't used. If it happens to a person of the checks, the test of the old version can end the same way, and then its people get the
  main app. Found by reading, not run.
- **Of a page that goes on without an end, an update looks at one step only.** A calendar always has a next month. The owner names such pages, and then
  the next and the previous month are opened, and nothing after them. So for an app with such pages, "the old version is safe" and "every saved
  record is still found" say less: what stands two months away is not looked at. If the owner doesn't name the page, the search never ends, and the
  answer is "we don't know". That happened in the second run of an update of the second app (28 December 2026, in containers): one
  person got the main app although their version worked. The school has no such page.
- **An update needs memory for `control` itself, and nobody reserves it.** To compare the new app with itself, it keeps all pages of both worlds: at
  most 334 MiB with 61 MiB in each world, and 655 MiB if a page can be our own silence (one run on a desktop, `evidence/team-app-update/memory.sh`).
  In our live runs `control` runs beside the server and not on it. Nobody has measured it on a computer that has `control` and the
  machines together: there, that much would have to be kept free. An app whose
  pages are over 64 MiB in one world, all its owner's journeys together, can't be updated: the update stops and the owner reads why.
- **An old version that answers with an error on a page isn't unsafe for that alone.** The test sees it only if a text is missing because of it, if the
  router can't show the answer, or on a page without an end. Found by reading, not run.
- **A version that is slow only while it is tested costs everybody time.** Each check of it ends after 120 seconds, and the comparison sends nothing more after 10
  minutes. But a version has up to three tries with up to three rounds of tests each, and nobody is switched before. Found by reading, not run.
- **A repaired security hole doesn't reach whoever stays on their old version.** The test of an old version asks only whether it works with the new
  data, and a release can't say that it has to reach everybody. A page of a wish that copied the old lines keeps the hole on the new release
  too. Found by reading, not run.
- A release whose database change is refused only at the very end, by a check that Postgres puts off until then (a deferred constraint),
  looks like a lost connection to us. The update then says "not now" again and again, until the owner stops it. Our own change has no such check.
- One statement of a database change may run for 10 seconds. If one always takes longer, the update says "not now" and names the code 57014,
  again and again, until the owner stops it: we can't tell a slow change from a slow server.
- An update begins only if the server has room for five copies of the system at once, 5 x 768 MiB beside the live one. That is asked once.
  If the room goes away later, the update says "not now" and why, again and again, until the owner stops it.
- After a switch, nobody can go back to an older version of theirs until the update is cleared up.
- Many tests of an update run in a copy of the live data. What a page showed never reaches the AI, and neither does an address that is not
  on the owner's list of pages. `control` reads that list when it starts, so it says nothing about a page of a release that came later: then
  the AI hears only which step failed, and not on which page.
- Without an AI, a wish comes along to a new release only if git can carry it over. Otherwise its person stays on the old version while that one is
  safe, or gets the normal app. In our `live` profile the AI is off.
- With an AI that nobody can ask for a while (the plan is used up, or nobody is signed in), an update waits for it. The owner can stop the update.
- **If the spend cap is used up, an update that needs the AI waits without an end,** and nobody gets the new release until the owner raises the cap or stops
  the update. One person can use it up with many wishes. Found by reading, not run.

## The pages for people, Pixelfed, and what has run on virtax

- The class app has no passwords: everybody picks who they are. So on a public demo, whoever picks a person from the setting `owners`
  can start and stop an update. Leave that list empty there, or put the whole demo behind a login. Visitors who choose the same person
  there also share that person's 32 open pages and 50 messages a day.
- **Others can use a change that one person has kept, each in a machine of their own** ([spec 13](specs/13-shared-branch.md)). It has [run on virtax once, and passed](../evidence/shared-branch/README.md),
  on 28 December, in the class app only: one wish, one who joined, and test programs as all the people. The owner's page showed the whole code, and a program pressed yes, so nobody judged that code.
  At most five people ever join one change. That rule was tested offline only. Two clicks at the same moment can make it six: we know that from reading the code, and no test shows it.
  - Not in that run, and tested offline only: an update of a shared branch. A harmful change that is shared was not tried, on virtax or offline. Two things that stand against one have tests: the rule about roles, and that the owner's page shows the whole code.
    Also not in the run: a second one who joins, a save through the shared change (its page only reads), and the panel beside the app.
  - What a hostile change still gains: in the machine of each new person it reads and saves as that person. It can hand in work or write to a teacher in a
    pupil's name. A teacher's change can send what it sees to that teacher's pupils and their parents as a message, and to another teacher of the class as an
    assignment. An owner is shown its code and has to say yes before others get it. That lowers this and does not remove it: a review can miss code that hides well.
    Letters that look like others, such as a Cyrillic "а" in a name, are not marked on the owner's page.
  - One hostile wish now gets several machines, and two are enough to hold every connection to the database (X11c). Before, that took two people with a wish each.
  - Only people with the author's role can use it. We look at both roles at each click that leads into the change. If a role changes while somebody uses it,
    without a click, nobody looks.
  - After an update, whoever came along uses a build that no owner has read. The owner's page says how many they are, and nobody new gets it until the owner has been shown it and said yes.
  - If the records of one person are lost in the test of an update, the new build fails for everybody who uses the change, its author too.
- Several people in one machine is rules and tests so far, and no page uses it. The tests run on fakes, with the ledger in SQLite and with the people's
  rows in Postgres. The factory isn't built either, so no real version can get as far as the owner's yes to a shared machine.
- Whoever uses a version made from somebody else's wish can't make a wish of their own on top of it yet. Their page
  says so in place of the form, with a way back to the normal app.
- When somebody joins a shared version, their small records come along if both versions keep the same kinds: the same names and
  the same patterns of keys. We don't compare what is in a record. Otherwise they start empty, and the old records stay.
- **An installation from before the rules for sharing (#185) can't be brought along.** Its live database and the stored point of the invented
  school have an old table of people, and nobody can change a point. Only a new ledger together with a new live database helps, and that begins
  without the old data. `control` and `first-database` refuse a ledger file of the older format at the start, say so, and leave the file as it is.
  An older `control` can go on with it. It can't open a ledger that the new one has made.
  After a new beginning, the machines, disks and points of the old installation stay on virtax until somebody removes them by hand: they have
  the mark of the old ledger, and the new `control` never touches them.
- "New on the first page: ..." in a trial is proved for a person of the test school with the same role, and not for the one who reads it.
  If a page shows the link only to some people, the hint can be wrong. If the check doesn't begin with a new link on the first page, the trial gives no hint.
- What the app says about a wish ("Your wish is ready.") appears when the page is opened. A page that is open already doesn't change.
- A trial of a wish lasts 7 days. Without a yes by then, the wish goes away with everything that was saved in it.
- A trial sends nothing to others and changes nothing of an older wish. So a wish about a form that sets a task, hands in work or
  sends a message can be tried only up to its button, and our page says so. If the same form also saves something of the new wish,
  that part is saved, and the page doesn't say it.
- While the start of a trial waits, for example for room, its author can't try another wish, and can't say no to this one
  yet.
- The pages for wishes have run on virtax 20 times, with a real AI and one sentence each, and a test program made the clicks: with the class app five times as golden path 1 (below), three times with an update after it, once with somebody who joined, ten times with the ten frozen wishes, and once with our second app.
  In the fifth of the five there was a second sentence, which the AI had to stop.
  A first run with that app failed at its first page, so nobody got as far as a wish there.
  Otherwise they have run only offline: on fakes, with recorded answers of an AI. In our `live` profile the AI is off unless somebody
  turns it on, so there they say that nobody can make a wish
  (what a real AI has built: see "Which stored runs show a real AI" below).
- Whoever chooses the same invented person sees that person's wishes, with their words.
- A wish can't be stopped while it is built, and its words can't be deleted. Whoever changes to another app ends their
  open wish, but we still build it to its end, and its questions to the AI are paid. If they go back to the app that it
  was made for before it is built, it goes on, although the page said that it ends.
- Nothing limits how many wishes one person makes, one after the other. All wishes share one spend cap.
- **A wish can wait without an end because of the spend cap.** Before each question to the AI, we set aside the most that
  it can cost. Through `claude -p` that is almost 2 dollars, while the 57 answers of our two rounds of ten wishes cost 0.01 to
  0.23 each. If the answer gets lost, all of it stays counted, because we can't know what was paid. When the next question
  doesn't fit under the cap any more, the wish waits and tries again, and that never ends by itself. The page says only
  that the wish has to wait. Only a higher cap helps, and that is for the owner to decide.
- **A version whose health page computes for more than about 5 seconds can pass its test and then not start for the
  trial.** The test asks that page once and waits 10 seconds. A start asks twice with 0.3 seconds and then with 10 seconds
  each, for 30 seconds in all, and the machine goes on with each question that we gave up. With the class app
  in a container (1 processor, 256 MB, 24 December 2026, output not stored), a page that computes for 3 seconds started after 9.1 to 9.4
  seconds and one that computes for 5 seconds after 26.9 to 28.4, in four runs each. With 6 seconds it never started, in
  three runs. The author then reads that the owner has to look at the wish.
- We work on two wishes at the same time, and the others wait in line. Two is a guess. A wish that had trouble comes after
  all that had none, so it can wait for long while many new ones come.
- **A slow wish can hold up a new wish that is built on it:** if a run of the test takes over 120 seconds without the new change,
  the new wish waits until the next release is live. While it is tried again, it holds one of these two places and the memory of
  its test worlds. An update doesn't wait for it, but on a server with just enough room that memory can make it say "not now".
  Found by reading, not run.
- A wish that has to wait because of trouble on our side is tried again after 5 seconds, then after longer and longer
  pauses of up to 5 minutes. So it can wait for 5 more minutes after the repair. A restart of `control` tries everything
  at once.
- **If the folder of the live release is damaged or can't be read, every new wish waits until it is whole again.** Our
  questions need the labels of that release. The log says what is wrong with it. No page of the owner says that a wish
  waits, and nothing checks this folder when the program starts, so the first wish finds it.
- After a crash in the middle of the start of a trial, the page can say "Your wish has to wait" for some seconds
  although it goes on.
- If the ledger can't say how somebody's wish ended, because its operation can't be read or was taken back by hand,
  their first page says that it can't be shown, and they can't make another wish until it is repaired. Their app and the
  way back still work.
- While somebody waits for a wish, the page loads itself again every 10 seconds. In Chromium and Firefox it stays at the
  same place, but the focus of the keyboard is lost. A link on the page stops the reloading.
- If we can't read who is signed in, the page that says so doesn't load itself again. Whoever waits for a wish has to do
  that.
- **On a very slow disk, a first visit can get "The app is starting" in place of the page.** Whoever comes first to their version
  starts a machine, and that writes about 15 times into the ledger, one after the other, each with a full sync, because the ledger has to
  survive a power cut. The fleet waits 5 seconds. Without virtax and beside other tests, 24 such visits took 0.5 to 2.0 seconds (24 December, six runs, our desktop PC, output not stored),
  and nearly all of that was these writes. At about 330 ms for each write, the limit is passed. The start goes on, so a later try finds the machine.
  One check of ours got this page on 24 December, before an update had begun. It did not come again in the six runs, so the slow disk is its likely
  cause and not a proven one. The log now says which limit it was.
- A wish that somebody sends while `control` starts is not sent, and nobody says so: they see "The app is starting", and
  then their first page without it. In Chromium, going back brings the words back.
- A second `control` on the same ledger file does not start. Nothing notices one that runs with a copy of the file, or after somebody
  deleted the `.in-use` file beside the ledger while the first one runs. The two would remove each other's machines.
- Each view of the pages for wishes reads all versions in the ledger, every 10 seconds while somebody waits. The list
  "Earlier wishes" has no limit.
- If the database hangs just when somebody goes back to another version, and meanwhile they try a new wish in a second tab
  and say yes to it, that yes is lost: the wish is gone, and they are told that the trial is over.
- If our program ends right after somebody went back to a version of theirs, or the database gives no answer to that, and an
  update came just before, they stay on a version for the old release until they open the normal app. If the update has
  removed that version already, they see an error page until they open the normal app, or until the next update moves them there. It holds up no update
  (tested on fakes, `crates/updates/tests/run/gone.rs`).
- The connection to the database is not encrypted. It stays on one server.
- Pixelfed ran on virtax twice without a wish (24 December, plain update in a fork, one round with 2 GiB and one with 1 GiB, all
  15 checks passed). Times come from a busy desktop and are not for publishing.
- The bakery wish survived the real update in a fork on virtax, in two rounds on 24 December (28 and 30 checks, the second one
  with a real browser). It doesn't show the whole product: scripts did it and not `control`, nobody was switched to the new
  version, and the wish was built again for the new release before, so the fork only got the finished files.
  It is one wish and one update, built by coding agents and not by our product (`experiments/pixelfed/wish/README.md`).
- During its update, a Pixelfed fork shows no page for 9.2 to 23.2 seconds (six updates in four runs, busy desktop,
  not for publishing). The original keeps answering.
- Making a disk from the Pixelfed image took 58 to 146 seconds (three times, busy desktop, not for publishing). It has to be done once for each release, before anybody waits.
- A copy of a Pixelfed server can't simply get a new address: Pixelfed stores full picture addresses in Redis and in its
  database (`media.thumbnail_url`). Until both are changed, the copy shows the original's pictures.
- Golden path 3 (a hostile version gets nobody else's data) ran on virtax on 24 December, and once more on 28 December: 51 of 51 checks in each of three runs of a
  test program made from the parts of `control`. On 24 December all six attacks also got nothing at the real `control` with its database
  in a machine. `control` ran outside the VM, and the attacks came through a plain client and not a browser. The runs with a
  defence off always use the test program, because `control` has no switches. A test program also put the hostile versions
  in, while `control` was stopped. One of the six attacks never works, also with every switch off, so we can't show what stops it.
  Raw output: `evidence/golden-3/`.
- What a person can do on virtax today: open the class app in a browser, choose an invented person, use its pages, save, and
  find it again after a restart of `control`. While the AI is off, as it is there by default, they can't make a wish or get a version of
  their own. No real person has done that on virtax yet, and none has seen an update.
- Not built yet: the pages for a machine that several people share, and the tool for the final measurements. The owner's page
  about an update has been used on virtax only by our programs: most of them send requests to it, and in run 15, the filmed one, a script pressed its buttons in a browser. No person has used it there.
- The building again of wishes by the AI has run on virtax to the end in runs 5, 7, 8 and 10 to 18, with the same three wishes, and three times with a wish that had just been made in the product: once on 25 December, and in the two film runs of 28 December. In runs 17 and 18 all three came along. In the ten runs before them, two came along each time, and the third
  failed its own check three times. So the comparison of pages judged only the first two. It said "looks different" each time, and the test program gave
  the owner's yes. It passed a fourth wish by itself, in run 8 and runs 10 to 18. In run 11 it alone stopped two mistakes that we had planted, the AI built both again without them, and the run got to its end. Two mistakes are few.
- An update takes minutes: 4.6 from "Begin" to the end in run 8, 6.4 in run 10 and 12.8 in run 11 (two more tries), with nothing else of ours on the computer, and 24 in run 7, with other builds beside it.
- `apps/control/tests/whole-update.sh` runs a whole update without virtax, through the `live` wiring of `control` with real
  Postgres databases and the real class app in both releases (24 December, six runs with two wishes and one with three: each switched, output not stored; git
  carries a wish over, another one stays on its old version, and the third asks the owner because it brings a script). What is not real there:
  **virtax** (a fake, and containers in place of its machines, so it says nothing about isolation, forks of memory, room or times), the doorman
  (until 28 December 2026 its stand-in let the pages of the app through one after the other, so no two pages ever ran together in these runs), and
  how the wishes came to be (the test writes them, and no AI builds one again).
- The faster tests of golden path 2 (`apps/control/tests/golden_2`) have more fakes: the databases, the releases, the comparison of pages, the
  search for people's records, the test of an old version, and in all but one of them the building again.
- Golden path 1, from a sentence to an app of one's own while others stay on the main app, works offline
  (`apps/control/tests/golden_1`), also in Chromium and Firefox (`evidence/golden-1/rehearse.sh`). virtax, the databases and the
  AI are fakes there.
- **On virtax, golden path 1 has run five times with the class app, and it passed each time** (with the second app twice, and the first of these failed: see "A second app" below; the two film runs with Mira's sentence and the ten wishes of 30 December are counted apart): 24, 25 and 28 December, with a real AI and two sentences, "Show me one page with
  everything for this week." and "Show me one page with what my child still has to hand in." In each run two invented people made the wish, one
  after the other. The AI wrote it each time and it passed its own test. One kept it and got their own version, the other said no and stayed on
  the main app, and a third one had the main app all the time. In the second run, a new open task was on the page at each look, and the one just handed in
  was not, and the wish's own test ran twice and passed. The task of the parent's other child wasn't seen on the live page. In the first run nobody checked such rows, and what the wish's own test said was not stored. The third run had the first sentence again: the new open task was on the page at each look, and so was the one just handed in, which "everything for this week" allows. The wish's own test ran twice and passed. The fourth run had the first sentence once more, with the same rows on the page. It was the first one with the AI's cards ("What the AI decided for you"), three for each of the two wishes, and with the owner's checks before the yes. These passed for both wishes, so nobody has seen their warning on virtax, and nobody pressed "Not like this" on a card. The fifth run had the first sentence again, with the question "Is it okay?" before the test, and a third person whose harmful wish was stopped there (above). A CI job of another project ran beside its start. Test programs in Chromium were in the place of
  the people, on a busy desktop. So it says nothing about how often it works or about other wishes, and no real person has done it:
  `evidence/golden-1/README.md`.
- **Three times, a wish that had just been made on virtax met an update in the same installation** (25 December, 02:52, 49 checks and 34 in Chromium; and twice on 28 December, the film runs, 40 checks and 16 in Chromium each; 0 failed): git's version broke a page, and the AI rebuilt it. These are three runs, with two sentences that we
  chose, a release that we knew, and programs as the people and the owner. It says nothing about other wishes: `evidence/golden-1/README.md`.
- Golden path 2 was started on virtax nineteen times: eighteen times on 24 and 25 December, two of them with planted mistakes, and once on 28 December (run 18). This does not count the updates of other tests: those in which we killed `control`
  (`evidence/kill-switch/`, `evidence/copy-switch/`), and three in an installation where a wish
  had just been made, one on 25 December and the two film runs of 28 December: the AI rebuilt that wish each time, and the owner, a program, said yes to it (`evidence/golden-1/README.md`). Three such runs are few. Runs 1 and 6 were stopped in the middle, runs 2 to 4 got to the end with fakes
  for some parts or without an AI, and run 5 was finished by hand. In run 7 the script got to its end by itself, two wishes were
  rebuilt by the AI and came along, and no save was lost. But one person got an error page (502), because a data request took over 2 seconds.
  **It passed six times (runs 8, 10, 13, 14, 15 and 16), with 42, 46, 47, 47, 50 and 48 checks; and once more with two mistakes that we planted (run 11, 51 checks),** both stopped before anybody had them. In run 11, 52 of 699 pages took over 2 seconds (4.3 at most), and we don't know why. Run 9 failed: after the owner's first yes, the page of the second question was
  a 404, and that is repaired. **Run 12 failed too:** 1 of 685 pages was our own error page (503), because a data request waited 1.5 seconds for the ledger while the disk was busy. Since then a read of a machine or a version no longer waits for the commits of others, if that row was read before and nobody has written it since. The first read after a start or after a write of the row still waits. Five normal runs with this repair have passed (runs 13, 14, 15, 16 and 18, no page over 2 s). Their ledger was on another disk than that of run 12, so they don't show which of the two helped, or that the repair is enough on a slow disk. **Run 17 failed as well:** 1 of 755 pages was our error page (503), before the switch. The ledger was quick this time. The database answered late, and why is not proven. **Run 18, on 28 December, passed with 48 checks,** and all four wishes came along. It is counted apart from the six, because release 2 had named its new label since. It doesn't show that the cause of run 17 is gone: this desktop was calmer. A page that wakes or starts a machine still waits for the disk. Seven passes, and one with planted mistakes, are few, on a busy desktop but with no other build of ours beside them. In run 8 the test program called what the owner's
  buttons call, in runs 10, 11, 13, 14, 16 and 18 it used the owner's pages, and in run 15, the filmed one, a script pressed the buttons there with a pointer in a browser. One of the four wishes stayed on its old version each time, as expected, in runs 8 and 10 to 16 at the same step. That was our gap and not the AI's: the wish's own check typed into the field "Deadline", which release 2 calls "Due date and time", and the product couldn't take over a renamed label then. Now it can, and release 2 names this one (#144). In run 17, the first one with it, the wish came along at its second try, with the owner's yes. That run failed for the other reason above. In run 18 it came along in the same way, and that run passed. Two runs are few. The AI hears that a step failed, but not which label it looked for. With the AI's text the three scenes of the check before that step passed; git's version stopped in the first scene in runs 8, 10 and 11, with a 502. The last scene, which looks at the finished page, ran each time, but what it said is not stored. It can't have passed, because it looks for the task that the failed step should have set. So up to run 16 nobody had shown that the page is right to the end. In runs 17 and 18 this check passed, with all its scenes. We don't know what the 502 of run 7 waited for: `evidence/golden-2/README.md`.
- After an update, each browser remembers for itself what it has told a person. So on a second device, or after deleting the
  cookies, they hear once more that their version came along or stays. The reason is one of four short ones and doesn't say which
  test failed.
- **One of these reasons can be untrue.** If no AI answered, or its answer was cut off or could not be used, no new version of a wish was built. Its person still reads "the new one did not work in our tests", and the page with the past of a wish says the same.
  There was nothing to test then (`why_not` in `crates/core/src/choice.rs`). We repair this only after the event.
- **"Back" in the browser finds the app again in Chromium and Firefox, with some limits.** In Firefox, what somebody typed and did not save is gone then.
  Chromium puts it back into its field, but not after "Open again". Our page knows the last eight pages of the app for each page of ours in this browser, and
  the frame stays empty for an older one. It can also stay empty in one of two tabs that open the app at nearly the same moment. Each "back" counts as one of the
  32 pages that a person can have open: after 32 of them the frame says "Your app has changed since you opened it", and "Open again" helps. If the last page in
  the app was the answer to a form that did not lead on to another page, Chromium shows an empty frame and Firefox "Document Expired". In the class app that
  happens only after a save that did not work. We never opened the app in Safari: Chromium and Firefox are what we tried.
- **After "back" to the owner's page with two pages side by side, both stay empty,** in Firefox always and in Chromium after some minutes. The page says
  what helps: "If a frame stays empty, load this page again." The answers stand under them all the same, so a yes can come from an owner who has seen neither page.
- On a phone, a tap into the app doesn't close the menu "More" in our bar: that tap never reaches our page, and our pages have no
  script. "More" itself and Escape close it. The bar was measured in Chromium and Firefox, not in Safari or with a screen reader.
- The live map, the tree with the past of all wishes (`/map/tree`) and the owner's page about updates are connected in both profiles, but
  no person has opened them on virtax yet. In the `offline` profile an update takes less than a second, so there they are seen only before and
  after it. Both were seen in Chromium and Firefox with invented wishes. The tree was also drawn from the stored ledgers of an update in
  containers and of run 8 on virtax. Neither was tried in Safari or with a screen reader.
- If somebody begins to use a version in the moment before the switch, after the update has read who uses what, they stay on the old one and
  the others move. The tree says one thing for the whole wish, so it can be wrong for one of them.
- Rows of machines that are gone stay in the ledger and only grow in number. The map leaves them out: with 10,000 rows, 200 of them
  still there, that took 2.7 ms in the ledger instead of 87, with 50,000 rows 6.4 instead of 455 (middle of 20, not an optimised
  build, a file in memory, busy desktop, output not stored, not for publishing). The cleanup and the start of a machine still read them all, and
  everybody else who needs the ledger waits for that long.

## Sleeping machines, limits and safety

- Each page of a running fork costs three calls to virtax before the app gets it (is the machine running, twice, and the tunnel). In our one
  measurement, such a question took about 0.3 ms and a whole request through the tunnel 1.4 (middles of 200, seen in a nested VM, no measure of virtax's
  speed: `crates/adapters/virtax/examples/dial-2026-12-24.txt`). It ran inside the VM, on the server itself, while in our runs `control` is outside of it, so
  its questions go a longer way. Nobody has measured the longer way, or any of it under load.
- Each time a fork sleeps, it takes more room on the disk, and removing the fork gives back all of it. So we count the sleeps: a fork sleeps at
  most seven times, and then it is removed, and its person gets a new one. Nothing of theirs is in a fork.
- We take 192 MiB for each sleep. That is an estimate for a fork that writes little: four forks in two runs took it when they had answered one page
  since the last sleep. A third run, everybody-home, read only the sum: 768 MiB for four sleeps. It is too low for a fork that writes a lot: after 80 MiB of writing, a sleep took 256
  (`evidence/machines/tries/sleep-small-2026-12-24-73f893a5.json`). Such a fork is kept longer than it is worth. And it is too high
  where virtax gives a part back by itself while the fork is awake: 320 MiB, twice in twelve sleeps, in one run with one fork
  (`evidence/machines/tries/often-2026-12-25-5f44be55.json`). Then we remove a fork sooner than we would have to.
- **Sleeping has saved little memory in the one run with people's machines** (25 December 2026, `evidence/everybody-home/README.md`): four machines slept by our rule, and each person, a test program, came back to their wish and the last save.
  Machines and points held 365 MiB awake, 322 asleep and 402 when all were back, more than before. virtax's storage rose from 3,264 to 4,032 MiB and stayed so until the end of the run. The main app and the database stayed awake, and it was one pause of some minutes.
- **We don't know if waking is really faster than a new fork,** and the rule rests on that: 112 against 294 ms, from other runs. In our first run of
  sleeping forks, waking took longer for two of three: 4,239 ms against 2,473 for a new one, 5,612 against 3,831, and 1,441 against 2,067 the
  other way round. In the second, one fork woke eleven times in 277 to 308 ms, and five new ones took 332 to 393. But after half an hour asleep it
  took 712 ms, once, and half an hour is what the rule lets a fork sleep. The computer was busy both times, so these times prove little. If waking
  is not faster, sleeping never pays, and the rule would remove idle forks without ever putting one to sleep.
- Once a fork has slept, a `control` from before we counted sleeps can't read the machines in that ledger any more: it takes the new field for
  damage. The format number of the file is the same, so nothing says that the program is too old.
- An idle private fork goes to sleep after 379 seconds and is removed after 2,184 (36 minutes), or sooner if it has slept before. A rule
  works these times out from what a fork costs, and they are only as good as its numbers. The room that a sleep takes was measured
  in two runs, on a busy computer, with four forks. That one waited second is worth 1 GiB of memory for a minute is our choice. For the
  112 ms of a wake the output is not stored. Apart from the sleeps the times are the same for every fork, because virtax doesn't say
  how much memory one machine uses.
- After a yes, the fork of the trial stays until these times are over, beside the new fork of its person. Nobody can reach it any
  more, and it needs its memory and its disk until then.
- An open page or a text that somebody is writing doesn't keep a fork awake, because nobody can see an open tab. The text is in the
  browser, so nothing is lost, but the next click waits until the fork is awake again, or for a new one.
- The rule was compared with fixed choices on invented clicks only, as a calculation. We have no recorded clicks. In one of the nine
  cases our old guesses (10 minutes, 24 hours) cost less than the rule, and in another one always deleting did
  (`evidence/smart-forks/README.md`).
- A list of messages or assignments shows only the newest items, at most 1,000 with 400 KiB of text, and the page doesn't
  say so yet (#111). Nobody can delete a message, so older ones can still be pushed out of the list: with the
  longest messages one person needs six days (400 KiB, at 72 KiB in 24 hours), and six users of one shared hostile version need one.
- **One person can still stop an update for everybody with long messages.** All pages that our tests open in one copy may have 32 MiB together.
  A list that one person has filled in six days (see above) can be a page of 2.5 MiB, if the text is all quotation marks, which take six bytes
  each on a page. About 13 such pages are over the limit. The update then stops and the owner reads why, but nobody gets the new release until
  the limit or the app is changed. This is a calculation, not a run.
- **The same six days are enough in another way.** One of the owner's checks reads old messages and tasks in the copy of the live data. If an old one
  has fallen out of its list (see above), that check fails and the update stops. In a school that writes a lot this comes by itself. The release then
  needs a check that looks where nothing falls out, for example as another invented person with a shorter list. Found by reading, not by a run.
- A hostile version can use up the 50 messages (72 KiB) that its own user has for 24 hours. Then they can't write from the
  main app either, and the page doesn't say why yet.
- **One person can probably make the main app slow for the whole school.** It is one machine with four workers, one session may have 16 requests
  open at once, and nothing keeps a worker free for the others. How slow it gets isn't measured. Found by reading, not run.
- **A teacher loses three pages when their classes have over 1,000 hand-ins, or over 5 MiB of them.** "Assignments", "Upcoming work" and the page of
  hand-ins then only say that the request was refused, and nobody can delete a hand-in. This is a fault of our app: all three load every hand-in with its whole text,
  although two of them only need to count. Two classes of 25 pupils are there after 21 tasks, if everybody hands in. The page of a single task still opens. We
  don't shorten the list, because a missing hand-in would look like "not handed in". With the worst text, one pupil needs more than 50 tasks for the 5 MiB, and several
  pupils together need fewer. The limit of 1,000 is tested. What the pages do then was found by reading.
- Two hostile versions together, each inside its limits, can hold all 16 connections to the database. Everybody else then waits
  in line. With five of them, reading the longest lists that are allowed, an honest request took at most 0.14 seconds in three runs, and none failed. In
  another run, on a computer busy with builds, one of 33 failed after 1.6 seconds (without virtax, not for publishing: `offline-2026-12-24-0539.json`, `-1507.json`
  and `-2246.json`, and `-2243.json` for the failure, in `evidence/attacks/results/`). We did not try more than five.
- When the database stands still, saves wait too. A read that we give up after 1.5 seconds keeps its connection until the
  database has answered or ended it (after 10 seconds, or 15 if it says nothing at all). 16 such reads hold every connection, and a save waits behind them.
  The doorman ends it after 2 seconds, and the person reads "Was it saved?", also if nothing was saved. Saves have no connections of their own.
- If the live database stands still for more than 5 seconds while a request is between two statements, Postgres ends that request's transaction as soon
  as it goes on, and the person can get an error page (502). In a container, Postgres ended it 3 times out of 3 with 7 seconds and never with 3
  (`apps/control/tests/stands-still.sh`, 25 December, output not stored). On virtax, no client waited nearly that long while a point was taken.
- In a machine that several people share, a hostile page can keep what one person saw and show it to the next. That is why a
  version is shared only after a review. A review can miss code that hides well.
- The attack on our own buttons was tried with "sign out" and with "The normal app" on the pages for wishes, both
  offline. The other buttons there have the same two defences and a test each, also those of the owner for a change that others can use.
- One hostile version using all of the processor, or as much memory as it can get, never got through to another person in our
  runs on virtax. In the last four runs we could also show that the size of a fork is why: without that defence both attacks worked
  each time. Before that, with a worse measure, only one run of seven had shown it. We changed the measure and wrote down its limits
  before those four runs (`evidence/attacks/README.md`). One of the old failures, too little memory taken in a used fork, isn't fully explained.
- **One hostile version can probably slow down everybody's saves through the disk. We have not measured it.** All machines of a server write through one storage
  service ([storage](https://docs.virtax.dev/internals/storage)). We give a fork a size in processors and memory, and set nothing for its writes: the API of virtax 0.1.19 has no field for it.
  The docs (read on 30 December) name one limit only: a disk's writes wait once 2 GiB of it are not in the pool yet. They also say that all machines' writes wait when the server's own disk is nearly full. We haven't tried that either.
- There are no passwords in the class app: every visitor can choose every invented person.
- A person has at most 10,000 sessions (a starting value). So 10,000 sign-ins as one person sign out everybody else who is that
  person. Sessions that have run out count too, and are deleted only when newer ones push them out.

## The AI and our tests

- A check can't say "this list doesn't offer Dorian": what a list offers counts as the value of a field, not as text of the
  page.
- A wish counts as checked when its check passes twice. If the version's machine is gone, the run is done again up to two times,
  because that can be our own trouble. So a version that ends its machine now and then can still pass. If a page hangs, the check fails.
- **Which stored runs show a real AI,** always through `claude -p` and with one model (`claude-opus-5-6`):
  - *New wishes:* `evidence/ten-wishes/run/`, 24 December. Our builder asked 19 questions, and 9 of 10 wishes came out. A test program ran it, not `control`: the class
    app was in one container, and virtax, the database and the ledger were fakes. Coming out doesn't mean right: `evidence/ten-wishes/README.md`.
  - *Building again after an update, on virtax, in `control`'s own wiring:* `evidence/golden-2/results/golden-2-2026-12-24-115037*` (run 5), `-131008*` (run 7),
    `-150835*` (run 8), `-163738*` (run 10), `-173307*` (run 11, with two planted answers before the real ones), `-181506*` (run 12), `-210426*` (run 13), `-232151*` (run 14), `golden-2-2026-12-25-041815*` (run 15) and `golden-2-2026-12-25-072530*` (run 16), 24 and 25 December, four questions each. Two of three rebuilt wishes came along each time. In `golden-2-2026-12-25-091235*` (run 17), with three questions, all three did, and that run failed by one error page. In `golden-2-2026-12-28-150806*` (run 18, 28 December), with three questions, all three did too.
    Only runs 8, 10, 13, 14, 15, 16 and 18 count as passed, and run 11 apart from them, as the one with planted mistakes.
    In `-135925*`, the first run with the same two planted answers, the real AI repaired both too, but that run did not get to the switch.
  - *By our scripts, and not by the product:* `evidence/first-test-2/`, `evidence/fourth-wish/`, and the recorded answers to wishes 1 to 3 in
    `crates/wishes/src/build/tests/recorded/`.
  - *A new wish from somebody's sentence, on virtax, in `control`'s own wiring:* `evidence/golden-1/results/golden-1-2026-12-24-174950*`, `-183109*` and `-185024*`, 24 December,
    three runs with one sentence and three questions each, and `golden-1-2026-12-25-065015*`, 25 December, with one sentence and five questions, two of them about the cards. `golden-1-2026-12-28-175758*`, 28 December: two sentences and seven questions, two of them about the cards and two whether a wish is okay.
  - *A new wish that then met an update, on virtax, in the same wiring:* `evidence/golden-1/results/wish-update-2026-12-25-005217*`, four questions, the last one to build it again. `film-2026-12-28-185502*` and `film-2026-12-28-203254*`, 28 December, the two runs for the film: five questions each, the first one whether the wish is okay, the last one to build it again.
  - *A new wish that somebody else then used too, on virtax, in the same wiring:* `evidence/shared-branch/results/shared-branch-2026-12-28-204529*`, 28 December. The code and the cards are new, two questions. The answers about whether the wish is okay and about its test are kept ones, from `golden-1-2026-12-28-175758*`.
  - *The ten frozen wishes, on virtax, in the same wiring:* `evidence/ten-wishes/live/results/`, 30 December, ten runs with one sentence each and 38 questions: ten whether a wish is okay, ten about the test, and nine each about the code and the cards.
  - *On our second app:* `evidence/team-app-wishes/`, 28 December. Three wishes with six questions, and two of them built again with one question each: a test program ran these, and the app was in one container. On virtax, in `control`'s own wiring,
    `live/team-app-2026-12-28-123615*`: one sentence and three questions.
  - All other tests of the builder use recorded or made-up answers.
- The AI client that uses a key was tried against a small server of our own only, never against a real service or a real bill.
- **The way to the AI through `claude -p` is for the owner's own wishes.** Anthropic doesn't permit sending the requests of other people
  through a personal plan ([its page](https://code.claude.com/docs/en/legal-and-compliance), read on 24 December). A public demo needs a key, or no AI.
  So `control` refuses it unless it listens only on this computer. It can't see a tunnel or a proxy on the same computer that lets others in.
- **On that way, Claude Code tells the AI the e-mail address of the account in each question.** Asked for it, the AI said it. We look for it in each answer and hold back one
  that has it, also in the usual encodings. An answer that hides it in another way, such as code that joins two halves, gets past. If the address
  in our settings is not the one of the account, nothing is found.
- It uses the normal sign-in of the computer, so our questions use up the same plan as the owner's own work. If we end Claude Code in the moment
  when it renews the sign-in, the owner may have to sign in again. This has not happened, and we have not tried to provoke it.
- On a subscription, the costs in the ledger are list prices that Claude Code computes. Nobody paid them, and they can differ from a bill.
- Claude Code tells the AI the path of the empty folder that it runs in, the kind of system and the date. It updates itself, and a new version
  can add more. One test shows what it sends, and somebody has to start that test by hand.
- If an answer is longer than allowed, Claude Code asks a second time by itself before we can stop it. So such a failure costs up to twice as much.
- If our own program is killed while it asks through `claude -p`, that one process goes on until its answer is there. The answer is lost and counts in full.
- **Many of our tests with Docker make networks of their own and remove them:** `guests/class-app/test` (also with `--serve`), `releases/test`,
  `evidence/faults/run.sh`, `apps/control/tests/whole-update.sh` and others. On a computer with Tailscale, each network that is
  made or removed resets the DNS. Many runs in a row made web pages fail to load there (one desktop, 24 December, seen in the log of `tailscaled`, no stored
  result). `docker build`, and a container on Docker's default bridge, did not do that.
- **`demo/start` shows the product, and nothing about isolation, memory or speed.** Our whole server runs on the fakes, and the real PHP app in containers without
  a network. A container shares the kernel of the computer, so a hole in that kernel is a way out. Linux only. It plays three recorded wishes, and any other one comes back (#213).
  - **It has run on one usual Linux computer only:** Debian 13 (kernel 7.3.4, AppArmor on) with Docker 29.10.2, on 25 December, not by its authors (output not stored). `demo/test` passed
    in its one run without the wishes and in its two runs with them, the second one merged with `next` (e9f37183 with ad55508c). A script found the three places right
    in Firefox 153.9 and Chromium 156, and it made, tried and kept a wish in Firefox, all without a visible window. No person has done that yet. Everything else that we
    tried ran in containers on a Windows PC: with Docker Engine 29.10.2 in a container of its own, and once (`--check`) with Docker Desktop 4.80.0. Nobody has tried
    WSL, a Mac, rootless Docker or SELinux.
  - The pages of a wish don't show "What the AI decided for you" ([spec 04](specs/04-wish-builder.md#what-the-ai-decided-for-you)). The AI is asked for that separately,
    and the demo has no recorded answer to this question.
  - A version can leave something in its container for the next person who uses it: a few megabytes in memory, or a program that goes on running. Only a new
    container for each person would end that. The demo plays only recorded answers, and we have read their code.
  - A program in a version can still get a crash dump onto the disk of the computer if it sets its own limit for one to 0 and then crashes, and if the crash
    handler of the computer doesn't ask for that limit. The one of WSL doesn't (tried on 25 December). That of systemd does, by
    [its manual](https://man7.org/linux/man-pages/man8/systemd-coredump.8.html).
  - Two demos that share one Docker and not one `/proc` take each other's containers away: two WSL distributions with Docker Desktop, or two computers with one
    remote Docker.
  - After `kill -9`, the containers of the versions stay until the next start: four, and up to eight of wishes. [Spec 09](specs/09-evidence.md#the-demo-without-virtax) has the command that removes them.
  - If the relay beside a version turns bad, the demo gives that version up. The relay itself runs on until the demo ends, with half a processor at most.
  - If one of the first four containers dies, nobody makes it again, and the terminal says nothing. If it is the one of the normal app, that hits everybody without
    a version, and every wish. A new start of the demo helps.
  - A `docker` command that hangs has no time limit. No new version comes then, and Ctrl-C waits for it too, so only `kill -9` ends the demo.
  - A run takes six wishes, but people who send theirs at the same moment can all get in, so there can be a seventh.
  - If a recorded answer ever failed its test, the page would say "We asked the AI three times and got no answer that we could use. Please ask again." Asking again would not help: the demo has one answer for each question, and no second one.

- **A second app runs from a package, and on virtax that is shown with one wish only** ([spec 10](specs/10-app-packages.md)). It had two runs there,
  both on 28 December 2026. The first one failed at the first page, by a mistake of ours. The second one passed: two test programs in the place
  of people made the same wish, one kept it, and one said no ([both runs](../evidence/team-app-wishes/README.md#on-virtax)).
  The app is ours too, and its people are invented.
  - **An update of it has passed in containers only** ([evidence](../evidence/team-app-update/README.md)). The five runs before the first green one were
    red: two by mistakes of ours, two stopped at a question for the owner without an answer, and one showed why old versions counted as unsafe,
    in part by a mistake of ours. The AI's answers were stored ones, the owner's
    answers had been chosen by an agent, and test programs were the people. The package can be updated from its first data contract to the second. Of
    three wishes, one came along and two were built again. Without the AI's answers to the update, one person stayed on their old version, and one got the main app
    although their old version works: its check wants exact numbers. This shows that an old version can stay, and not that it usually does. We gave the people of this
    case other roles after the fifth run: the one who stays has a wish whose check the saves of the run can't disturb. The version that was built again for `paste-a-list` can do less than before, 20 lines
    at a time and not 200.
  - Not shown on virtax: an update of this app, and many people. Many people saving at the same time is shown in containers only, with two
    stored runs (below). The wish says "what is due first on top": its own test checked that there,
    on the invented data of the package. In the browser all tasks that these two ticked were due on the same day.
  - Nobody can share a wish in it, and the page of a wish doesn't say what the AI decided.
  - Its saves take one lock, for the whole app, so they run one after the other. How many a second that allows is not measured. In one measured
    run in containers, with 60 invented people and up to 24 saves at the same moment, a save waited 3.4 ms for the others in the median and
    54.6 ms at most, and a new task took 0.26 s in all. None was lost or there twice ([evidence](../evidence/team-app-many/LOCK.md)). While saves
    were running, the lock was taken nearly all the time with comments and new tasks. In this run most of the 0.26 s was the wait for
    one of the four PHP processes of the normal app, which 44 people used at the same moment. A save that waits for the lock
    keeps its process, so others wait behind it: of the time in which the normal app's pages with new tasks ran, a third was that. With more
    saves at once the waiting can be longer.
  - On its boards, the button "To review" covers a part of the name of whoever does the task. We saw it in a window 1,000 pixels wide, in both
    releases. We leave it so until after the event: with other styles, the stored answers, pictures and update runs would be those of an older app.
  - One `control` runs one app. Several apps are several installations.
  - A package can only say what its format has: no delete, no search, no counting, and rights by group or by person. A wish that needs more
    from the shared data can't be built.
  - Whoever writes the package decides who sees what. We check that its rules fit together, and not that they are wise.
  - The class app still has its own operations in our program. Pixelfed ran as a separate test with its own data, without our data service.

## Declare in the submission

- CLAUDE.md and the files in docs/ were adapted from a set of working rules written before the event. No code was
  brought in.
