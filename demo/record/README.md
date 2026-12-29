# The recording stage

Tools for recording the film of `docs/DEMO.md` ("What is in each take" and "Rules for the recording"). Not part of the product and not of the public page.

Comments in `break-it-take.sh` ("row 2:02") and `switch-take.sh` ("row 0:00") name rows of the plan of the cut of
25 December 2026, which are no longer in `docs/DEMO.md`: they are in its history (`git show 728c455e:docs/DEMO.md`), and
the scripts stay byte for byte, because the `.txt` beside each take records its script's sha256.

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
still there, and so were 10 of its programs. They were gone when somebody looked later. `stage_down` sent the signal
and did not wait then, and `stage_up` refuses while the screen is there. Once is once: no second run says that the
whole rehearsal does so every time.
**Since then (24 December 2026):** `stage_down` and `shut` wait for their programs, with a limit, and a take can end at
a sign and be read after it was cut off (below). Tried with the real Xvfb, one real browser (the page behind the
windows) and the real ffmpeg, no app and no virtax, beside a live run that kept the computer busy. The first try found
two mistakes that the stand-ins could not: the pieces of a take stayed in ffmpeg's memory, so a take killed after 7 s
had 28 bytes on the disk, and a sign that was there before its take gave a film of 0.6 s with the take's name. In the
second try, after both repairs: after `stage_down` the screen was gone and a second `stage_up` on the same screen came
up at once (so in the first try); a take with a sign ended half a second after its sign and was 6.1 s long where the
sign came after 6; a take whose ffmpeg was killed with `-9` after 7 s could be read for 4.25 s, and a plain mp4 killed
in the same way not at all; the early sign was refused. **Against it:** in that try a take of 3 s had 47 pictures
where 60 were asked, so on a busy computer pictures are missing. No program has refused its TERM on the real stage, so
the kill after the limit has run on stand-ins only, and no real take here was longer than 7 s.
`strip-live.sh` has run on stand-ins only. Nothing here has run beside virtax.
**25 December 2026:** one shot of the film is recorded on this stage, the page "Try to break it" (below). It needs no
virtax. The terminal with the stored switch run is recorded here too (below): it shows a file, and no run. No other second of
the film is recorded here.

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
- `shut` and `stage_down` return when their programs are gone, so the screen is free for the next `stage_up`. They
  signal only what bash still lists as a running program of this script: a number that somebody else has by then is
  left alone. What has not ended 10 seconds after its TERM (`STAGE_PATIENCE`, for all of them together) is killed,
  and a line says which. A browser that hangs can't hold the script, or its end.
- Nothing is ever replaced. A take or a picture refuses a name that is there, has its name only when it is complete,
  and ends the script when it fails (a take that was started with `&` ends only its own shell: wait for it by its
  number). The seconds of a take are a whole number. Each run has a folder of its own for its takes, and beside each take a small
  file says the commit, the command and the length.
- A take ends after its seconds, or at a sign: `take NAME SECONDS SIGN` ends as soon as the file SIGN is there, and
  SECONDS is then the most that it waits. Without its sign it fails, and what there is stays `NAME.part.mp4`. A sign
  that is there before the take begins is refused. No take gets its name if ffprobe can't read it, if it has no
  length, or, without a sign, if it is more than half a second shorter than asked. The length of a take with a sign
  is not compared with a clock: read it in the file beside the take.
- The film is written in pieces of two seconds, each handed to the system at once (a fragmented mp4). One that is cut
  off, by `kill -9` or a full memory, can be read up to its last whole piece, which a plain mp4 can't. It does not
  help against a power cut.

