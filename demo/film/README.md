# The film

One person, one wish, one tree and one diagram, in two views of the same world. This folder is a
[HyperFrames](https://hyperframes.heygen.com/) project: HTML that is rendered to video frame by frame, so the same
second is the same picture in every render. Its plan, scene by scene with the file that each comes from, is in
[docs/DEMO.md](../../docs/DEMO.md), "The film in two views". What is in the takes that it shows is in the same
file, "What is in each take".

**State, 28 December 2026: the sixth cut, not rendered yet.** Its twelve scenes, its voice and its subtitles exist,
and it is 177.6 seconds long as set, with the phase "Is it okay?", because the wish check is in `next`
since #519. Every scene was looked at in stills, by the agent that made it and by the
orchestrator, and a second agent read its new words against their sources. Nobody has heard its voice, and no
program has compared the voice with the script: both follow the first render. **Its first shot is a stand-in.** The
take of Mira's wish in the widget, on virtax with the real AI, is planned for 30 December 2026; until then four
stills of the widget stand there, with another person and another wish, and the shot's line of origin says so.
Nothing here is online.

**Why a sixth cut.** The fifth showed four people, three wishes and a run's 168 machines, and the owner found it
hard to understand at a first glance. The sixth follows Mira, a teacher, and her one wish from the first second to
the last: she asks, the wish goes through its phases by name, it becomes a branch of her own, the app gets an
update, and her branch comes along. The tree and the diagram are the website's own two drawings, and the phases
have the names that the website, the README and the app use. The kill, the switch, "Against us" and one sentence
on the second app stayed. `docs/DEMO.md` says what left and where it is now.

**The fifth cut** is the last one that was rendered. Its file is not in the repository: 178.0 s, 1920x1080,
24,254,938 bytes, sha256 `362ba7f94ccec766fa6b0240990e7139cfa417cb7d5b9e818fde1202fedb19fa`. Its scenes are in this
folder's history (`git show ca121ef1:demo/film/README.md` has how it was made and checked).

## How it is put together

**The voice is the clock.** [film.json](film.json) holds the scenes in their order and every spoken sentence with its
subtitle. `tools/film.py` makes the voice, measures each sentence, and writes where everything is:

| File | What it is |
|---|---|
| `film.json` | The scenes, the sentences (`sub` is shown, `say` is spoken when the voice needs another spelling), the moments of a recording that a sentence has to meet (`at`), the phase that begins with a sentence (`phase`), the few sounds, and two settings (`with`): `okay`, for the phase "Is it okay?", and `shared`, which is "next" until others can use a branch. A sentence with `if` is in the film only when the setting says the same |
| `tools/film.py` | `speak` makes one WAV per sentence, also for those that a setting leaves out; `place` writes `assets/film.js`, `compositions/subs.html` and the marked part of `index.html`; `times` only prints. It refuses sentences that overlap or have less than 0.3 s between them (also from one scene to the next), a subtitle above 17 signs a second, and a film above 178 s |
| `tools/heard.py` | `TRANSCRIPT.json CUT.wav`: compares what a speech recognition wrote down from a finished cut with the words that the voice was asked to say, word by word, and measures the silence between each two sentences in the cut's sound |
| `tools/drawings.py` | `FOLDER`: copies the website's two drawings, `site/src/one-tree.js` and `one-diagram.js`, into `assets/` as plain scripts. It changes how they are loaded and nothing else: a drawing is changed in the website's file, never here |
| `tools/test_film.py` | 32 tests of the first two tools, with voices and a transcript made in the test; of `film.json` itself (the voice says the subtitle's words, the kill has its two approved sentences, the phases have their names and order, and no word that the film may not say); of the plan (its table has the film's scenes, sentences and lines of origin, word for word); and of the numbers: "Against us" is counted from the raw files, and what the update's shot says of Mira's wish is read from its run's file, as are the days on which the refusal was tested |
| `tools/test_drawings.py` | 6 tests of `drawings.py` |
| `index.html` | Colours and type in one place, then the scenes, the subtitles and the sound in their order (written by `place`) |
| `assets/world.css`, `assets/world.js` | What every scene shares: sky, ground line and earth, the one world with the app's window, the tree and the diagram, the list and the row of phases, and how a drawing follows the timeline |
| `assets/one-tree.js`, `assets/one-diagram.js` | The website's two drawings, as `drawings.py` wrote them. Each is a function of one number: the tree from the bare app (0) to the app after its update (7), the diagram through the phases of a wish or of an update |
| `compositions/*.html` | One file per scene, in the order of `film.json`: `app`, `twig`, `wish`, `own`, `update`, `switch`, `kill`, `mark`, `along`, `package`, `against`, `end`. Each begins with what it shows and where that comes from |
| `assets/pages/` | Pictures of pages that runs stored: Mira's page before and after the update (`run16/`), the People page of the second app (`evidence/team-app-wishes/pictures/busy-people-after.png`), and `kill-last.jpg`, the last frame that the film shows of the kill's take (its second 139.45), over which the ground rises in the next shot |
| `assets/fonts/`, `assets/sfx/` | Familjen Grotesk (the website's file, with the dots of i and j raised), Patrick Hand and JetBrains Mono, each with its licence (OFL 1.1); four sound effects with their credits, of which this cut uses two |

**Not in the repository,** and needed for a render: `assets/voice/` (48 WAVs, one for each sentence of `film.json`,
made by `film.py speak` with Kokoro's stock voice `af_heart` at speed 0.9, on this computer: nothing is sent
anywhere, and nobody's voice is cloned) and `assets/takes/`: `kill.mp4` and `update.mp4`, the takes that
`docs/DEMO.md` names, which were never in the repository, and `widget/`, the four stills that stand in for the
first shot. `film.json` and the scenes say for each take which seconds are shown.

## Where things come from

Every scene says in its lower left corner what it is: **recorded**, a **replay** with its run, or a **drawing**. The
first shot's line begins "a stand-in" until its take exists.

- **The tree and the diagram** are the website's drawings, so film and website show one picture. The film adds a
  few signs of its own to the diagram, each with its word: a wall round the wish's machine, "no internet", "no
  database", the door with "only what Mira may see", and a red line for a version that asks for another person's
  data. That line ends at the door and says "refused": it never reaches the database.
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
- **Three pictures are enlarged,** and each line of origin says so: the take of the switch by a third, from the
  moment its four windows fill it; the take of the kill 1.9 times for its first seconds, on its terminal; the page
  of the second app 1.56 times. Nothing is drawn on any of them.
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

On 28 December 2026, on a desktop PC (16 cores, Debian 13), for the sixth cut:

- `python3 demo/film/tools/test_film.py`: 32 tests passed. `python3 demo/film/tools/test_drawings.py`: 6 passed. The
  new test of the update's shot was seen to fail when the scene's line of origin or the run's file said something
  else.
- `check`: ok, no error, before the last change of three lines of origin and not run again since. Its warnings that
  stay: the line of origin and the name of the view are 24 px (22 px where a line of origin needs two lines), under
  the tool's floor of 28 px for a phone; some of the tree's and the diagram's labels stand for less time than
  their words need while the drawing moves on; and one frame near the end of the switch's take was not read in the
  tool's browser (the take has frames to its last second, 316.05: to be looked at in the first render).
- Stills of every scene were looked at, 45 at first and 23 more after the changes, among them the film with the
  setting `okay` on.
- **The length** with each setting, measured with the voice files: 177.6 s as set (`okay` on), 169.6 s with it
  off, 177.4 s with both settings on. No test holds these, because the voice files are not in the repository: `film.py place` refuses a
  film above 178 s.
- **Not checked:** a render, the motion at full speed, what a speech recognition writes down from the finished
  sound, the pauses in it, the loudness, and how it sounds to a person. `tools/heard.py` and the commands above do
  the second to the fourth once a render exists.
