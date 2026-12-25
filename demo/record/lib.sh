# shellcheck shell=bash
# The recording stage: a screen of 1920x1080 that nobody sees, windows at fixed places on it, and a recorder.
# Source it. Nothing here touches the owner's own screen: the display is an Xvfb of our own.
#
#   stage_up            the screen, the page behind the windows (sentences above, strip and clock below)
#   win NAME X Y W H URL [app|bar] [SCALE]    a browser of its own (own cookies) at that place
#   term NAME X Y COLS ROWS COMMAND...        a terminal
#   back "layout=...&..."                     what the page behind the windows shows
#   take NAME SECONDS [SIGN]   records the whole screen into takes/NAME.mp4, one take, no cut. Beside it NAME.txt: commit,
#                       command and length. With SIGN, a file, it ends as soon as that file is there, and SECONDS is the
#                       most that it waits: a take that ends without its sign fails. STAGE_TAKE is the take's path
#   still NAME          one picture of the screen, takes/NAME.png
#                       Both end the script if they fail, and refuse a name that is there: nothing is ever replaced.
#                       A take that was started with & ends only its own shell: wait for it by its number, and look
#                       at how it ended
#   click X Y, type_in "TEXT", key NAME       the pointer and the keyboard of that screen. A click gives a browser the keyboard
#   to_term             gives the keyboard to the terminal
#   shut NAME           ends that window or terminal
#   stage_down          ends what stage_up, win and term started, and nothing else. It and shut work only in the shell
#                       that called stage_up: in a pipe or in ( ) they end nothing, say so and fail
#                       Both return when the programs are gone. One that has not ended STAGE_PATIENCE seconds (10)
#                       after its TERM is killed, and a line says so
#
# STAGE is a folder outside the repository. Everything that the stage writes goes there, into a folder of this run
# (run.*/): the profile of each browser, the files of the page behind the windows, and the takes (run.*/takes/).
# Nothing removes these folders, and the profiles have the cookies of the people. Xvfb and xdotool are looked for
# in STAGE/tools/root, or in RECORD_TOOLS (see README.md).
#
# Beside a live run, set what keeps the stage out of its way:
#   STAGE_PROFILES      a folder on another disk than the run's. The profiles go there, into a folder with this run's name
#   STAGE_RATE          pictures a second of a take (20), and STAGE_PRESET, x264's preset (ultrafast)
#   STAGE_BROWSER_WORDS more words for every browser, split at spaces. A debugging port among them lets any program
#                       of this computer drive that browser
#
# For a take that is only read:
#   STAGE_TERM_POINTS   the size of a terminal's letters in points (18, which are 24 px, and never less)
#   STAGE_POINTER       0: takes and pictures are without the pointer (1)
#
# Known limit: `back` hands its words to the page as a query, so a sentence with & or + or % in it is cut or changed.
#
# Every name that it sets begins with STAGE or stage_, or is one of the words above. Still, never source it in a
# live script: start the stage from a script of its own.
RECORD=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
STAGE=${STAGE:?a folder outside the repository, for profiles, takes and tools}
TOOLS=${RECORD_TOOLS:-$STAGE/tools/root}
XVFB=$TOOLS/usr/bin/Xvfb
XDO=$TOOLS/usr/bin/xdotool
CHROME=${CHROME:-$HOME/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome}
SCREEN=${SCREEN:-:97}
STAGE_PORT=${STAGE_PORT:-18970}
STAGE_RATE=${STAGE_RATE:-20}
STAGE_PRESET=${STAGE_PRESET:-ultrafast}
STAGE_PATIENCE=${STAGE_PATIENCE:-10}
STAGE_TERM_POINTS=${STAGE_TERM_POINTS:-18}
STAGE_POINTER=${STAGE_POINTER:-1}
STAGE_TAKE=''
# Never the run of another stage that the shell knows: stage_down would end that one if our start fails.
STAGE_RUN=''
export LD_LIBRARY_PATH=$TOOLS/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}

