# The film

The new film, planned in [STORYBOARD.md](STORYBOARD.md): one picture, two views of the same second. This folder is a
[HyperFrames](https://hyperframes.heygen.com/) project: HTML that is rendered to video frame by frame, so the same
second is the same picture in every render. Its plan, scene by scene with the file that each comes from, is in
[docs/DEMO.md](../../docs/DEMO.md), "The film in two views". The cut of 25 December is still made by `demo/cut/`, from
the rows below that part.

**State, 28 December 2026:** a second full cut of 177.7 seconds with voice, subtitles and a few sounds. It was
rendered on a desktop PC and looked at in sheets of frames; nobody has heard it yet, and the orchestrator has not
seen it. The second cut has the shot of the second app (in `next` since #489) in place of the take of the page "Try to break it", whose scene `breakit` is switched off in `film.json`. Nothing here is in the README or online.

## How it is put together

**The voice is the clock.** [film.json](film.json) holds the scenes in their order and every spoken sentence with its
subtitle. `tools/film.py` makes the voice, measures each sentence, and writes where everything is:

| File | What it is |
|---|---|
| `film.json` | The scenes, the sentences (`sub` is shown, `say` is spoken when the voice needs another spelling), the moments of a recording that a sentence has to meet (`at`), and the few sounds |
| `tools/film.py` | `speak` makes one WAV per sentence; `place` writes `assets/film.js`, `compositions/subs.html` and the marked part of `index.html`; `times` only prints. It refuses sentences that overlap, a subtitle above 17 signs a second, and a film above 178 s |
| `tools/test_film.py` | 21 tests of that tool, with voices made in the test, of `film.json` itself (the voice says the subtitle's words, and the kill has its two approved sentences) and of the plan: its table has the film's scenes, sentences and lines of origin, word for word |
| `index.html` | Colours and type in one place, then the scenes, the subtitles and the sound in their order (written by `place`) |
| `assets/world.css`, `assets/world.js` | What every scene shares: sky, ground line, earth, strips, windows, machines, wood and leaves, the band of a run's machines |
| `compositions/*.html` | One file per scene, in the order of `film.json`: `hook`, `wish`, `keep`, `release`, `snapshot`, `worlds`, `ends`, `switch`, `hostile`, `kill`, `mark`, `platform`, `against`, `end`. Each begins with what it shows and where that comes from |
| `tools/worlds.py` | `STORY.json HOOK.html OUT.html`: writes `compositions/worlds.html` and `assets/run16.js` from the ledger of the update run, and refuses if step 115 is not the five worlds of Mira's second try |
| `assets/pages/` | Pictures of pages that runs stored: ten of the update run, two of the wish run, the page "Page unavailable", and two of the second app (`evidence/team-app-wishes/pictures/`) |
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
  run stored no time for each step, so the row stands still.
- **Whose machine turns hostile,** how many saves wait at the door and when, and the earth that flies up are drawings.
- **Colours, type and the tree's shapes** are shared with the website (`site/src/tokens.json` and `tree.ts` in its
  branch). Colour says whose a thing is, shape says what it is: a rounded square is an app's machine, a cylinder a
  database, an outline alone a snapshot. Red is only "did not pass".

## Make it

It needs Node, ffmpeg and, for the voice, Python with `kokoro-onnx` and `soundfile`. From this folder (we ran the
same version, 0.10.79, through an installed copy of the tool):

```bash
python3 tools/film.py speak                                   # the voice, once, and again for a changed sentence
python3 tools/film.py place                                   # times, subtitles, index.html
npx --yes hyperframes@0.10.79 check                           # the rules of the format, and the layout
npx --yes hyperframes@0.10.79 snapshot --at 4,9,40,70 --out /tmp/stills
npx --yes hyperframes@0.10.79 render -o film.mp4
python3 tools/test_film.py                                    # no voice, no render
```

The tool reports its use to its maker unless `HYPERFRAMES_NO_TELEMETRY=1` is set. The page loads GSAP from a CDN
when it is rendered.

## What was checked, and what was not

On 28 December 2026, on a desktop PC (16 cores, Debian 13):

- `python3 demo/film/tools/test_film.py`: 21 tests passed. Three of them compare the plan in `docs/DEMO.md` with the film, and two count the film's numbers from the raw files.
- `check`: ok, no error. Its warnings that stay: the line of origin and the name of the view are 24 px, under the
  tool's floor of 28 px for a phone; the small line under the three numbers stands for less time than its 41 words
  need; one label is pale for a moment while it fades in.
- A render of the whole film, and sheets of its frames every 2.5 seconds, were looked at by the agent that made it.
- **Not checked:** how it sounds (the loudness was measured, nobody listened), the motion at full speed (frames were
  looked at, not the film).
