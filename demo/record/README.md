# The recording stage

Tools for recording the film of `docs/DEMO.md` ("Shots, 180 seconds"). Not part of the product and not of the public page.

**State, 24 December 2026:** rehearsed four times without virtax, from a scratch folder, before the files came here.
Two readers then found twelve mistakes in these copies (#237), and they are repaired. A thirteenth showed in the
first run of the tests: a program of the stage was started as the child of a shell, so the script held the wrong
process number for its windows, for `shut` and for the end of the script. The three test files ran on stand-ins
(9, 14 and 3 tests), and each of 22 repairs, taken out again, made a test red. **These copies have run once with
real browsers** (`rehearse.sh` at f40b9dac, 24 December 2026, with class apps in containers): it got to its end,
wrote the takes of the four people and of the kill and a picture of each layout, and left no container behind. The
search for a browser's own window (`xdotool search --onlyvisible --pid`) did not stop the script, and its output says
"windows with a name: 15"; one picture was looked at (the update: the stage, four windows, the strip with its clock and
the yellow note of a rehearsal). **Against it:** right after the script had ended with 0, the stage's screen `:97` was
still there, and so were 10 of its programs. They were gone when somebody looked later. `stage_down` sends the signal
and does not wait, nobody has measured how long they take, and `stage_up` refuses while the screen is there: a second
take right after the first can be refused. Once is once: no second run says that it does so every time.
`strip-live.sh` has run on stand-ins only. Nothing here has run beside virtax, and no second of the film is recorded
on this stage.

## What it is

A screen of 1920x1080 that nobody sees (Xvfb). Real browsers and a real terminal are placed on it at fixed places, a
pointer and a keyboard of that screen press and type (xdotool), and ffmpeg records the whole screen. One command is
one take, without a cut, and it can be made again from a commit.

- Each person is a browser with a profile of its own, so four people at one address have four sets of cookies.
- A page behind the windows (`frame/frame.html`) shows each person's sentence above the windows, and below them a
  strip with a clock. It reads two small files twice a second. The strip's line says when it was written, and a
  line that is older than five seconds turns red and loses its numbers: a file that is still there says nothing
  about whether anybody writes it.
- The owner's own desktop is never touched: the screen is an Xvfb of our own, and nothing goes on before that server
  itself has said that it is ready. The browsers and the terminal get neither the owner's Wayland and D-Bus
  addresses nor their shell history.
- The stage ends only what it started, by the process numbers it wrote down. Each of its programs also ends when the
  script ends, however that happens (`setpriv --pdeathsig`).
- Nothing is ever replaced. A take or a picture refuses a name that is there, has its name only when it is complete,
  and ends the script when it fails. Each run has a folder of its own for its takes, and beside each take a small
  file says the commit and the command.

| File | What it does |
|---|---|
| `lib.sh` | Source it: `stage_up`, `win`, `term`, `back`, `status`, `take`, `still`, `click`, `point`, `type_in`, `key`, `to_term`, `shut`, `stage_down`. Its head says what each one takes. Never source it in a live script |
| `frame/frame.html` | The page behind the windows |
| `rehearse.sh` | The four layouts of the film (four people, the kill, the update, one page), a picture and a short take of each, with apps that already run |
| `strip-live.sh` | The strip on virtax: the release and the gate by `psql` inside the database's machine, machines and points by `vx`, "answered N, found once N" from the file of the people who save and from the database. It only reads, and never asks our own program. **Never run on virtax** |
| `test_stage.py`, `test_rehearse.py`, `test_strip.py` | The three above on stand-ins: no screen, no browser, no virtax |

## What it needs

- `STAGE`: a folder outside the repository. Profiles, the files of the page behind the windows and the takes go there.
- Xvfb and xdotool in `$STAGE/tools/root`, or where `RECORD_TOOLS` points. Without installing anything:

      mkdir -p "$STAGE/tools/debs" "$STAGE/tools/root" && cd "$STAGE/tools/debs"
      apt download xvfb xdotool libxdo3
      for one in *.deb; do dpkg -x "$one" ../root; done

- A Chromium with a window (`CHROME`; by default the one that Playwright keeps in `~/.cache/ms-playwright`), `xterm`,
  `xwininfo`, `ffmpeg`, `setpriv`, `curl` and `jq`.
- Screen `:97` and port 18970 on 127.0.0.1 (`SCREEN`, which has to be a colon and a number, and `STAGE_PORT`).

**What it leaves:** a folder `run.*` in `STAGE` for each start, with the takes of that run and one browser profile
for each window. The profiles hold the cookies of the people who were signed in. Nothing removes these folders.

## A rehearsal without virtax

`rehearse.sh` takes four addresses of class apps that already run and let a test sign in at `/__dev/as/PERSON`, and
two pages:

    STAGE=/somewhere/outside rehearse.sh ELIA MIRA CAI TOMA OWNER_PAGE ONE_PAGE

In the four rehearsals the apps were the test worlds of first test 2 (`evidence/first-test-2/ft2.py serve`, one for
wish 1, one for wish 3, one for wish 11 of `evidence/fourth-wish`, one plain). They stand in for our router, so the
strip's yellow note says "REHEARSAL without virtax" in every picture. The pictures and takes are in the folder
`takes` of that run (`$STAGE/run.*/takes`), and the last line of the script names it. Before anything starts, each
of the six addresses has to answer.

What those rehearsals showed, and four mistakes that they found:

1. The browser counts its place and size in its own points, the screen in pixels. `win` divides by the scale.
2. A browser with tabs is never narrower than 500 points, so four of them with address bars don't fit. The four have
   none (`app`). One address bar is in the layout of the kill (`bar`).
3. Windows lie in the order in which they appear. `win` waits for each one before the next starts.
4. The keyboard goes to the browser that was opened or pressed last. `to_term` gives it to the terminal.

## The strip beside a live run

    TESTS=/the/commit/apps/control/tests demo/record/strip-live.sh WORK MARK FRAME

`WORK` and `MARK` are `work` and `RUN` of the live script, `FRAME` is the folder `frame` in the run folder of the
stage. It finds our VM by itself (`use_our_vm`). It ends when `WORK` or `FRAME` is gone, when `WORK/strip.stop` is
there, or when the program that started it is gone, and it writes nothing into `WORK`. Start it while there is one
database and no test world: it keeps the live database by its id, and shows `?` when it does not know or gets no
answer. **Not seen on virtax:** how long one round takes, and whether its one question a second gets in the way when
`control` starts and ends the other sessions of the live database. That is why it has to be read once more, and
tried alone on the VM, before it runs beside a run that counts.

## A take from the film of one tab

The scene from a sentence to a yes is not recorded on this stage. `evidence/golden-1/live.sh` films the one tab in which
the test program makes the wish (1920x1200, only the page, at its real times), and `label.sh` makes a take of that file:

```bash
demo/record/label.sh FILM.mp4 TAKE.mp4 REST
```

The take is 1920x1080: the upper 1920x1020 of the film, cut and not scaled, and under it a black strip of 60 lines with
one line of text: "A test program types and clicks." and then REST, which is the date of that run and which of the
stored runs it is, as the stored files say on that day. The strip covers nothing of the page. The first half of the line
is fixed in the script, so no take of such a run is made without it. It refuses a film of another size and a line of more
than 95 signs (a longer one can lose its beginning), draws a `%` as it is written, and replaces nothing. The tab's film
is full-range video, and the take is limited range. The line and where the take came from are written beside it.
`python3 demo/record/test_label.py` tests it with a fake ffmpeg. Real takes were made on 24 December 2026 and looked at:
from a film of the offline rehearsal, and from the film of the third run of golden path 1 on virtax (`docs/DEMO.md` says
how that one was cut before it came here). The second one is in the repository, with its film and the script that cut it
(`evidence/golden-1/cut.sh`). The first is not.

## Rules for a take

They are in `docs/DEMO.md`, "Rules for the recording". For the stage they mean:

- A take is kept only with the result file of its run, under the same name. A take without its file is a rehearsal.
- What stands in for virtax says so in the strip's yellow note for the whole take (`back "...&note=..."`).
- The strip and the clock are on the screen from the first frame of a take to the last, and the strip's line ends with
  the time at which it asked. With the yellow note of a rehearsal beside it, the end of a long line is cut off.
- No letter is under 24 px at 1080p: the texts of the page behind the windows, the terminal (18 points), and each
  person's browser at 150 %.
- No take is sped up. A cut is shown by the clock.
