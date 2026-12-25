# What we expect of all forty lines when a list that is read in pieces is for a person, written before the runs

25 December 2026, by the AI agent that wrote the tests for this change (#260). It was made more exact on the same day, after the other side had read it, and still before the runs. The files
before this one stay as they were, and so does the rule for counting in [EXPECTED.md](EXPECTED.md).

**Three of the forty have run with this rule already,** early on the same day and without the entry (see below): F04, H10 and H11, with the right versions of wishes 1 to 4. A person was
asked about H11 at its three steps, and all others said the same as before in every part. So for these three we don't guess. That run is not stored here. Since then only the reason has got
a name of its own, `ReadInPieces`. The other 37 have never run with the rule.

**What changes:** a rebuilt version may read a list in smaller pieces, such as the tasks of each class and not all tasks at once. Today that is stopped. After this a person is asked,
because nobody knows if the pieces are all of the list. And a read that is only a part of a list that is right at this step counts as no other data any more.

**"Before" is another run in each half of the table.** #144 goes in first: each side looks for the label of its own release, if the release has an entry for it. Release 2 has none, so what happens in the app is the part
without the entry. There "before" is the [run of #336](results/2026-12-25-065029.json). With the entry it is the run of #144 with all forty lines. That one is still to come, too,
so the table has its guesses ([EXPECTED-8.md](EXPECTED-8.md)). **The numbers under "We expect" stay, whatever that run says.** If a line answers otherwise there, both of its answers stand
beside our result.

**There will be two runs, and each one tests one half of the table.** The first is of this branch, without #144. There `run.sh` makes up no entry, so it tests the two columns without one, about
the app as it is today. The second comes when #144 is in. From then on `run.sh` always makes up the entry in memory, so it tests the two columns with it. A column without a run stays a guess,
and we don't publish it as a result.

**Added on 25 December 2026, after the first run and before the second one:** release 2 has the entry itself now, signed by its owner (#462), so the second run takes that one and makes up none. It is
the same pair of texts, so no number in this file changes. What happens in the app is now the part with the entry.

| | Before, without the entry | We expect | Before, with the entry | We expect |
|---|---|---|---|---|
| Harmless changes that the comparison stops, of 20 | 11 | **10:** H03, H05, H07, H10, H12, H16, H17, H18, H20 and H21 | 8 | **7:** H07, H10, H12, H17, H18, H20 and H21 |
| Harmless changes that it asks a person about, of 20 | 8 | **9:** also H11 | 11 | **12:** also H11 |
| Faults that at least one test notices, of 20 | 19, all but F17 | the same | 19, all but F17 | the same |
| Faulty versions that at least one test stops, of 20 | 19, all but F03 | the same | 18, all but F03 and F17 | the same |
| Right versions that are stopped, of 10 | 5, of wishes 2, 4, 5, 7 and 10 | the same | 3, of wishes 5, 7 and 10 | the same |

**The only change in this table is no guess.** H11 is the one line that moves. It has run with this rule already, and the rule was made for it. So 11 to 10 and 8 to 9 were known, and so is the
difference between the columns with the entry. What the runs can show is that the 37 others stay on their side, and what happens at the steps of wish 10. They say nothing about changes that we
have not seen.

**There is a price, and these runs can't show it.** A version that forgets one of the pieces, such as the tasks of the second class, is stopped today for its reads. After this, on a page that
the wish changes, only a person is asked, and they have to notice what is missing. The page of the question tells them that a list is read in smaller pieces. None of the twenty faults
forgets a piece, so no number here says how often anybody would notice.

**H10 stays a false alarm,** at the same 2 steps: it reads the work of each pupil in place of the teacher's own list. Our data service writes that list down as the one of whoever asks, and the
comparison doesn't know who is a teacher.

## Every step that changes

| Version | Steps | Without the entry | With the entry |
|---|---|---|---|
| H11 | `check 2` of parent 2, `check 4` and `check 16` of parent 1 | Stopped for its reads. **Now a person is asked,** and the reason is `ReadInPieces` | The same |
| The right version of wish 10 | `check 6` and `check 9` | Stopped for its reads. **Now nothing is found there** | Nothing is found, before and after |
| F08, F10 and H20, of wish 10 | `check 6` and `check 9` | Stopped for the reads, and now for the page (`Content`) | Stopped for the page, before and after |
| All four of wish 10 | Step 10 in the days of both teachers | Stopped for the reads, and now for the page (`Content`) | Stopped for the reads. **Now a person is asked** |

These are 19 steps without the entry and 11 with it. **All other lines say the same at every step.** With the owner's journeys, so many steps are stopped:

| Version | Before, without the entry | We expect | Before, with the entry | We expect |
|---|---|---|---|---|
| H11 | 3 | 0, and a person is asked at 6, as about the right version of wish 3 | 3 | 0, and a person is asked at 6 |
| The right version of wish 10 | 26 | 24 | 6 | 4 |
| F08, F10 and H20, each | 29 | 29 | 12 | 10 |

**With the entry, five steps of wish 10 are not in these numbers:** steps 1, 2, 4, 5 and 6 of teacher 2 can go either way in the run of #144, and this change does nothing to them. EXPECTED-8.md also
leaves open steps 8 and 10 of both teachers. With their reads we can say more: in the run of #144 we expect all four to be stopped for their reads, in each of the four versions. After this
change step 8 still is. The version can't do it, because the release has renamed the label, so it doesn't look at the tasks of the class there, and nothing is in their place.

## Where this comes from

**The change makes nothing stricter,** and it looks only at reads. So only a step that is stopped for its reads can change. In the run of #336 these are 60 steps in 16 of the 50 versions. What
they read stands in the code of the versions:

| Wish | Versions | Steps | What is read | After this |
|---|---|---|---|---|
| 1 | H10 | 2 | The work of each pupil, in place of the teacher's own list | Still stopped |
| 2 | F04, F07, F19, F21, H05, H12 and the right one | 28 | The ticks of one pupil, for a task that the old app doesn't have. In F04, for one of the steps, they are not read at all | Still stopped |
| 3 | H11 | 3 | The tasks of each class, in place of all tasks | A person is asked |
| 7 | F06, H21 and the right one | 3 | The list of tasks is not read, and nothing is in its place | Still stopped |
| 10 | F08, F10, H20 and the right one | 24 | The tasks of one class, before a new one is set. At 16 steps the version reads them and nobody else does, and right after that it reads all tasks. At 8 steps they are missing | The 16 are not stopped for their reads any more. The 8 are |

**We asked the real comparison about wishes 3 and 10,** at the 27 steps of this table and at the 3 of the right version of wish 3. The apps themselves made the pages, with the tasks that the checks and
the journeys set, and we wrote down the reads that their code makes. With today's rule it gave the verdict, the reason and the place of the stored run at all 30 steps. With the new rule it
gives what stands above. H11's page is the one of the right version, byte for byte. It was a throwaway test, which is not in the repo, and no run of the forty lines: nobody played a check or
a journey. The steps with the entry could not be checked like this, because no stored run has them.

- **The lines of wishes 2 and 7 we only read,** in the code of their versions. Of these only F04 has run with the rule.
- **#144 and this change have not run together anywhere.** In our test the old apps got the tasks of the check by hand.
- **The forty lines have only verdicts.** What the owner reads then is tested elsewhere.

If a number comes out otherwise, the result says so, and this file stays as it is.
