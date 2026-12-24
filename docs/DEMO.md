# The demo: what makes somebody say "wow", and what is missing for it

Written on 24 December 2026 from `next` at 649b44b. This is a plan. Nothing in it is built, and a scene goes into the video only after it has
really run. What works today is in [KNOWN.md](KNOWN.md).

**In short**

- **The scene:** three people have the same address open and see three different apps. The app gets a new release, for everybody at one
  moment. One wish came along. One could not, and its owner still has it, with everything she saved.
- **Today a visitor sees almost nothing of this.** `main` has no README and no code. The server that starts without virtax shows one heading,
  "The offline app". "My wishes" leads to a page that says "Control is running offline".
- **The strongest parts are invisible:** the attacks with each defence switched off, the crash tests, the frozen test that missed its target.
- **First to build:** the real class app behind our server without virtax, with two finished wishes in it (step 1 of [the command](#one-command)).
  By reading the code, it needs nothing that is not on `next`.

## 1. What a stranger meets

A fresh clone of local `next`, README followed word for word, on the shared desktop (16 cores, load 15 to 47, at most 4 build jobs). The times
are from this busy computer and are not for publishing.

| Step | What happened | Verdict |
|---|---|---|
| Open the repository | `main` has `CLAUDE.md`, `SPEC.md` and `docs/`. No README, no code. The repo is private, and has no licence | **Broken** for everybody who doesn't know about `next` |
| Read the README | It explains the idea well in four sentences. Then come eight boxes that say "GAP", two of them before the first real section | Looks unfinished on the first screen |
| `guests/class-app/test --serve` | Works. 34 s for the first release and 9 s for the second, with the base images already here. Prints seven hashes, then "Development router: http://127.0.0.1:33776/__dev" | Works. The output is noise, and the address says "dev" |
| Look around in it | Calm, readable, good on a phone, nothing too wide at 390 px. It is the best-looking part of the project | **Good** |
| `cargo run -p control -- apps/control/profiles/offline.json` | 281 s to build 254 crates, then one line: `ready public=127.0.0.1:8080 data=127.0.0.1:8081`. It doesn't say what to open | Slow, and silent at the end |
| Open `localhost:8080`, as everybody would | 404 with an empty body: a white page. The README warns of it, the program doesn't | Broken for whoever skips a line |
| Open `app.localhost:8080`, choose a person | Ten equal grey buttons. Then our bar, and under it "The offline app" in the browser's default font | **The worst moment.** Five minutes of building for one heading |
| Click "My wishes" | "Control is running offline. The local services are ready." No way back | Dead end. `mount` gives the `live` profile the same page (`apps/control/src/wiring.rs`, `ManagePage`) |
| Start it a second time | `cannot bind public_address`, without the address or what to do | Unclear |
| End both | `control` stops in 0.1 s. The class app leaves no container, network or image behind | **Good** |
| `cargo test` | 199 s after the build above, 128 of them for the tests' own build. 1,590 passed, 0 failed, 53 ignored | **Good.** True as the README says it |
| `evidence/attacks/run.sh` | 239 s, 138 of them for the main build. 32 runs, "all as expected" | **Good,** but it prints 36 lines of raw JSON. Nobody sees what it has just proved |

**First test 2 can't be repeated on this computer as it is.** `docker create` refuses `evidence/first-test-2/world.py`, line 81: "cannot attach both
user-defined and non-user-defined network-modes" (Docker 29.10.2; the test ran on Windows with 29.6.1). With a second network of its own in place of
`bridge`, Docker accepts it. Whoever repeats our most honest result should not meet this first.

Not tried: a computer without our Docker cache, Firefox, Safari, macOS, a real phone, and everything on virtax (the VM was in use).

**What a viewer would notice in the pictures**

- **Nothing says that this is Ana's own version.** The bar says "You are Ana Mără, pupil" for everybody (`apps/control/src/frame/around.rs`).
  Only a small link "Normal app" is there more. The whole point of the project has no place on the screen.
- **After an update our bar tells nobody anything,** except people who were sent back to the main app. SPEC.md promises "switched to it and told".
- **Release 2 looks like release 1.** The home page differs by one line in the menu. Only the page of one assignment has a new layout. So an
  update that works looks as if nothing had happened.
- **The test data is on camera.** Ana's only message is `Display this as text: <script>alert('hello')</script>`, and her most important
  task has a title of 40 words, which fills the first screen of a phone.
- **Two headers.** Our bar and the app's header both name the person. On a phone our bar takes two lines.
- **In dark mode** our bar is dark and the app under it white.

**How the finished wishes look.** We started the frozen builds of first test 2 on both releases and looked at them, in containers.

- **Ana's steps are the best picture that we have:** six lines with a box each, and what is done is struck through. They look right on release 2 too
  (the AI's first answer, which the counted result refused because of the label).
- **Mira's list has one name on it: Ana,** with her two missed tasks. So the two wishes belong to one story, and nobody had planned that.
- **The steps start about 740 px down the page,** behind the long title and the same text once more. In a window of 800 px they can't be seen without
  scrolling. A shorter title in the school for the demo repairs that.

**At the switch, nothing on the screen moves by itself.** By reading `router/request.rs` and `frame/inside.rs`: an open page stays as it is, and the
next click in it answers "This page is out of date. Your app has changed since you opened it", for everybody. They then have to press "Open
again" in our bar. That is safe, but it looks like an error in the moment that should be the best one. Point 6 of the list is about it.

## 2. The story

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

**Not shown yet, so the scene waits for it:** Ana's wish and her ticks were in no run on virtax, a test program called what "Begin" and "Yes" call, and nobody has
opened the tree during a run. The tree of run 8 was drawn afterwards from its stored ledger.

### Shots, 180 seconds

A plan. No second of it is recorded. Written on 24 December 2026 after runs 5 and 7 of golden path 2 on virtax (#162) and the fourth wish
(`evidence/fourth-wish`). **Run 7 is the source: the only run that its script finished alone. It has not passed:** 34 of 35 checks, and two
of 1,028 looks at a page showed an error (a 502 and a 409). A take from such a run says "not passed" on the screen.

**The cast is the one of runs 5 and 7, and not the one of "The scene" above,** so that nobody has to pretend: Mira Lumen (teacher, "who missed two
deadlines in a row": the AI wrote it again), Cai Vânt (parent, "one page for this week": the merge and two answers of the AI failed, and he
keeps his old version), Toma Brin (teacher, no wish). The fourth is Élia Vânt (pupil, "how many of my tasks I have handed in"): her change
still fits release 2. That is shown in containers and **not yet on virtax**. Iona Mără's wish (put messages away) was also written again in
both runs. She is not in the four windows. Ana Mără is on Mira's list, and has no window.

**"File" is the stored result that the picture has to come from.** A shot is recorded only when that file exists, from the same run as the
picture. "Else" is what we show if it does not exist at the freeze (31 December, 20:00). 411 words are spoken. No shot is faster than 164
words a minute. The shots at 0:50, 2:24 and 2:38 are the fast ones, and lose a sentence first if the speaker needs air.

| Second | Picture | Said | File it comes from | Else, at the freeze |
|---|---|---|---|---|
| 0:00 to 0:14 | **No title.** Left a browser: Cai's page for this week, he presses "Send" on a message. Right a terminal. Under both a strip that asks the database and virtax, never our program: release, saves open or held, "answered N, found once N" with the numbers of that run, machines. A clock with seconds. `kill -9` is typed and entered. The browser's own error page. Two to four seconds. The page is back, the message is there once | "This is our own server, in the middle of moving a live app to a new release. We kill it." *(silence until the page is back)* "Nobody lost anything they had saved. Here is why." | **Does not exist.** A stored run in which the real `control` is killed in its own switch, with a browser open. It needs the kill at each named step of the switch, stored with its output | The terminal of `apps/control/tests/copy-switch-live.sh switch`: three kills, "44 checks, 0 failed". Said instead: "We kill a test program made of our server's parts, in the middle of the switch. The real server repairs it." No browser in the picture |
| 0:14 to 0:32 | Title "Wishtree" for one second. Then four windows at one address: Élia ("Tasks handed in: 3 of 6"), Mira ("Missed deadlines", with Ana Mără on it), Cai (his week), Toma (the normal app). Over each window the sentence that the person typed | "Wishtree. One school app, one address, four people. Three of them asked for a change in a sentence. An AI wrote it into their own copy of the running app: a fork of a virtax machine. Toma asked for nothing, and got nothing." | A live run with the four of them. Run 7 has three: `evidence/golden-2/results/golden-2-2026-12-24-131008.txt` (#162, not in `next` yet), "each sees the old release, three with their wish and one without". Élia: `evidence/fourth-wish/proof/result.json` (#205), containers only | Three windows without Élia. Or all four in containers, and the bar of each window says "without virtax: containers stand in" for the whole shot |
| 0:32 to 0:50 | Mira types her sentence. The steps of the build, with the real time on a clock, and a visible cut. Her trial with its bar. "Yes, keep it" | "Mira types what she wants. The AI writes the change, and a check that fails without it. The check is locked: the AI can never edit it again. She tries it on her own data, and says yes." | **Does not exist.** Golden path 1 on virtax: a wish from the sentence to the yes, through our pages (#39) | The stored answer of first test 2 for this wish (`evidence/first-test-2/run/wish-01/build-1/`), and the word "recorded" on the screen during the build. If the pages are not there either: cut the shot, give its 18 seconds to the update, and say in the shot before: "The versions were put in beforehand." |
| 0:50 to 1:00 | The tree: the app is the trunk, each wish a branch, a leaf for each fork, one asleep. Cai clicks, his leaf wakes | "Each branch is a version. Each person on it has a fork with its own kernel and its own network. It can sleep until they come back." | The owner's page of the same live run (`/map`) | `vx machine list` beside the four windows, one machine "hibernated" |
| 1:00 to 1:44 | **The update.** The owner presses "Begin". Above, a new level grows on the tree and each branch gets its result. Below, the four windows. A clock shows the real time, with visible cuts. Then the owner's question: Mira's old and new page side by side, "Yes". **The switch: six seconds without a word.** After it three windows have "Upcoming work" in the menu, and Cai's has not. The bar of each says what happened | "Now the app itself gets a new release. This is where custom versions die. virtax takes a snapshot of the live database while people keep working. Their saves wait for a moment. On that copy every wish is merged or written again, and tested." *(the switch, silence)* "Élia's change still fitted. Mira's broke a page: her check caught it, the AI wrote it again, and the owner had to say yes. Cai's could not be rebuilt. He keeps his old version, which we tested with the new data first." | A live run that passes. Run 7 has most, and its script finished alone: `golden-2-2026-12-24-131008.txt` (Mira at the second try, Cai "old one safe", "each of 114 answered saves is there once", a save waited 476 ms at most during the copy and 1,458 ms during the switch). **Against it:** 35 checks, 1 failed: two broken pages in 1,028 looks. The comparison passed no wish by itself, and a test program gave the owner's yes to both. **Missing in it:** Élia, and "Begin" and "Yes" pressed on a page | Run 7 as it is: three people, the terminal beside them, and the sentence "Élia's change still fitted" is not said. The screen says "34 of 35 checks: not passed" and "a test program pressed the owner's buttons". If no further run works at all: the same in containers, marked for the whole shot |
| 1:44 to 2:02 | The ten steps of the switch as a row, "switch" marked. The kill of the beginning again, small, at its place in the row. Then the same with the kill after the mark | "The switch is ten steps, and one database transaction decides. We killed our program before it, so it went back to the snapshot. Killed after it, it goes forward. Each save that got an answer is there, once." | The same file as in the first shot, with a kill on each side of the transaction | The row of steps, and the two lines of `copy-switch-live.sh switch` ("the real control has gone back", "has gone forward"). That output is not stored in the repository yet. Without a stored run, the shot shows the offline test `crates/updates/tests/run/crash.rs` and says "on fakes" |
| 2:02 to 2:24 | The page "Try to break it". A card: "Use a pass after its page has ended", "Stopped by the end of its page". The switch on the card is pressed: "Works without the end of its page". Then the red card: "Flood it from two hostile machines: STILL WORKS" | "We never count on anybody reading the AI's code, so every version is treated as hostile. Twenty-nine attack scenes. For twenty-five we switch the defence off, and the attack works. For three we can't show what stops them. One still works: two hostile versions can hold every database connection. It is on our page, in red." | `evidence/golden-3/results/golden-3-2026-12-24-054254.txt`, `evidence/attacks/results/live-2026-12-24-0625.json`, `offline-2026-12-24-1507.json`. All exist. The page is made from them by `evidence/break-it/page`, and it is online at https://wishtree.bogdantruta.com/break-it (with 28 scenes until it is made again from the newer file) | `evidence/attacks/show` on the same files in a terminal. It exists and says the same |
| 2:24 to 2:38 | Pixelfed: the baker's profile with pickup times, before the update, during it, after it | "The school app is ours. Pixelfed is not: one thousand four hundred commits that we did not write. A baker's pickup times survived its real update, in a fork on virtax. Scripts did that one, not our product." | `experiments/pixelfed/wish/README.md` and its pictures, `experiments/pixelfed/vm/README.md` for the fork on virtax, `SPEC.md` for the 1,402 commits. Exist | Nothing is needed. If time is short, this is the first shot to go |
| 2:38 to 2:54 | Three lines, one after the other, each with its file under it | "Our target: nine of ten wishes survive an update. Six did. A fork needs more memory than a container. And a passed check only shows what the check looks for: nine of ten passed, and at most three were right in every line." | `evidence/first-test-2/RESULT.md`, `evidence/ten-wishes/README.md` (9 of 10 came out; 3 of 10 are right in every line by the first judge, 2 by the second, #212), `spikes/live/README.md` (22 MiB a fork, 14 a container, stand-in app, nested VM). Exist | Nothing is needed |
| 2:54 to 3:00 | "Wishtree", the address of the page and of the repository, one command, "Built on virtax 0.1.19", "Written by AI agents. What a person read is in the README" | "It is all in the repository. Also the runs that went against us." | The command `demo/start` (#186, not built) | `cargo test` and `evidence/attacks/run.sh`, which exist |

**Rules for the recording**

- **The film opens with the kill and explains nothing first,** also if only the terminal version exists by the freeze.
- **One take for the kill and one for the switch.** A clock with seconds is in both, from the first frame to the last. Every other cut is
  seen as a cut, with the time that passed on the screen: in run 7 the update took 24 minutes from "Begin" to its end, and the whole script 26. In first test 2 the calls for
  one build of a wish took 7 to 27 minutes (`call.json`, the AI at its highest effort, a Windows PC).
- **A picture and its number come from the same run.** A count like "114 of 114" is said only over the run that counted it, and "nobody saw a broken
  page" only if the recorded run counted the pages of people who clicked all the time. That sentence is out of the spoken text
  until a stored run shows it: run 7 saw two.
- **Whatever stands in for virtax says so on the screen, for the whole shot.** The same for "recorded" and for "continued by hand".
- **Never said:** "no downtime" (for some seconds nobody is served), "nothing lost" without "that they had saved" or "that got an
  answer", a time as speed, "nobody has read the code" (the frozen versions were read by a judging agent and by us), a count of wishes
  that passed their check without the count that was right in every line, "power cut" (that is another test, on the database's
  machine), "proven", "secure".
- **The sentence about the attacks follows the counts that the page "Try to break it" shows** on the day of the recording. On 24 December, from
  `offline-2026-12-24-1507.json`: 29 scenes. 25 are stopped and work again without their defence. 3 are stopped without a run that
  shows by what, and one of these was not tried, because virtax is a fake there. 1 still works. The page online showed 28 scenes
  (24, 3 and 1) that evening, from the older file, until it is made again.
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
- **Record twice:** on 30 December everything that works, with the "else" column where needed. That one is the insurance. Again after the freeze.

**What each shot waits for, in the order in which it hurts**

| Waits for | Shots | Without it |
|---|---|---|
| A live run of golden path 2 that passes, with Élia's wish in it and the owner's page connected | 0:14, 1:00 | Run 7: three people, "not passed" on the screen, one sentence less |
| The real `control` killed in its own switch, stored, with a browser open | 0:00, 1:44 | The film opens on a terminal and a test program. It is still true, and half as strong |
| Golden path 1 on virtax through our pages (#39) | 0:32 | A recorded answer, or 18 seconds more for the update |
| The tree and the bar's sentence after an update, connected in the live profile | 0:50, 1:00 | `vx machine list`, and the result read from the terminal |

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
- **A finished program to download,** which would save the five minutes of building. It is the best next step after step 1 and needs the owner,
  because it is published in the repo's name. The doorman is already built as one static file, so the way is known.

## 3. What is missing, by what a viewer notices for each hour of work

Sizes as in [WORK_PACKAGES.md](WORK_PACKAGES.md): S is a quarter of a day, M half a day, L a day. "XS" is under an hour. All are guesses.

| # | What a viewer notices | Where | Size | Who |
|---|---|---|---|---|
| 1 | **The repository opens on a page without README or code** | `main` | XS, but it is a merge | The owner decides, the integrator does it |
| 2 | **The project has no name.** "Apps that become yours" is a working title. The sign-in page is called "Sign in", the tab "Your app" | README, `apps/control/src/frame/` | XS | The owner chooses, then anybody |
| 3 | **Nothing on the screen says "this is your version".** The bar needs the words of the wish: "Your version: *Show me who has missed two deadlines in a row*" | `apps/control/src/frame/around.rs` | S | The owner of the frame. The trial bar already has the words |
| 4 | **"The offline app"** is what five minutes of building lead to | Step 1 of the command, `apps/demo` | M | Whoever takes this plan |
| 5 | **"My wishes" is a dead end,** in both profiles | `apps/control/src/wiring.rs`, `manage/wishes/` | On its way (#39) | Tudor's agents |
| 6 | **The best moment looks like an error.** After the switch, a click says "This page is out of date". It should say "The app was updated, and your version came along" or "... and you keep your old version for now, because ...", with "Open again" as a real button in our bar. The same sentence belongs into the bar on the first visit | `frame/inside.rs`, `frame/around.rs`, `crates/core/src/choice.rs` (`Notice` has only two cases) | S | The owner of core and the frame |
| 7 | **The start says nothing useful:** which address to open, which port is taken, what to do on `localhost:8080` | `apps/control/src/main.rs`, `shell/serve.rs`, `router/site.rs` | S | Anybody |
| 8 | **GAP boxes** in the README | Done on 24 December: a table of what works, with a file for each row, stands there instead | | |
| 9 | **Test data in the picture:** the `<script>` message and the title of 40 words | A second school for the demo, in the same format as `contracts/seed.json`. The first one stays: tests need it | S | Whoever has the contracts |
| 10 | **Ten equal buttons** at the sign-in. Three groups by role, and a word on what is special about a person | `apps/control/src/frame/who.rs` | S | The owner of the frame |
| 11 | **Waiting for a wish takes minutes.** It needs a page that shows each step with its time, and says that one may close it | `manage/wishes/`, with the look of #145 | In #39, please check | Tudor's agents |
| 12 | **The map** | `manage/map/` | On its way (#44) | Bogdan's agents |
| 13 | **Two headers, two lines of bar on a phone, a dark bar over a light app** | `apps/control/src/frame/html.rs` | S | With #145, so that the two don't meet |
| 14 | **The owner can't see the two pages side by side** | `manage/updates/` | M | Bogdan's agents, the text comes first (#117) |
| 15 | **"The app is starting ... a few minutes"** is one sentence on an empty page. It could name the step it is at | `frame/starting.rs` | S | Anybody |
| 16 | **The update is hard to see,** because the releases look alike. We don't touch release 2: it is signed and first test 2 was made with it. Point 6 and the map do this job | | | |
| 17 | **The attacks end in raw JSON.** One line for each attack, "stopped" beside "works without *the pass's time*", is our best proof and can be filmed | `evidence/attacks/run.sh`; the JSON file stays | S | Bogdan's agents |
| 18 | `--serve` prints seven hashes and calls itself a "Development router" | `guests/class-app/test` | XS | Anybody |

**If there is time for only one day:** 1, 2, 3, 6, 8, 17 and step 1 of the command. With them, a stranger sees the idea in the first minute, and the
scene of the video can be understood without a narrator.

**Not worth it now:** a nicer class app (it is good enough, and first test 2 was made with it), animations, a landing page, dark mode in the class app.

## 4. For judges: two minutes in the repository

**What is unusual here,** and where it is:

| | Where to look | In one sentence |
|---|---|---|
| 1 | [evidence/attacks](../evidence/attacks/README.md) | Each attack runs again with its defence switched off, and then has to work. Where that is not possible, the table says so |
| 2 | [run/crash.rs](../crates/updates/tests/run/crash.rs), [recovery/crashes.rs](../crates/fleet/tests/recovery/crashes.rs) | The program is ended at every place of an update and of making a machine, and again during the repair. Then every person still has a version, and every save. On fakes; `kill -9` of the switch also ran on virtax |
| 3 | [First test 2](https://github.com/Hour49/virtax-hackathon/pull/143) | The target was written down and frozen first, then missed: 6 of 10 and not 9. The page also says what its own count hides |
| 4 | [whois.rs](../apps/doorman/src/whois.rs), [golden path 3](../evidence/golden-3/README.md) | A machine is never asked who it is. A host service asks virtax for each connection |
| 5 | [testkit/src/suite](../crates/testkit/src/suite) | One set of tests runs against the fakes and against the real SQLite, Postgres and virtax, so that a fake can't drift away unnoticed |
| 6 | [crates/layers](../crates/layers/src/lib.rs), [Cargo.toml](../Cargo.toml) | Rules that the build enforces: who may depend on whom, no `unsafe`, no `unwrap` outside of tests |

This table belongs near the top of the README, under the picture. Today a judge finds none of it without reading 1,800 lines in `docs/`.

**What would make a judge doubt us,** and what helps:

| Doubt | What is true | What to do |
|---|---|---|
| "565 Rust files and 120,000 lines since yesterday evening. Has anybody read this?" | Agents wrote it. More than half are tests. An agent that is not the author reads each part. We know of no person who has read all of it | Say it in the README, in these words, before they count. Name what a person did read |
| "Does it work, or do its tests work?" | The whole update and the wishes have run only on fakes. On virtax: golden path 3, the start, copy and switch, the attacks | The table "What works today", with a file for each row. No row without one |
| "Where is virtax?" | Points, forks, `WhoIs` and egress are used for things that need them. Nobody sees it in the pages | The map, and the table "What virtax does here", which is good |
| "Containers would do" | A container needed 14 MiB for one more person and a fork 22, with a stand-in app in a nested VM | We say it first, in the video too. The answer is a kernel and a network for each person, and a copy of a running system |
| "A passed check proves little" | True. In first test 2, two judges found something wrong in 6 of 9 wishes that had passed | Say it next to the word "check" |
| "The build is red" | GitHub starts no jobs, because of a payment | The owner settles it before the repo is public. A red mark on every commit costs more trust than anything else in this list |
| "Is the attack real?" | Of six attacks in golden path 3, one never works, also without defences. One attack on the database works (X11c) | Both stand in the table. The video says "five of the six" and mentions X11c |
| "May I use this?" | There is no licence yet | The owner and Tudor decide |

## Decisions for the owner

1. **The name,** and when `main` gets the code.
2. **Which class of claim the video makes** if golden path 2 doesn't run on virtax by the freeze: recorded without virtax and marked (proposed),
   or left out.
3. **GitHub's CI:** pay, or move the jobs, before the repo is public.
4. **A program to download,** see above.
