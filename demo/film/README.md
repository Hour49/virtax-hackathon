# The film

The new film, planned in [STORYBOARD.md](STORYBOARD.md): one picture, two views of the same second. This folder is a
[HyperFrames](https://hyperframes.heygen.com/) project: HTML that is rendered to video frame by frame, so the same
second is the same picture in every render. Its plan, scene by scene with the file that each comes from, is in
[docs/DEMO.md](../../docs/DEMO.md), "The film in two views". The cut of 25 December is still made by `demo/cut/`, from
the rows below that part.

**State, 28 December 2026:** a fifth full cut of 178.0 seconds with voice, subtitles and a few sounds. It was
rendered on a desktop PC and looked at in sheets of frames, and a speech recognition on the same PC wrote down its
voice, which a script compared with the film's words (below). Nobody has heard it yet. Since the second cut it has
the shot of the second app (in `next` since #489) in place of the take of the page "Try to break it", whose scene
`breakit` is switched off in `film.json`. The third cut answers what the orchestrator asked for after the second:
no empty moment where the view changes, the second app's page close, the switch enlarged with its steps lit one
after the other, the kill's command large enough for a phone, and at least 0.3 s between two sentences. The
fourth, on that base: the name of the switch's lit step stands once, large, above the row; where the ground rises,
the line of origin comes when it stands; the other half of "Against us" is as large as the texts under its
numbers; and the second app's last sentence became three, which say what happened on virtax on 28 December: one
run failed by our mistake, then another wish passed. The shot's two pictures are still the ones from containers,
and its line of origin says so. Nothing here is online.

**The fifth cut is the fourth with nine corrections of words.** The orchestrator accepted the fourth as the final
cut on 28 December 2026 on two conditions: a second agent reads every word against its source, and the owner hears
it once. The reading found two things that were untrue and seven that were inexact, and the fifth cut has all
nine. Spoken: the end said "What we showed is in the repository", but the takes of the update and the kill are not
in it; it now says "The raw results are in the repository." Written: nine of the ten wishes were built, not ten;
the page that Mira's check caught did not open (it was not gone); the filmed update is another run than the replay
around it; the ten wishes ran in containers too; the memory is the middle of three runs; about 12 harmless
changes a person "is asked" (nobody was, in that test); the server sends each person to "the right" version; and
for 3 attack scenes we can't show by what they are stopped. Compared frame by frame with the fourth cut, the
picture differs only where those words stand, and in a few frames of the second app's shot by less than 1 in
1,000. The second reading of the changed lines and the owner's hearing are still open. Its file is not in the
repository: 178.0 s, 1920x1080, 24,254,938 bytes, sha256
`362ba7f94ccec766fa6b0240990e7139cfa417cb7d5b9e818fde1202fedb19fa`, rendered with the voice files and takes named
below.

## How it is put together

**The voice is the clock.** [film.json](film.json) holds the scenes in their order and every spoken sentence with its
subtitle. `tools/film.py` makes the voice, measures each sentence, and writes where everything is:

| File | What it is |
|---|---|
| `film.json` | The scenes, the sentences (`sub` is shown, `say` is spoken when the voice needs another spelling), the moments of a recording that a sentence has to meet (`at`), and the few sounds |
| `tools/film.py` | `speak` makes one WAV per sentence; `place` writes `assets/film.js`, `compositions/subs.html` and the marked part of `index.html`; `times` only prints. It refuses sentences that overlap or have less than 0.3 s between them (also from one scene to the next), a subtitle above 17 signs a second, and a film above 178 s |
| `tools/heard.py` | `TRANSCRIPT.json CUT.wav`: compares what a speech recognition wrote down from a finished cut with the words that the voice was asked to say, word by word, and measures the silence between each two sentences in the cut's sound |
| `tools/test_film.py` | 26 tests of these two tools, with voices and a transcript made in the test, of `film.json` itself (the voice says the subtitle's words, and the kill has its two approved sentences) and of the plan: its table has the film's scenes, sentences and lines of origin, word for word |
| `index.html` | Colours and type in one place, then the scenes, the subtitles and the sound in their order (written by `place`) |
| `assets/world.css`, `assets/world.js` | What every scene shares: sky, ground line, earth, strips, windows, machines, wood and leaves, the band of a run's machines |
| `compositions/*.html` | One file per scene, in the order of `film.json`: `hook`, `wish`, `keep`, `release`, `snapshot`, `worlds`, `ends`, `switch`, `hostile`, `kill`, `mark`, `platform`, `against`, `end`. Each begins with what it shows and where that comes from |
| `tools/worlds.py` | `STORY.json HOOK.html OUT.html`: writes `compositions/worlds.html` and `assets/run16.js` from the ledger of the update run, and refuses if step 115 is not the five worlds of Mira's second try |
| `assets/pages/` | Pictures of pages that runs stored: ten of the update run, two of the wish run, the page "Page unavailable", two of the second app (`evidence/team-app-wishes/pictures/`), and `kill-last.jpg`, the last frame that the film shows of the kill's take (its second 139.45), over which the ground rises in the next shot |
| `assets/fonts/`, `assets/sfx/` | Familjen Grotesk (the website's file, with the dots of i and j raised), Patrick Hand and JetBrains Mono, each with its licence (OFL 1.1); four sound effects with their credits |

**Not in the repository,** and needed for a render: `assets/voice/` (47 WAVs, made by `film.py speak` with Kokoro's
stock voice `af_heart` at speed 0.95, on this computer: nothing is sent anywhere, and nobody's voice is cloned) and
`assets/takes/` (the four recordings: `wish.mp4` is `evidence/golden-1/results/golden-1-2026-12-24-185024-take.mp4`;
`kill.mp4`, `update.mp4` and `break-it.mp4` are the takes that `docs/DEMO.md` names, which were never in the
repository). `film.json` says for each take which seconds are shown.

## Where things come from

Every scene says in its lower left corner what it is: **recorded**, a **replay** with its run, or a **drawing**.

- **The pages** in the opening, the five worlds and the ends are the ones that the update run of 25 December 2026 kept
  for each person (`evidence/golden-2/results/golden-2-2026-12-25-072530-shown/`), opened from the file in a Chromium
  without a window at 520 by 700. The two pages of the wish are that run's own pictures
  (`evidence/golden-1/results/golden-1-2026-12-25-065015/shots/`). All people in these runs are test programs.
- **The numbers of the update** (168 machines, 162 removed again, 86 made and 16 running at step 115, the five steps
  of the copy, how each wish ended) are read from that run's ledger and output, through the `story.json` that the
  website's branch makes from the ledger. `tools/worlds.py` wrote them into `assets/run16.js` on 28 December.
- **The wish below the ground line** is the ledger of the fourth run of golden path 1
  (`golden-1-2026-12-25-065015/live.ledger`): 20 machines for the wish, 18 removed again, one point forked twice for
  the parent. The take above it is the third run's, and both scenes say which run they show.
- **The ten steps of the switch** are the ones that the code had at the commit of the filmed update (e158c5e6). That
  run stored no time for a step, and the row says so. The steps are lit in their order so that "switch" is lit when
  the take's own strip changes from release 1 to release 2, which is 4.9 s into the shot (measured in the take's
  frames). The first two cuts lit the row 1.7 s too early.
- **Three pictures are enlarged,** and each line of origin says so: the take of the switch by a third, from the
  moment its four windows fill it; the take of the kill 1.9 times for its first seconds, on its terminal; the two
  pages of the second app 2.3 times, on one person of the list. Nothing is drawn on any of them.
- **Whose machine turns hostile,** how many saves wait at the door and when, and the earth that flies up are drawings.
- **Colours, type and the tree's shapes** are shared with the website (`site/src/tokens.json` and `tree.ts` in its
  branch). Colour says whose a thing is, shape says what it is: a rounded square is an app's machine, a cylinder a
  database, an outline alone a snapshot. Red is only "did not pass".

## Make it

It needs Node, ffmpeg and, for the voice, Python with `kokoro-onnx` and `soundfile`. From this folder (we ran the
same version through an installed copy of the tool: 0.10.79 for the first two cuts, 0.10.80 from the third on):

```bash
python3 tools/film.py speak                                   # the voice, once, and again for a changed sentence
python3 tools/film.py place                                   # times, subtitles, index.html
npx --yes hyperframes@0.10.80 check                           # the rules of the format, and the layout
npx --yes hyperframes@0.10.80 snapshot --at 4,9,40,70 --out /tmp/stills
npx --yes hyperframes@0.10.80 render -o film.mp4
python3 tools/test_film.py                                    # no voice, no render

ffmpeg -i film.mp4 -vn -ac 1 -ar 16000 /tmp/heard/film.wav    # what was said in the finished cut:
npx --yes hyperframes@0.10.80 transcribe /tmp/heard/film.wav --engine parakeet --dir /tmp/heard --json
python3 tools/heard.py /tmp/heard/transcript.json /tmp/heard/film.wav
```

The tool reports its use to its maker unless `HYPERFRAMES_NO_TELEMETRY=1` is set. The page loads GSAP from a CDN
when it is rendered.

## What was checked, and what was not

On 28 December 2026, on a desktop PC (16 cores, Debian 13), for the fifth cut:

- `python3 demo/film/tools/test_film.py`: 26 tests passed. Three of them compare the plan in `docs/DEMO.md` with the
  film, two count the film's numbers from the raw files, two hold the pause between sentences, and three are about
  `heard.py`.
- `check`: ok, no error. Its warnings that stay: the line of origin and the name of the view are 24 px, under the
  tool's floor of 28 px for a phone, and so are the labels of the switch's steps; the name of the lit step stands
  above the row for less time than its words need (ten in under five seconds: they show an order, and are not
  there to be read one by one); the line of origin of the two kills' mark, 20 words, stands 4.1 s, because it comes
  when the ground stands; one label of the opening's drawing has too little contrast. Gone since the third cut: the
  small line under the three numbers, and the 3.3 s in which nothing moved beside the second app's two windows.
- A render of the whole film, and sheets of its frames every 2.5 seconds, were looked at by the agent that made it.
- **What was said.** Parakeet (`parakeet-tdt-0.6b-v3`, on this PC) wrote down the cut's sound, and `heard.py`
  compared it with the 396 words that the voice was asked to say. 396 words were heard, and 11 places differ. Ten
  are spellings or the same sound: "Wish Tree", "get" for "git", "hours" for "ours", "Verdax" and twice "Vertex"
  for virtax, "Aliy's" for Élia's, "Miras" for Mira's, "20" for "twenty", "2" for "too". The eleventh: the last
  word of "and we wanted nine" was not written down, as in the third and fourth cut. That sentence's voice file, written down
  alone by the same recognition, has the word, so it is a miss of the recognition in the whole cut. "git" was
  written down right from the third cut, which has the same voice file there. A person still has to hear both.
  The new end line was written down word for word. It is 2.19 s long, 0.2 s more than the old one; the end card
  is as long as before, so the last word now ends 1.1 s before the film does.
- **What that check changed.** The first render of the third cut had "the A.I.'s code" and "The A.I.'s first answer":
  the voice spelled the letters out, and the recognition wrote "A, I, S". Both sentences are now made from "AI's",
  which it writes down as "AI's". "virtax" was heard as "Verdax"; with a capital letter the voice says a harder t
  ("Vertax"), so the sentences with the name are made from "Virtax". The subtitles did not change.
- **The pauses.** Between each two of the film's 46 sentences, the silence in the cut's sound is at least 0.45 s,
  except twice in the opening, where a sound effect plays between two sentences and 0.21 s are silent.
- **Not checked:** how it sounds to a person (the loudness was measured, -19.1 LUFS; nobody listened), and the
  motion at full speed (frames were looked at, not the film).
