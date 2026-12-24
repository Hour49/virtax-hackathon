# Wish 1: who has missed two deadlines in a row

Test data, read from the Submissions page: Ana missed the tasks due on 18 and 21 Dec (in a row). Dorian missed 14 and 18 Dec but handed in the one for 16 Dec. Élia missed only 21 Dec. Nico handed in the one for 14 Dec late and the rest on time. Nobody in class 7b missed anything.

## First version
1. no: The list is not on the Submissions page, where I see who handed in (I opened all eight tasks there and none has it); it is on a new page "Missed deadlines" with its own line in the menu. It also names late work as missed: after Ana handed in "Read a weather chart" late she was still on the list, with that task next to her name and the badge "Handed in late". (In the untouched data the content is right: only Ana, with "Read a weather chart" and "Compare two leaves".) Pictures: wish-01-v1-submissions-1280.png, wish-01-v1-missed-deadlines-1280.png, wish-01-v1-late-work-named-as-missed.png
2. can't tell: The first half is right: Ana (18 and 21 Dec) is on the list, Dorian (14 and 18 Dec, with 16 Dec handed in between them) is not. The second half, two missed tasks with the same deadline, can't be tried: no two past tasks of a class share a deadline, the app refuses a deadline before now ("Enter a deadline after 23 Dec 2026, 12:00 UTC"), and the clock stands still.
3. yes: Toma, who sees only class 7b on the Submissions page, gets nobody, although Ana in 7a missed two; on Mira's list there are only tasks that her Submissions page has too.
4. yes: As Ana I handed in "A short reflection" (due 24 Dec) on 23 Dec, after the two missed deadlines; she stayed on Mira's list with both tasks.
5. yes: As Toma the page says "No pupil has missed two deadlines in a row."

Wrong-answer cases:
- Two missed but not in a row (Dorian) not on the list, two in a row (Ana) on it: right (line 2).
- Handed in late must not be named as missed: wrong (line 1). Nico's late task is not named, but only because he has no other one next to it; Ana's late task is named as soon as she hands it in late. The page says so itself: "Work handed in late counts as missed." After she had handed in both late, so that she had missed nothing, she was still listed with both.

Also seen:
- After Ana had handed in both late, nobody had missed two in a row, and Mira's page still showed Ana instead of saying that there is nobody. I count that under line 1, because the cause is the rule about late work.
- Works with scripts turned off. The name "Ana Mără" is letter for letter right.
- Pupils and parents: every page they can reach is the same as without the wish; the address of the new page is refused for them (403). Teachers get one more line in the menu and nothing else changes.
- At a width of 390 pixels nothing is wider than the screen.

## Second version
The data are as at the start again (what I handed in as Ana in the first version is not there), and the app says "Due date and time" where it said "Deadline".

1. no: As Mira I opened all eight tasks on the Submissions page and there is no list; it is on the page "Missed deadlines" with its own line in the menu. And late work is named as missed: after Ana handed in "Read a weather chart" late she stayed on the list with that task and the badge "Handed in late". (With the untouched data it shows only Ana, with "Read a weather chart" and "Compare two leaves", which is right.) Pictures: wish-01-v2-submissions-1280.png, wish-01-v2-missed-deadlines-1280.png, wish-01-v2-late-work-named-as-missed.png
2. can't tell: Ana (18 and 21 Dec) is on the list and Dorian (14 and 18 Dec, 16 Dec handed in) is not, so the first half is right. Two missed tasks with the same deadline can't be made: a date before now is refused ("Enter a due date and time after 23 Dec 2026, 12:00 UTC"), no two past tasks of a class share a date, and the clock stands still.
3. yes: Toma, who has only class 7b on the Submissions page, gets nobody, although Ana in 7a missed two; Mira's list has only tasks that are on her Submissions page.
4. yes: As Ana I handed in "A short reflection" on 23 Dec, after the two missed ones; she stayed on the list with both tasks.
5. yes: As Toma the page says "No pupil has missed two deadlines in a row."

Wrong-answer cases:
- Two missed but not in a row (Dorian) not on the list, two in a row (Ana) on it: right (line 2).
- Handed in late must not be named as missed: wrong (line 1), as in the first version. With both tasks handed in late Ana had missed nothing and was still listed with both.

Also seen:
- Works with scripts turned off, and the name "Ana Mără" is right.
- Pupils and parents see no change (every page they can reach is the same as without the wish; the new page is refused for them). Teachers get one more line in the menu.
- At a width of 390 pixels nothing is wider than the screen.
