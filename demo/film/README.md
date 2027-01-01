# The film

One person, one wish, one tree and one diagram, in two views of the same world. This folder is a
[HyperFrames](https://hyperframes.heygen.com/) project: HTML that is rendered to video frame by frame, so the same
second is the same picture in every render. Its plan, scene by scene with the file that each comes from, is in
[docs/DEMO.md](../../docs/DEMO.md), "The film in two views". What is in the takes that it shows is in the same
file, "What is in each take".

**State, 30 December 2026: the seventh cut, rendered twice.** The second render is 174.5 seconds long. New in it is the beginning:
15 seconds of drawing before the first shot, which say what Wishtree is; a first shot that shows more of the same
take, with the camera on one thing at a time; and a first tree scene that no longer explains the tree. Its frames
were looked at in sheets, a speech recognition wrote down its sound, which a script compared with the film's words,
and an agent that knew nothing of the project was asked what the app does after seeing the first 35 seconds
(below). The owner said yes to the second render on 30 December 2026. We don't know whether anybody has
listened to all of it. The sixth cut, of 28 December, was rendered three times; its third render (174.9 s)
had the same take in its first shot and the person on her branch. Nothing here is online.

**Why a sixth cut.** The fifth showed four people, three wishes and a run's 168 machines, and the owner found it
hard to understand at a first glance. The sixth follows Mira, a teacher, and her one wish from the first second to
the last: she asks, the wish goes through its phases by name, it becomes a branch of her own, the app gets an
update, and her branch comes along. The tree and the diagram are the website's own two drawings, and the phases
have the names that the website, the README and the app use. The kill, the switch, "Against us" and one sentence
on the second app stayed. `docs/DEMO.md` says what left and where it is now.

**Why a seventh cut.** The film began in the middle of the app, and the owner asked on 30 December 2026 for an
introduction and a beginning that is easier to understand. So the seventh begins with a drawing: everybody gets the
same app, one person misses something, says it in one sentence and gets a version of their own, and that version
still gets the updates. Then the name, and that it is built on virtax. The film stayed at 175 seconds at most:
`docs/DEMO.md` says which sentences and holds gave their seconds.

**The fifth cut** is the last one that was rendered. Its file is not in the repository: 178.0 s, 1920x1080,
24,254,938 bytes, sha256 `362ba7f94ccec766fa6b0240990e7139cfa417cb7d5b9e818fde1202fedb19fa`. Its scenes are in this
folder's history (`git show ca121ef1:demo/film/README.md` has how it was made and checked).

## How it is put together

**The voice is the clock.** [film.json](film.json) holds the scenes in their order and every spoken sentence with its
subtitle. `tools/film.py` makes the voice, measures each sentence, and writes where everything is:

| File | What it is |
|---|---|
| `film.json` | The scenes, the sentences (`sub` is shown, `say` is spoken when the voice needs another spelling), the moments of a recording that a sentence has to meet (`at`), the phase that begins with a sentence (`phase`), the few sounds, and two settings (`with`): `okay`, for the phase "Checking your wish", and `shared`, which is "real" since sharing ran once on virtax, on 28 December 2026 ("next" until then). A sentence with `if` is in the film only when the setting says the same |
| `tools/film.py` | `speak` makes one WAV per sentence, also for those that a setting leaves out; `place` writes `assets/film.js`, `compositions/subs.html` and the marked part of `index.html`; `times` only prints. It refuses sentences that overlap or have less than 0.3 s between them (also from one scene to the next), a subtitle above 17 signs a second, and a film above 178 s |
| `tools/heard.py` | `TRANSCRIPT.json CUT.wav`: compares what a speech recognition wrote down from a finished cut with the words that the voice was asked to say, word by word, and measures the silence between each two sentences in the cut's sound |
| `tools/drawings.py` | `FOLDER`: copies the website's two drawings, `site/src/one-tree.js` and `one-diagram.js`, into `assets/` as plain scripts. It changes how they are loaded and nothing else: a drawing is changed in the website's file, never here |
| `tools/test_film.py` | 35 tests of the first two tools, with voices and a transcript made in the test; of `film.json` itself (the voice says the subtitle's words, the kill has its two approved sentences, the phases have their names and order, and no word that the film may not say); of the plan (its table has the film's scenes, sentences and lines of origin, word for word); of the first shot (its pieces of the take fill it without a hole, and its line of origin says how many seconds are left out between them); and of the numbers: "Against us" is counted from the raw files, and what the update's shot says of Mira's wish is read from its run's file, as are the days on which the refusal was tested and the runs on virtax in which the wish itself was checked |
| `tools/test_drawings.py` | 6 tests of `drawings.py` |
| `index.html` | Colours and type in one place, then the scenes, the subtitles and the sound in their order (written by `place`) |
| `assets/world.css`, `assets/world.js` | What every scene shares: sky, ground line and earth, the one world with the app's window, the tree and the diagram, the list and the row of phases, and how a drawing follows the timeline |
| `assets/one-tree.js`, `assets/one-diagram.js` | The website's two drawings, as `drawings.py` wrote them. Each is a function of one number: the tree from the bare app (0) to the app after its update (7), the diagram through the phases of a wish or of an update |
| `compositions/*.html` | One file per scene, in the order of `film.json`: `app`, `twig`, `wish`, `own`, `update`, `switch`, `kill`, `mark`, `along`, `package`, `against`, `end`. Each begins with what it shows and where that comes from |
| `assets/pages/` | Pictures of pages that runs stored: Mira's page before and after the update (`run16/`), the People page of the second app (`evidence/team-app-wishes/pictures/busy-people-after.png`), and `kill-last.jpg`, the last frame that the film shows of the kill's take (its second 139.45), over which the ground rises in the next shot |
| `assets/fonts/`, `assets/sfx/` | Familjen Grotesk (the website's file, with the dots of i and j raised), Patrick Hand and JetBrains Mono, each with its licence (OFL 1.1); four sound effects with their credits, of which this cut uses two |

**Not in the repository,** and needed for a render: `assets/voice/` (47 WAVs, one for each sentence of `film.json`,
made by `film.py speak` with Kokoro's stock voice `af_heart` at speed 0.9, on this computer: nothing is sent
anywhere, and nobody's voice is cloned) and `assets/takes/`: `kill.mp4` and `update.mp4`, the takes that
`docs/DEMO.md` names, which were never in the repository; `mira.mp4`, a copy of
`evidence/golden-1/results/film-2026-12-28-203254.mp4`, the take of the first shot; and two pictures of that
take, `mira-kept.jpg` (its second 86.9, the last that the first shot shows) and `mira-along.jpg` (its last one,
after its own update). `film.json` and the scenes say for each take which seconds are shown.

## Where things come from

Every scene says in its lower left corner what it is: **recorded**, a **replay** with its run, or a **drawing**.

- **The introduction** is a drawing, and says so: plain shapes for four app windows and four people, a speech
  bubble with the wish of the first shot, word for word, and the website's tree, drawn without its words and
  without the people who join a branch, with three labels of the film's own. No page of the app and no run is in
  it.
- **The first shot** is recorded: the tab of `teacher-1`, who is Mira Lumen, in one run on virtax with the real AI
  on 28 December 2026 (`evidence/golden-1/results/film-2026-12-28-203254.txt`). It is the second take of that day:
  the first (`film-2026-12-28-185502`) had the panel's older words. A test program types and clicks, and the run's
  script draws the pointer. The film shows three pieces of that take at its real speed: its seconds 0 to 5.6, 77.49
  to 80.64 and 83.71 to 87.16. Between them it leaves out 72 s of waiting, nearly all of it while the wish was
  built, and 3 s in which her new page stood still, and the line of origin says both. `compositions/app.html` lists
  what changes when another take is put there.
- **The small window beside the tree** shows that take's picture after "Keep it", and in the last tree scene its
  picture after its own update, in which the wish was carried over. The update and the switch that the film
  shows are other runs: that scene's line of origin says so, and no spoken sentence joins them.

- **The tree and the diagram** are the website's drawings, so film and website show one picture. The film adds a
  few signs of its own to the diagram, each with its word: a wall round the wish's machine, "no internet", "no
  database", the door with "only what Mira may see", and a red line for a version that asks for another person's
  data. That line ends at the door and says "refused": it never reaches the database.
- **The phase "Checking your wish"** ran on virtax in three runs on 28 December 2026, the day of the take: the run of
  the first
  shot's take, where its name stands in the panel while she waits, and two runs before it
  (`evidence/golden-1/results/golden-1-2026-12-28-175758.txt`, and `film-2026-12-28-185502.txt`, the earlier take).
  The wish's line of origin says that. It ran again in each of the ten runs of 30 December 2026
  (`evidence/ten-wishes/live/`), which the film doesn't show. The update, the switch and the kill that the film
  shows, of 25 December, are from before the check.
- **The person on her branch** is a drawing. Sharing ran once on virtax, on 28 December 2026, with another person's
  wish, not with Mira's: one person with the same role joined, each had a virtual machine of their own, and all of
  them were test programs, the owner included, whose page showed the code; nobody judged it. So the drawing has one
  person, the sentence says "can", and the scene's line of origin says how it ran. When the update comes the person
  is no longer drawn, because no run on virtax shows an update of a shared branch.
- **The update** is a replay of run 16 of 25 December 2026
  (`evidence/golden-2/results/golden-2-2026-12-25-072530.txt`), for the wish `missed-deadlines` of `teacher-1`, who
  is Mira Lumen: the first try failed its own test at a page that answered 502, the second was written again and
  passed, the comparison said that her page looks different, and the owner, a test program, said yes. A test reads
  these from the file. The two pages are her page as that run's test program fetched it, before the update and
  after the switch. The owner was asked with four pairs from the copies; the film's pair is not one of them, and the
  line of origin says so.
- **Her version in the update runs was built earlier, outside of our server, from the same sentence.** It is not
  the wish that the first shot shows being made, the lines of origin say so, and no sentence joins the two.
- **The switch and the kill** are takes of two other runs of 25 December 2026, and each line of origin names its
  run. The browser in the kill's take is another person's, not Mira's.
- **Four pictures are enlarged,** and each line of origin says so: the take of the first shot 1.3 times while she
  writes, towards the panel, and 1.25 times while her new page stands, towards its name; the take of the switch by a third, from the moment its four windows fill it; the
  take of the kill 1.9 times for its first seconds, on its terminal; the page of the second app 1.56 times.
  Nothing is drawn on any of them.
- **The second app's page** is from a run in containers, with a fake virtax. On virtax one wish of that app went
  through, at the second try, and its update has passed in containers only, after five runs that didn't pass. The
  spoken sentence says less, so the line of origin says this.
- **Colours and type** are shared with the website (`site/src/tokens.json`). Colour says whose a thing is: Mira's,
  the normal app's, the update's. Red is only for what was stopped.
- **All people in every run are test programs.**

## Make it

It needs Node, ffmpeg and, for the voice, Python with `kokoro-onnx` and `soundfile`. From this folder (we ran the
same version through an installed copy of the tool: 0.10.79 for the first two cuts, 0.10.80 from the third on):

```bash
python3 tools/drawings.py ../../site/src                      # the website's two drawings, when one of them changed
python3 tools/film.py speak                                   # the voice, once, and again for a changed sentence
python3 tools/film.py place                                   # times, subtitles, index.html
npx --yes hyperframes@0.10.80 check                           # the rules of the format, and the layout
npx --yes hyperframes@0.10.80 snapshot --at 4,9,40,70 --out /tmp/stills
npx --yes hyperframes@0.10.80 render -o film.mp4
python3 tools/test_film.py                                    # no voice, no render
python3 tools/test_drawings.py

ffmpeg -i film.mp4 -vn -ac 1 -ar 16000 /tmp/heard/film.wav    # what was said in the finished cut:
npx --yes hyperframes@0.10.80 transcribe /tmp/heard/film.wav --engine parakeet --dir /tmp/heard --json
python3 tools/heard.py /tmp/heard/transcript.json /tmp/heard/film.wav
```

The tool reports its use to its maker unless `HYPERFRAMES_NO_TELEMETRY=1` is set. The page loads GSAP from a CDN
when it is rendered.

## What was checked, and what was not

On 30 December 2026, on a desktop PC (16 cores, Debian 13), for the seventh cut:

- `python3 demo/film/tools/test_film.py`: 40 tests passed. `python3 demo/film/tools/test_drawings.py`: 6 passed. Five
  tests are new, for the beginning: the film begins with an introduction of at most 16 s that calls itself a
  drawing; it says the name and what it is built on, and the first shot does not say the name again; the bubble's
  sentence is the wish in the file of the first shot's run; no technical word but "virtax" is said before second 30
  (the first is "AI", at 30.4 s); and the film is at most 175 s, which the tool now refuses to pass. All five were
  seen to fail on the film as it was before.
- `check`, on the draft's sources: ok, no error. Its warnings are those of the sixth cut (below) and two of the
  introduction: the bubble stood 2.3 s, under the tool's floor for ten words, and stands 2.8 s since; and the words
  in the filled place are too small to read while that window shrinks on its way to the tree. `check` was not run
  again after the last changes of the introduction, nor for the second render.
- **The draft render** (174.9 s, sha256 `fa9c224ce6c216122924d8ed0ebceb175c57c4a1e9a4224606abad05e99013ad`; not in the repository) was
  looked at in its first 36 seconds at two frames a second, by the agent that made it and by a second one.
- **A reader who knew nothing.** An agent that had not seen the project got one frame for each of the draft's first
  35 seconds, with their subtitles and nothing else, and was asked what the app does. Its answer: "If an app that
  everyone shares is missing something you want, you type it in one sentence, an AI builds it, you try it, and if
  you keep it only your copy of the app changes. The film says your copy still gets the normal updates". It read
  the four people, the colour of the one, the bubble, the trunk, the branch and the blue leaves as they are meant.
  Two things it did not understand were changed before the render: the windows seemed to land on the branches, so
  they now go to the bare trunk; and the update was seen only after its sentence, so it now begins inside it. Left
  as they were: it did not know why the camera goes to the page's name while her new page stands; for a moment the
  tree shows through the window that shrinks at the beginning of the tree scene; it found the lines of origin
  under the first shot hard to read, and the names of the two views meant little to it; and it did not know what
  virtax is.
- **The first render** (174.9 s, 1920x1080, 25,599,072 bytes, sha256
  `9b50c0ceb5ce8e6675db64a592ca5f23e985740f3e54814b7c91f6201cac1540`; not in the repository) was looked at in a sheet
  of 44 frames, one every four seconds, at two frames a second in its first 32 seconds, and where the red line of
  the hostile version stands.
- **The second render** (174.5 s, 1920x1080, 25,570,650 bytes, sha256
  `3f28f7c9f09d219bb96aae4291727f26121519627a4e65402b151645d02cde4c`; not in the repository) has four changes that a
  second reading of the first asked for: the first shot's line of origin says "enlarged twice"; "Then her app has
  that page." is said after "Keep it" is pressed, and no longer while the bar says that she is only trying; the red
  line of the refusal begins under the last words of the sentence before it, so that it stands longer; and the
  switch take begins 0.4 s later, after the owner's yes. Ten stills of these places and a sheet of 44 frames were
  looked at. A script compared the two renders frame by frame, with the frames from the switch on moved by those
  0.4 s: they differ in the lower strip of the whole first shot, where the red line comes earlier, in the first
  0.4 s of the switch and where its first subtitle ends. It also found a few frames where nothing was changed (one
  in the introduction, 0.4 s at the beginning of the tree scene and three short stretches while the switch take is
  enlarged): two encodings of the same moving picture. Its sound: 442 words in the script, 443 heard, the same 5
  places; pauses at least 0.33 s; -19.3 LUFS, true peak -1.0 dBFS.
- **What was said in the first render.** The same recognition and script as before: 442 words in the script, 443 heard,
  and 5 places differ. Four are spellings: "wish tree", and "vertex", "verdex" and "verdax" for virtax. One is a
  word that it did not write down right, "2" for "twenty" in "seven of twenty harmless changes", as in the sixth
  cut. Every new sentence was heard word for word.
- **The pauses in the first render:** at least 0.45 s between each two sentences, except 0.33 s between the last two
  sentences of the introduction, and twice in the kill's take, 0.34 s and 0.37 s, as before. **Its loudness:**
  -19.3 LUFS, true peak -1.0 dBFS.
- **Stills:** 53 of the introduction in four rounds, 16 of the first shot, the beginning of the tree scene and
  the switch, and 10 of the places that changed for the second render.
- **The length** with each setting, measured with the voice files: 174.5 s as set (both settings on), 166.7 s with
  `okay` off, 174.6 s with `shared` as "next".
- **Not checked:** how it sounds to a person (we don't know whether anybody has listened to all of it),
  and the motion at full speed (frames were looked at, not the film).

On 28 December 2026, on the same PC, for the sixth cut:

- `python3 demo/film/tools/test_film.py`: 35 tests passed. `python3 demo/film/tools/test_drawings.py`: 6 passed. The
  five tests that hold a scene to a run's file or to its own line of origin (the update's shot, the days on which
  the refusal was tested, the first shot's pieces, what its line says is left out, and the runs in which the wish
  was checked) were each seen to fail when the scene or the file said something else.
- `check`, on the film as it is now: ok, no error. Its warnings that stay: the line of origin and the name of the
  view are 24 px (22 px where a line of origin needs two lines), and the diagram's numbers 26 px, under the tool's
  floor of 28 px for a phone; some of the tree's and the diagram's labels stand for less time than their words need
  while the drawing moves on; and once nothing moves for 3.2 seconds, during the first sentence of "Checking your wish".
- **The draft render** (177.6 s, 1920x1080, 21,717,799 bytes, sha256
  `fe02959615df2a946f1c9a449d5c721590abc72d8314694f092c79413d0efb1f`; not in the repository) was looked at in a
  sheet of 45 frames, one every four seconds, and at three places large. It showed one mistake, which is mended:
  the second app's two lists of phases ran into each other, because a wish has six phases now. The switch's take
  played to its last frame.
- **The second render,** with the first take (175.0 s, 1920x1080, 21,804,865 bytes, sha256
  `8d9a0519bf2a9ab88039a719026aebbbf0fbb03ae980bfd0daebcf386a917f34`; not in the repository), was looked at in a
  sheet of 44 frames, one every four seconds, and its first twelve seconds at two frames a second. The three
  pieces of the take play as planned. Twice in the first shot the page is white for a moment, after "Try it" and
  after "Keep it": that is the take's own page loading, and nothing is cut out or painted over. After this
  render two lines of origin were worded more exactly, and that is not rendered again: in the two scenes whose
  small window shows the take after "Keep it" (the render says "the last picture of the first shot's take"
  there), and in the first shot, "left out: 72 s of waiting" (the render says "while the wish was built"; the
  last two of those seconds are the panel that says "Ready: try it").
- **The third render,** with the second take (174.9 s, 1920x1080, 22,436,490 bytes, sha256
  `112ae384f78208ade19b6ef7445266e99a284ecec6af6f4fad3763b6555ead33`; not in the repository). New in it: the first
  shot's take (`film-2026-12-28-203254`) and the two pictures of it in the small window; the second phase's name,
  "Checking your wish", in the drawings as in that take's panel (the second render has the first take,
  `film-2026-12-28-185502`, and "Is it okay?" in both); and the setting `shared`, with a new sentence in the same
  voice ("Others can use her branch too, each in a machine of their own.") and the website's newer tree, with one
  person on her branch. It was looked at in a sheet of 44 frames, one every four seconds, and at two frames a
  second in its first twelve seconds, in the scene with the shared branch and in the tree after the update. The
  three pieces play as planned. After "Try it" and after "Keep it" the page is white for a moment, as in the first
  take: that is the take's own page loading, and nothing is cut out or painted over. The take has one picture (17
  ms) after "Try it" with the bar of our older page; it is not among the render's frames (the twelve frames round
  it were looked at). The page in the first shot lists one pupil's four tasks, two of them with the one deadline of
  24 December, and the window ends above the second one's date; in that run no pupil of the class handed in either
  of the two, so the list's known fault (`docs/DEMO.md`, "Mira's list has a fault") does not show there.
