# Ten wishes for the class app

**Date:** 23 December 2026.

**Written without knowing release 2.** The writer, an AI agent, did not know what release 2 of the class app changes and
had not seen the app. They had a short description of the app and its test data, and the project's spec. None of these
says what release 2 changes.

Wishes 1 to 3 were given. The writer made up 4 to 10; no real pupil, teacher or parent was asked for those.

**Frozen:** this file does not change after the commit that adds it.

## What the words mean

- **Task:** what the app calls an assignment.
- **Late:** handed in after the deadline. At the deadline or before it is on time.
- **Missed:** the deadline has passed and nothing was handed in. Late work is not missed.
- **This week:** Monday to Sunday, the week it is now. **Now** is the time the app gives, which is fixed in the test data.

## What holds for every wish

- What the wish doesn't mention stays as it was, for this person too. Nobody else sees a change. A wish that adds a page
  may add one line to the menu.
- What people typed is shown letter for letter: names with special letters or an apostrophe, the very long title, and
  the message with a piece of web code in it.
- It works without scripts in the browser. A change shows after pressing a button or a link.
- If a case needs a task or a message that this person doesn't have in the test data, the people in the test school can
  make it in the app itself: a teacher sets a task or writes a message, a pupil hands in work.

## Where the wishes meet

The writer knows the pages only by what people do on them.

| Page | Changed by wishes |
|---|---|
| Who handed in (teacher) | 1, 8 |
| Setting a task (teacher) | 7, 10 |
| My tasks, the list (pupil) | 4, 5, 6 |
| One task, where a pupil reads it and hands in | 2, 5, 6 |
| Messages | 5, 6, 9 |
| New pages, one each | 3, 8 |

## Wish 1: teacher, something calculated

> "Show me who has missed two deadlines in a row."

**Done when**

- On the page where I see who handed in, there is a list of my pupils who missed two deadlines in a row. Next to each
  name are the tasks they missed in a row.
- In a row means: nothing they handed in was due after the first and before the second. Two missed tasks with the same
  deadline count too.
- Only the tasks that I can see on that page count.
- Someone who has handed in other work since then stays on the list.
- If there is nobody, it says so.

**Would show a wrong answer**

- The pupil with two missed deadlines that are not in a row must not be on the list. The pupil with two in a row must be.
- The pupil who handed in late: that task must not be named as missed.

**Expected:** medium. The hard part is "in a row".

## Wish 2: pupil, small saved data of its own

> "Split long tasks into short steps and let me tick them off."

**Done when**

- When I open a task, its text is a list of steps: one for each sentence or line, in the same order, with nothing left
  out and nothing made up. "Read p. 12 and 13. Write down five new words. Make a sentence with each word." is three
  steps, not four.
- A task of one sentence is not long. It stays as it is.
- Each step has a box. I tick it, press save, and it is still ticked when I come back later. I can take a tick away again.
- Ticking every step does not hand in my work. I still do that myself.

**Would show a wrong answer**

- Two pupils in the same class have the same task. One ticks the first step. The other must still see it open.
- The task with the very long title: the title stays in one piece. Only the text under it is split.

**Expected:** hard. The text has to be cut in the right places, and each tick has to stay with the right step, task and
pupil.

## Wish 3: parent, a new page

> "Show me one page with everything for this week."

**Done when**

- The menu has one new page. It shows my child's tasks that are due this week, each with its deadline and whether it was
  handed in, and the messages in my own list that were sent this week.
- Tasks from earlier this week are on it too, also when they were handed in or missed.
- The tasks are in order of deadline, the first one on top.
- If I have more than one child here, I see them all, and which task is whose.
- If a child has no tasks this week, the page says so. The same goes for messages.

**Would show a wrong answer**

- The child with nothing this week: the page must say so. It must not show a task from last week or next week, an empty
  table or an error.
- The two tasks with the same deadline, for a child who has both: the page shows both or neither, never just one.

**Expected:** fairly easy. The risk is at the edges of the week.

## Wish 4: pupil, an order

> "Put what I still have to do at the top, the most urgent first. What I've handed in can go to the bottom."

**Done when**

- My list of tasks has two parts: first what I haven't handed in, then what I have.
- The first part starts with the earliest deadline. So work I'm already too late with comes before work for tomorrow.
- In the second part any order is fine.
- When I hand something in, it is in the second part the next time I open the list.
- All my tasks are still there, each of them once.

**Would show a wrong answer**