| File | What it does |
|---|---|
| `lib.sh` | Source it: `stage_up`, `win`, `term`, `back`, `status`, `take`, `still`, `click`, `point`, `type_in`, `key`, `to_term`, `shut`, `stage_down`. Its head says what each one takes. Never source it in a live script |
| `frame/frame.html` | The page behind the windows |
| `rehearse.sh` | The four layouts of the film (four people, the kill, the update, one page), a picture and a short take of each, with apps that already run |
| `strip-live.sh` | The strip on virtax: the release and the gate by `psql` inside the database's machine, machines and points by `vx`, "answered N, found once N" from the file of the people who save and from the database. It only reads, and never asks our own program. It stood in the two filmed runs of 25 December 2026, started by `update-take.sh` and `kill-take.sh` |
| `test_stage.py`, `test_rehearse.py`, `test_strip.py` | The three above on stand-ins: no screen, no browser, no virtax |
| `break-it-take.sh` | Films the page "Try to break it" as it is online, for the shot at 2:02: one browser with its address bar, a script that turns the wheel and presses one switch, each move at its own second of the film. It can't see the page, so every take is looked at |
| `test_break_it_take.py` | It on stand-ins: no screen, no browser, no network |
| `switch-lines` | Prints seven lines of the stored switch run that passed, as the file has them, without their times. It prints nothing for a run that failed a check |
| `switch-take.sh` | Films a terminal that runs `switch-lines`, under the limits of that run, for the film's 17 seconds about the kill. No browser, no virtax |
| `test_switch_lines.py`, `test_switch_take.py` | The two above: the first on the real stored file, the second on stand-ins for the stage |
| `pointer.sh` | Source it after `lib.sh`: what the takes with a pointer share (`update-take.sh`, `kill-take.sh`). It moves the pointer to a place that the page itself names and presses there, signs a person in, opens a page of the app by its menu, and waits for what a window shows. A wait that runs out, a run that has ended or a film that has stopped is a failed take, and the stage comes down |
| `kill-take.sh` | Films the second kill of `apps/control/tests/kill-switch-live.sh`, for the film's opening: Cai's browser on the left, a terminal on the right, the strip of `strip-live.sh` under both. It is started beside the run, and the two tell each other in a folder that both have (`TAKE_FACTS`) when the run holds the database, when `control` is dead and when it is back. Before the film a teacher writes Cai a message in the app. Enter after the typed `kill -9` comes only at the run's sign. Then the pointer reloads: the browser's own error page, and after the run has started `control` again the app, where the message has to be there once. The line at the top says all the time that our script holds the database, types the kill, moves the pointer and starts the server again. The film counts only if the run ends with "all checks passed" |
| `test_kill_take.py` | It and `pointer.sh` on stand-ins for the stage, the browsers, the terminal and the run: nothing about what a real browser shows, and nothing about virtax |

## What it needs

- `STAGE`: a folder outside the repository. Profiles, the files of the page behind the windows and the takes go there.
- Xvfb and xdotool in `$STAGE/tools/root`, or where `RECORD_TOOLS` points. Without installing anything:

      mkdir -p "$STAGE/tools/debs" "$STAGE/tools/root" && cd "$STAGE/tools/debs"
      apt download xvfb xdotool libxdo3
      for one in *.deb; do dpkg -x "$one" ../root; done

- A Chromium with a window (`CHROME`; by default the one that Playwright keeps in `~/.cache/ms-playwright`), `xterm`,
  `xwininfo`, `ffmpeg`, `ffprobe`, `setpriv`, `curl` and `jq`.
- Screen `:97` and port 18970 on 127.0.0.1 (`SCREEN`, which has to be a colon and a number, and `STAGE_PORT`).

Beside a live run, so that the stage stays out of its way:

- `STAGE_PROFILES`: a folder on another disk than the run's ledger. The browsers write to their profiles all the
  time. Each run gets a folder of its own there, under the name of its `run.*`, closed to others (mode 700), as the run's
  own folder is.
- `STAGE_RATE` and `STAGE_PRESET`: pictures a second of a take (20) and x264's preset (`ultrafast`). 15 to 20 and
  `ultrafast` take less from the run. Nobody has measured how much.
- `stage_down` and `shut` work only in the shell that called `stage_up`. In a pipe or in `( )` they end nothing, say
  so and fail: bash's list of the programs that a shell started is empty there.
- `STAGE_BROWSER_WORDS`: more words for every browser, split at spaces. With a debugging port among them, any program
  of this computer can drive that browser and read its cookies.

For a take that is only read: `STAGE_TERM_POINTS`, the size of a terminal's letters (18 points, never fewer), and
`STAGE_POINTER=0`, which keeps the pointer out of takes and pictures.

**What it leaves:** a folder `run.*` in `STAGE` for each start, with the takes of that run and one browser profile
for each window (in `STAGE_PROFILES`, if that is set). The profiles hold the cookies of the people who were signed in.
Nothing removes these folders.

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
answer. **On virtax** it stood in the two filmed runs of 25 December 2026: the update
(`evidence/golden-2/results/golden-2-2026-12-25-041815.txt`, "50 checks, 0 failed") and the kill
(`evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt`, "35 checks, 0 failed"). **Not measured:** how long
one round takes, and whether its one question a second gets in the way when `control` starts and ends the other
sessions of the live database. Two runs that passed with it don't show that it never does.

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

## The take of "Try to break it"

```bash
STAGE=/somewhere/outside demo/record/break-it-take.sh [ADDRESS]
```

One browser at 150 % shows the page that is online. Nothing is typed. The script turns the wheel 7 times, presses the
switch of the card "Use a pass after its page has ended", and turns the wheel 17 times more, to the red card "Flood it
from two hostile machines". Its head has the seven moments. Each move waits for its own second of the film, counted
from the film's begin, and not for the move before it. Without the page nothing starts. The take's `.txt` names the
script, its sha256, the address, and the sha256 of the page as curl got it right before the take.

The script can't see the page. The turns and the place of the switch were measured on the page of 25 December 2026
(31 scenes), with pictures of each step. On a page with other cards they are wrong, and only a look at the take shows it.

**What ran, 25 December 2026,** on a desktop PC with 16 cores that other jobs kept busy, real Xvfb, browser and ffmpeg,
the page at https://wishtree.bogdantruta.com/break-it (sha256 `25fb7b76cde62494`, with 31, 26, 2 and 3 at its top):