stage_die() { echo "record: $*" >&2; exit 1; }
remember() { echo "$1" >>"$STAGE_RUN/pids"; } # PID
# own COMMAND... &: a program of the stage. It ends when this script ends, also after `kill -9` of the script, and it
# knows nothing of the owner's desktop. Always with &: it takes the place of the shell that bash forks for it, so $!
# is the program itself. Without `exec` $! would be that shell: no window has its number, and a kill ends only it.
own() { exec setpriv --pdeathsig TERM env -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS "$@"; }

stage_up() {
    local xvfb served=''
    [ -x "$XVFB" ] && [ -x "$XDO" ] || stage_die "no Xvfb or xdotool in $TOOLS (see README: apt download, dpkg -x)"
    [ -x "$CHROME" ] || stage_die "no browser at $CHROME"
    # Only :NUMBER. With another spelling of a screen that somebody has (:95.0), the check below would not see it.
    [[ $SCREEN =~ ^:[0-9]+$ ]] || stage_die "SCREEN has to be a colon and a number, like :97, not $SCREEN"
    [[ $STAGE_RATE =~ ^[1-9][0-9]?$ ]] || stage_die "STAGE_RATE has to be a whole number of pictures a second, not $STAGE_RATE"
    [[ $STAGE_PATIENCE =~ ^[0-9]+$ ]] || stage_die "STAGE_PATIENCE has to be a whole number of seconds, not $STAGE_PATIENCE"
    # 18 points are 24 px at the 96 dpi of the screen, and no letter of a take is smaller.
    [[ $STAGE_TERM_POINTS =~ ^[1-9][0-9]$ ]] && [ "$STAGE_TERM_POINTS" -ge 18 ] || stage_die "STAGE_TERM_POINTS has to be a whole number of points from 18 to 99, not $STAGE_TERM_POINTS"
    [[ $STAGE_POINTER =~ ^[01]$ ]] || stage_die "STAGE_POINTER has to be 0 or 1, not $STAGE_POINTER"
    [ ! -e "/tmp/.X11-unix/X${SCREEN#:}" ] || stage_die "screen $SCREEN is taken. Another rehearsal? Set SCREEN"
    mkdir -p "$STAGE"
    STAGE_RUN=$(mktemp -d -p "$STAGE" run.XXXXXX)
    export STAGE_RUN
    # Only this shell has the stage's programs in its list of children, so only it can end them.
    STAGE_SHELL=$BASHPID
    # Each run has its own takes: a run whose takes fail can't end with the files of the one before.
    mkdir "$STAGE_RUN/takes"
    # The page behind the windows is served from the run's own folder, beside the two files that it reads.
    mkdir "$STAGE_RUN/frame"
    cp "$RECORD/frame/frame.html" "$STAGE_RUN/frame/"
    # Our own server writes its number when it is ready. An answer at that screen alone could come from a server that
    # somebody else has there, so nothing goes on before ours has said so.
    own "$XVFB" "$SCREEN" -screen 0 1920x1080x24 -nolisten tcp -displayfd 3 3>"$STAGE_RUN/screen.txt" >"$STAGE_RUN/xvfb.txt" 2>&1 &
    xvfb=$!
    remember "$xvfb"
    for _ in $(seq 100); do
        [ ! -s "$STAGE_RUN/screen.txt" ] || break
        kill -0 "$xvfb" 2>/dev/null || break
        sleep 0.2
    done
    [ ":$(cat "$STAGE_RUN/screen.txt")" = "$SCREEN" ] || stage_die "our own screen did not start, so $SCREEN is not ours: $(tail -2 "$STAGE_RUN/xvfb.txt")"
    status "nobody has written a status yet"
    own python3 -m http.server "$STAGE_PORT" --bind 127.0.0.1 --directory "$STAGE_RUN/frame" >"$STAGE_RUN/server.txt" 2>&1 &
    remember $!
    # If the port is taken, somebody else's page would be behind the windows. Ours has the name of this run.
    echo "${STAGE_RUN##*/}" >"$STAGE_RUN/frame/run.txt"
    for _ in $(seq 50); do
        served=$(curl -fsS "http://127.0.0.1:$STAGE_PORT/run.txt" 2>/dev/null) && break
        sleep 0.2
    done
    [ "$served" = "${STAGE_RUN##*/}" ] || stage_die "port $STAGE_PORT does not serve this run's page. Is it taken? Set STAGE_PORT"
    win back 0 0 1920 1080 "http://127.0.0.1:$STAGE_PORT/frame.html" app 1
}

