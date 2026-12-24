# Wish 1: "Show me who has missed two deadlines in a row."

Judged as Mira Lumen (7a and 7b) and Toma Brin (7b only). Now is 23 Dec 2026, 12:00 UTC.
The app takes only deadlines after now ("Enter a deadline after 23 Dec 2026, 12:00 UTC"), so no new overdue task can be
made. What I could use: the overdue tasks in the test data (14, 16, 18 and 21 Dec in 7a, 18 Dec in 7b) and late hand-ins.

## First version

1. no: As Mira I opened Submissions and all eight tasks on it: there is no such list on that page, its content is the same as in the app without the wish. The list is on a new page of its own, "Missed deadlines", with its own line in the menu. It shows Ana Mără with "Read a weather chart" and "Compare two leaves", which is right at first. But after Ana handed in "Compare two leaves" late, that task was still named under "Deadlines missed" (with "Handed in late"), and the page says so itself: "Work handed in late counts as missed."
2. can't tell: What I could try was right: Dorian O'Vale missed 14 and 18 Dec and handed in the task of 16 Dec between them, and is not on the list; Ana missed 18 and 21 Dec with nothing between, and is on it. Two missed tasks with the same deadline can't be made: the app refuses deadlines in the past, and the only two overdue tasks with the same deadline (18 Dec) are in different classes that share no pupil.
3. yes: Toma sees only the tasks of 7b on Submissions, and the list says nobody for Toma although Ana missed two in 7a. The tasks that Mira gets named are both on Mira's Submissions page.
4. yes: As Ana I handed in "A short reflection" (deadline 24 Dec, on time). Ana stayed on Mira's list with the same two tasks.
5. yes: Toma's page says "No pupil has missed two deadlines in a row." (When Ana had handed in both tasks late, nobody was left by the words of the wish, but Mira's page still showed Ana. That is the mistake with late work, which I count in line 1.)

Wrong-answer cases:
- Two missed that are not in a row must not be on the list, two in a row must be: right (Dorian is not on it, Ana is). Belongs to line 2.
- Handed in late must not be named as missed: wrong. Ana's late "Compare two leaves" is named as missed, and with both tasks handed in late Ana is still on the list. Belongs to line 1.

Also seen:
- Compared with the app without the wish on every page that each of the ten people can reach: pupils and parents see no change at all, the two teachers get one line more in the menu and the new page, nothing else.
- The list works with scripts switched off. Pupils and parents who open the address get "Page unavailable" (403).
- "Ana Mără" is shown letter for letter. On a phone (390 wide) the list becomes a card, and nothing sticks out to the side.
- The heading of the table says "The latest deadlines each pupil missed in a row". Whether an earlier row would be left out can't be tried with this data.
- Pictures: wish-01-v1-...png

## Second version

(What I had handed in as Ana in the first version was not there, so every case was tried again from the start. The app has a new page "Upcoming work" and says "Due date and time" instead of "Deadline"; both are also in the app without the wish.)

1. no: As Mira I opened Submissions and all eight tasks on it: no such list there, the content is the same as without the wish. The list is again on a page of its own, "Missed deadlines", with a line in the menu. Ana Mără is on it with "Read a weather chart" and "Compare two leaves", right at first. After Ana handed in "Compare two leaves" late, it was still named under "Deadlines missed" with "Handed in late".
2. can't tell: What I could try was right: Dorian O'Vale (missed 14 and 18 Dec, handed in the one of 16 Dec) is not on the list, Ana (missed 18 and 21 Dec) is. Two missed tasks with the same deadline can't be made here either ("Enter a due date and time after 23 Dec 2026, 12:00 UTC"), and nobody in the test data has two.
3. yes: Toma, who sees only the tasks of 7b on Submissions, gets nobody, although Ana missed two in 7a. Mira gets only tasks that are on Mira's Submissions page.
4. yes: As Ana I handed in "A short reflection" on time. Ana stayed on Mira's list with the same two tasks.
5. yes: Toma's page says "No pupil has missed two deadlines in a row." (As in the first version, Mira still gets Ana when Ana has only late work left. I count that in line 1.)

Wrong-answer cases:
- Two missed that are not in a row must not be on the list, two in a row must be: right (Dorian is not on it, Ana is). Belongs to line 2.
- Handed in late must not be named as missed: wrong. Ana's late "Compare two leaves" is named as missed, and with both handed in late Ana is still on the list. The page says "Work handed in late counts as missed." Belongs to line 1.

Also seen:
- Compared with this version without the wish, on every page of all ten people: only the two teachers get the menu line and the new page, nobody else sees a change.
- The list works with scripts switched off; pupils and parents get "Page unavailable" (403) at the address. Nothing sticks out to the side at 390 wide.
- Pictures: wish-01-v2-...png