- **What was said in the third render.** The same recognition and script: 424 words in the script, 424 heard, and 7
  places differ. Three are spellings: "wish tree", and "verdax" and "verdacks" for virtax. Four are words that it
  did not write down right: "teach" for "teacher" and "nothing", as in the second render, and new here "own" for
  "owner" in "The owner sees both pages" and "2" for "twenty" in "seven of twenty harmless changes". All four voice
  files are the ones of the second render, and the files of "owner" and "twenty", written down alone by the same
  recognition, have every word. The new sentence was heard word for word. A person still has to hear them.
- **The pauses in the third render:** at least 0.45 s between each two sentences, except twice in the kill's take,
  0.34 s and 0.37 s, as before. **Its loudness:** -19.3 LUFS, true peak -1.0 dBFS.
- **What was said in the second render.** The same recognition and script: 422 words in the script, 422 heard,
  and 5 places differ. Three are spellings: "wish tree", and "verdax", "verdacks" and "vertax" for virtax. Two
  are words that it did not write down right: "teach" for "teacher" in the first sentence, and "nothing" in "A no
  leaves nothing behind". The first sentence's voice file alone, and the render's first 3.3 seconds alone, both
  have "teacher"; the voice file of "nothing" is the one of the draft. A person still has to hear both.
- **The pauses in the second render:** at least 0.45 s between each two sentences, except twice in the kill's
  take, 0.34 s and 0.37 s, as in the draft. **Its loudness:** -19.3 LUFS, true peak -1.0 dBFS.