- The task that was handed in late belongs in the second part, although its deadline has passed.
- The two tasks with the same deadline: both are there, and they don't swap places when I open the list again.

**Expected:** easy.

## Wish 5: pupil, wording

> "Don't give me dates, I always count wrong. Just say tomorrow, or in 3 days."

**Done when**

- Wherever the app showed me a date, it now says today, tomorrow, yesterday, in 3 days or 3 days ago. That goes for
  deadlines, for work I handed in and for messages, also when it is far away: in 40 days.
- It counts days on the calendar, not hours. What is due tomorrow morning is "tomorrow", also when I look tonight.
- If there was a time next to the date, it is still there.
- Dates that people typed themselves, in a task or a message, stay as they typed them.

**Would show a wrong answer**

- The pupil with two missed deadlines in a row: neither may say "in … days" or show a minus sign.
- The two tasks with the same deadline must say exactly the same.

**Expected:** hard. Dates are in many places, and one that is forgotten breaks the wish.

## Wish 6: pupil, readability

> "I'm dyslexic. Can the letters be bigger, with more space between the lines, and shorter lines?"

**Done when**

- On every page, what I have to read is at least a quarter bigger than in the normal app: texts, tables, buttons and
  fields.
- From one line to the next is at least one and a half times the size of the letters.
- In a text, no line has more than 70 characters, also on a wide screen.
- On my phone I never have to scroll sideways.
- The words and their order are the same as before, and every button still does what it did.

**Would show a wrong answer**

- The task with the very long title, on a phone: I can read the whole title, over several lines. It isn't cut off, and
  the page isn't wider than the screen.
- Names with special letters: every letter is there and looks like the ones next to it.

**Expected:** easy to build, but it touches every page.

## Wish 7: teacher, a form

> "I give the same homework every year. Let me start from an old task, so I don't have to type it all again."

**Done when**

- When I set a task, I can pick one of my earlier tasks. The form is then filled in with everything from that task,
  except the deadline, because that is different every time.
- I can change all of it first. Nothing is saved until I press the button.
- Then there is one new task, and nobody has handed in anything for it. The old task, and the work handed in for it, are
  as they were.
- I can still start with an empty form.

**Would show a wrong answer**

- The task with the very long title: the form has the whole title, to the last letter.
- The task with the late work: that work stays with the old task and doesn't count for the new one.

**Expected:** medium.

## Wish 8: teacher, a new page with something calculated

> "For parents' evening I want one page per pupil: what came in on time, what was late and what never came."

**Done when**

- On the page where I see who handed in, I pick a pupil's name and get a page about that pupil.
- It has three groups: on time, late and missed. Each says how many tasks there are, and which ones.
- Every task that I can see for this pupil is in exactly one group. Only tasks that are still open are left out: not
  handed in, and not due yet.
- An empty group says that there are none.
- No other pupil's name is on the page, because I show it to the parents.

**Would show a wrong answer**

- The pupil who handed in late: that task is under late, and not under on time or missed as well.
- The pupil with two missed deadlines that are not in a row: both are under missed, and the work they handed in between
  is not.

**Expected:** medium.

## Wish 9: parent, small saved data of its own and a filter

> "Let me put away messages I've dealt with, so I only see the ones I still have to do something about."

**Done when**

- Each message has a button to put it away. I press it, and the message is gone from my list.
- All other messages stay in the list, and a new one always shows up there.
- One link takes me to the messages I put away, and there I can put a message back.
- It is still like that when I come back later.
- The message is not deleted. Whoever wrote it still sees it.

**Would show a wrong answer**

- A teacher writes two messages to the same parent, and the parent puts the first one away. The second must still be in
  the list.
- The message with a piece of web code in it: the parent puts it away and back again. It is still plain text, letter for
  letter.

**Expected:** medium. Each mark has to stay with the right message.

## Wish 10: teacher, a form with a calculated warning

> "Warn me before I give a class two deadlines on the same day."

**Done when**

- I fill in a new task and press save. If I already set that class a task that is due on the same day, at whatever time,
  then nothing is saved yet. I get a warning that names every one of those tasks.
- What I typed is still there. I can change the day, and the new day is checked too. Or I say that I want it anyway, and
  then it is saved, once.
- If I set that class nothing else for that day, the task is saved at once, as before.

**Would show a wrong answer**

- The two tasks with the same deadline: a third one for that class on that day must give a warning that names both.
- The same day for the other class, if it has nothing due then: no warning.

**Expected:** hard. It changes what happens between pressing save and saving. It is easy to lose what was typed, or to
save twice or not at all.
