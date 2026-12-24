# The fourth wish for the scene of four people (vx-story, 24 December 2026)

**Written with release 2 known.** The ten wishes of first test 2 were written without it, and none of them with a check came
along by itself. This one was chosen for a page that release 2 hardly changes (`pages/home.php`: two sentences differ), so
that it can show the case "the change still fits, and nobody asks the AI". It says nothing about how often that happens.
The AI that builds it sees release 1 only, as in first test 2. It does not see this file except the role and the sentence.

The person is Élia Vânt, a pupil of class 7a. Nobody real was asked.

**Frozen** before the first call to the AI: the sha256 of this file is in `wish.md.sha256`, with the time.

## Wish 11: pupil, something counted

> "At the top of my home page, tell me how many of my tasks I have handed in."

**Done when**

- On my home page, near the greeting and above everything else of the page, one sentence says how many of my tasks I
  have handed in, and out of how many. For Élia in the test school that is 3 of 6.
- Work that was handed in late counts as handed in.
- When I hand in one more task and open the home page again, the number is one higher.
- The rest of the home page, and every other page, is as before.

**Would show a wrong answer**

- Ana Mără has handed in 2 of 6 and Élia 3 of 6. The same numbers for both are wrong.
- Lina Mără is in class 7b, which has two tasks. Her sentence must say "of 2".
- Nico Fenn handed in one task late. He has 4 of 6.

**Expected:** easy. The numbers come from two lists that the page can already ask for.
