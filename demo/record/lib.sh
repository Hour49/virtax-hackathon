# shellcheck shell=bash
# The recording stage: a screen of 1920x1080 that nobody sees, windows at fixed places on it, and a recorder.
# Source it. Nothing here touches the owner's own screen: the display is an Xvfb of our own.
#
#   stage_up            the screen, the page behind the windows (sentences above, strip and clock below)
#   win NAME X Y W H URL [app|bar] [SCALE]    a browser of its own (own cookies) at that place
#   term NAME X Y COLS ROWS COMMAND...        a terminal
#   back "layout=...&..."                     what the page behind the windows shows
#   take NAME SECONDS   records the whole screen into takes/NAME.mp4, one take, no cut
#   still NAME          one picture of the screen, takes/NAME.png
#   click X Y, type_in "TEXT", key NAME       the pointer and the keyboard of that screen. A click gives a browser the keyboard
#   to_term             gives the keyboard to the terminal
#   stage_down          ends what stage_up, win and term started, and nothing else
#
# STAGE is a folder outside the repository. Everything that the stage writes goes there: the profile of each browser
# and the files of the page behind the windows (run.*/), and the takes (takes/). Xvfb and xdotool are looked for in
# STAGE/tools/root, or in RECORD_TOOLS (see README.md).
RECORD=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
STAGE=${STAGE:?a folder outside the repository, for profiles, takes and tools}
TOOLS=${RECORD_TOOLS:-$STAGE/tools/root}
XVFB=$TOOLS/usr/bin/Xvfb
XDO=$TOOLS/usr/bin/xdotool
CHROME=${CHROME:-$HOME/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome}
SCREEN=${SCREEN:-:97}
PORT=${PORT:-18970}
export LD_LIBRARY_PATH=$TOOLS/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}

die() { echo "record: $*" >&2; exit 1; }
remember() { echo "$1" >>"$RUN/pids"; } # PID

stage_up() {
    [ -x "$XVFB" ] && [ -x "$XDO" ] || die "no Xvfb or xdotool in $TOOLS (see README: apt download, dpkg -x)"
    [ -x "$CHROME" ] || die "no browser at $CHROME"
    [ ! -e "/tmp/.X11-unix/X${SCREEN#:}" ] || die "screen $SCREEN is taken. Another rehearsal? Set SCREEN"
    mkdir -p "$STAGE/takes"
    RUN=$(mktemp -d -p "$STAGE" run.XXXXXX)
    export RUN
    # The page behind the windows is served from the run's own folder, beside the two files that it reads.
    mkdir "$RUN/frame"
    cp "$RECORD/frame/frame.html" "$RUN/frame/"
    "$XVFB" "$SCREEN" -screen 0 1920x1080x24 -nolisten tcp >"$RUN/xvfb.txt" 2>&1 &
    remember $!
    for _ in $(seq 50); do DISPLAY=$SCREEN xdpyinfo >/dev/null 2>&1 && break; sleep 0.2; done
    DISPLAY=$SCREEN xdpyinfo >/dev/null 2>&1 || die "the screen did not start: $(tail -2 "$RUN/xvfb.txt")"
    python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$RUN/frame" >"$RUN/server.txt" 2>&1 &
    remember $!
    echo '{"words":"nobody has written a status yet"}' >"$RUN/frame/status.json"
    win back 0 0 1920 1080 "http://127.0.0.1:$PORT/frame.html" app 1
}

