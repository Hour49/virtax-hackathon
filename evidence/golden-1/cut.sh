#!/usr/bin/env bash
# cut.sh FILM.mp4 TAKE.mp4: makes the video's 19 seconds of the wish out of the film of the third run (results/golden-1-2026-12-24-185024.mp4).
#
# Pieces are named by the number of the film's picture (30 a second, from 0). "held" is one picture, shown for longer than it stood there, because
# a test program clicks faster than anybody reads. Between two pieces that don't follow each other, waiting is cut, and once four pictures:
# 1974 to 1977 show the app's start page with the school's clock for a moment, and then white.
# "near" is the column of the wish's own page, 1.7 times as large. "whole" is the picture as it is: the app in the trial fills the width.
# Then demo/record/label.sh puts the line under it that says all this. The film is only read, and nothing is replaced. It needs what label.sh needs.
set -euo pipefail
SUM=c2b2d582fc82e6549ac447c9862530db2ba378ee77d9913b2b75e8dafa6549b4
REST="Waiting cut, pages held. The third run, 24 December 2026."
# kind, how large, first picture, last picture (held: for how many), what
PIECES="held near 9 100 the form with the sentence in its field
real near 12 56 We are working on your wish: writing a test
real near 898 942 the test is written, building begins
real near 1499 1543 it is built and passed the test, getting it ready begins
real near 1801 1875 Your wish is ready to try
real near 1950 1961 Your wish is ready to try, until Try it is pressed
real whole 1962 1973 the trial opens, white for a moment
real whole 1978 2017 This week, in the trial (the four pictures before it are left out)
held whole 2017 84 This week, in the trial
held near 2019 40 Keep this version?
held near 2022 72 This is your app now"
NEAR="crop=1130:706:395:20,scale=1920:1200:flags=lanczos,setsar=1,"
[ $# = 2 ] || { echo "usage: cut.sh FILM.mp4 TAKE.mp4" >&2; exit 2; }
film=$1 take=$2
[ -f "$film" ] || { echo "cut.sh: there is no $film" >&2; exit 2; }
[ "$(sha256sum <"$film" | cut -d' ' -f1)" = "$SUM" ] || { echo "cut.sh: $film is another film, and these numbers are for the pictures of the third run" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -f -- "$work/cut.mp4"; rmdir -- "$work"' EXIT
# One pass over the film. Held pieces that went through a PNG file came out grey: the film is full range.
i=0 graph="[0:v]split=$(wc -l <<<"$PIECES")" chains="" ends=""
while read -r kind size a b _; do
    i=$((i + 1)) graph="$graph[in$i]" ends="$ends[p$i]" z=""
    [ "$size" = whole ] || z=$NEAR
    if [ "$kind" = real ]; then
        chains="$chains;[in$i]trim=start_frame=$a:end_frame=$((b + 1)),${z}setpts=N/30/TB[p$i]"
    else
        chains="$chains;[in$i]trim=start_frame=$a:end_frame=$((a + 1)),${z}loop=loop=$((b - 1)):size=1:start=0,setpts=N/30/TB[p$i]"
    fi
done <<<"$PIECES"
ffmpeg -nostdin -hide_banner -loglevel error -i "$film" -filter_complex "$graph$chains;${ends}concat=n=$i:v=1:a=0[v]" -map "[v]" -an \
    -c:v libx264 -preset veryfast -crf 12 -r 30 "$work/cut.mp4"
"$(dirname "$0")/../../demo/record/label.sh" "$work/cut.mp4" "$take" "$REST"
