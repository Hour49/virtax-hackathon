#!/usr/bin/env bash
# label.sh IN.mp4 OUT.mp4 REST: makes a take for the film out of the film of one tab of golden path 1
# (evidence/golden-1/live.sh with FILM=yes: 1920x1200, only the page, at its real times).
#
# OUT is 1920x1080: the upper 1920x1020 of IN, cut and not scaled (scaled down, the letters of the page get too small),
# and under it a black strip of 60 lines with one line of text: "A test program types and clicks." and then REST, which
# is the date of that run and which of the stored runs it is, as the stored files say on that day. The strip is in every
# picture and covers nothing of the page. The first half is fixed here, so that no take of such a run is made without
# it: nobody typed or clicked there. The line also goes into OUT's .txt, with where it came from.
# The line is drawn as it is written (a % is a %), and at most 95 signs long: it is centred, so a longer one could lose
# its beginning. The film of a tab is full-range video; OUT is limited range, which every program shows the same way.
#
# Nothing is replaced. It needs ffmpeg with drawtext, ffprobe and a font (LABEL_FONT, else DejaVu Sans).
set -euo pipefail
LINE="A test program types and clicks."
die() { echo "label.sh: $*" >&2; exit 2; }
[ $# = 3 ] || die "usage: label.sh IN.mp4 OUT.mp4 REST, and REST is which stored run it is and its date"
in=$1 out=$2 rest=$3
font=${LABEL_FONT:-/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf}
[ -f "$in" ] || die "there is no $in"
[[ $out == *.mp4 ]] || die "OUT has to end with .mp4: $out"
to=${out%.mp4}
[ ! -e "$out" ] && [ ! -e "$to.txt" ] || die "$out or its .txt is there already: nothing is replaced"
[ -n "${rest//[[:space:]]/}" ] || die "REST is empty: the date of the run and how many runs there were"
[[ $rest != *$'\n'* ]] || die "REST has to be one line"
whole="$LINE $rest"
[ ${#whole} -le 95 ] || die "the line would have ${#whole} signs, and with more than 95 signs its beginning can be out of the picture"
[ -f "$font" ] || die "there is no font $font (LABEL_FONT)"
# The filter gets two paths, and these signs would end them.
case "$to$font" in *[":,;'[]\\"]*) die "a path of OUT or of the font has one of : , ; ' [ ] \\ in it" ;; esac
size=$(ffprobe -v error -select_streams v:0 -show_entries stream=width,height -of csv=p=0 "$in") || die "$in can't be read"
[ "$size" = 1920,1200 ] || die "$in is $size, and the film of a tab is 1920,1200: nothing is scaled here"
printf '%s' "$whole" >"$to.line"
ffmpeg -hide_banner -loglevel error -xerror -y -i "$in" -an \
    -vf "scale=out_range=tv,format=yuv420p,crop=1920:1020:0:0,pad=1920:1080:0:0:black,drawtext=fontfile=$font:textfile=$to.line:expansion=none:fontsize=28:fontcolor=white:x=(w-text_w)/2:y=1020+(60-text_h)/2" \
    -c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -color_range tv "$to.part.mp4" || die "the take failed, and $to.part.mp4 is not a take"
mv "$to.part.mp4" "$out"
# What it can be made from again.
here=$(cd "$(dirname "$0")" && pwd)
printf 'take:    %s\nfrom:    %s\nline:    %s\ncommit:  %s%s\ndate:    %s\n' "$(basename "$out")" "$in" "$(cat "$to.line")" "$(git -C "$here" rev-parse HEAD 2>/dev/null || echo 'not in a git repository')" \
    "$([ -z "$(git -C "$here" status --porcelain 2>/dev/null | head -1)" ] || echo ' with changes that are not committed')" "$(date -u +%FT%TZ)" >"$to.txt"
