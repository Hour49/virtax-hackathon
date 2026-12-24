# Wish 3: "Show me one page with everything for this week."

Judged as Iona Mără (children: Ana in 7a, Lina in 7b) and Cai Vânt (child: Élia in 7a). This week is Monday 21 to Sunday 27 Dec 2026.
What the test data doesn't have, I made in the app as the teachers and pupils.

## First version

1. yes: The parents' menu has one new entry, "This week". For Iona it shows Ana's three tasks due 21, 24 and 24 Dec, each with its deadline and "Not handed in" or "Not handed in · overdue", and of the four messages in Iona's own list only the one from 22 Dec. Two messages that I sent now came onto it too. (It also shows work that is due in another week if it was handed in this week. I count that in line 5.)
2. yes: "Compare two leaves", due on Monday, is on it: for Ana, who missed it, as "Not handed in · overdue", and for Élia, who handed it in now, as "Handed in late". Work from earlier this week that was handed in on time can't be tried, because no pupil who did that has a parent in the app.
3. yes: I set five tasks in a mixed order. The page showed them by deadline from 21 to 27 Dec, also across both children, the first on top. The task due Sunday 23:59 was on it, the one due Monday 28 Dec 00:00 was not.
4. yes: Iona sees both children, and every task has the name of the child on it ("Ana Mără" or "Lina Mără").
5. no: With the test data as it is, the page says "No schoolwork this week for Lina Mără." But when Lina, who had nothing due this week, handed in next week's task today, that sentence was gone and the page showed "Plan next week's walk" with the deadline 29 Dec. For messages I couldn't see any such sentence: both parents have a message from this week and none can be taken back. Before I sent one about Lina, the page said nothing about Lina having no messages this week.

Wrong-answer cases:
- The child with nothing this week: right with the test data (it says so, no empty table, no error), wrong as soon as this child hands in a task of another week: then a task from next week is shown. The same with last week: Ana handed in "Read a weather chart" (due 18 Dec) today, and it came to the top of the page. The page says so itself: "Work that is due this week, or was handed in this week." Belongs to line 5.
- The two tasks with the same deadline (24 Dec, 16:00): right, both are shown, for Ana and for Élia. Belongs to line 1.

Also seen:
- Compared with the app without the wish on every page of all ten people: only the two parents get the menu line and the new page. Teachers and pupils see no change and get "Page unavailable" (403) at the address.
- Works with scripts switched off. Names, the very long title and the message with web code are shown letter for letter.
- Nothing sticks out to the side at 390 wide.
- Pictures: wish-03-v1-...png