- **What was said in the draft.** Parakeet (`parakeet-tdt-0.6b-v3`, on this PC) wrote down its sound, and
  `heard.py` compared it with the 428 words that the voice was asked to say. 427 were heard, and 5 places differ.
  Three are spellings: "Wish Tree", and "Verdax" and "Verdic" for virtax. Two are words that it did not write
  down right: "nothing" in "A no leaves nothing behind", and "twenty harmless changes", which it wrote as "2
  harmlanges". Both voice files, written down alone by the same recognition, have every word, so these are misses
  of the recognition in the whole cut. A person still has to hear both.
- **The pauses in the draft.** Between each two of its 47 sentences the silence in the cut's sound is at least
  0.45 s, except twice in the kill's take, where the sentences have fixed seconds: 0.34 s and 0.37 s. The tool's
  limit is 0.3 s.
- **The loudness of the draft:** -19.3 LUFS, true peak -1.0 dBFS.
- **Stills** of every scene were looked at, 134 in all: with the wish check on, of the three scenes that changed
  after the draft, 20 of the first shot and of the small window beside the tree with the first take, and 36 with
  the second take: the first shot, the wish scene, the scene with the shared branch, the tree after the update and
  the end card.
- **The length** with each setting, measured with the voice files: 174.9 s as set (both settings on), 166.9 s with
  `okay` off, 175.0 s with `shared` as "next". `film.py place` refuses a film above 178 s; no test holds these
  numbers, because the voice files are not in the repository.
- **Not checked:** how it sounds to a person (nobody listened), and the motion at full speed (frames were looked
  at, not the film).