# A browser with a profile of its own, so each person has their own cookies, as four people at four computers.
win() { # NAME X Y W H URL [app|bar] [SCALE]
    local name=$1 x=$2 y=$3 w=$4 h=$5 url=$6 mode=${7:-app} scale=${8:-1.5} how before
    if [ "$mode" = app ]; then how="--app=$url"; else how="$url"; fi
    # The browser counts its place and size in its own points, the screen in pixels: 480 pixels are 320 points at 150 %.
    read -r x y w h <<<"$(awk -v s="$scale" -v x="$x" -v y="$y" -v w="$w" -v h="$h" 'BEGIN { printf "%d %d %d %d", x/s + .5, y/s + .5, w/s + .5, h/s + .5 }')"
    before=$(windows)
    mkdir -p "$RUN/profile-$name"
    # shellcheck disable=SC2086
    DISPLAY=$SCREEN "$CHROME" --user-data-dir="$RUN/profile-$name" --no-first-run --no-default-browser-check --disable-sync \
        --password-store=basic --disable-features=Translate,MediaRouter --disable-gpu --ozone-platform=x11 --test-type --disable-infobars \
        --force-device-scale-factor="$scale" --window-position="$x,$y" --window-size="$w,$h" $how >"$RUN/win-$name.txt" 2>&1 &
    remember $!
    echo "$!" >"$RUN/win-$name.pid"
    # Windows lie in the order in which they appear, so each one is waited for before the next one starts.
    for _ in $(seq 100); do [ "$(windows)" -gt "$before" ] && break; sleep 0.2; done
    [ "$(windows)" -gt "$before" ] || die "the window $name did not appear"
    sleep 1.5 # its first window may be a helper, and the visible one follows
}
windows() { DISPLAY=$SCREEN xwininfo -root -children | grep -c '^ *0x'; }
shut() { kill "$(cat "$RUN/win-$1.pid")" 2>/dev/null || true; } # NAME

term() { # NAME X Y COLS ROWS COMMAND...
    local name=$1 x=$2 y=$3 cols=$4 rows=$5; shift 5
    DISPLAY=$SCREEN xterm -geometry "${cols}x${rows}+${x}+${y}" -fa 'DejaVu Sans Mono' -fs 17 -bg '#141412' -fg '#ece8de' -b 14 \
        +sb -T "$name" -e "$@" >"$RUN/term-$name.txt" 2>&1 &
    remember $!
    echo "$!" >"$RUN/win-$name.pid"
}

# The page behind the windows is told what to show through a file that it reads twice a second.
back() { printf '%s' "$1" >"$RUN/frame/layout.tmp" && mv "$RUN/frame/layout.tmp" "$RUN/frame/layout.txt"; } # QUERY
status() { printf '{"words":%s}' "$(python3 -c 'import json,sys; print(json.dumps(sys.argv[1]))' "$1")" >"$RUN/frame/status.tmp" \
    && mv "$RUN/frame/status.tmp" "$RUN/frame/status.json"; } # WORDS

take() { # NAME SECONDS
    ffmpeg -hide_banner -loglevel error -y -f x11grab -framerate 30 -video_size 1920x1080 -draw_mouse 1 -i "$SCREEN" -t "$2" \
        -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p "$STAGE/takes/$1.mp4"
}
still() { ffmpeg -hide_banner -loglevel error -y -f x11grab -video_size 1920x1080 -draw_mouse 1 -i "$SCREEN" -frames:v 1 "$STAGE/takes/$1.png"; } # NAME
click() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2" click 1; } # X Y
point() { DISPLAY=$SCREEN "$XDO" mousemove "$1" "$2"; } # X Y
type_in() { DISPLAY=$SCREEN "$XDO" type --delay 70 "$1"; } # TEXT
key() { DISPLAY=$SCREEN "$XDO" key "$1"; } # NAME
# The keyboard goes to the browser that was opened last or pressed last. A terminal has to be given it by name.
to_term() { DISPLAY=$SCREEN "$XDO" search --class XTerm | tail -1 | xargs -r -I{} env DISPLAY=$SCREEN "$XDO" windowfocus {}; }

stage_down() {
    local pid
    [ -f "${RUN:-}/pids" ] || return 0
    tac "$RUN/pids" | while read -r pid; do kill "$pid" 2>/dev/null || true; done
}
