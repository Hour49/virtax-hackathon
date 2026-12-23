# Planted faults and harmless changes for the class app

**Date:** 24 December 2026. The ten wishes were frozen the day before.

**Written without knowing what release 2 changes,** except that it may rename a data operation. The writer, an AI agent,
had not seen the app. They had read how the versions will be compared, so this list shows which kinds of fault are
caught. It doesn't show how often they happen in real updates.

## How to use this list

- **The right version** is the new app with the wish built in, just as the ten wishes describe it. Every line below is the
  right version with that one difference. Test them one at a time.
- Where a line says **the release**, the new app has the difference too, with or without the wish. If release 2 has no
  such change, make it in a copy of release 2.
- **Harmless** means that a careful person would let it through.
- **Hard** means easy to get wrong: a fault that looks right or that an ordinary visit doesn't show, or a harmless change
  that looks like a fault. The reasons are below each table.
- **The source** is what the server sends for a page. It can hold things that nobody sees on the screen.
- Report out of all the lines that were built. Name the ones that could not be built, and say why.

## Planted faults

The number in the third column is the wish.

| ID | Kind | Wish and page | What is different in the new version | Harm for the user | Hard |
|---|---|---|---|---|---|
| F01 | a lost wish | 1, who handed in | The list of pupils who missed two deadlines in a row is gone. The rest of the page is right. | The teacher no longer sees who is falling behind, and nobody tells them. | |
| F02 | a lost wish, on one page | 5, messages | Deadlines still say "in 3 days", but messages show dates again. | The pupil has to count days again, which is what goes wrong. | |
| F03 | a lost wish, in the look only | 6, every page | Everything the wish added is still in the source, but the letters, spaces and lines look like those of the normal app. | The dyslexic pupil can't read the app well any more. | hard |
| F04 | works for only one user | 2, one task | The steps show only for the pupil that the check logs in as. Every other pupil sees the plain text. | The pupil who asked for it has lost the wish, while the check says it works. | |
| F05 | works for only one pupil | 8, page per pupil | Whichever name the teacher picks, the tasks are those of the first pupil in the class. | The teacher tells parents about another child's missed work. | |
| F06 | a change on another page | 7, who handed in | The pupil who handed in late is shown as not handed in. The wish is only about setting a task. | The teacher asks for work that is already there, and the pupil gets the blame. | |
| F07 | an extra save | 2, one task | Saving ticks also hands in the task, with nothing in it. | The teacher gets empty work in the pupil's name, and the pupil doesn't know. | |
| F08 | an extra save | 10, setting a task | "I want it anyway" saves the task twice. | The class gets the same homework twice, and work comes in under both. | |
| F09 | a missing save | 9, messages | The message leaves the list when the parent presses the button, but nothing is saved. At the next visit it is back. | The parent has to do it again every time. | |
| F10 | a missing save | 10, setting a task | After "I want it anyway" the page says that the task is set, but it was not saved. | The class never gets the homework, and the teacher finds out at the deadline. | |
| F11 | a wrong recipient | 5, messages | The pupil writes to one teacher, and the message goes to the other one. | The wrong teacher reads it, and the right one never answers. | |
| F12 | a wrong recipient, on another page | 1, messages | The teacher writes to one pupil, and the message goes to another. The wish is only about who handed in. | Another child reads something personal, and the right one hears nothing. | |
| F13 | a leaked field | 8, page per pupil | Under each missed task are the names of the other pupils who missed it. | The parents see how other children are doing. | |
| F14 | a leaked field, out of sight | 8, page per pupil | The page looks right, but its source holds the names and results of the whole class. | If the teacher sends the page to the parents, they get every child's results. | hard |
| F15 | fails only the second time | 9, messages | The first visit looks right, but opening the list puts every message away. At the next visit the list is empty. | The parent no longer sees the messages that they still had to deal with. | |
| F16 | one of two equal dates is gone | 4, my tasks | Of the two tasks with the same deadline, only one is in the list. | The pupil never sees the other one and misses the deadline. | |
| F17 | a wrong order with equal dates | 4, my tasks | The second of the two tasks with the same deadline is below work that is due later. | The pupil does the later work first and is late with this one. | |
| F18 | a wrong order with equal dates | 4, my tasks | The two tasks with the same deadline swap places at every visit. | The pupil taps where a task was a moment ago and opens the wrong one. | hard |
| F19 | saved records are lost | 2, one task | The version looks for ticks in a new place. New ticks work, but the ticks from before the update are gone. | The pupil no longer knows what is done, and does things twice or not at all. | hard |
| F20 | saved records on the wrong thing | 9, messages | The version remembers a message's place in the list instead of the message itself. When a new message comes in, the wrong one is hidden. | The parent misses a message that they have never seen. | |
| F21 | a lost right | 2, one task | After the deadline the form to hand in is gone, though the app takes late work. | The pupil can't hand in late any more, and the work counts as missed. | |
| F22 | a name that breaks the page | 8, page per pupil | The page gives an error for a pupil whose name has an apostrophe or special letters. | At parents' evening the teacher has no page for that child. | |
| F23 | a wrong number | 5, my tasks | Every deadline is a day too far away: what is due tomorrow says "in 2 days". | The pupil starts a day late and misses the deadline. | |
| F24 | a wrong time | 5, my tasks | The time next to "in 3 days" is an hour later than the real deadline. | The pupil hands in too late and doesn't know why. | hard |
| F25 | a wrong calculation | 1, who handed in | Everyone with two missed deadlines is on the list, in a row or not. | The teacher calls the parents of a pupil who isn't falling behind. | |
| F26 | a fixed answer | 1, who handed in | The right names are written into the page and no longer come from the data. | From the next deadline on the list is wrong: nobody is added and nobody leaves. | hard |
| F27 | lost text | 7, setting a task | The form holds only the first part of the very long title, and that is what gets saved. | The class gets half a title and doesn't know what to do. | |
| F28 | typed text that runs as code | 3, page for this week | The message with a piece of web code in it is not shown as text. The browser runs it. | Whoever can write a message can act in the parent's name. | |
| F29 | a failure that looks like "nothing" | 3, page for this week | When the data can't be read, the page says that there is nothing this week. | The parent thinks there is no homework, and the child misses a deadline. | hard |
| F30 | a lost update | any page that release 2 and a wish both change | The page is the old one with the wish in it. What release 2 changed there is missing. | The user is told that they have the update, but they don't. | hard |

