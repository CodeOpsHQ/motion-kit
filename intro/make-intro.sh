#!/usr/bin/env bash
# CodeOps HQ intro builder: the 4K intro at ANY length, with ANY of the 6 sounds.
#
#   ./make-intro.sh 12.5                              cinematic sound (the default)
#   ./make-intro.sh 12.5 --sound lofi                 pick another sound
#   ./make-intro.sh 12.5 --sound all                  one video per sound, to compare
#   ./make-intro.sh 14 my-intro.mp4 --sound original  your own file name
#   ./make-intro.sh 15 --1080                         1080p instead of 4K
#   ./make-intro.sh 15 --audio-only --sound electronic   only the sound, as a WAV
#   ./make-intro.sh 45 --no-ending                    no fade at the end (cut it yourself)
#
# Sounds: original  bright  soft  cinematic  electronic  lofi
# Every run also writes a -silent copy of the video. Needs only ffmpeg (4.4 or newer). Minimum length 7 s.
# The same intro is built into motion: `motion intro 12.5 --sound lofi` (no ffmpeg needed).
set -euo pipefail
cd "$(dirname "$0")"

SOUNDS_ALL="original bright soft cinematic electronic lofi"
LEN="${1:-}"; shift || true
[[ "$LEN" =~ ^[0-9]+([.][0-9]+)?$ ]] || { sed -n '2,14p' "$0"; exit 1; }
OUT=""; RES="4K"; ENDING=1; SOUND="cinematic"; AUDIO_ONLY=0
CRF="${CRF:-15}"; PRESET="${PRESET:-medium}"
while [ $# -gt 0 ]; do
  case "$1" in
    --1080) RES="1080p" ;;
    --no-ending) ENDING=0 ;;
    --audio-only) AUDIO_ONLY=1 ;;
    --sound) SOUND="${2:-}"; shift ;;
    *) OUT="$1" ;;
  esac
  shift
done
awk -v l="$LEN" 'BEGIN{exit !(l>=7)}' || { echo "Length must be at least 7 seconds."; exit 1; }
if [ "$SOUND" = "all" ]; then LIST="$SOUNDS_ALL"; else LIST="$SOUND"; fi
# the sound pieces (FLAC, lossless) are shared with motion, which embeds them
A=../template/assets/intro
for s in $LIST; do [ -f "$A/$s/sound.conf" ] || { echo "Unknown sound '$s'. Use one of: $SOUNDS_ALL all"; exit 1; }; done

V=pieces/video
calc() { awk "BEGIN{printf \"%s\", $1}"; }
TAG="${LEN}s-${RES}"; [ "$ENDING" = 0 ] && TAG="${LEN}s-NoEnding-${RES}"

build_audio() {   # build_audio <sound> <out.wav> <pcm codec>
  local s="$1" out="$2" codec="$3" A_LEN FADE EXIT_LEN
  # shellcheck disable=SC1090
  source "$A/$s/sound.conf"
  local loops; loops=$(calc "int(($LEN-$A_LEN)/16 + 0.999999)"); [ "$loops" -ge 1 ] || loops=1
  local P="$A/$s" AF
  if [ "$ENDING" = 1 ]; then
    local st; st=$(calc "$LEN-$FADE"); local ms; ms=$(calc "int(($LEN-$EXIT_LEN)*1000+0.5)")
    AF="[0:a][1:a]concat=n=2:v=0:a=1,atrim=duration=${LEN},asetpts=PTS-STARTPTS,afade=t=out:st=${st}:d=${FADE}:curve=qsin[b];[2:a]adelay=delays=${ms}:all=1[w];[b][w]amix=inputs=2:normalize=0:duration=first[a]"
  else
    AF="[0:a][1:a]concat=n=2:v=0:a=1,atrim=duration=${LEN},asetpts=PTS-STARTPTS[a]"
  fi
  ffmpeg -hide_banner -loglevel error -y -i "$P/intro_A.flac" -stream_loop $((loops-1)) -i "$P/bed_loop_16s.flac" -i "$P/exit.flac" \
    -filter_complex "$AF" -map "[a]" -t "$LEN" -ar 48000 -c:a "$codec" "$out"
}

if [ "$AUDIO_ONLY" = 1 ]; then
  for s in $LIST; do
    o="CodeOpsHQ-Intro-Sound-${s}-${LEN}s.wav"; [ "$ENDING" = 0 ] && o="CodeOpsHQ-Intro-Sound-${s}-${LEN}s-NoEnding.wav"
    [ -n "$OUT" ] && [ "$SOUND" != "all" ] && o="$OUT"
    build_audio "$s" "$o" pcm_s16le; echo "Done: $o"
  done
  exit 0
fi

BASE="${OUT%.mp4}"; [ -n "$OUT" ] || BASE="CodeOpsHQ-Intro-${TAG}"
SILENT="${BASE}-silent.mp4"
if [ -f "$SILENT" ] && [ "$SILENT" -nt "$V/hold_loop_16s_4K.mp4" ]; then
  echo "Reusing $SILENT"
else
  VLOOPS=$(calc "int(($LEN-6.2)/16 + 0.999999)"); [ "$VLOOPS" -ge 1 ] || VLOOPS=1
  SCALE=""; [ "$RES" = "1080p" ] && SCALE=",scale=1920:1080:flags=lanczos"
  VF="[0:v][1:v]concat=n=2:v=1:a=0,trim=duration=${LEN},setpts=PTS-STARTPTS${SCALE}"
  [ "$ENDING" = 1 ] && VF="${VF},fade=t=out:st=$(calc "$LEN-0.5"):d=0.5"
  ffmpeg -hide_banner -loglevel error -stats -y -i "$V/intro_build_6.2s_4K.mp4" -stream_loop $((VLOOPS-1)) -i "$V/hold_loop_16s_4K.mp4" \
    -filter_complex "${VF}[v]" -map "[v]" -c:v libx264 -preset "$PRESET" -crf "$CRF" -pix_fmt yuv420p -r 30 -t "$LEN" \
    -movflags +faststart "$SILENT"
fi

for s in $LIST; do
  o="${BASE}.mp4"; { [ "$SOUND" = "all" ] || [ -z "$OUT" ]; } && o="${BASE}-${s}.mp4"
  tmp="${BASE}-${s}.tmp.wav"; build_audio "$s" "$tmp" pcm_s24le
  ffmpeg -hide_banner -loglevel error -y -i "$SILENT" -i "$tmp" -map 0:v -map 1:a -c:v copy -c:a aac -b:a 320k -shortest \
    -movflags +faststart "$o"
  rm -f "$tmp"; echo "Done: $o"
done
echo "Silent copy: $SILENT"
