# The film, drawn parts

The new film is planned in [STORYBOARD.md](STORYBOARD.md). This folder holds its drawn and animated scenes as a
[HyperFrames](https://hyperframes.heygen.com/) project: HTML that is rendered to video frame by frame, so the same
second is the same picture in every render. The cut of 25 December is still made by `demo/cut/`.

**State, 28 December 2026:** a storyboard and three moments, no cut. Nothing here is in the README or online yet.

| File | What it is |
|---|---|
| `STORYBOARD.md` | The plan: one picture, two views of the same second, and the shots with what is said |
| `index.html` | The film: colours and type in one place, and the scenes in their order |
| `assets/world.css`, `assets/world.js` | The picture that every scene shares: sky, ground line, earth, strips, windows, machines, wood and leaves |
| `compositions/hook.html` | 0:00 to 0:15: four windows, then the ground line goes up and their machines come out |
| `compositions/worlds.html` | One moment of the update: step 115 of run 16, with the five worlds of a comparison |
| `tools/worlds.py` | `STORY.json HOOK.html OUT.html`: writes `compositions/worlds.html` for one step of the ledger, and refuses if the step is not the five worlds of Mira's second try |
| `assets/pages/run16/` | Ten pictures of pages that run 16 stored |
| `assets/fonts/` | Familjen Grotesk, Patrick Hand and JetBrains Mono, each with its licence (OFL 1.1) |

## Where things come from

- **The pages** are the ones that the update run of 25 December 2026 kept for each person
  (`evidence/golden-2/results/golden-2-2026-12-25-072530-shown/`), opened from the file in a Chromium without a
  window at 520 by 700. Eight are made by `evidence/site/pictures.sh`, the two of `parent-1` by the same command
  for that one person. The people in that run are test programs.
- **The numbers in `worlds.html`** (168 machines, 86 made and 16 running at step 115, and which five worlds those
  are) are read from that run's ledger, through the `story.json` that the website's branch makes from it. They were
  written into the scene by `tools/worlds.py` on 28 December. The verdict under the five worlds ("looks different", and the
  owner was asked) is that run's. Which step differed in which world is not drawn: the run stored no such line for the old app twice.
- **Colours and type** are the website's (`site/src/tokens.json` in its branch). Colour says whose a thing is, shape
  says what it is: a rounded square is an app's machine, a cylinder a database, an outline alone a snapshot.
- **Everything below the ground line is a drawing,** and every scene says so in its lower left corner.

## Look at it

It needs Node. From this folder (we ran the same version, 0.10.79, through an installed copy of the tool):

```bash
npx --yes hyperframes@0.10.79 check                           # the rules of the format, and the layout
npx --yes hyperframes@0.10.79 snapshot --at 4.2,10.5,20 --out /tmp/stills
npx --yes hyperframes@0.10.79 preview                         # in a browser
```

The tool reports its use to its maker unless `HYPERFRAMES_NO_TELEMETRY=1` is set. The page loads GSAP from a CDN
when it is rendered.

Checked on 28 December 2026 on a desktop PC: `check` says ok with no error and one warning (a long file), and the
stills were looked at: eight across the opening, twelve through the rise of the ground, and one of the update.