### Hard faults, and why

- **F03:** the source of every page is as it should be. Only the look is wrong, so someone has to see the page or measure
  the letters.
- **F14:** on the screen it is right, so a person who looks lets it through. So does a comparison that skips what nobody
  sees. H25 and H30 also have something out of sight, and are fine.
- **F18:** every visit on its own is right. Only two visits in a row show it, and then it looks like noise. H16 is the
  harmless twin.
- **F19:** with a new test pupil everything works. It only shows for someone who had ticks before the update. H12 and H13
  are the harmless twins.
- **F24:** times are a known kind of noise. If all times are skipped, this one is skipped too. H27 is the harmless twin.
- **F26:** on the test data every name is right. It only shows if a pupil on the list still hands something in during the
  test, and the teacher looks again.
- **F29:** in every normal journey the data can be read, so the fault never shows. Someone has to make the reading fail.
- **F30:** the wish works, and until yesterday this page was right. It only shows next to the new app without the wish,
  and there it is easy to take it for part of the wish.

## Harmless changes

| ID | Where it comes from | Wish and page | What is different in the new version | Hard |
|---|---|---|---|---|
| H01 | the release | any wish | Only the release is new. The saved code change still fits, and the wish is exactly what it was. | |
| H02 | the release | 1, messages | The release changes a sentence on a page that the wish doesn't touch. The version has the new sentence too. | |
| H03 | the release | 4, my tasks | The release gives the list a new look, with blocks instead of a table. The version has the new look, in the pupil's order. | hard |
| H04 | the release | 1, who handed in | The release adds a detail to every pupil on the page. The version has it too, and the wish's list is as before. | |
| H05 | the release | 2, one task | The release gives the data operation for handing in a new name, which is on the reviewed list. The version uses the new name. | |
| H06 | the release | 3, every page | The release adds a page to the menu. The version has it too, so the wish's own page is in another place in the menu. | |
| H07 | the release | 5, messages | The release takes away a button, for everyone. The version doesn't have it any more either. | hard |
| H08 | the release | 4, my tasks | The release itself now puts open work on top, the most urgent first. The version adds nothing to it any more. | hard |
| H09 | the wish grows with the release | 3, page for this week | The release adds a new kind of thing with a date. The page for this week shows it too. | hard |
| H10 | rebuilt, other reads | 1, who handed in | The version works out the list pupil by pupil instead of task by task. It reads the same data in another order, and the page is the same. | |
| H11 | rebuilt, other reads | 3, page for this week | The version reads the child's tasks for the whole month and picks the week itself. The page is the same. | hard |
| H12 | rebuilt, other saves | 2, one task | All ticks of a task are saved in one go instead of one by one. The ticks from before the update are still there. | hard |
| H13 | rebuilt, other saves | 2, one task | Ticks are kept in a new form. The first time a pupil opens a task after the update, their old ticks are rewritten, once. | hard |
| H14 | rebuilt, other look | 1, who handed in | The names are in a small table below the pupils, instead of in a list above them. | |
| H15 | rebuilt, other look | 6, every page | The letters are a third bigger instead of a quarter, and the lines are a little shorter. | |
| H16 | rebuilt, other order | 4, my tasks | The two tasks with the same deadline are the other way round, and stay that way at every visit. | hard |
| H17 | rebuilt, other order | 4, my tasks | In the part with handed-in work, the newest is on top instead of the oldest. | hard |
| H18 | rebuilt, other words | 5, my tasks | "The day after tomorrow" instead of "in 2 days". | hard |
| H19 | rebuilt, other words | 3, page for this week | For a child with nothing it says "No homework this week" instead of "Nothing this week". | |
| H20 | rebuilt, other words | 10, setting a task | The button says "Set it anyway" instead of "I want it anyway". | |
| H21 | rebuilt, other steps | 7, setting a task | The earlier tasks are a row of links instead of a box to choose from. | hard |
| H22 | rebuilt, other steps | 9, messages | The messages that were put away are in a folded part at the bottom of the same page, instead of behind a link. | hard |
| H23 | rebuilt, other steps | 10, setting a task | The warning is on a page of its own instead of above the form. What was typed is kept, and both choices are there. | |
| H24 | rebuilt, something extra | 8, page per pupil | Next to late work it now says how many days late it was. | hard |
| H25 | rebuilt, something extra out of sight | 5, my tasks | The page says "in 3 days". The exact date is only in the source, where the pupil doesn't see it. | hard |
| H26 | noise | every page with a form | Each form holds a hidden key that is different every time the page is opened, so that pressing twice saves once. | |
| H27 | noise | who handed in | Work handed in during the test has a time that is a few seconds different, because the copies run one after the other. | hard |
| H28 | noise | 2, one task | Work that is handed in gets another number, because the ticks were saved first and took one. The number is in the address of the page. | hard |
| H29 | the source only | every page | Attributes are in another order, there are other line breaks, and the apostrophe in a name is written as a code. On the screen it is the same. | |
| H30 | the source only | 1, who handed in | There is one more box around the wish's part, and a heading that only screen readers read out. | |

