# The recording stage

Tools for recording the film of `docs/DEMO.md` ("Shots, 180 seconds"). Not part of the product and not of the public page.

**State, 24 December 2026:** rehearsed four times without virtax, from a scratch folder, before the files came here.
The copies in this folder have other paths since then and **have not run yet** (`bash -n` only).
`strip-live.sh` is a draft that never ran. Nothing here has run beside virtax, and no second of the film is recorded.

## What it is

A screen of 1920x1080 that nobody sees (Xvfb). Real browsers and a real terminal are placed on it at fixed places, a
pointer and a keyboard of that screen press and type (xdotool), and ffmpeg records the whole screen. One command is
one take, without a cut, and it can be made again from a commit.

- Each person is a browser with a profile of its own, so four people at one address have four sets of cookies.
- A page behind the windows (`frame/frame.html`) shows each person's sentence above the windows, and below them a
  strip with a clock. It reads two small files twice a second. After two seconds without an answer the strip turns
  red and says so.
- The owner's own desktop is never touched. The stage ends only what it started, by the process numbers it wrote down.

| File | What it does |
|---|---|
| `lib.sh` | Source it: `stage_up`, `win`, `term`, `back`, `status`, `take`, `still`, `click`, `point`, `type_in`, `key`, `to_term`, `shut`, `stage_down`. Its head says what each one takes |
| `frame/frame.html` | The page behind the windows |
| `rehearse.sh` | The four layouts of the film (four people, the kill, the update, one page), a picture and a short take of each, with apps that already run |
| `strip-live.sh` | The strip on virtax: the release and the gate by `psql` inside the database's machine, machines and points by `vx`, "answered N, found once N" from the file of the people who save and from the database. It never asks our own program. **Draft, never run** |

## What it needs

- `STAGE`: a folder outside the repository. Profiles, the files of the page behind the windows and the takes go there.
- Xvfb and xdotool in `$STAGE/tools/root`, or where `RECORD_TOOLS` points. Without installing anything:

      mkdir -p "$STAGE/tools/debs" "$STAGE/tools/root" && cd "$STAGE/tools/debs"
      apt download xvfb xdotool libxdo3
      for one in *.deb; do dpkg -x "$one" ../root; done

- A Chromium with a window (`CHROME`; by default the one that Playwright keeps in `~/.cache/ms-playwright`), `xterm`,
  `xwininfo`, `xdpyinfo` and `ffmpeg`.
- Screen `:97` and port 18970 on 127.0.0.1 (`SCREEN`, `PORT`).

## A rehearsal without virtax

`rehearse.sh` takes four addresses of class apps that already run and let a test sign in at `/__dev/as/PERSON`, and
two pages:

    STAGE=/somewhere/outside rehearse.sh ELIA MIRA CAI TOMA OWNER_PAGE ONE_PAGE

In the four rehearsals the apps were the test worlds of first test 2 (`evidence/first-test-2/ft2.py serve`, one for
wish 1, one for wish 3, one for wish 11 of `evidence/fourth-wish`, one plain). They stand in for our router, so the
strip's yellow note says "REHEARSAL without virtax" in every picture. The pictures and takes are in `$STAGE/takes`.

What those rehearsals showed, and four mistakes that they found:

1. The browser counts its place and size in its own points, the screen in pixels. `win` divides by the scale.
2. A browser with tabs is never narrower than 500 points, so four of them with address bars don't fit. The four have
   none (`app`). One address bar is in the layout of the kill (`bar`).
3. Windows lie in the order in which they appear. `win` waits for each one before the next starts.
4. The keyboard goes to the browser that was opened or pressed last. `to_term` gives it to the terminal.

## Rules for a take

They are in `docs/DEMO.md`, "Rules for the recording". For the stage they mean:

- A take is kept only with the result file of its run, under the same name. A take without its file is a rehearsal.
- What stands in for virtax says so in the strip's yellow note for the whole take (`back "...&note=..."`).
- The strip and the clock are on the screen from the first frame of a take to the last, and the strip's line ends with
  the time at which it asked.
- No take is sped up. A cut is shown by the clock.
