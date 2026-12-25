#!/usr/bin/env bash
# A rehearsal of the recording without virtax: each layout of the film placed on the stage, a picture and a short take
# of each.
#
#     STAGE=FOLDER rehearse.sh ELIA MIRA CAI TOMA OWNER_PAGE ONE_PAGE
#
# The first four are addresses (http://127.0.0.1:PORT) of class apps that ALREADY RUN and let a test sign in at
# /__dev/as/PERSON: Élia's, Mira's and Cai's version, and the plain app for Toma. README.md says where they come
# from. The last two are pages for the layouts "update" and "one", as addresses or file:// paths. This script starts
# and removes no container. It ends its own programs.
set -u
[ $# = 6 ] || { echo "usage: STAGE=FOLDER $0 ELIA MIRA CAI TOMA OWNER_PAGE ONE_PAGE" >&2; exit 2; }
STAGE_ARGUMENTS=$*
. "$(dirname "$0")/lib.sh"
ends() { # [CODE]: the exit code after a signal
    local code=${1:-$?}
    trap '' HUP INT TERM # once it cleans up, nothing stops it
    trap - EXIT
    stage_down
    exit "$code"
}
trap ends EXIT
# ffmpeg catches a ctrl+c and ends with a code of its own, so without this the script would go on to the next layout.
# Not `exit 130`: a second ctrl+c just after the first would end it without a cleanup.
trap 'ends 130' INT
trap 'ends 143' TERM
trap 'ends 129' HUP
elia=$1 mira=$2 cai=$3 toma=$4 owner_page=$5 one_page=$6
NOTE="REHEARSAL without virtax"
# A page with an error opens a window too. So each address has to answer before anything starts.
for one in "$elia/__dev/as/pupil-3" "$mira/__dev/as/teacher-1" "$cai/__dev/as/parent-2" "$toma/__dev/as/teacher-2" "$owner_page" "$one_page"; do
    curl -fsS -o /dev/null "$one" || { echo "record: no page at $one" >&2; exit 2; }
done
stage_up
# Somebody has to write the strip's line again and again, as strip-live.sh does: the page turns an old line red.
(while [ -d "$STAGE_RUN/frame" ] && kill -0 $$ 2>/dev/null; do
    status "release-1 | saves: open | answered 0, found once 0 | machines 0, points 0 | a rehearsal, nobody was asked"
    sleep 1
done) &
remember $!

# 1. Four people (0:14 and 1:00 of the script).
back "n1=Élia Vânt, pupil&s1=“…tell me how many of my tasks I have handed in.”&n2=Mira Lumen, teacher&s2=“Show me who has missed two deadlines in a row.”&n3=Cai Vânt, parent&s3=“Show me one page with everything for this week.”&n4=Toma Brin, teacher&s4=asked for nothing&note=$NOTE"
win elia 0 96 480 920 "$elia/__dev/as/pupil-3" app
win mira 480 96 480 920 "$mira/__dev/as/teacher-1" app
win cai 960 96 480 920 "$cai/__dev/as/parent-2" app
win toma 1440 96 480 920 "$toma/__dev/as/teacher-2" app
sleep 8
still four-1
DISPLAY=$SCREEN xwininfo -root -tree | grep -c '"' | sed 's/^/windows with a name: /' || true
# Mira opens her list: the pointer of the stage presses a link of her menu while the take runs.
(sleep 2; point 700 600; sleep 1; click 765 334; sleep 2; point 1200 700) &
moves=$!
take four 7
wait "$moves"
still four-2
for one in elia mira cai toma; do shut $one; done
sleep 1

# 2. The kill (0:00): a browser left, a terminal right, the strip under both.
back "title=Our own server, in the middle of a switch&note=$NOTE"
win cai2 0 96 960 920 "$cai/__dev/as/parent-2" bar
term kill 960 96 62 28 env PS1='$ ' bash --norc --noprofile
sleep 6
point 1400 500
to_term
type_in 'echo "here: kill -9 of control, typed and entered"'
key Return
sleep 1
still kill-1
take kill 4
shut cai2; shut kill
sleep 1

# 3. The update (1:00): the owner's page above, the four below.
back "title=The update: the owner's page above, four people below&note=$NOTE, a draft for the owner's page"
win owner 0 96 1920 360 "$owner_page" app
win elia 0 456 480 560 "$elia/__dev/as/pupil-3" app
win mira 480 456 480 560 "$mira/__dev/as/teacher-1" app
win cai 960 456 480 560 "$cai/__dev/as/parent-2" app
win toma 1440 456 480 560 "$toma/__dev/as/teacher-2" app
sleep 8
still update-1
for one in owner elia mira cai toma; do shut $one; done
sleep 1

# 4. One page (0:32, 2:02).
back "title=Try to break it&note=$NOTE"
win one 0 96 1920 920 "$one_page" app
sleep 6
still one-1
ls -la "$STAGE_RUN/takes"
for f in four kill; do
    measured=$(ffprobe -v error -show_entries format=duration,size -of csv=p=0 "$STAGE_RUN/takes/$f.mp4") || stage_die "the take $f can't be read"
    echo "$f.mp4 seconds,bytes: $measured"
done
ffmpeg -hide_banner -loglevel error -ss 4 -i "$STAGE_RUN/takes/four.mp4" -frames:v 1 "$STAGE_RUN/takes/four-at-4s.png" || stage_die "no picture from the take four"
echo "the rehearsal got to its end: $STAGE_RUN/takes"