- **One take with this script** at 853c59bc (load 19 before it, 15 after): 23.05 s, 461 pictures where 461 fit at 20 a second. Measured
  with `ffmpeg -i TAKE -vf "select='gt(scene,0.003)',showinfo" -f null -`: the counts stand until 7.1 s, the page moves
  until 8.75 s, the switch changes at 10.6 s, the page moves from 12.8 to 17.0 s, and the red card stands from there to
  the end. The script asks for 7, 10.5 and a last turn at 16.75 s. Three pictures of it were looked at. One take is one
  take: nothing here says how far the moments move on another day.
- **Before it, one take with pauses between the moves** (a script that is not here, load 32 to 39): 29.6 s, 584
  pictures where 592 fit. The 7 turns took about 1.8 s and the 17 turns 4.45 s where 1.05 and 2.55 were planned, so every
  later move was late by that much. That is why each move has its own moment now.
- The films are not in the repository. The second take is the one that the cut of 25 December 2026 showed at 2:02. The film in two views does not show it (`docs/DEMO.md`, "What left the film").

`python3 demo/record/test_break_it_take.py` ran 150 times in a row without a failure, and each of nine rules, taken
out of the script, made a test red: the script ends the moves when it ends; the moves end by themselves when the
script is killed before the film; they begin only when the film's file is there; without the page nothing starts; the
press and each turn have their own moments; the notes name the script and the page; only the script's own shell takes
the stage down; and a second ctrl+c does not end the clean-up in its middle (found in review). The one about the script's own
shell was found by the tests: a shell that bash has just forked still has the script's
traps for a moment, and one that was ended in that moment took the stage down a second time.

## The terminal with the switch run

```bash
STAGE=/somewhere/outside demo/record/switch-take.sh
```

The film's 17 seconds about the kill show the one stored run of `copy-switch-live.sh switch` that passed
(`evidence/copy-switch/results/live-switch-2026-12-24-231213.txt`). Nothing runs again for them. A terminal shows the
command `demo/record/switch-lines FILE` and the seven lines that it prints, each at its second of the film. Above the
terminal stands the plan's line about that run, in two halves: that it is one run, who was killed, and what nobody
learned about 9 saves. The strip says that the lines come from a stored file at the film's pace, without their times.

This take has no clock and no pointer, and its letters are 24 points. The script sets all three itself, and no word
from outside changes them. The lines come at our pace, so a running clock beside them would let a viewer read how long
the server took to be ready again, and nobody measured that. `MOMENTS` (seven seconds, one for each line) and
`SECONDS_OF_IT` (the take's length) are for the day the voice is recorded. Before the stage comes up the script refuses
moments that are not one for each line, that are no numbers, or that would come after the take's end.

`switch-lines` prints a line only as the file has it. It leaves the time out, with blanks where a time stood in front,
and refuses a file in which one of the seven lines is missing or there twice, or whose last count is not "0 failed".

**What ran, 25 December 2026,** on a desktop PC with 16 cores (load 20 before, 28 after), real Xvfb, xterm and ffmpeg:
one take at 3023e104, 18.65 s, 371 pictures where 373 fit. ffmpeg's scene filter saw the picture change 0.2 s after
the film's begin (the command) and at 6.0, 9.3, 10.3, 11.2, 12.6 and 13.8 s, where the script asks for lines at 5.7,
9, 10, 10.9, 12.3 and 13.5: each about 0.3 s late. The last line, at 15 s, changes too little for that filter. One
picture, at second 16, was looked at and measured: all seven lines, the command and both halves of the line above, no
clock and no pointer. The command, the longest line, is 1,774 px wide (1,335 at 18 points), the rows are 39 px apart,
and the terminal ends at line 866, above the subtitles' line 896.

Two takes before it, at d375f9ca and 0fab2536, **are not for the film:** both show the stage's clock, and their letters
are 18 points. The films are not in the repository.

`python3 demo/record/test_switch_lines.py` (6 tests) and `python3 demo/record/test_switch_take.py` (6 tests) ran green.

## Rules for a take

They are in `docs/DEMO.md`, "Rules for the recording". For the stage they mean:

- A take is kept only with the result file of its run, under the same name. A take without its file is a rehearsal.
- What stands in for virtax says so in the strip's yellow note for the whole take (`back "...&note=..."`).
- The strip and the clock are on the screen from the first frame of a take to the last, and the strip's line ends with
  the time at which it asked. With the yellow note of a rehearsal beside it, the end of a long line is cut off.
  One take has no clock: the terminal with the switch run (`back "...&clock=no"`). It plays a stored file at the film's
  pace, so a clock in it would show no time of the run.
- No letter is under 24 px at 1080p: the texts of the page behind the windows, the terminal (18 points, and `stage_up`
  refuses fewer), and each person's browser at 150 %.
- No take is sped up. A cut is shown by the clock.
