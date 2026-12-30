# Ten wishes on virtax: what we expect, written before the first run

**30 December 2026. Nothing has run yet.** This file doesn't change after the first run. What comes out is published beside it, whatever it is.

On 24 December the ten frozen [wishes](../../plans/wishes.md) went through the builder with fakes in the place of virtax ([result](../README.md)):
9 of 10 came out, 30 to 33 lines were right, and 2 or 3 wishes were right in every line. This time each wish is asked, built, tested, tried and kept on virtax.

## What we expect

| | Expected | Why |
|---|---|---|
| Wishes that come out, of 10 | 9 | Wish 6 changes only the looks, and the product refuses that |
| Lines that are right, of all 45 | 30 to 33 | The two prompts that build a wish (`wish-check-2`, `wish-code-3`) and the model (`claude-opus-5-6`) are those of 24 December. The version of the `claude` program can be another one, and each run writes it down |
| Wishes that are right in every line, of 10 | 2 or 3 | The same |

**So we don't expect a better number.** What is new is where it runs: on 24 December virtax wasn't in it, and until now only four sentences that we knew
well had been asked, built and kept there.

**All 45 lines are the base.** Each line of a wish that was not built, or that has no result, counts as not right. The old text says "of 40", because it leaves
out the five lines of wish 6. Beside the 45 we give the lines of the wishes that came out.

**Wishes 4 to 10 stand apart.** Wishes 1 to 3 were asked while the prompts were written, and our own page shows their sentences as examples.

## How it runs

- Ten runs, one wish each, in the order 1 to 10. Each has a new installation, a new ledger and a new database. No answer of the AI is a kept one.
- Role and words come from the frozen file. The person sends the wish, waits, tries it, keeps it and opens their app. Somebody with the same role
  looks at their own app before, during and after it, and it has to stay the normal one.
- When the wish is ready to try, the run stores the hash of each changed file, from the ledger. The machine of the trial starts when its person opens it. As soon as its first
  page is there, the run stores the files as they lie in that machine, and compares them with the hashes. After the yes it compares the files in the machine of the person's
  own app with those of the trial.
- If a trial never opens, the judges get the files made from the stored answer of the AI and the class app, if they have the hashes in the ledger. The table says so.
- **The run doesn't say if a wish is right.** It stores what the pages showed, with and without the wish. It also says where a test program could see a change.
- **All runs have the same product.** `all.py` starts nothing with changes that are not committed, and nothing if the builder, the prompts, `control`, the door, the class app, the
  contracts, the frozen words or this file are not those of the first run. If a script has to be repaired between two runs, the runs from before stay. The table shows the commit of each run.
- No update to release 2. It would cost more than the sum below allows.

## Who judges

Two fresh AI agents, each without the other's answers and without those of 24 December. They answer the "Done when" lines in containers, on exactly the files that the
runs on virtax stored, compared by hash. So the text will say: built, tried and kept on virtax, judged line by line in containers on the same files.
Some lines need test data that nobody can make in the app, and there is no way to get it into a run on virtax.

A line is right only if all of it is. Both counts are published, also where the two differ. No person judges.

## What a result is, and when a wish is asked again

- **A wish has a result** as soon as the page says "Your wish is ready to try", or that it was not built and why. It is stored at that moment, before any check. It counts
  also if a check of the same run is red afterwards, or if the trial breaks. The table shows that.
- "We tried three times and it didn't work" and "We asked the AI three times and got no answer that we could use" are results too.
- **No result** means that the run broke before that, or that the page gives a reason which has nothing to do with the wish: the app was updated, or the
  owner has to look at it. Then this wish gets one more run, after all others had their first. Not a third one.
- **A wish that was kept or not built is never asked again.** One that was ready and then broke isn't either, or the worst ones would get a second chance. The one exception: somebody has shown that the cause was ours
  (network, VM, script). Then a file `ours.txt` in the folder of that run says why, and both runs stand in the table.
- A run that broke before anybody could ask the AI anything is no try of the wish. After one like that, or after two runs in a row without a result, everything stops until somebody has looked.
- **Our own cap can break a run.** Each question sets about 2 dollars aside. So once a run has spent about 1 dollar, the next question is refused, and the wish waits.
  That can happen only to a wish that needed many tries, or after a question that got no answer. The table says then that it was our cap.
- **Every run is stored and published,** also the broken ones.

[all.py](all.py) decides this from the stored files, and [test_all.py](test_all.py) has a case for each rule.

## The money

At most 3.00 dollars at list prices for one run, and 8.00 for all together. The ledger of a run lets no question begin that could pass 3.00. `all.py`
starts a run only while 3.00 of the 8.00 are left. If they aren't, it stops and names the wishes that have no result.

A run counts with its stored ledger, and a question that got no answer counts with all that was set aside for it. If the cleanup of a run did not come to its end, or not
all files could be stored, nobody knows what it spent. Then it counts with 3.00, and as a try.
Each start is on the disk before the run begins. If the computer or `all.py` dies in the middle of a run, that run counts with 3.00 too, also if nothing else of it is left.

We expect about 5 dollars. The questions go through `claude -p` and a subscription, so nobody pays the list price. The rehearsal has stored answers and asks no AI. There is no
other dry run on virtax. The two judges are not in this sum.
