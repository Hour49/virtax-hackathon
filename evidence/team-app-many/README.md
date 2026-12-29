# 60 people in one app, 16 of them in a version of their own

**28 December 2026.** All 60 invented people of [Tidewater](../../guests/team-app/README.md) use the app in the same minutes. 16 of them first get a version of their own by a wish, and the other 44 have the normal app. Then everybody saves, in 5 rounds. In each round there are three moments at which all of them press. **Our test then let the pages through to the app one after the other,** so this is no test of many saves at the same time.

**Of six runs, four passed, one failed and one was stopped.** In each of the four: 1,160 presses, no save lost, none there twice, and nothing of another team on 2,996 pages. In 240 of the presses somebody moved a task that somebody else had moved a moment before, and all of them were told so.

| Run | Began | Ended | From the first wish to 16 versions (no time of the product) | "The app is starting" seen | Rows of the database in the raw file |
|---|---|---|---|---|---|
| 1 | 13:12 | passed, 326 s | 269 s | 0 | no |
| 2 | 13:19 | **failed** after 151 s, before any save | - | yes, see below | no |
| 3 | 13:23 | passed, 445 s | 347 s | 3 | no |
| 4 | 13:30 | passed, 365 s | 308 s | 0 | 680, all right |
| 5 | 13:36 | passed, 384 s | 287 s | 0 | 680, all right |
| 6 | 13:43 | stopped by us after 8 s, for a live run on the same computer | - | - | no |

**Run 2 failed before anybody saved, by a mistake in our test.** It began at 13:19. A person came to the app while it was starting, got "The app is starting", and asked for the address of the frame a second time. That address works once, so the answer was 403, "This page is not open here". A browser loads the page behind it again, and since then our test person does so too. In run 3 this happened three times, and all three got in.

**Four attempts before these six didn't pass either,** between 12:49 and 13:11, while we were still writing the test: we stopped the first, because its limit of 300 seconds for a wish was too short, the second ended when a safety stop of ours ended all test containers, the third met "The app is starting" and didn't wait, and a short one with three versions stopped at a mistake in our own query. None of them got as far as the last checks, so they say nothing about the saves.

**What these runs, and a seventh one, don't show: saves at the same time.** All 60 press at the same moment, but our test brought their pages to the app one after the other, for all versions together (`apps/control/tests/release_checks/wire.rs`, `one`). We found that only after the runs, on the same day ([LOCK.md](LOCK.md)). So no save was ever in the way of another one.

**What stays:** 60 people, in the normal app and 16 versions, work on the same data in turns. No save is lost or there twice, nobody sees anything of another team, and whoever moves a task that somebody else has moved since they looked is told so.

## Run 8, with the repaired test: up to 24 saves at the same time

On the same day we repaired the test, so that the pages of the app run together. **The first run after that passed.** It began at 15:25 and took 138 s, 120 s of them from the first wish to 16 versions. That is no time of the product, in none of the runs: virtax is a fake here and the answers of the AI are stored, and before run 8 our queue was in it too.

- **24 saves were open at the same time** at most, counted from the app's question to our answer. The test failed under 4, a number that we had written down before. Since then it fails under 5, because one container alone can have 4.
- Again 1,160 presses, 680 rows in the database, no save lost, none there twice, and nothing of another team on 2,996 pages. All 240 people who moved a task that somebody else had just moved were told so, and none of these moves was saved.
- A comment was pressed twice at the same moment 300 times, and each is there once.

**A ninth run, with the measuring on, passed too,** at 15:43, also with up to 24 saves open at the same time. In 88 of its 300 double presses both saves met, and each comment is there once. All saves of one app run one after the other, behind one lock. The verdict on it is "partly the lock": a save waited 3.4 ms for it in the median and 54.6 ms at most, while a new task took 0.26 s in all. That is only a save's own wait: it keeps its PHP process meanwhile, so it holds up those behind it too. With new tasks, the pages of the normal app spent a third of the time in which they ran waiting for the lock. From the first save to the last one the lock was taken 88 to 98 % of the time with comments and new tasks ([LOCK.md](LOCK.md)).

