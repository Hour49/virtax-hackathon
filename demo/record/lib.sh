# shellcheck shell=bash
# The recording stage: a screen of 1920x1080 that nobody sees, windows at fixed places on it, and a recorder.
# Source it. Nothing here touches the owner's own screen: the display is an Xvfb of our own.
#
#   stage_up            the screen, the page behind the windows (sentences above, strip and clock below)
#   win NAME X Y W H URL [app|bar] [SCALE]    a browser of its own (own cookies) at that place
#   term NAME X Y COLS ROWS COMMAND...        a terminal
#   back "layout=...&..."                     what the page behind the windows shows
#   take NAME SECONDS   records the whole screen into takes/NAME.mp4, one take, no cut. Beside it NAME.txt: commit and command
#   still NAME          one picture of the screen, takes/NAME.png
#                       Both end the script if they fail, and refuse a name that is there: nothing is ever replaced
#   click X Y, type_in "TEXT", key NAME       the pointer and the keyboard of that screen. A click gives a browser the keyboard
#   to_term             gives the keyboard to the terminal
#   stage_down          ends what stage_up, win and term started, and nothing else
#
# STAGE is a folder outside the repository. Everything that the stage writes goes there, into a folder of this run
# (run.*/): the profile of each browser, the files of the page behind the windows, and the takes (run.*/takes/).
# Nothing removes these folders, and the profiles have the cookies of the people. Xvfb and xdotool are looked for
# in STAGE/tools/root, or in RECORD_TOOLS (see README.md).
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
    [ ! -e "/tmp/.X11-unix/X${SCREEN#:}" ] || stage_die "screen $SCREEN is taken. Another rehearsal? Set SCREEN"
    mkdir -p "$STAGE"
    STAGE_RUN=$(mktemp -d -p "$STAGE" run.XXXXXX)
    export STAGE_RUN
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
    local name=$1 x=$2 y=$3 w=$4 h=$5 url=$6 mode=${7:-app} scale=${8:-1.5} how pid
    if [ "$mode" = app ]; then how="--app=$url"; else how="$url"; fi
    # The browser counts its place and size in its own points, the screen in pixels: 480 pixels are 320 points at 150 %.
    read -r x y w h <<<"$(awk -v s="$scale" -v x="$x" -v y="$y" -v w="$w" -v h="$h" 'BEGIN { printf "%d %d %d %d", x/s + .5, y/s + .5, w/s + .5, h/s + .5 }')"
    mkdir -p "$STAGE_RUN/profile-$name"
    # shellcheck disable=SC2086
    DISPLAY=$SCREEN own "$CHROME" --user-data-dir="$STAGE_RUN/profile-$name" --no-first-run --no-default-browser-check --disable-sync \
        --password-store=basic --disable-features=Translate,MediaRouter --disable-gpu --ozone-platform=x11 --test-type --disable-infobars \
        --force-device-scale-factor="$scale" --window-position="$x,$y" --window-size="$w,$h" $how >"$STAGE_RUN/win-$name.txt" 2>&1 &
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
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    grep -vx "$pid" "$STAGE_RUN/pids" >"$STAGE_RUN/pids.tmp" || true
    mv "$STAGE_RUN/pids.tmp" "$STAGE_RUN/pids"
}

term() { # NAME X Y COLS ROWS COMMAND...
    local name=$1 x=$2 y=$3 cols=$4 rows=$5; shift 5
    # Without a history file: the owner's commands must not come up with the arrow key, and ours must not go there.
    DISPLAY=$SCREEN HISTFILE='' own xterm -geometry "${cols}x${rows}+${x}+${y}" -fa 'DejaVu Sans Mono' -fs 18 -bg '#141412' -fg '#ece8de' -b 14 \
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
# two seconds would get its name.
take() { # NAME SECONDS
    local to=$STAGE_RUN/takes/$1
    [ ! -e "$to.mp4" ] || stage_die "the take $1 is there already: nothing is replaced"
    ffmpeg -hide_banner -loglevel error -xerror -y -f x11grab -framerate 30 -video_size 1920x1080 -draw_mouse 1 -i "$SCREEN" -t "$2" \
        -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p "$to.part.mp4" || stage_die "the take $1 failed"
    mv "$to.part.mp4" "$to.mp4"
    # What it can be made from again.
    printf 'take:    %s.mp4\ncommit:  %s%s\ncommand: %s\ndate:    %s\n' "$1" "$(git -C "$RECORD" rev-parse HEAD)" \
        "$([ -z "$(git -C "$RECORD" status --porcelain | head -1)" ] || echo ' with changes that are not committed')" \
        "$0 ${STAGE_ARGUMENTS:-}" "$(date -u +%FT%TZ)" >"$to.txt"
}
still() { # NAME
    local to=$STAGE_RUN/takes/$1
    [ ! -e "$to.png" ] || stage_die "the picture $1 is there already: nothing is replaced"
    ffmpeg -hide_banner -loglevel error -xerror -y -f x11grab -video_size 1920x1080 -draw_mouse 1 -i "$SCREEN" -frames:v 1 "$to.part.png" || stage_die "the picture $1 failed"
    mv "$to.part.png" "$to.png"
}
click() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2" click 1; } # X Y
point() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2"; } # X Y
type_in() { DISPLAY=$SCREEN "$XDO" type --delay 70 "$1"; } # TEXT
key() { DISPLAY=$SCREEN "$XDO" key "$1"; } # NAME
# The keyboard goes to the browser that was opened last or pressed last. A terminal has to be given it by name.
to_term() { DISPLAY=$SCREEN "$XDO" search --class XTerm | tail -1 | xargs -r -I{} env DISPLAY=$SCREEN "$XDO" windowfocus {}; }

stage_down() {
    local pid
    [ -f "${STAGE_RUN:-}/pids" ] || return 0
    tac "$STAGE_RUN/pids" | while read -r pid; do kill "$pid" 2>/dev/null || true; done
}
