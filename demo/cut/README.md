# The cut: one list, one film

```bash
demo/cut/cut.py demo/cut/film.txt OUT --takes FOLDER [--subtitles SRT]
```

`cut.py` puts the film of [docs/DEMO.md](../../docs/DEMO.md) together from a list: takes, pictures, lines on the screen,
and a grey card for whatever is not made yet. It needs `ffmpeg` and `ffprobe`, and nothing else. It makes no sound: the
voice is recorded later and laid under the film.

`film.txt` is the list, in the film's order. Each row has its seconds, its name, and one source:

```
shot 2:02 2:23 try-to-break-it
take takes/run.zmDTYG/takes/try-to-break-it.mp4
line 0 21 strip 15 of the 31 scenes ran on virtax, 16 without it. A script moves the pointer.
line 17 21 box 667 606 564 This scene ran without virtax,|on a fake.
```

A `take` is a film, a `picture` stands still, and `missing` is a grey card with its words. A `line` is on the screen
for its seconds of the row, white in a black strip over the lowest 60 lines or in a dark box at a place. Films are not
in the repository, so a file that begins with `takes/` is looked for in the folder given with `--takes`.

In the new folder OUT: `rough.mp4` (1920x1080, 30 pictures a second), one part and one still for each row
(`parts/`, `stills/`), and `cut.txt`, which names every file that went in with the start of its sha256. With
`--subtitles`, `with-subtitles.mp4` too, burnt in by [`demo/subtitles/subtitles.py`](../subtitles/subtitles.py).

**What it refuses, before it makes anything:** rows that do not follow each other from 0:00 without a gap, a row with
no source or with two, a line that leaves its row or is too long for its place (95 signs in the strip, 16 px a sign in
a box: ffmpeg would cut both its ends off without a word), and a film of more than 178 seconds (the entry may have three
minutes, and an upload can round a film up). A folder that is there is never written into.

**What it does not refuse:** a file that is not there. That row gets a grey card with the file's name, and `cut.txt`
says MISSING, so the cut can be looked at while takes are still to be made. If the subtitles are refused, the cut and
`cut.txt` are there all the same, and the command ends with 2. A take that is shorter than its row keeps
its last picture, and `cut.txt` says for how long. So a cut is finished only when `cut.txt` has no grey card and no
held picture that nobody wanted.

`python3 demo/cut/test_cut.py` tests the list's rules and what ffmpeg is asked for, with stand-ins for ffmpeg and
ffprobe. It says nothing about what a picture looks like.
