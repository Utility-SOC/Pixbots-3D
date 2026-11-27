#!/usr/bin/env bash
# Cut the teaser from capture.sh's clips: title, a fight in the city, a boss wave, the crate reveal, Frank, the end card; captions over the
# middle; the game's own combat music under it (export_wav). 1280x720, 30 fps, H.264 and AAC (what itch.io, YouTube and Steam take).
# Usage: tools/trailer/assemble.sh CLIPS_DIR END_CARD.png MUSIC.wav OUT.mp4
set -euo pipefail
clips="${1:?clips dir}"; card="${2:?end card png}"; music="${3:?music wav}"; out="${4:?out mp4}"
font=/usr/share/fonts/truetype/lato/Lato-Black.ttf
cap() { # a caption, bottom left, fading in and out over the clip
  printf "drawtext=fontfile=%s:text='%s':fontcolor=0xFFC440:fontsize=46:borderw=3:bordercolor=black@0.7:x=60:y=h-120:alpha='min(1,t/0.4)*min(1,(%s-t)/0.4)'" "$font" "$1" "$2"
}
ffmpeg -hide_banner -loglevel error -y \
  -ss 0 -t 4.5 -i "$clips/title.mp4" \
  -ss 1.0 -t 4.0 -i "$clips/city.mp4" \
  -ss 4.0 -t 4.0 -i "$clips/boss.mp4" \
  -ss 0.4 -t 4.6 -i "$clips/reveal.mp4" \
  -ss 0 -t 4.5 -i "$clips/frank.mp4" \
  -loop 1 -t 3.5 -i "$card" \
  -i "$music" \
  -filter_complex "
    [0:v]scale=1280:720,setsar=1,fps=30,fade=in:0:15[a];
    [1:v]scale=1280:720,setsar=1,fps=30,$(cap 'BUILD IT. FIGHT IT.' 4.0)[b];
    [2:v]scale=1280:720,setsar=1,fps=30,$(cap 'THEY LEARN HOW YOU FIGHT.' 4.0)[c];
    [3:v]scale=1280:720,setsar=1,fps=30,$(cap 'EVERY PAINT AND KIT IS EARNED.' 4.6)[d];
    [4:v]scale=1280:720,setsar=1,fps=30[e];
    [5:v]scale=1280:720,setsar=1,fps=30,format=yuv420p,fade=in:0:12,$(cap 'EARLY ALPHA - ITCH.IO FIRST, THEN STEAM' 3.5)[f];
    [a][b][c][d][e][f]concat=n=6:v=1:a=0,format=yuv420p[v];
    [6:a]atrim=0:25.2,afade=in:st=0:d=1,afade=out:st=23.4:d=1.8[m]" \
  -map "[v]" -map "[m]" -c:v libx264 -preset slow -crf 18 -c:a aac -b:a 160k -shortest -movflags +faststart "$out"
echo "$out: $(ffprobe -v error -show_entries format=duration -of csv=p=0 "$out") s"
