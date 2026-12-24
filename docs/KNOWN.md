# Known issues and limits

State them plainly. The README and the video script are written from this file.

- The numbers in SPEC.md are targets, not results.
- A wish check can be satisfied by a page that simply prints the expected text. Reading the check and the four-way
  comparison lower this risk and do not remove it.
- Checks see pages built on the server. Wishes that need scripts in the browser are not supported at first.
- A check does not see styles. Text that only a style hides counts as visible.
  So a wish that changes only the looks is refused: no check could tell whether it works.
- A check applies no rules that only a browser applies, such as `required` or a number field with letters in it.
- A hostile page can misuse saves its user is allowed to make, and can show a fake login form inside its frame.
- Without Chrome 152 or later, a link opened in a new tab can carry data out of a hostile page.
- On a normal domain, a hostile version could fill the browser with cookies for all our addresses and lock its user out
  until they delete them. A real installation needs a domain on the Public Suffix List.
- Approved shared code that hides well could still show one person's data to another.
- Our crash tests cover a crash of our controller, not a power cut.
- We build and test on one virtax server. It runs in a virtual machine on a desktop PC, so times measured there are
  not for publishing without saying so.
- **Forks need more memory than containers.** In our first live test (virtax 0.1.19, nested VM, stand-in app), one more
  person added 22 MiB as a fork, 14 as a container and 175 as a whole machine. The first fork costs
  about as much as a whole machine, because its point has to be in memory. What a fork gives for that is its own
  kernel and its own network. We never claim that forks save memory against containers.
- A new fork answers about 150 ms after virtax calls it running (middle of 40, nested VM). A call that starts
  earlier can hang, because the fork still has the address of the machine it was copied from. We ask again instead
  of waiting.
- virtax's worker mostly says within a millisecond which machine is calling. While it makes and removes forks, a single
  answer took up to 0.58 s (nested VM, three runs, `apps/doorman/results/`). The doorman waits 1.5 s for its two
  questions together and then refuses. So on a very busy server an honest page can be refused. Nothing is saved then.
- Putting all machines to sleep before the server stops can't see a wake that is asked for at the very last moment.
- Database changes have to finish within 10 seconds, or the update fails and nothing changes.
- Old answers to repeated saves and expired sessions are not deleted yet.
- Text with the character U+0000 can't be saved.
- A save that takes longer than 10 seconds to arrive, or is larger than 1 MB or 1,000 fields, is not read. The page says
  that nothing was saved. We don't have the text then, but going back in the browser usually brings it back.
- An update cuts off a save that is still running after 5 seconds. The person is told that we don't know whether it was
  saved.
- What people save after an update has taken its copy is not in the tests of their new version.
- The tries to bring a wish along end with the update. Whoever is left behind gets another chance with the next release, or
  by making the wish again.
- If our own program is ended three times while it tests the same version, that version is not carried over, although nothing
  may be wrong with it. We can't tell whether the version ended it. Its people stay safe. A failure that our program can still
  report, such as a database that does not answer, costs the version nothing: the update waits.
- Whether a rebuilt wish still finds somebody's old records is seen only on pages that links lead to. We see that the version
  asks for the record, not that it shows it. If the old version shows none of somebody's records any more, that person's test
  passes without having compared anything. The log counts these cases.
- The comparison in an update misses a failure that looks like "nothing": if a version says "nothing this week" because it could
  not read the data, no normal journey shows it.
- **That comparison is strict, so it also refuses rebuilt wishes that are fine** but save or work in another way than before: all
  ticks of a task are saved in one go, old ticks are rewritten once in a new form, there are links instead of a box to choose from,
  put-away messages are in a folded part of the same page, or a warning has a page of its own.
- If a new release does by itself what a wish did, the wish never counts as "the same". On a page a person decides. If both save
  the same, the version is not carried over, because it could send a message twice.
- If a wish adds something, and a new release takes away or moves what stood right beside it, nobody knows if the two belonged
  together. On a page a person decides. If it is a save, the version is not carried over, although it may be right.
