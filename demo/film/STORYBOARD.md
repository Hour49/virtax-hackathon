# The film, new storyboard (28 December 2026)

**This is the plan of the morning of 28 December, which the orchestrator accepted that day.** What the cut says now is in `film.json`, and its plan,
scene by scene, is in `docs/DEMO.md`, "The film in two views": where they differ from this page, they are right.

A plan, not a cut. It replaces the 178 seconds of `docs/DEMO.md` once the orchestrator says yes. Every rule of that plan about
what may be said stays. What I saw in cut 13 as a stranger: nothing says what Wishtree is for 20 seconds after the title, the
screen has up to 60 words at once, six of its shots are slides of text, and the two grey cards are the two shots that would
explain it.

## The idea

**One picture, two views of the same second.** The tree stands on a ground line. Above it is what people see: the tree, the
wishes tied to it as paper strips, and the real app. Below it is what runs: our server at the ground line, the machine of each
version as a root straight under its branch, the doorman, and at the bottom the database with its snapshot and the forks of it.
"Behind it" means that the ground line goes up. The film crosses that line once in each part: first the calm app, then the same
moment opened up. The website tells the same story with the same picture (agreed with vx-look today).

- **Colour says whose** (vx-look's tokens): Mira amber, Iona pink, Cai violet, Élia teal, the main app white, the database blue.
  Red is only "did not pass". How a wish ended is a mark and a word, never a colour alone.
- **Shape says what:** a rounded square is an app's machine, a cylinder a database, an outline alone a snapshot.
- **Type:** Familjen Grotesk for words, Patrick Hand only on the strips, JetBrains Mono only for real code or a real command.
- **Words on the screen:** one line of at most 8 words at a time, the names on the parts, and one small line of origin that
  always stands at the lower left: "recorded", "replay" with its run, or "drawing". The line never repeats what is said.
- **Sound:** an AI voice (the owner, today), a stock voice of Kokoro on this computer. 318 words in 176 seconds, cut 13 had 448.
  Subtitles carry every spoken sentence in the earth strip at the bottom, so the film works without sound.

## Shots, 176 seconds

| Time | View | What moves | Said | Comes from |
|---|---|---|---|---|
| 0:00 to 0:05 | What you see | Sky, the tree, four windows with the real pages. A strip with its sentence comes down over three of them. Line: "What you see", and small "only the app" | "One school app, one address, four people. Three of them have a version of their own, and each began as one sentence." | Replay: the stored pages of run 16 (`golden-2-2026-12-25-072530-shown/`), four of its five people, all test programs. The line of origin says so |
| 0:05 to 0:11 | Behind it | The ground line goes up and the windows sink into it up to their heads. Under each window its machine comes out, with the same page in it, and the roots grow on down to the one door and the database. Line: "Behind it", and small "the same second, opened up" | "Behind each is a virtual machine of its own. All their data goes through one door." | Drawing with the stored pages of run 16: the database, the app for all and the versions of the three people shown. The run had a sixth machine, the fifth person's version: the line of origin says "four of its five people", and the update's shots show it |
| 0:11 to 0:15 | Both | The line stops in the middle. Above it the name, below it "apps that become yours" and "built on virtax" | "This is Wishtree." | |
| 0:15 to 0:32 | What you see | The take of the wish, as it is: the sentence, "We are working on your wish", the trial, "Keep this version?", "This is your app now" | "A test program plays a parent and asks for one page with her week. An AI writes the change, and a check that fails without it. She tries it, and says yes." | Recorded: the take of the third run of golden path 1 (in `next`), with its own line under it |
| 0:32 to 0:50 | Behind it | The same minute below: pairs of fresh machines come and go, first without the change (red, as it must be), then with it (passed). An outline, the snapshot of the tested build, and her machine as a fork of it. Only her line goes there. At the yes nothing moves: the word on her machine changes from "trial" to "hers". Lines: "The check must fail first.", then "No deploy step." | "Below, the check runs on fresh forks: first without the change, where it has to fail, then with it. Her trial is a fork of the tested build. Her yes builds nothing again. What she tried is what she keeps." | Replay: the ledger of the fourth run (`golden-1-2026-12-25-065015`): 22 machines for this wish; "nothing was built again: the same build and the same clean point", "all 12 files ... to the byte" |
| 0:50 to 0:55 | What you see | The real page "Page unavailable". Line: "Git said: no conflict." | "Then the app itself gets a new release. Here custom versions die: git merged ours without a conflict, and a page was unavailable." | Recorded page of first test 2, in a container (`evidence/site/no-conflict/`), named on the picture |
| 0:55 to 1:02 | Behind it | Saves fall as dots through the doorman into the database. They wait at the door, an outline lifts off the database, they fall again. Line: "A snapshot of the running database." | "virtax takes a snapshot of the running database, with its memory. Saves wait for that moment." | Replay of run 16: the five steps of its copy; a save waited 440 ms at most |
| 1:02 to 1:14 | Behind it | From the outline, forks fan out, in the colour of the wish that they test. A counter runs to 168. The camera goes into one group: five worlds side by side, the same day step by step. What differs between OLD and OLD AGAIN turns grey. Line: "Five worlds. The same day in each." | "On forks of it, every wish meets the new release. The same day is played in five worlds. The old app runs twice: what differs there is noise." | Replay of run 16's ledger: 168 machines, each with its world. The old app twice is the idea of Twitter's Diffy (2015), named small |
| 1:14 to 1:30 | Behind it | Back out. Each branch gets its end, one after the other: Élia "came along"; Mira one red cross, then "written again", and the owner's question; Cai three red crosses and "kept the old one". Line: "168 machines. 162 removed again." | "Élia's change still fitted. Mira's broke a page: her check caught it, the AI wrote it again, and the owner said yes. Cai's was stopped three times by a mistake in our own check. He keeps his old version, tested with the new data." | Run 16: `carried_over 1`; try 1 with a 502, try 2 `looks_different` and the yes; three tries stopped at `/new-assignment`, "old one safe". A test program gave the yes, and the line of origin says so |
| 1:30 to 1:50 | Both at once | Above the line the take of the switch, uncut, from the closed gate to the fourth "Open again". Below it the steps of that switch as one track, and a marker that runs with the take's own clock. Line: "The switch." | "The switch." *(silence while it runs)* "Three windows have the new release. Cai's has his old version. Each answered save is there once." | Recorded: the filmed update run of 25 December (`golden-2-2026-12-25-041815`): "each of 31 answered saves is there once". Its ten steps, named "of this run". If its stored times can't carry the marker, the track stands still |
| 1:50 to 2:01 | Behind it | One machine turns red at its edge and reaches for another person's rows. Two questions light up: the doorman's, "Which machine?", and our server's, "Whose pass?". Our server refuses, and the line ends. Line: "Every version counts as hostile." | "We never count on anybody reading the AI's code, so every version counts as hostile. The doorman asks virtax which machine is calling, and our server checks the person's pass." | Drawing. Golden path 3: 51 of 51 checks in each of two runs on virtax |
| 2:01 to 2:10 | What you see | The page "Try to break it", the piece of the take that ends on the red card | "Thirty-one attack scenes. Twenty-six are stopped, three we can't show, two still work. Those are red on our page." | Recorded: the take of 25 December from the page online; 15 of the 31 ran on virtax, on the screen as today |
| 2:10 to 2:25 | What you see | The real kill, 15 seconds, uncut, nothing of ours on it | The two approved sentences, with the silence between them | Recorded: `kill-switch-2026-12-25-051828`, as in cut 13 |
| 2:25 to 2:30 | Behind it | The track of the switch again, with both kills of that run on it: the one before the mark goes back, the one after it goes forward. Line: "Before the mark: back. After it: forward." | "Killed before the mark, it went back. After it, forward." | Drawing from that run's output: release-1 after the first kill, release-2 after the second |
| 2:30 to 2:40 | What you see | A second tree beside the first, larger, with the second app's real page | "Wishtree knows nothing about schools. An app describes its data. This is a second one." | **Only if it is in `next` by the gate of 30 December, 12:00,** and only what ran. Else 5 seconds go to the update and 5 to the next shot |
| 2:40 to 2:51 | Both | Three numbers, one at a time, each with its file. Under them, small: the fork's 22 MiB against a container's 14, and the 2 or 3 of ten wishes that were right in every line | "Against us: six of ten wishes survived our first update test, and we wanted nine. The comparison stopped eleven of twenty harmless changes by mistake. Two attacks still work." | The files of cut 13's four lines, the same numbers and days |
| 2:51 to 2:56 | Both | The name, the page's address, the repository's address (public on 2 January), "Built on virtax 0.1.19", "Written by AI agents. The voice is an AI voice." | "What we showed is in the repository. Failed runs, too." | As cut 13, with the two new lines |

## What I need decided

1. **Yes or no to this order.** Two other films that I did not choose: (b) the kill first, as in cut 13, and then "how did it get there":
   the strongest opening for somebody who knows such systems, but a stranger is lost until 0:30; (c) only one sentence, followed from
   the wish through the update to the kill: the easiest to follow, but without the four windows and with little of the attacks.
2. **The voice:** two samples are beside the stills. My choice is the first.
3. **Music:** none, only a few quiet sounds on what happens (a fork, the gate, the kill). A music bed would have to be made on this
   computer; I would only do it on your word.
4. **The take of the wish** has Iona's sentence "one page with everything for this week", and in run 16 that sentence is Cai's.
   The website shows the same two runs. Both say which run they show; the film names nobody in the wish's shot.
5. **No new live take is needed for this plan.** One would be worth it only for the switch at 1:30: a take with the tree page
   beside the four windows. The stored take is enough.

## Not in the film any more, and where it stays

The planted mistake with its five copies (1:43 of cut 13) is now one beat of the update, and its numbers stay in the README and on
the page "past us". The three drawings of virtax's surprises (2:23) stay in the README and move to the website's "Behind it". The tree
asleep (0:50) was never filmed and is not shown.
