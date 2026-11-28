#!/usr/bin/env bash
# Put a screen recording inside the CodeOps HQ rounded frame (animated background + shadow).
#
#   ./frame-recording.sh <input.mp4> <output.mp4> [start_seconds] [duration_seconds] [4k|1080]
#
# Examples:
#   ./frame-recording.sh PR-1.mp4 PR-1-framed.mp4              # whole clip, 4K
#   ./frame-recording.sh PR-3.mp4 PR-3-framed.mp4 24.6 4.7     # 4.7 s starting at 24.6 s
#   ./frame-recording.sh demo.mp4 demo-framed.mp4 0 10 1080    # 1080p output
#
# Needs ffmpeg. Works with variable-frame-rate screen recordings (converted to 30 fps).
set -euo pipefail
IN="$1"; OUT="$2"; START="${3:-0}"; DUR="${4:-}"; RES="${5:-4k}"
DIR="$(cd "$(dirname "$0")" && pwd)"
if [ "$RES" = "1080" ]; then
  BG="$DIR/backgrounds/codeops-bg-frame-loop-1080p.mp4"; MASK="$DIR/backgrounds/codeops-recording-mask-1080p.png"
  W=1560; H=878; X=180; Y=130
else
  BG="$DIR/backgrounds/codeops-bg-frame-loop-4k.mp4"; MASK="$DIR/backgrounds/codeops-recording-mask-4k.png"
  W=3120; H=1755; X=360; Y=260
fi
if [ -z "$DUR" ]; then
  DUR=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$IN")
  DUR=$(python3 -c "print(max(0.1, float('$DUR') - float('$START')))")
fi
FRAMES=$(python3 -c "print(round(float('$DUR') * 30))")
ffmpeg -loglevel error -y -stream_loop -1 -i "$BG" -ss "$START" -t "$DUR" -i "$IN" -framerate 30 -loop 1 -i "$MASK" -filter_complex \
"[1:v]fps=30,scale=${W}:${H}:flags=lanczos,format=yuva420p,trim=end_frame=${FRAMES},setpts=PTS-STARTPTS[v];\
[2:v]format=gray,trim=end_frame=${FRAMES},setpts=PTS-STARTPTS[m];[v][m]alphamerge[vm];\
[0:v]trim=end_frame=${FRAMES},setpts=PTS-STARTPTS[bg];[bg][vm]overlay=${X}:${Y}:format=auto,format=yuv420p[out]" \
-map "[out]" -frames:v "$FRAMES" -c:v libx264 -preset veryfast -crf 17 -pix_fmt yuv420p -r 30 -movflags +faststart "$OUT"
echo "Wrote $OUT ($FRAMES frames)"