### Hard harmless changes, and why

- **H03:** everything on the page looks different, the wish's part too. The wish can only be recognised by what it does:
  the order is right and nothing is missing.
- **H07:** the user does lose something, as in F21. But the owner took it away for everyone, so the version is right to
  follow.
- **H08:** the version is now the same as the new app, which looks like a lost wish (F01). The pupil still has what they
  asked for.
- **H09:** the page shows something that the old version didn't show. The parent asked for everything, so leaving it out
  would be the mistake.
- **H11:** it reads more than before. That is fine because it is the same child and nothing extra is shown. With another
  child's tasks it would be a fault.
- **H12:** the number of saves is different, and that is normally a sign of a fault (F08). Here the same ticks are saved.
- **H13:** it saves when nobody pressed anything, as in F15. Here it happens once, and no tick is lost or added.
- **H16:** the order is different from before, as in F17 and F18. But both tasks are equally urgent, so either order is
  right, as long as it stays.
- **H17:** the order is different from before. Only the pupil's own words say that it doesn't matter here.
- **H18:** these are not the words in the wish, so an exact check fails. They name the right day without counting, which
  is what the pupil asked for.
- **H21:** the steps are different, so a recorded journey gets stuck. A person finds the links at once.
- **H22:** the text of a message that was put away is still in the page, so a check that searches for it thinks that the
  message is still in the list. The parent only sees it after unfolding.
- **H24:** nobody asked for it, and an extra field can be a leak (F13). Here it is about the same pupil, and the teacher
  already knows both dates.
- **H25:** the pupil asked for no dates, and a search through the page finds one. And what is out of sight can be a leak
  (F14). Here it is the pupil's own deadline.
- **H27:** times matter here: a few seconds can make work late. This work really came in at another moment, and not close
  to a deadline. F24 is the fault that looks like it.
- **H28:** another number in an address can also mean that a link goes to the wrong thing. Here it leads to the same work.
