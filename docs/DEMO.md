# The demo: the story, the film and one command

Written on 24 December 2026. This is a plan. A scene goes into the video only after it has really run, and the command
`demo/start` below is not built yet. What works today, and what doesn't, is
in [KNOWN.md](KNOWN.md).

**The scene in short:** three people have the same address open and see three different apps. The app gets a new release, for everybody at one
moment. One wish came along. One could not, and its owner still has it, with everything she saved.

## The story

### The scene

> Ana has missed two deadlines in a row. She asked her school app to split long tasks into small steps. Mira, her teacher, asked it to show who
> misses deadlines, and Ana is on that list. Toma, another teacher, asked for nothing.
>
> Three windows side by side, the same address in each, three different apps. In Ana's, two steps are ticked. The owner starts the update. On the
> map, a second tree grows beside the first, and each wish in it gets its result. The switch. One after the other, the three press "Open again".
> Toma has the new release. Mira has the new release **and her list**. Ana's wish failed its check, so she has her old version, **and her two ticks**.

It is the only scene that shows the wish, the copy, the test, the switch and the safety at once. Everything before it is there so that a viewer
understands it, and everything after it is there so that they believe it.

**Why these people.** Nobody has to pretend. In [first test 2](https://github.com/Hour49/virtax-hackathon/pull/143) the AI carried Mira's wish (1)
over at the first try, and Ana's (2) failed all three. The reason was a renamed label that our check still had, and we say so.

**What can change the cast.** Decide it on 30 December, by what the live run (#49) did, and never by what looks better:

| If | Then |
|---|---|
| Reviewed renames (#144) are in, and Ana's wish passes live | Ana moves too, with her ticks. The one who fails is a version with a planted fault, and the video says "we broke this one on purpose" |
| Her old version turns out not to be safe with the new data | She gets the normal app with our notice, and the sentence is "her wish and her ticks are kept" |
| Golden path 2 doesn't run on virtax by the freeze | The scene is recorded without virtax, and that stands on the screen the whole time |

**Known flaws of these two versions,** found by the judges of first test 2. We don't film around them; the narrator doesn't claim more either:

- Mira's list is on a page of its own, not on "Submissions", and work that came late counts as missed. The page says so itself.
- Ana's steps stand below the same text, so a split task is there twice. Tasks of two sentences are not split.

### Four people on one screen: what has to be really recorded

The owner chose this scene, and the name Wishtree, on 24 December 2026. The scene can take the place of the three windows in "The scene" above. Nothing in it is drawn: the four windows
are four browsers, the strip above them is the owner's page [the tree](specs/03-router.md#the-tree) with its three wishes, and the only thing
that we add is subtitles. The drawing in `.agents/reports/look-1/` is a sketch of the frame, and no picture of it goes into the film.

**One run of `control` on virtax, with one update, gives all of it.** What is recorded in several runs is not one scene, and then we say so.

| Window | Before the update, recorded | After it, recorded | The run has to have | If it comes out otherwise |
|---|---|---|---|---|
| **Toma,** no wish | Signs in, opens Home. The menu has no "Upcoming work". The bar says "The normal app" | Presses "Open again". The menu has "Upcoming work", and our page says "The app was updated." | He opened the app in this browser before the switch, or that sentence isn't said | |
| **The wish that comes along by itself** (vx-story looks for it) | Its person uses it, and one sees what it does | "Open again", "... your version came along", the wish still works, "Upcoming work" is there | `how` is `carried_over` and every part passed. It needs a check, so not wish 6 | There is no such wish: three windows, and no green branch |
| **Mira,** "Show me who has missed two deadlines in a row" | "Missed deadlines" names Ana with two tasks | "Open again", "... your version came along", the list names Ana again, "Upcoming work" is there | `how` is `rebuilt`, with the number of the try. The AI worked in this run or its stored answer was used, and then the screen says "recorded" | It stays behind: then Mira is the one who keeps the old version, and we say why |
| **Ana,** "Split long tasks into short steps and let me tick them off" | Opens the task, ticks two steps, presses "Save steps" | "Open again", "You keep your old version for now, because ...", then **loads the page anew**: both ticks are there, and no "Upcoming work" | No try passed, `old_version` is `safe`, and both ticks are rows in `extras` of the live database after the switch | Not safe: Ana gets the normal app, and the sentence is "the wish and the ticks are kept". Passed: Ana moves too, and nobody stays behind |
| **The strip,** `/map/tree?words` | One level, three branches | During the update the dotted level with each result, and after the switch the new level | It is the page of the same `control`, and not `map-show` | |

**How it is recorded**

- **At one moment, uncut:** from "Begin" the picture may be cut, with a clock on the screen. From the closing of the gate until the fourth "Open again" it may not.
- **The windows:** four browser profiles, 440 px wide each, the strip above them, at 1920x1080. A script places the windows and presses the buttons, and nothing else. It stands
  in the repository.
- **Ana's page is scrolled to "Steps",** so the name in the app's header is not in the picture. The subtitle says whose window it is.
- **Our own marks,** such as a ring around "Upcoming work", are subtitles too: they lie over the film, and not in a page.
- **To keep, in `evidence/`:** the film without cuts, the ledger's row of the update, the rows of `access` and `extras` of the four people before and after (they
  are invented), the four pages as HTML before and after, the commit, and the version of virtax.
- **Look before it is used:** does each sentence in our bar fit what the row of the update says? Two people check it with the files, and not with the film.

**Shown on virtax so far,** in run 8 of 24 December 2026 (`evidence/golden-2/results/golden-2-2026-12-24-150835.txt`): one wish came along by itself, two were
rebuilt by the AI and came along after the yes, and one stayed on its old version, which was found safe with the new data. The tree is connected in `control`, and the map has a link to it.

**Not shown yet, so the scene waits for it:** Ana's wish and her ticks were in no run on virtax, no person has pressed "Begin" and "Yes" in a browser (in run 10 a
test program sent them to the owner's real pages), and nobody has opened the tree during a run. The tree of run 8 was drawn afterwards from its stored ledger.

### Shots, 180 seconds

A plan. No second of it is recorded. Written on 24 December 2026 after runs 5, 7, 8 and 10 of golden path 2 on virtax (#162, #264) and the fourth wish
(`evidence/fourth-wish`), and brought up to run 10 that evening. **Run 10 is the source of the four windows and of the update:** it passed, 46 of
46 checks, with all four people of the film in it (`evidence/golden-2/results/golden-2-2026-12-24-163738.txt`). "Begin" and both yeses went
through the owner's real pages in it, as requests of a test program and not by a person in a browser, and it kept the page of each person
before the update and after it (`golden-2-2026-12-24-163738-shown/`). **Run 8 passed too,** 42 of 42, with the same end for each wish
(`-150835.txt`); there a test program called what "Begin" and the owner's yes call. Run 9, between them, failed, by a mistake of ours in
`control`. In all three the wishes were built before the run, by scripts and outside of our server, and a test program put them in. The
times of all runs are of a busy computer and not for publishing. A take says on the screen what stood in for the owner.
The shot at 1:43 alone comes from another run of that day: run 11, with two mistakes that we planted
(`evidence/golden-2/results/golden-2-2026-12-24-173307.txt`), which passed: both were stopped before the owner was asked.

**The cast is the one of runs 8 and 10, and not the one of "The scene" above,** so that nobody has to pretend: Mira Lumen (teacher, "who missed two
deadlines in a row": the merge broke a page, her check saw it, and the AI wrote it again), Cai Vânt (parent, "one page for this week": the
merge and two answers of the AI failed his check, and he keeps his old version), Toma Brin (teacher, no wish), Élia Vânt (pupil, "how many
of my tasks I have handed in": git alone moved her change to release 2, and nobody asked the AI). Iona Mără's wish (put messages away) was
also written again in that run, and the owner was asked about hers and Mira's. She is the fifth person of the run and is not in the four
windows. Ana Mără is on Mira's list, and has no window.

**"File" is the stored result that the picture has to come from.** A shot is recorded only when that file exists, from the same run as the
picture. "Else" is what we show if it does not exist at the freeze (31 December, 20:00). 449 words are spoken. No shot is faster than 164 words a minute, and four are close to it: 0:31, 0:50, 1:43 and 2:23.
If the speaker needs air, these go first: "A fork needs more memory than a container" (2:34), and then the spoken part of the shot about virtax (2:23), whose three drawings stay on the screen.
"Toma asked for nothing, and got nothing" (0:17) went already, on 24 December: its words and two seconds went to the shot of the wish.

| Second | Picture | Said | File it comes from | Else, at the freeze |
|---|---|---|---|---|
| 0:00 to 0:17 | **No title.** Left a browser: Cai's page for this week, he presses "Send" on a message. Right a terminal. Under both a strip that asks the database and virtax, never our program: release, whether saves are open, "answered N, found once N" with the numbers of that run, machines. The strip asks about once a second, so the word "held" may never be on it: no picture and no sentence of the film needs it. A clock with seconds. `kill -9` is typed and entered. The browser's own error page. Two to four seconds. The page is back, the message is there once. Nothing explains the switch here: its ten steps are shown where the switch happens (1:00) | "This is our own server, in the middle of moving a live app to a new release. We kill it." *(silence until the page is back)* "Nobody lost anything they had saved." | **Does not exist.** A stored run in which the real `control` is killed in its own switch, with a browser open. It needs the kill at each named step of the switch, stored with its output: at which step it landed, and which release was live afterwards. The last two sentences need a kill on each side of the mark in it | **Then the film opens with its name and the planted mistake, and not with the four windows** (the orchestrator, 24 December 2026, after vx-ai read the plan as a judge; the title and the words on 25 December, after `.agents/reports/research-opening-1.md`: eight of nine READMEs of such tools say what they are before anything moves, and ours said it at second 19). **0:00 to 0:01, the title:** "Wishtree", and under it the README's own first line, "apps that become yours". The voice says "Wishtree." here, and no longer at the four windows. **0:01 to 0:20,** the shot of 1:43, with its 19 seconds, but without the tree and its line, which name people whom nobody has met in second 16: it ends on the stored sentence ("journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)"), without the next answer ("both checks passed. The comparison: looks different. A person decides"): that one is about the try after it, and under "That stopped it." it would say the opposite. **Its words, when it stands first,** need nothing that a later shot explains (no "wish", no "that sentence"). The drawing still names two of its windows "OLD + WISH" and "NEW + WISH": for the opening they should read "+ CHANGE", as the voice says it, and that pair of pictures is not made yet (the same page, `evidence/film/five-copies.html`, with one word changed). The words: "We planted a mistake in a change that an AI wrote: this line sends every message twice. Both checks passed. We played the same day in five copies of the running database. The old app twice: what differs there is noise. In one, a message was saved twice. That stopped it." That is 51 words, as the shot has at 1:43, 161 a minute. "Saved twice" is the run's own count (`golden-2-2026-12-24-173307-counts.txt`, `messages.create 1 1 1 1 2`). **0:20 to 0:33,** the four windows, 13 seconds as before, without their title second, and their text begins with "One school app": 34 words, 157 a minute. The shots after them follow in their order, each two seconds later, as before. Spoken in this form: at most 434 words (the 449 of the table, without the 26 of the kill and the 10 about the mark, which need it, with the 21 of the terminal). **The opening with a real kill keeps "No title",** and there the mistake's shot at 1:43 keeps the words of its row. At the mistake's old place stand these 17 seconds, from a stored run of `apps/control/tests/copy-switch-live.sh switch` only: its terminal, with the count of kills and checks that its own file has. The second stored run (`evidence/copy-switch/results/live-switch-2026-12-24-190446.txt`) has kills before the switch and after it and ends with "each of 90 answered saves is there once", and it failed 2 of its 49 checks (twice "nothing else is left"). So it did not pass. By the rule for a run that failed a check it may be shown with the failure in the file's own words on the screen, "This run failed 2 of 49 checks: 'one database and 1 app(s), and nothing else is left', twice", and is never counted as passed. Said instead: "We kill a test program made of our server's parts, in the middle of the switch. The real server repairs it." No browser in the picture. Without that stored run there is no kill in the film, and its seconds go to the update. **Without a stored kill on each side of the mark,** the row of steps is not shown and the last two sentences are not said: the opening ends with "Nobody lost anything they had saved." Nobody has seen on virtax yet on which release the real `control` ends after a kill before the mark: it may go on with the open update by itself (#209) |
| 0:17 to 0:31 | Title "Wishtree" for one second. Then four windows at one address: Élia ("Tasks handed in: 3 of 6"), Mira ("Missed deadlines", with Ana Mără on it), Cai (his week), Toma (the normal app). Over each window the sentence of its wish. On the screen for the whole shot: "All people here are test programs. Nobody has used it yet." | "Wishtree. One school app, one address, four people. Three of them have their own version. Each began as one sentence, and an AI wrote the change. Each runs in a fork of a virtax machine." | Run 10 has the four of them, and Iona as a fifth: `evidence/golden-2/results/golden-2-2026-12-24-163738.txt`, "each sees the old release, four with their wish and one without", and the page of each as it was served, before the update and after it (`golden-2-2026-12-24-163738-shown/`). We wrote the sentences, the versions were built before the run and outside of our server, and a test program put them in: nobody in the run asked for anything. **Missing in it:** a recording. The stored pages are files, and not windows that somebody uses, so the windows need a run that is recorded while it goes | All four in containers, and the bar of each window says "without virtax: containers stand in" for the whole shot |
| 0:31 to 0:50 | **From a sentence to a yes.** A parent's page "Make a wish" (Iona Mără, who is not one of the four), with the sentence in the field: "Show me one page with everything for this week." Then "We are working on your wish" with its four steps, in three pieces with a visible cut between them and no clock: a test is written, it is built, it is made ready. "Your wish is ready to try". Her trial with its yellow bar, "You are trying a new version", and the new page "This week". "Keep this version?". "This is your app now". **The take is 19 seconds out of the 67 of the tab's film.** The waiting is cut. Four pictures are held for longer than they stood there, because the test program clicks faster than anybody reads: the form with the sentence (3.3 s; it stood for about a tenth of a second), "This week" in the trial (2.8 s more), "Keep this version?" (1.3 s; a tenth of a second) and "This is your app now" (2.4 s; the film's last two pictures). The other pieces run at their real speed, with the white moment under the yellow bar in them. **The wish's own pages are shown 1.7 times as large,** cut to their column, so that the sentence can be read on a phone; the app in the trial fills the width and is shown as it is. In the trial's picture is the deadline of a task of the invented school with its hour ("Deadline: 21 Dec 2026, 16:00 UTC"): the school's data, and not a time of the run. Four pictures of the film are left out of the trial (1974 to 1977): two showed the app's start page with the school's clock, which is a time of the run, and the two after them were white. That cut is not waiting, and the line under the picture does not name it. **Under the picture for the whole shot,** in a strip of its own that covers nothing of the page: "A test program types and clicks. Waiting cut, pages held. The third run, 24 December 2026." | "A test program plays a parent and asks for one page with her week. The AI writes the change, and a check that fails without it. The AI can never edit that check. She tries it on her own data, and says yes. Three runs so far, with two different wishes." | **The run and the take exist.** `evidence/golden-1/results/golden-1-2026-12-24-185024.txt` and its `-wishes.json` (in `next` since batch 11, #305): the third stored run of `evidence/golden-1/live.sh`, on virtax 0.1.19 with a real AI, at 8839683c with `FILM=yes`. It says "26 checks, 0 failed" and "ended with: 0", and that the tab of parent-1 is on film with 355 pictures. All three stored runs passed. Two had this sentence and one had another ("Show me one page with what my child still has to hand in."), so "three runs" are three runs of this path, and two of this sentence. The film of the tab is vx-ai's `golden-1-2026-12-24-185024.mp4` (67.4 s, 1920x1200, sha256 c2b2d582...), made by `evidence/golden-1/film.py`, uncut and at the real times. vx-access read all of its text and looked at 48 of the 355 pictures, vx-ai at all 132 that differ: only our pages and the invented school. The take is `take.mp4` (19.0 s, 570 pictures, 1920x1080, limited range), made on 24 December 2026 from these pieces of the film, by the number of its picture (30 a second, from 0): 9 held for 100 pictures; 12 to 56; 898 to 942; 1499 to 1543; 1801 to 1875; 1950 to 1961; 1962 to 1973 and 1978 to 2017 (the trial, not enlarged); 2017 held for 84 (not enlarged); 2019 held for 40; 2022 held for 72. An enlarged piece is the film's lines 20 to 725 and columns 395 to 1524, made 1920x1200. Then `demo/record/label.sh` (#300, f3dc142d) took the upper 1020 lines and put the strip with the line under them. I looked at fifteen pictures of the take, one of each piece among them and five around the place where the four are left out, and at one in the size of a phone (of the cut before this one). **In the repository** (#340, in `next` since batch 14): the film `evidence/golden-1/results/golden-1-2026-12-24-185024.mp4`, the take `evidence/golden-1/results/golden-1-2026-12-24-185024-take.mp4` (the same bytes as the take that was looked at: sha256 b99cd267...), and `evidence/golden-1/cut.sh FILM.mp4 TAKE.mp4`, which cuts the take out of the film again (vx-ai). Not said by this shot: that a person typed, any time of the run, what the wish's own test said | The seven stills of the stored run, each standing still, with "pictures of one run, 24 December 2026" on the screen. The sentence is then shown as text beside the first still and not in a field. Said the same. Without the stills (if they are lost): cut the shot, give its 17 seconds to the update, and say in the shot before: "The versions were put in beforehand." |
| 0:50 to 1:00 | The tree: the app is the trunk, each wish a branch, a leaf for each fork, one asleep. Cai clicks, his leaf wakes. "It can sleep until they come back" is said only over a leaf that is asleep and wakes in this take: no stored run of our server shows a sleep on virtax yet, only the first tests with a stand-in app | "Each branch is a version. Each person on it has a fork with its own kernel and its own network. It can sleep until they come back." | The owner's page of the same live run (`/map`) | `vx machine list` beside the four windows, one machine "hibernated" |
| 1:00 to 1:43 | **The update.** **The first five seconds,** under the first two spoken sentences: the class app's page "Page unavailable", opened on "Missed deadlines" (`evidence/site/no-conflict/film.png`, vx-ai, #355, in `next` since batch 15: a real page from a container, with "in a container, 24 December 2026" on it), and one line: "Git merged 4 of our 10 wishes without a conflict. In 3, a page was unavailable (502)." It has 85 signs for its five seconds, at 17 signs a second, the limit of the subtitles (the orchestrator, 25 December 2026: shorten the words, and do not show them longer; it had 164). What left the screen is in the README ("What was hard") and in `evidence/site/no-conflict/said.txt`: git did it alone, and it was one release, written by us, whose one renamed field broke all three. It is our first test with ten wishes, in containers, and not the run of this shot: the label on the picture and the line say so. The rules for it (the orchestrator, 24 December 2026): "without a conflict" and "a page was unavailable (502)", never a rate, never the first sentence without the second, and for the runs on virtax "merged" and not "git". It adds no spoken word. On the screen for the rest of the shot: "We had tried these wishes with this release before, and they ended the same way. Élia's was chosen so that one comes along." That line is put on the screen only once the recorded run has ended the same way; if a wish ended otherwise, it names which. The owner presses "Begin": a press is in the picture only if this take goes through the owner's pages in a browser, and otherwise the screen says "a test program sent the owner's clicks". If the pointer of the stage presses it, a script moves that pointer, and the screen says for the whole shot: "A script moves the pointer and presses the owner's buttons." In vx-core's take of the update (`demo/record/update-take.sh`, #339, in `next` since batch 15) the stage's own top line says it: "The update: the owner and four people. A script moves the pointer and presses the owner's buttons", and while the owner is asked, the owner's window covers the four people. Above, a new level grows on the tree and each branch gets its result. Below, the four windows. A clock shows the real time, with visible cuts. Then the owner's question: Mira's old and new page side by side, "Yes". **The switch,** for as long as it takes in this take: nothing is held or slowed to make it longer, and the voice stops only while it lasts. The plan no longer says how long that is, and no picture has to show saves that wait: in run 12 a save waited 443 ms at most during the switch (`golden-2-2026-12-24-181506.txt`), which the strip, asking about once a second, can miss. Over the strip at the switch: its ten steps as a row, the step "switch" marked, and, only from a stored run with a kill on each side of that mark, where each kill landed. After it three windows have "Upcoming work" in the menu, and Cai's has not. The bar of each says what happened | "Now the app itself gets a new release. This is where custom versions die. virtax takes a snapshot of the live database while people keep working. Their saves wait for a moment. On that copy every wish is merged or written again, and tested." *(the switch)* "Killed before this mark, it goes back. After it, forward. Élia's change still fitted. Mira's broke a page: her check caught it, the AI wrote it again, and the owner had to say yes. Cai's was stopped by our own check: it still looks for a label that the release renamed. He keeps his old version, which we tested with the new data first." | Run 10 passed, and its script finished alone: `golden-2-2026-12-24-163738.txt` ("46 checks, 0 failed"; Élia "git moved it, and nobody asked the AI"; Mira at the second try; Cai "old one safe" after three tries; "each of 36 answered saves is there once"; 15 saves during the switch, none given back; none of 580 looks showed an error, and one showed our note about the update). Run 8 passed too, and run 9, between them, failed by a mistake of ours. **Against it:** three runs that passed are few (the third is run 13, `golden-2-2026-12-24-210426.txt`, "47 checks, 0 failed"). The owner was asked about two versions, Mira's and Iona's, because the comparison passed neither by itself, and a test program gave the yes to both, through the owner's real pages. One of its four wishes did not come along. **Missing in it:** a browser on the owner's pages, and a recording | A new run of the same command, recorded, with the terminal beside the windows. The screen says "a test program pressed the owner's buttons". If no further run works at all: the same in containers, marked for the whole shot |
| 1:43 to 2:02 | **The mistake that we planted.** One line of code, its second `sendMessage` marked. Under it: "its own check: passed", "the owner's checks: passed". Then a drawing, with the word "drawing" on it: one point, "the running database, with its memory", becomes five windows, OLD, OLD AGAIN, OLD + WISH, NEW, NEW + WISH. The same step in each, with how often it saved a message there, as the run stored it: 1, 1, 1, 1, 2. The last one turns red. Then the stored sentence, letter by letter as in the file: "journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)", and the next answer: "both checks passed. The comparison: looks different. A person decides". **The last three seconds, only when #308 is in `next`:** the owner's tree of that run (`/map/tree?words`, drawn from the run's stored ledger), with its six crosses. **On the screen until the tree:** "Planted by us. Only the comparison stopped it, and the owner was never asked about that build. It also stops 11 of 20 harmless changes, and asks a person about 8 more." (167 signs. Until 25 December it had 171, and gave the 11 without the 8.) And in one line: "The old app twice, to know the noise: the idea of Twitter's Diffy, 2015." **On the screen over the tree,** because the page never says "planted": "Did not pass: 2 planted, 2 merges, 2 our old check" (50 signs for its three seconds; it had 137, and meant the same: a cross is a try that did not pass, two planted by us, two merges that broke a page, two stopped by a check of ours that was out of date). It names no wish: the picture numbers the wishes and also has the number of the try that came through at two tips, and nobody sorts two kinds of numbers in three seconds (vx-look). Which cross is which stands in this row's column "File it comes from" | "We broke this line: it sends every message twice. Both checks passed. We play the same day in five copies of the running database. The old app twice: what differs there is noise. Only the new app with the wish saves something else. The AI gets that sentence and tries again." | **Run 11,** `evidence/golden-2/results/golden-2-2026-12-24-173307.txt`: virtax 0.1.19, a real AI, "51 checks, 0 failed", "ended with: 0"; two answers of the AI got a mistake of ours (`evidence/golden-2/planted/plant.py`, "sends-twice" for Mira's wish and "wrong-order" for Iona's). For Mira's wish (`missed-deadlines`): try 2 passed its own check and the owner's and the comparison failed with the sentence (line 76); try 3 passed both and the comparison said "looks_different" (line 82); "only the comparison refused it", "the owner was never asked about the build with the planted mistake" and "the reason names the page of the planted mistake" (lines 116 to 118). The counts: `golden-2-2026-12-24-173307-counts.txt`, `messages.create 1 1 1 1 2`, in the order of the five windows. The five copies, and the old app twice: `crates/updates/src/compare/step.rs`, `as_before`. The 11 of 20 and the 8 more: `evidence/faults/README.md` ("The comparison stops 11 of 20 harmless changes by mistake, and asks a person about 8 more"; only one of the twenty goes through without a person; #260: containers, one run). The crosses, from the same file: Mira's try 1 and Cai's try 1 (`this-week`) failed on a page that answered 502 (lines 70 and 100). That was the merged code of the wish, which still asks for `deadline` where release 2 says `due_at` (`evidence/golden-2/README.md`, "Two first tries failed with a 502"), and not trouble of ours, as this plan said until vx-ai compared it with that file. Cai's tries 2 and 3 failed his wish's own check, and that fault is ours: the check looks for a label that release 2 renamed. His wish did not come along, and his old version was found safe (lines 103 to 109, 126 to 128); Iona's try 1 (`put-away`) is the second planted mistake (line 89). The tree: #308 (vx-look) is in `next` since 24 December (989086ba); a picture of this run's tree at 1280 is in vx-look's scratch. **The picture exists** (vx-look, 24 December 2026): 1920x1080, a still, the tree cut out of the page that is drawn from run 11's stored ledger, and nothing added. `evidence/golden-2/planted/tree/draw FILE.png` makes it again from the ledger (#354, in `next` since batch 15; vx-look: no pixel differs from the one that I looked at, sha256 4d5e9892...). The PNG is `evidence/film/run-11-tree.png`, the same bytes. I compared it with the run's file: two crosses at wish 1 ("Show me who has missed two deadlines in a row.", Mira's), one at wish 3 ("Let me put away messages...", Iona's), three at wish 2 ("Show me one page with everything for this week.", Cai's), and the four results. The violet numbers at two tips are the number of the try that came through ("rebuilt by the AI, 3rd try"), and not a wish's number. **"6 people use The normal app" at its top is right, and so is the run's "four people have a version, and one has none"** (vx-look): the school has ten people, four have a version of their own and six use the normal app, and the run watched five of them. The six comes from the count that the run asked of the live database at its end (the file `people` beside the ledger, in #354), and not from the run's own output. I have not read that file yet. Measured by vx-look: the wishes' names 29.1 px, the results 24.7, each cross 20.1, and two labels on the ground line under the 24 px of our rule ("release-1" and "release-2" 20.7, "live" 17.7); nothing spoken needs those two. The lower 130 lines are white. The picture is white where the drawings are dark. On a phone held upright the crosses can be seen and the words can not. The page's own line of signs is not in it, so the line over it explains the cross, in the page's words ("did not pass"). **The drawing exists:** two pictures of 1920x1080, the fifth copy plain and then red (`evidence/film/five-copies.png` and `five-copies-red.png`, made from `evidence/film/five-copies.html` by `five-1.sh` in vx-story's scratch, whose output puts the drawing's counts beside the run's line: both `1 1 1 1 2`). It has the word "drawing" in its upper left corner, the point as "one point: the running database, with its memory", and in each copy "day-of-teacher-2, step 12, on /messages" with its count. The lower 130 lines are empty, for the subtitle. It stays a drawing: the run stored the counts and the verdict, and not a picture of each copy | Until the tree's take is made: the shot ends on the stored answer, without the tree and its line. Better, and not written: a take of its own with five forks of one point |
| 2:02 to 2:23 | The page "Try to break it", as it is online, in a browser with its address bar: one take, nothing typed. Its top with the headline and the counts 31, 26, 2 and 3. The page moves down to the card "Use a pass after its page has ended", "Stopped by the end of its page". The pointer presses the card's switch: "Works without the end of its page. In a test program. The real control has no such switch." The page moves down to the red card: "Flood it from two hostile machines", "STILL WORKS: we have no defence". Since 25 December 2026 the page has a second red card with the same red line, "Take the teacher's next click by a form": the take ends on the first, and the 2 at the top counts both. On the screen for the whole shot: "15 of the 31 scenes ran on virtax, 16 without it. A script moves the pointer." Over the red card: "This scene ran without virtax, on a fake." The page says that in the head of the card's group ("Recorded without virtax ... a fake, so this says nothing about it"), and that head is not in the picture there | "We never count on anybody reading the AI's code, so every version is treated as hostile. Thirty-one attack scenes. For twenty-six we switch the defence off, and the attack works. For three we can't show it. Two still work. One: two hostile versions can hold every database connection. Both are red on our page." | `evidence/golden-3/results/golden-3-2026-12-24-054254.txt`, `evidence/attacks/results/live-2026-12-24-0625.json`, `offline-2026-12-24-2246.json`. The first two exist. The third is vx-fix's run of 25 December 2026 on 8eb954ad, which passed: it comes into `next` with their change (batch 15c) and takes the place of `offline-2026-12-24-1507.json`. The page is made from them by `evidence/break-it/page`. Online at https://wishtree.bogdantruta.com/break-it it has the older counts, two scenes fewer, until the new page is put there, and the take waits for that (the orchestrator, 25 December 2026). The 15 and the 16 are counted from the groups of that page, as the front page counts them (`evidence/site/fill.py`). **The take is not made.** Two dry runs on the stage, with stills and no film (24 December 2026, `demo/record/lib.sh` of #333, on the page as it was then): at 150 % the page has three cards in a row, one turn of the wheel moves it 180 lines, 7 turns from the top show the first card whole, the press works, and 17 turns more show the red card whole. The script of the take is written from those places. The new page has two cards more, so the places are measured again on it before the take | `evidence/attacks/show` on the same files in a terminal. It exists and says the same |
| 2:23 to 2:34 | **Where virtax surprised us.** Three drawings (vx-ai, 24 December 2026), each with the word "drawing" on it and the name of its raw file. **The first grows in its three steps, for 5 seconds, while the voice speaks:** "The snapshot call answers before the memory is taken." A line of saves on the live database, two of them after "the call answers" and before "the memory is taken", and both "in the copy": "sent up to 127 ms after the answer". Beside the line: "not to scale". Then: "So all saves wait until virtax says: the snapshot is ready." **The other two stand finished, 3 seconds each:** "A copy wakes up locked, by somebody who is not there. Locked: 60 of 60 copies. We held a lock on purpose in each test. After we end the old connections: 0 of 60." and "The same address, another machine. Told apart: 20 of 20 times." On each, for as long as it stands: "virtax 0.1.19, stand-in app, in a VM on a desktop PC" (not "on a busy computer", as first ordered: for these three findings no file says how busy it was, and the orchestrator confirmed "desktop PC" on 24 December 2026). **Never said or shown:** that 127 ms is a speed or a usual value (it is the latest of ten runs, and the middle one is 23.5 ms); when the memory is taken (nobody measured it: only that such saves were in the copies, and none that was sent after "ready"); that copies come up locked by themselves (in each of the 60 we held a lock on purpose, a client in the middle of a save or the gate itself, so 60 of 60 shows that a lock lives on in the copy, and not how often there is one); that the 20 new forks came to that address by themselves (the test started each one on the address of the fork that it had just removed: `spikes/live/README.md`, "Remove a fork, start the next one on its address"; that a fork which asks for no address can get the old one too is another line of that file, and has no count) | "virtax's snapshot call answers before the memory is taken. Saves sent up to 127 milliseconds later were in the copies. The gate stays shut until the point is ready." | `spikes/live/README.md`: "What our specs must change", points 1 and 2 (the 127 ms; 60 of 60 copies), and its first table ("A new fork gets the address of a removed one: the new fork is reported, 20 of 20"). Exist. They are the first tests, with a stand-in app (for the first two: four test clients on a Postgres, and no page of an app), and no runs of our server. The raw files: `spikes/live/results/postgres-single.json` (127.01 ms, the highest of ten runs), `postgres-free.json`, `postgres-single.json` and `postgres-gate.json` (20 copies each: the gate could be closed in none, in none a second later, and in all after the old connections were ended) and `again/g1-run2.json`. **The drawings exist:** `demo/drawings/1-snapshot-3.png`, `2-lock-3.png` and `3-address-3.png`, with `demo/drawings/draw.py`, which counts each number from those raw files and makes all nine steps (vx-ai, #343, in `next` since batch 14). The third one says "our test asked for the same address each time" on its arrow (#349, in `next` since batch 15): the shot is cut with the pictures of `next`. I looked at the three finished ones and compared the 127 ms and the 60 copies with the raw files. The lower 130 lines of each are empty, for the subtitle, and the sentence about the lock held on purpose stands in the red line, as large as the count: vx-ai changed both on 24 December, when I asked, and I looked at the three again **Pixelfed left the film on 24 December 2026** (the orchestrator, after vx-ai's reading: its pictures are from the run in containers, and the two rounds on virtax have none) and stays in the README | The same three findings as three cards of text, each with its file, and with the same two sentences on them: "We held a lock on purpose in each test" and "The test started each new fork on the removed one's address". No take is needed |
| 2:34 to 2:54 | Four lines, one after the other, each with its file under it. The fourth has both numbers: "11 of 20 harmless changes stopped by mistake, 8 more asked of a person". Under all four: "Only the memory was measured on virtax. The other three ran in containers." ("Six did" too: `evidence/first-test-2/RESULT.md`, "It ran in Docker with stand-ins, not on virtax") | "Our target: nine of ten wishes survive an update. Six did. A fork needs more memory than a container. Our builder: nine of ten passed their check, at most three were right in every line. The five-copy comparison stops eleven of twenty harmless changes by mistake, and asks a person about eight more." | `evidence/faults/README.md` (11 of 20 harmless changes stopped by the comparison, and a person asked about 8 more; #260, in `next`: containers, one run), `evidence/first-test-2/RESULT.md`, `evidence/ten-wishes/README.md` (9 of 10 came out; 3 of 10 are right in every line by the first judge, 2 by the second, #212), `spikes/live/README.md` (22 MiB a fork, 14 a container, stand-in app, nested VM). Exist | Nothing is needed. If #260 counts again, the sentence follows its file |
| 2:54 to 3:00 | "Wishtree", the address of the page and of the repository, one command, "Built on virtax 0.1.19", "Written by AI agents. What a person read is in the README" | "What we showed is in the repository. So are the runs that went against us." | "What we showed is in the repository" needs everything that the film shows in `next`: the film of the wish, its take and the script that cut it (in `next`, #340), the three drawings of 2:23 (in `next`, #343), the picture of 1:00 (in `next`, #355), the tree's picture and the drawing of the five copies (`evidence/film/`, where the film's own pictures go, each with one line that says where it comes from: the orchestrator, 25 December 2026; the tree's command and ledger are in `next`, #354), and the takes that are not made: the update, the kill, "Try to break it". Until all of them are there, the sentence is "The raw output is in the repository." The command `demo/start` (#186, not built) | `cargo test` and `evidence/attacks/run.sh`, which exist |

**Rules for the recording**

- **The film opens with the kill, and explains nothing first, only if the real one is recorded:** our own `control`, killed in its switch
  with a browser open, from a stored run that passed. Without it the film opens with the planted mistake (the shot of 1:43) and not with
  the four windows, and a terminal version of the kill stands at the mistake's old place (the orchestrator, 24 December 2026, after vx-ai
  read the plan as a judge; until then the four windows came first). A kill, or a count of kills and checks, without a stored run is not
  in the film at all.
- **"The owner presses Begin"** is shown, and said, only if that take goes through the owner's pages in a browser. In runs 9 and 10 a
  test program sent the requests of those pages without a browser, and in run 8 it called what the buttons call. Such a take says so on the screen.
- **A wish was made in three stored runs only, and a test program made it.** In each run of golden path 1 (all on 24 December) a
  test program sent one sentence as two parents; one kept the wish and one said no. Two runs had the sentence of the film and one had
  another. In the runs of the update (8 and 10) nobody made a wish: we wrote
  the sentences, scripts built the versions before the run and outside of our server, and a test program put them in. So for Élia, Mira
  and Cai the film says "began as one sentence". "Asks", "types", "tries" and "says yes" are said only in the shot at 0:31, whose screen
  says for its whole length that a test program types and clicks. Never said or shown there: that wishes work in general, that a person
  did it, what the wish's own check said, a time or a clock of the run, or Mira's sentence in the field (the run had another one). One
  hour is in the picture and is not the run's: the deadline of a task of the invented school. "Three runs so far, with two different wishes"
  follows the stored runs of golden path 1 on the day of the recording (three, all passed, two with the film's sentence and one with
  another): if more have run when the film is cut, it says how many, and runs that did not pass are named on the screen.
- **One take for the kill and one for the switch.** A clock with seconds is in both, from the first frame to the last. Every other cut is
  seen as a cut, with the time that passed on the screen: in run 8 the update took 275 s from "Begin" to its end, and the whole script 438 s (in run 7, beside a test run of ours, 24 minutes and 26). In first test 2 the calls for
  one build of a wish took 7 to 27 minutes (`duration_ms` in the `call.json` files under each `evidence/first-test-2/run/wish-*/build-*`, added up; 20 builds, the AI at its highest
  effort, a Windows PC).
- **A picture and its number come from the same run.** A count like "114 of 114" is said only over the run that counted it, and "nobody saw a broken
  page" only if the recorded run counted the pages of people who clicked all the time. Run 7 saw two. Run 8 is the first stored run
  that shows it: none of 500 looks by five people was broken. The sentence is still not in the spoken text, and may be said only
  over a take of a run that counted it.
- **Whatever stands in for virtax says so on the screen, for the whole shot.** The same for "recorded" and for "continued by hand".
- **Never said:** "no downtime" (for some seconds nobody is served), "nothing lost" without "that they had saved" or "that got an
  answer", a time as speed, "nobody has read the code" (the frozen versions were read by a judging agent and by us), a count of wishes
  that passed their check without the count that was right in every line, "power cut", "crash-safe", or anything else that suggests that answered
  saves survive a power cut of the server: on virtax a flush inside a machine waits for no disk, so a power cut can take back saves that
  we had answered. What the kill shows is our own program killed, and that each answered save was there once in that run. Also never:
  "proven", "secure".
- **Running the old app twice to know the noise is not our idea.** Twitter's Diffy did it in 2015 (github.com/twitter-archive/diffy). The
  film shows it, never calls it new or ours, and the screen at 1:43 names Diffy in one line.
- **The mistake at 1:43 is ours, and the shot says so first.** Never said or shown there: that the AI made this mistake. That the
  comparison passed the next answer: both checks passed and the comparison said "looks different", so the owner decided, and said yes
  (a test program on the owner's pages). That the comparison finds every mistake (of 20
  planted faults, 19 were noticed by at least one of our tests, two of them by a rule that we wrote after we had seen them slip
  through, and before it 17; `evidence/faults/README.md`, in `next`. Never the 19 without the 11 of 20
  harmless changes that the comparison stops by mistake, and never the 11 without the 8 more that a person is asked about) or is always right. "All five at the
  same moment": it goes step by step, and no copy begins a step before the others are done. A count for a copy that the run did not
  store (run 11 stored how often each copy saved a message at that step). That every cross on the tree is a planted mistake: two of
  the six are. "A copy of what people do": we wrote the day, and the school is invented.
- **"Killed before this mark, it goes back. After it, forward"** is said only with a stored run that has a kill on each side of the
  mark and says which release was live after each. Since 24 December it is said at the switch of the update (1:00), where the row of
  the ten steps is shown, and no longer in the opening. Without such a run it is not said, and the row has no kill on it.
- **A recorded run that failed a check may still be used,** if it got to its end and every answered save is there. Then the failed
  check stands on the screen for the whole shot, in the words of the run's own file ("This run failed 1 of 47 checks: ..."), and no
  text counts it as a run that passed (the orchestrator, 24 December 2026). No sentence of that shot may say what the failed check denies. A run in which a save is missing, or that did not get to
  its end, is not used: then the cut of 165 seconds below is made.
- **The sentence about the attacks follows the counts that the page "Try to break it" shows** on the day of the recording. On 25 December, from
  `offline-2026-12-24-2246.json`: 31 scenes. 26 are stopped and work again without their defence. 3 are stopped without a run that
  shows by what, and one of these was not tried, because virtax is a fake there. 2 still work: "Flood it from two hostile machines" and,
  new, "Take the teacher's next click by a form". Until then the page had two scenes fewer (`offline-2026-12-24-1507.json`), and the
  page online stays so until the new one is put there.
- **A passed check** means that the wish does what its check looks for. The person decides after trying it. How many of the ten wishes
  are right in every line depends on the judge: 3 by the first, 2 by the second (#212). So the film says "at most three".
- **Mira's list has a fault, and no take may show it as if it were right.** If two tasks have the same deadline and a pupil hands in the
  one of them that was set first, the other no longer counts as "in a row" with the missed one before, and the pupil is not on the list (found by the second
  judge, #212). Within one class of the test school only tasks 5 and 6 of 7a share a deadline, 24 December, 16:00 UTC. Before a take that shows the
  list, look in the database: no pupil of 7a has handed in exactly one of the two. If one has, the list is not filmed in that run.
  The list also counts late work as missed, which the wish did not ask for. So no sentence of the film calls the list right.
- **The address is seen once, in the first shot:** the browser of the kill has its address bar, and it stands still for a second before
  anything is pressed. The four browsers side by side have no room for one.
- **The voice is the owner's decision.** With a voice or without one, every spoken sentence is a subtitle, so the film works without sound.
- **Every number on the screen** has a file in `evidence/`. Times from the VM on the desktop are not shown as speed.
- **Sharing (#50)** gets the ten seconds of the tree only if one person has really approved and two have really joined. It is not in the plan.
- **Subtitles are in the picture,** because many people watch without sound. Letters are at least 24 px at 1080p, so the browser is at 150 %.
- **The calendar empties pages, so some takes have a last day.** A live run uses the real clock (`contracts/seed/README.md`), and
  the school's dates are fixed (`contracts/seed.json`):
  - **Cai's page "This week" is recorded by Sunday 27 December 2026.** From Monday 28 December, 00:00 UTC, his week has nothing in
    it (vx-ai). It touches every take with his window: 0:00 (the browser of the kill is his page, and he presses "Send" there),
    0:17 and 1:00 to 1:43 (the four windows), and 0:50 if his window is in the picture when his leaf wakes. The take of
    golden path 1 at 0:31 has the same last day: the page that its wish makes is "This week", of another parent.
  - **Mira's list:** since 24 December, 16:00 UTC, the two tasks of 7a with one deadline are overdue, so a pupil's card can show
    both under one date. That is the fault that no take may show as right (the rule above). A take of the list is cut above them,
    or made with `contracts/demo-school.json`, where these two tasks are due on 29 January 2027.
  - **"Upcoming work"** is only a word in the menu in this film. The page behind it is empty for class 7a since 24 December,
    16:00 UTC, and for everybody from 29 December, 16:00 UTC: no take opens it.
  - "School time" on a home page shows the day of its take. Takes of two days say so, as every cut does.
  - Not touched by the calendar: 0:31 if it is taken from stored answers, 1:43, 2:02, 2:23, 2:34 and 2:54.
- **Record twice:** by 27 December every take with Cai's window that can be made, and on 30 December everything else that works,
  with the "else" column where needed. These are the insurance. Again after the freeze, but then only what the calendar still
  shows, unless the school of the take has other dates, and the screen says which school it is.

**What each shot waits for, in the order in which it hurts**

| Waits for | Shots | Without it |
|---|---|---|
| A recorded live run of golden path 2 that passes as runs 8 and 10 did, with a browser on the owner's pages | 0:17, 1:00 | The same command recorded as run 10 went: "a test program sent the owner's clicks" on the screen |
| The real `control` killed in its own switch, stored, passed, with a browser open, and a kill on each side of the mark | 0:00, and the two sentences about the mark at 1:00 | The planted mistake opens the film (0:00, "else"). A terminal and a test program stand at its old place, from a stored run only, and the sentences about the mark are not said |
| `evidence/golden-1/results/red-without-the-change.txt` in `next` (vq-engine, #328: there since batch 15, so the sentence is said). It says for the three stored runs of golden path 1 that the wish's own test was red without the change, and for runs 2 and 3 that it was green twice with it; run 1's log has no line for the green half. It was read afterwards from the kept ledgers: no run printed it itself | 0:31, "and a check that fails without it" | Said: "The AI writes the change, and a check." |
| The picture of the owner's tree of run 11 in `next`, with its command and ledger (#354) and the file `people`. All of it is there since batch 15, and the picture is `evidence/film/run-11-tree.png` | 1:43, its last three seconds | The shot ends on the stored answer, without the tree |
| The take of "Try to break it": one place to run it, after the rehearsals of the update | 2:02 | `evidence/attacks/show` on the same files in a terminal |
| `evidence/site/no-conflict/film.png` in `next` (#355: there since batch 15) | 1:00, its first five seconds | The shot begins with the owner's page, as before |
| The tree and the bar's sentence after an update, connected in the live profile | 0:50, 1:00 | `vx machine list`, and the result read from the terminal |

**If the recorded run can't be used: a cut of 165 seconds, with nothing live**

From vx-ai's reading of the plan as a judge (24 December 2026); the orchestrator made it the written fallback. It is for a recorded
run in which a save is missing or that did not get to its end. A run that only failed a check is used, by the rule above.

| Second | Shot | Said | In hand |
|---|---|---|---|
| 0:00 to 0:18 | The planted mistake: the line, the two checks that passed, 1 1 1 1 2, the stored sentence. On the screen what the film's shot at 1:43 has there, without the tree and its line and without the next answer ("looks different. A person decides"), because this shot ends with "That stopped it." too. The windows "+ WISH" should read "+ CHANGE" here as well, once that pair of pictures is made | "We planted a mistake in a change that an AI wrote: this line sends every message twice. Its own check passed. The owner's checks passed. Then we played the same day in five copies of the running database. In one, a message was saved twice. That stopped it." | Run 11, the drawing |
| 0:18 to 0:35 | "Wishtree." The three wishes one by one, then the four pages. On the screen: "Pages stored in run 10, opened again. All people are test programs" | "Wishtree. One school app, one address, four people. Three of them have their own version. Each began as one sentence, and an AI wrote the change. In this run each ran in a fork of a virtax machine. These pages were stored as they were served." | Run 10's `-shown/` |
| 0:35 to 1:00 | From a sentence to a yes: the take, with its line under the picture, and six seconds of the check beside the change | "A test program plays a parent and asks for one page with her week. The AI writes the change, and a check that fails without it. The AI can never edit that check. She tries it on her own data, and says yes. Three runs so far, with two different wishes." *(the six seconds begin)* "This is that check, beside the change." | The take; `golden-1-2026-12-24-185024-wishes.json` |
| 1:00 to 1:35 | The update, told from its files: the tree grows; Mira's page before and after; Cai's before and after, the same, and why. On the screen: "Not from the run that we recorded: that one failed. The tree is drawn from what the server stored in run 10", and: "We had tried these wishes with this release before. Élia's was chosen so that one comes along." | "Then the app itself got a new release. This is where custom versions die. virtax took a snapshot of the live database while the test programs kept working. On that copy every wish was merged or written again, and tested. Élia's change still fitted. Mira's broke a page: her check caught it, the AI wrote it again, and a test program gave the owner's yes. Cai's was stopped by our own check: it still looks for a label that the release renamed. He kept his old version, tested with the new data first." | Run 10, the tree (#308) |
| 1:35 to 1:55 | Whose fault a difference is: the old app twice, noise, Diffy, and 11 of 20 false alarms with 8 more that a person is asked about. On the screen: "11 of 20 stopped, 8 more asked of a person: in containers, one run" | "Whose fault is a difference? Two of the five copies run the old app without the wish. What differs between those two is noise. The idea is Twitter's Diffy, 2015. Against us: ours stops eleven of twenty harmless changes by mistake, and asks a person about eight more." | Run 11, `crates/updates/src/compare/step.rs`, `evidence/faults/README.md` |
| 1:55 to 2:15 | virtax: the three drawings of the film's shot at 2:23, five seconds each, with the line about the VM on each. Then for five seconds one line: "One more person: 22 MiB with a fork, 14 with a container, 175 with a whole machine. Stand-in app, virtax in a VM" | "virtax's snapshot call answers before the memory is taken. Saves sent up to 127 milliseconds after the answer were in the copies. So our gate stays shut until the point is ready. For one more person, with a stand-in app: a fork took 22 mebibytes, a container 14, a whole machine 175." | `demo/drawings/` (#343), `spikes/live/README.md` |
| 2:15 to 2:35 | "Try to break it", with the red card. On the screen what the film's shot at 2:02 has there | "We never count on anybody reading the AI's code, so every version is treated as hostile. Thirty-one attack scenes. For twenty-six we switch the defence off, and the attack works. For three we can't show it. Two still work. One: two hostile versions can hold every database connection. Both are red on our page." | The page |
| 2:35 to 2:45 | Against us: six of ten and not nine, with "Six of ten: in containers, not on virtax" under it. Then what failed in the run that we wanted to film, in the words of its own file, with the number of answered saves that are missing if there are any, and the name of that file | "Our target: nine of ten wishes survive an update. Six did. The run we recorded lost N of M answered saves. Its output is in the repository." | That run's file |

No kill is in it, unless a run of the real kill that passed is stored by then. Nothing of the update is filled with containers.

**Its spoken text** was written on 24 December 2026, so that it is ready on Sunday: 426 words in 165 seconds, and no shot above 164 a minute
(0:18, 2:15 and 2:35 are at 162). It is the film's own text wherever the picture is the same, and in the past where the film speaks of a run that goes on.

- **0:35:** "and a check that fails without it" has the condition that it has in the film (the table above). Without it: "The AI writes the change, and a check."
- **1:00:** each sentence is one of run 10's file, as the film's shot at 1:00 lists them. "A test program gave the owner's yes" is said, and not "the owner had to say yes", because no take shows an owner here.
- **2:35:** N and M are the numbers of the recorded run, from its own line about answered saves. If it lost none and did not get to its end, the third
  sentence is "The run we recorded did not get to its end.", which is as long. "Its output is in the repository" is said only once that file is in `next`.
- **Each number and its file:** five copies and the message saved twice (`golden-2-2026-12-24-173307-counts.txt`, `messages.create 1 1 1 1 2`); four people and
  three versions (run 10); three runs and two wishes (`evidence/golden-1/results/`); 127 ms (`spikes/live/results/postgres-single.json`, the highest of ten
  runs); 22, 14 and 175 MiB (`spikes/live/README.md`, G2: what one more person adds); 31, 26, 3 and 2 (the files of the page "Try to break it");
  11 of 20, and 8 more that a person is asked about (`evidence/faults/README.md`); nine and six of ten (`evidence/first-test-2/RESULT.md`); 2015 (Diffy's year).

## One command

A text for [spec 09](specs/09-evidence.md), ready for tests.

```bash
demo/start              # without virtax. Needs Docker and Rust
demo/start --virtax     # everything real. Needs the VM of infra/
```

**What it is.** One program that starts the product with the invented school, checks it, says what to open, and removes everything at the end.

**The two are never mixed up.** Without the word `--virtax` it doesn't look for virtax, and with it, it never falls back. `control` keeps its two
profiles: the demo without virtax is a program of its own (`apps/demo`) that uses `control` as a library, as the test of golden path 2 does
(`apps/control/tests/golden_2/town.rs`). So `live` still has no way to a fake.

| | Without virtax | With `--virtax` |
|---|---|---|
| Router, frame, access rules, wishes, update | Ours, real | Ours, real |
| The class app, both releases | Real PHP in containers, one for each set of files | In forks |
| Machines, points, sleep | The fake fleet. **It shows nothing about isolation, memory or speed** | virtax |
| Who is asking for data | The address of the container | The doorman and `WhoIs` |
| Database | In memory, gone at the end | Postgres in a machine |
| The AI | The stored answers of first test 2, marked "recorded" | The same. `--ai` asks `claude -p`, and says before what it can cost |

On every page of the demo without virtax, our bar says **"Demo without virtax: containers stand in for its machines"**.

### What it prints

```text
Apps that become yours: demo without virtax
Containers stand in for virtax's machines, so this shows the product and not the isolation.

  ok  Docker answers, 16 GB free, ports 8080 and 8081 are free
  ok  two releases of the school app built                                31 s
  ok  Ana and Mira have their versions, Toma has the normal app
  ok  the same address gives three different pages
  ok  the hostile version got nothing of Ana's

Open these, each in a window of its own (a private window keeps the sign-ins apart):
  1  http://app.localhost:8080     choose Ana Mără     her long task has steps to tick
  2  http://app.localhost:8080     choose Mira Lumen   the menu has "Missed deadlines"
  3  http://app.localhost:8080     choose Toma Brin    the normal app
Then: http://manage.localhost:8080/updates as the owner (Mira), release-2

Ctrl-C ends it and removes everything.
```

A line stands there only after its check. A failed check ends the program with a code other than 0, one sentence about what is wrong, one about
what to do, and nothing left behind.

### Rules

1. **Before it makes anything,** it checks: Docker or the VM answers, the ports are free, there is enough memory (asked, not guessed) and disk. A
   port that is taken is named, with the way to choose another one.
2. **It installs nothing and changes nothing outside its own things.** If the VM is not there, it prints the commands of
   [infra](../infra/README.md) and ends. It never makes the VM by itself.
3. **It opens ports on 127.0.0.1 only.** The hostile version runs in a container on a network without a way out, also in the demo.
4. **Everything it makes has the label `yours-demo=<run>`,** and it removes only that. It cleans up after Ctrl-C, after a closed terminal and
   after a failure. After `kill -9`, the next start finds the leftovers of runs whose program has ended, names them and removes them. It never
   touches a run that is still going, or anything without the label.
5. **It asks no AI and spends nothing** without `--ai`.
6. **What is recorded says so,** on the page where it is seen.
7. **A second start is quick:** it uses the images again. Target, not measured: under 15 s to the last "ok".
8. **`demo/start --check`** does all of it without waiting for anybody, ends, and looks whether anything is left. This is what CI runs.

### In three steps

Each step can be shown to somebody by itself.

| Step | What a visitor can do | Needs | Size |
|---|---|---|---|
| **1** | Three people, one address, three apps. Save, sign out, come back. The hostile version | By reading, nothing that is not on `next`. The way to real PHP is in `apps/control/tests/release_checks/wire.rs`, and the versions are in `evidence/first-test-2`. Not tried | M |
| **2** | Make a wish, follow it, try it, say yes or no | #39, #146, #147 | S |
| **3** | Begin the update and see the scene | #41, #131 with #142, #44, the owner's page connected (#117) | M |
| `--virtax` | The same on virtax | Step 1, and `apps/control/tests/live-helpers.sh`, which has start and cleanup. Live time | M |

### Tests to write first

- Each check of the start fails with its own sentence: no Docker, a port that is taken, too little memory.
- The three people get three different pages from one address, told apart by the text on them. **Goes red** when everybody gets the main app.
- The hostile version gets nothing of Ana's. **Goes red** when the access rules are off.
- The bar says that it is without virtax. **Goes red** when the sentence is taken out.
- It is ended at each step, with Ctrl-C and with `kill -9`. After the next start nothing of the old run is left.
- A container with another label, and a second demo that is still running, are untouched.
- With `--virtax` and no VM it ends, makes nothing, and prints what to do.

### Not in it

- **A public server.** The class app has no passwords, so whoever chooses an owner could start an update, and the AI would run on a personal
  sign-in. The owner would have to decide that.
- **A finished program to download,** which would save the building. It is the best next step after step 1 and needs the owner,
  because it is published in the repo's name. The doorman is already built as one static file, so the way is known.

## Two minutes in the repository

**What is unusual here,** and where it is:

| | Where to look | In one sentence |
|---|---|---|
| 1 | [evidence/attacks](../evidence/attacks/README.md) | Each attack runs again with its defence switched off, and then has to work. Where that is not possible, the table says so |
| 2 | [run/crash.rs](../crates/updates/tests/run/crash.rs), [recovery/crashes.rs](../crates/fleet/tests/recovery/crashes.rs) | The program is ended at every place of an update and of making a machine, and again during the repair. Then every person still has a version, and every save. On fakes; `kill -9` of the switch also ran on virtax |
| 3 | [First test 2](https://github.com/Hour49/virtax-hackathon/pull/143) | The target was written down and frozen first, then missed: 6 of 10 and not 9. The page also says what its own count hides |
| 4 | [whois.rs](../apps/doorman/src/whois.rs), [golden path 3](../evidence/golden-3/README.md) | A machine is never asked who it is. A host service asks virtax for each connection |
| 5 | [testkit/src/suite](../crates/testkit/src/suite) | One set of tests runs against the fakes and against the real SQLite, Postgres and virtax, so that a fake can't drift away unnoticed |
| 6 | [crates/layers](../crates/layers/src/lib.rs), [Cargo.toml](../Cargo.toml) | Rules that the build enforces: who may depend on whom, no `unsafe`, no `unwrap` outside of tests |