These are two runs, in containers. The test has passed once more since then, with the code for an update of this app (79 s, #507). Its output isn't stored, so nothing here counts on it. Versions with the same files still share a container and take turns there: 4 with `busy-people` in one, and 4 with `paste-a-list` in another.

## What everybody does in a round

1. **A comment on the same task of the team, pressed twice at the same moment.** It has to be there once.
2. **Their own work:** a new task, a list of four tasks at once (`paste-a-list`), or a tick that only they see (`waiting-for`).
3. **Everybody who works in a team moves the same task.** One of them is the first. The others have to hear that somebody was faster, and nothing of theirs may be saved.

Then we compare the rows in Postgres with what each person was told, and everybody opens their boards and lists. Each page that anybody gets is searched for tasks and comments of teams that they are not in, 2,996 pages in each run. Whoever asks for the page of another team gets a 404.

## How long a save took

From the press to the page that comes after it, after 60 people pressed at the same moment, handled one after the other by our test in runs 1 to 5. These are times of a desktop that other programs kept busy, and not of a server. The load beside each run is the one of the last minute, before and after it, on 16 threads.

| Run | Commit | Load before, after | Comment | Task | List of 4 | Tick | Move |
|---|---|---|---|---|---|---|---|
| 1 | 04bcb411 with the files of 6bc390d7 | by hand: 49.0 while it ran, 12.7 half a minute after | 1.5 s, 2.4 s | 0.8 s, 1.2 s | 1.0 s, 1.2 s | 0.8 s, 1.1 s | 0.4 s, 0.8 s |
| 2 | f7018af2 | 17.0, not written down | - | - | - | - | - |
| 3 | a0e3706c | 23.1, 41.2 | 3.7 s, 5.9 s | 1.9 s, 3.2 s | 2.1 s, 3.3 s | 1.8 s, 3.3 s | 0.7 s, 2.0 s |
| 4 | 81160eb6 | 41.2, 18.4 | 1.2 s, 1.7 s | 0.7 s, 1.4 s | 0.8 s, 1.4 s | 0.7 s, 1.3 s | 0.3 s, 0.6 s |
| 5 | 81160eb6 | 17.7, 34.3 | 4.2 s, 7.0 s | 2.1 s, 3.2 s | 2.1 s, 3.1 s | 2.0 s, 3.2 s | 1.0 s, 2.1 s |
| 8, repaired | 33ebb0de | 4.1, 7.3 | 0.4 s, 0.6 s | 0.2 s, 0.4 s | 0.2 s, 0.3 s | 0.03 s, 0.06 s | 0.09 s, 0.2 s |

Each cell is the median and the longest. **In runs 1 to 5 that is mostly the queue in our test,** where one page follows the other, and says nothing about the app or about the lock that all saves of an app share. A seventh run, made to measure that lock on a quiet computer, passed too and showed us the queue: 0.59 s for a new task in the median, at about 6 ms for each page before it ([LOCK.md](LOCK.md)).

## What is real here, and what isn't

- **Real:** `control` with its router, gate and data service, the rules of the package's contract, Postgres, the wish builder and the check runner, and the PHP of the app in containers. The three wishes went from the sentence to the yes.
- **Fake:** virtax. The machines are containers of Docker, and versions with the same files share one. So this says nothing about how machines are kept apart, and nothing about the time or the memory that 16 versions need on virtax.
- **Also a stand-in: what tells us whose app asks for data.** On virtax that is the doorman. Here it is `wire.rs` of the test, which let one page at a time through before run 8.
- **Stored:** the answers of the AI, from [`evidence/team-app-wishes`](../team-app-wishes/README.md). 16 versions are three wishes: 4 times `busy-people`, 4 times `paste-a-list`, 8 times `waiting-for`.
- **Invented:** the people. They are a test program without a browser. No real person has used this app.

## What it doesn't show

- "A move that was refused is never saved" stands on runs 4, 5, 8 and the two measured ones only. The raw files of runs 1 and 3 don't have the rows of the database, and the check of that time would not have noticed it. That no save was lost or there twice in those two is what the test itself found, and nobody can count it again.
- Five saves of one person are few. It is a test of many people, and not of a long day.
- That a comment pressed twice is there once although both saves were open at the same time stands on 88 double presses of the ninth run. In run 8 we didn't count how many met.
- How many saves a second are possible was not measured, and the waiting for the one lock of all saves was measured in one run, at the width of this test: at most 24 saves at once.

## Do it again

    VX_WISH_RAW=FILE.jsonl apps/control/tests/whole-wish.sh many   # 5 to 8 minutes, needs Docker
    evidence/team-app-many/count.py                                # counts the stored files of runs 1 to 8 again
    evidence/team-app-many/count.py evidence/team-app-many/results/{evening,together}.jsonl    # and those of the seventh and the ninth
    evidence/team-app-many/pages.py evidence/team-app-many/results/together-pages.jsonl        # where the pages of the ninth waited

`results/run-N.jsonl` has one line for each press: who, in which app, what it should save, the answer and the time. From run 4 on, one more line has the rows of the database. `results/run-N.txt` is the output of each run, also of the one that failed and the one that we stopped, with its commit, times and load on top. On our desktop PC: Ryzen 7 9800X3D (8 cores, 16 threads), 30 GB, Debian 13, Docker. The commit of run 6 is 81160eb6, and those of the others are in the table of times.