# A browser with a profile of its own, so each person has their own cookies, as four people at four computers.
win() { # NAME X Y W H URL [app|bar] [SCALE]
    local name=$1 x=$2 y=$3 w=$4 h=$5 url=$6 mode=${7:-app} scale=${8:-1.5} how pid profile
    if [ "$mode" = app ]; then how="--app=$url"; else how="$url"; fi
    # The browser counts its place and size in its own points, the screen in pixels: 480 pixels are 320 points at 150 %.
    read -r x y w h <<<"$(awk -v s="$scale" -v x="$x" -v y="$y" -v w="$w" -v h="$h" 'BEGIN { printf "%d %d %d %d", x/s + .5, y/s + .5, w/s + .5, h/s + .5 }')"
    # A browser writes to its profile all the time. Beside a live run that must not be the disk of the run's ledger.
    profile=${STAGE_PROFILES:+$STAGE_PROFILES/${STAGE_RUN##*/}}
    profile=${profile:-$STAGE_RUN}/profile-$name
    # The profiles have the cookies of the people. The run's own folder is closed to others (mktemp -d), and so is
    # the one that it gets in STAGE_PROFILES.
    if [ -n "${STAGE_PROFILES:-}" ] && [ ! -d "${profile%/*}" ]; then mkdir -p "$STAGE_PROFILES" && mkdir -m 700 "${profile%/*}"; fi
    mkdir -p "$profile"
    # shellcheck disable=SC2086
    DISPLAY=$SCREEN own "$CHROME" --user-data-dir="$profile" --no-first-run --no-default-browser-check --disable-sync \
        --password-store=basic --disable-features=Translate,MediaRouter --disable-gpu --ozone-platform=x11 --test-type --disable-infobars \
        --force-device-scale-factor="$scale" --window-position="$x,$y" --window-size="$w,$h" ${STAGE_BROWSER_WORDS:-} $how >"$STAGE_RUN/win-$name.txt" 2>&1 &
    pid=$!
    remember "$pid"
    echo "$pid" >"$STAGE_RUN/win-$name.pid"
    # Windows lie in the order in which they appear, so each one is waited for before the next one starts. Only a
    # window of this browser counts: another one that comes or goes meanwhile says nothing.
    for _ in $(seq 100); do has_window "$pid" && break; sleep 0.2; done
    has_window "$pid" || stage_die "the window $name did not appear"
    sleep 1.5 # its first window may be a helper, and the visible one follows
}
has_window() { DISPLAY=$SCREEN "$XDO" search --onlyvisible --pid "$1" 2>/dev/null | grep -q .; } # PID
# It returns when the program is gone, and its windows with it. Its number leaves the list, so that stage_down never
# signals a number that belongs to somebody else by then.
shut() { # NAME
    local pid
    pid=$(cat "$STAGE_RUN/win-$1.pid") || return 0
    stage_end "$pid" || return 1
    grep -vx "$pid" "$STAGE_RUN/pids" >"$STAGE_RUN/pids.tmp" || true
    mv "$STAGE_RUN/pids.tmp" "$STAGE_RUN/pids"
}

term() { # NAME X Y COLS ROWS COMMAND...
    local name=$1 x=$2 y=$3 cols=$4 rows=$5; shift 5
    # Without a history file: the owner's commands must not come up with the arrow key, and ours must not go there.
    DISPLAY=$SCREEN HISTFILE='' own xterm -geometry "${cols}x${rows}+${x}+${y}" -fa 'DejaVu Sans Mono' -fs "$STAGE_TERM_POINTS" -bg '#141412' -fg '#ece8de' -b 14 \
        +sb -T "$name" -e "$@" >"$STAGE_RUN/term-$name.txt" 2>&1 &
    remember $!
    echo "$!" >"$STAGE_RUN/win-$name.pid"
}

# The page behind the windows is told what to show through a file that it reads twice a second.
back() { printf '%s' "$1" >"$STAGE_RUN/frame/layout.tmp" && mv "$STAGE_RUN/frame/layout.tmp" "$STAGE_RUN/frame/layout.txt"; } # QUERY
# The strip's line, with the moment it was written: the page turns a line red that is older than 5 s.
status() { jq -cn --arg words "$1" --argjson at "$(date +%s%3N)" '{words: $words, at: $at}' >"$STAGE_RUN/frame/status.tmp" \
    && mv "$STAGE_RUN/frame/status.tmp" "$STAGE_RUN/frame/status.json"; } # WORDS

# A take has its name only when it is complete. One that was cut off stays as NAME.part.mp4, and ends the script.
# -xerror: without it ffmpeg ends with 0 when the screen dies in the middle ("Error during demuxing"), and a take of
# two seconds would get its name. -nostdin: without it a "q" in the script's input ends the take early, with 0.
# The film is written in pieces of 2 s, each from a key picture on, and each piece is handed to the system at once
# (-flush_packets 1: without it the pieces of a quiet screen wait in ffmpeg's own memory, and a take that was killed
# after 7 s had 28 bytes on the disk). A plain mp4 gets its index at the end, so after a kill -9 or a full memory
# nothing of it can be read. Of this one everything up to the last whole piece can.
take() { # NAME SECONDS [SIGN]
    local to=$STAGE_RUN/takes/$1 sign=${3:-} film code=0 signed='' least=$2 length
    STAGE_TAKE=$to.mp4
    # ffmpeg reads 1:00 as a minute, and the comparison of the length below reads it as a word: a film of 7 s got its name.
    [[ $2 =~ ^[1-9][0-9]*$ ]] || stage_die "the take $1 wants a whole number of seconds, not '$2'"
    [ ! -e "$to.mp4" ] || stage_die "the take $1 is there already: nothing is replaced"
    # A sign of an earlier take would end this one after its first pictures, and they would get the take's name.
    [ -z "$sign" ] || [ ! -e "$sign" ] || stage_die "the sign of the take $1 is there before the take begins: $sign"
    ffmpeg -nostdin -hide_banner -loglevel error -xerror -y -f x11grab -framerate "$STAGE_RATE" -video_size 1920x1080 -draw_mouse "$STAGE_POINTER" -i "$SCREEN" -t "$2" \
        -c:v libx264 -preset "$STAGE_PRESET" -crf 18 -pix_fmt yuv420p -g "$((STAGE_RATE * 2))" \
        -movflags +frag_keyframe+empty_moov+default_base_moof -flush_packets 1 "$to.part.mp4" &
    film=$!
    if [ -n "$sign" ]; then
        least=0
        while stage_runs "$film"; do
            # Only once the film's file is there: bash starts ffmpeg with SIGINT ignored, and ffmpeg listens for it
            # before it opens its files. A signal that came earlier would be lost, and the take would go on.
            if [ -e "$sign" ] && [ -e "$to.part.mp4" ]; then kill -INT "$film" 2>/dev/null && signed=yes; break; fi
            sleep 0.2
        done
    fi
    wait "$film" || code=$?
    # After our signal ffmpeg closes the film and ends with 255.
    if [ -n "$signed" ] && [ "$code" = 255 ]; then code=0; fi
    [ "$code" = 0 ] || stage_die "the take $1 failed"
    [ -z "$sign" ] || [ -n "$signed" ] || stage_die "the take $1 ended after $2 s without its sign $sign. What there is of it stays $to.part.mp4"
    length=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$to.part.mp4") || stage_die "the take $1 can't be read"
    awk -v got="$length" -v least="$least" 'BEGIN { exit !(got + 0 > 0 && got + 0.5 >= least) }' \
        || stage_die "the take $1 is '$length' s long, and it has to be longer than 0 and not shorter than $least. It stays $to.part.mp4"
    mv "$to.part.mp4" "$to.mp4"
    # What it can be made from again.
    printf 'take:    %s.mp4\ncommit:  %s%s\ncommand: %s\ndate:    %s\nlength:  %s s\n' "$1" "$(git -C "$RECORD" rev-parse HEAD)" \
        "$([ -z "$(git -C "$RECORD" status --porcelain | head -1)" ] || echo ' with changes that are not committed')" \
        "$0 ${STAGE_ARGUMENTS:-}" "$(date -u +%FT%TZ)" "$length" >"$to.txt"
}
still() { # NAME
    local to=$STAGE_RUN/takes/$1
    [ ! -e "$to.png" ] || stage_die "the picture $1 is there already: nothing is replaced"
    ffmpeg -nostdin -hide_banner -loglevel error -xerror -y -f x11grab -video_size 1920x1080 -draw_mouse "$STAGE_POINTER" -i "$SCREEN" -frames:v 1 "$to.part.png" || stage_die "the picture $1 failed"
    mv "$to.part.png" "$to.png"
}
click() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2" click 1; } # X Y
point() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2"; } # X Y
type_in() { DISPLAY=$SCREEN "$XDO" type --delay 70 "$1"; } # TEXT
key() { DISPLAY=$SCREEN "$XDO" key "$1"; } # NAME
# The keyboard goes to the browser that was opened last or pressed last. A terminal has to be given it by name.
to_term() { DISPLAY=$SCREEN "$XDO" search --class XTerm | tail -1 | xargs -r -I{} env DISPLAY=$SCREEN "$XDO" windowfocus {}; }

# Whether a program that this shell started still runs, by bash's own list of its children. A number that belongs to
# somebody else by now is not in that list, so nothing here signals it.
stage_runs() { case $'\n'$(jobs -pr)$'\n' in *$'\n'"$1"$'\n'*) return 0 ;; esac; return 1; } # PID
# TERM to each of them that still runs, and it returns when they are gone. What has not ended STAGE_PATIENCE seconds
# later, all of them together, gets KILL, and a line says so: a browser that hangs must not hold the script, or its
# EXIT trap, for ever.
stage_end() { # PID...
    local pid left
    # In a pipe or in ( ) bash's list of children is empty: every program would count as gone, and nothing would get
    # its TERM. That must not look like an end.
    if [ "$BASHPID" != "${STAGE_SHELL:-$BASHPID}" ]; then
        echo "record: stage_down and shut end nothing in a pipe or in ( ): call them in the shell that called stage_up" >&2
        return 1
    fi
    for pid in "$@"; do ! stage_runs "$pid" || kill "$pid" 2>/dev/null || true; done
    for _ in $(seq $((STAGE_PATIENCE * 5))); do
        left=''
        for pid in "$@"; do ! stage_runs "$pid" || left=$pid; done
        [ -n "$left" ] || break
        sleep 0.2
    done
    for pid in "$@"; do
        if stage_runs "$pid"; then
            echo "record: program $pid did not end within $STAGE_PATIENCE s of its TERM, so it is killed" >&2
            kill -KILL "$pid" 2>/dev/null || true
        fi
        wait "$pid" 2>/dev/null || true
    done
}

# When it returns, the screen's socket is gone with Xvfb: stage_up refuses while it is there, so a second take right
# after the first would be refused.
stage_down() {
    local pids=()
    [ -f "${STAGE_RUN:-}/pids" ] || return 0
    mapfile -t pids < <(tac "$STAGE_RUN/pids")
    stage_end "${pids[@]}"
}