- Which row of a list became which one is known by its ID, or else by its words. If a release sorts a list anew and changes each
  row, a person often decides. But in three cases a mark of the wish can stand at another record, and nobody is asked: there is
  only one row of a kind and the new app shows another record in its place; the new app shows a new record right beside the mark;
  or the names stand in one list and the marks in another one, as in the columns of a table, and only the names are sorted anew.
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
- The test of an old version with the new data finds only what the owner's checks save. If they save nothing, no old version
  counts as safe. The same happens if the checks of the two releases get in each other's way, for example when both hand in
  the same assignment as the same pupil: that works only once.
- While the live system is copied for an update, new saves wait (planned: at most 5 seconds) and then go on, each one once. After
  10 seconds, or when 200 requests wait already, the person gets their text back instead. A save that was already running and is
  slower than 1 second is refused; nothing of it is stored, and it can be sent again.
- After a switch, nobody can go back to an older version of theirs until the update is cleared up.
- The connection to the database is not encrypted. It stays on one server.
- Pixelfed ran on virtax twice without a wish (24 December, plain update in a fork, one round with 2 GiB and one with 1 GiB, all
  15 checks passed). Times come from a busy desktop and are not for publishing.
- The bakery wish survived the real update in a fork on virtax, in two rounds on 24 December (28 and 30 checks, the second one
  with a real browser). It doesn't show the whole product: scripts did it and not `control`, nobody was switched to the new
  version, and the wish was built again for the new release before, so the fork only got the finished files.
  It is one wish and one update, built by coding agents and not by our product (`experiments/pixelfed/wish/README.md`).
- During its update, a Pixelfed fork shows no page for 9 to 22 seconds. The original keeps answering.
- Making a disk from the Pixelfed image took 58 to 146 seconds. It has to be done once for each release, before anybody waits.
- A copy of a Pixelfed server can't simply get a new address: Pixelfed stores full picture addresses in Redis and in its
  database (`media.thumbnail_url`). Until both are changed, the copy shows the original's pictures.
- Golden path 3 (a hostile version gets nobody else's data) ran on virtax on 24 December: 51 of 51 checks in each run of a
  test program made from the parts of `control`, and all six attacks also got nothing at the real `control` with its database
  in a machine. `control` ran outside the VM, and the attacks came through a plain client and not a browser. The runs with a
  defence off always use the test program, because `control` has no switches. A test program also put the hostile versions
  in, while `control` was stopped.
- What a person can do on virtax today: open the class app in a browser, choose an invented person, use its pages, save, and
  find it again after a restart of `control`. They can't make a wish, get a version of their own or see an update yet.
- A list of messages or assignments shows only the newest items, at most 1,000 with 400 KiB of text, and the page doesn't
  say so yet (#111). Nobody can delete a message, so older ones can still be pushed out of the list: with the
  longest messages one person needs six days, and six users of one shared hostile version need one.
- A hostile version can use up the 50 messages (72 KiB) that its own user has for 24 hours. Then they can't write from the
  main app either, and the page doesn't say why yet.
- A teacher can't open the list of hand-ins any more when it has over 1,000 or is over 5 MiB. We don't shorten it, because a
  missing hand-in would look like "not handed in". A pupil hands in once for each task, so with the worst text one pupil
  needs more than 50 tasks for that, and several pupils together need fewer.
- Two hostile versions together, each inside its limits, can hold all 16 connections to the database. Everybody else then waits
  in line. With five of them, reading lists of 8 MB (longer than #111 allows), an honest request took up to 0.35 seconds and none failed
  (two runs, busy desktop, not for publishing). We did not try more.
- In a machine that several people share, a hostile page can keep what one person saw and show it to the next. That is why a
  version is shared only after a review.
- The attack on our own buttons was tried with "sign out" only. There is no "approve" button yet.
- The attack on memory was stopped in all four runs on virtax. Without the defence it counted as working only in the last run,
  and narrowly (`evidence/attacks/README.md`).
- There are no passwords in the class app: every visitor can choose every invented person.
- A check can't say "this list doesn't offer Dorian": what a list offers counts as the value of a field, not as text of the
  page.
- A wish counts as checked when its check passes twice. If the version gives no answer, the run is done again up to two times,
  because that can be our own trouble. So a version that is silent now and then can still pass.
- The wish builder has never asked a real AI by itself. Its tests use recorded answers.
- The AI client was tried against a small server of our own only, never against a real service or a real bill.

## Declare in the submission

- CLAUDE.md and the files in docs/ were adapted from a set of working rules written before the event. No code was
  brought in.
