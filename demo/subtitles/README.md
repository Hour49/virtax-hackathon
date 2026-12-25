# The subtitles of the film

`subtitles.py` makes them from the words in [docs/DEMO.md](../../docs/DEMO.md), for both cuts: `film` (178 seconds) and `165`. It needs Python, and `burn` needs ffmpeg.
It has no words of its own. Subtitled is what stands in quotes under "Said", and nothing else: what the plan puts on the screen itself belongs to the picture.

```bash
demo/subtitles/subtitles.py make OUT --with red-check --pause switch=17,2.4   # film.srt, film-165.srt and forms.json in the new folder OUT
demo/subtitles/subtitles.py check film OUT/film.srt                        # again, after a change in the file or in the plan
demo/subtitles/subtitles.py burn film OUT/film.srt FILM.mp4 NEW.mp4        # into the picture. --from 62: FILM begins at second 62 of the cut
python3 demo/subtitles/test_subtitles.py
```

There is no SRT file in the repository yet: the times of the takes are not known. Whoever cuts the film makes it then.

## What is checked

| | Limit | Source |
|---|---|---|
| Speed | 17 characters a second | Netflix, [English (USA) Timed Text Style Guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/217350977): 20 for adults, 17 for children. We take the slower one, because many here read a second language |
| Lines | 2, of 42 characters | The same guide |
| Time of one | 5/6 of a second to 7 seconds | Netflix, [General Requirements](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617) |
| Between two | They never overlap. `make` leaves 0.1 s | Netflix, [Subtitle Timing Guidelines](https://partnerhelp.netflixstudios.com/hc/en-us/articles/360051554394): at least 2 frames |
| The whole | 178 seconds | The rules of the hackathon allow 180, and an upload can round a film up |
| Words | Those of the plan, each once and in their order | docs/DEMO.md |
| Times | Each subtitle inside of its shot, as the plan's table has it (without `kill`: as the plan's "Else" has it), and none in a measured pause. So a file is red when the plan changes after it was made | docs/DEMO.md |
| Numbers | Each number that is said, and those on the screen that `COMPARED` knows, is the one in the README. A number that is said and that nobody compares is red. One exception, below | README.md, and one stored run |

**Compared with a stored run, and not with the README:** how many of the twenty harmless changes the comparison stopped and asked a person about (at 1:43 and 2:34, and at 1:35 in the cut of 165 seconds), and the day that the film names with them. The film says them in the past tense, as the numbers of a test on 24 December, so they are counted in `evidence/faults/results/2026-12-24-162200.json` as [show.py](../../evidence/faults/show.py) counts its rows. The README follows the newest run: other numbers there leave the film true, and turn nothing red. Another count or another day in that file is red, and so is a file that is not there.

**Not compared with the README,** because it doesn't have them: "60 of 60", "0 of 60" and "20 of 20" on the drawings, which [draw.py](../drawings/draw.py) counts in the raw files; the line over the
tree; numbers of a run that stand in its own picture. N and M of `--lost` come from you, and `make` says so.

## Sentences with a condition

The plan lets some sentences be said only if something is true. A condition counts as not met until you name it with `--with`, and then the plan's other words are taken, or none.

| Name | Say it only if | Without it |
|---|---|---|
| `kill` | A stored run that passed killed the real `control` in its own switch, with a browser open | The film opens with its name and the planted mistake, and the words about a test program stand at the mistake's old place |
| `mark` | That run has a kill on each side of the mark, and says which release was live after each. Needs `kill` | "Killed before this mark, it goes back. After it, forward." is left out |
| `red-check` | `evidence/golden-1/results/red-without-the-change.txt` is in `next` (it is, since 25 December 2026) | "..., and a check." |
| `leaf` | In the take of 0:50 a leaf is asleep and wakes | "It can sleep while nobody uses it." is left out |
| `all-stored` | Everything that the film shows is in `next` | "The raw output is in the repository." |
| `run-stored` | The output of the run that we recorded is in `next` | "Its output is in the repository." is left out |

In the cut of 165 seconds the recorded run needs one of two: `--lost N M` (answered saves), or `--not-ended` if it lost none but did not get to its end.

**The two pauses** are measured in the take: `--pause page-back=AT,LONG` (0:05, only with `kill`) and `--pause switch=AT,LONG` (1:00). `AT` is the second of its shot in which the pause begins, `LONG`
how many seconds it lasts. **The film is cut by the plan's table, and a pause changes no shot.** The words before it and after it get the time that it leaves. If they don't fit, they are too fast and the check is red
(with hardly any time left, `make` writes no file at all):
then the take is cut differently, or the plan needs other words or times. Until somebody measured a pause, a line in square brackets stands in the file. `burn` refuses such a line, and also "N of M".

`make` writes the forms into `forms.json`. `check` and `burn` read it, so it has to stay beside the SRT files.

## In the picture

White on a dark box, about 46 px high at 1920x1080. Normally in the lowest 130 lines, which the drawings leave empty. Takes have a strip of their own at the bottom,
or will get one from `label.sh` (`STRIPS`: six shots of the film, two of the other cut, and the terminal in place of a real kill). There the box is above it, in lines 896 to 1016. In the wish's take the button "Send my wish" stands in those lines: the subtitle that begins before it is pressed stands right of it (`BESIDE`, the style `beside`). On a phone held sideways the letters are about 20 px high, on one held upright about 9 px. That is small.
