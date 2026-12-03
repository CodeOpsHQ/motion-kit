#!/bin/sh
# CI smoke test for a built motion binary:  tools/ci-smoke.sh <binary>
# Renders the quick-start scene with each built-in encoder and a still, the intro (with sound) and a
# framed recording read by the built-in decoder, shell completions, and checks the outputs.
set -eu
bin="$1"
cd "$(dirname "$0")/.."
out="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/motion-smoke"
rm -rf "$out"
"$bin" --version
"$bin" check examples/hello.yaml
for enc in x264 openh264; do
  "$bin" render examples/hello.yaml "$out/$enc" --encoder "$enc"
  f="$out/$enc/hello.mp4"
  [ -s "$f" ] || { echo "no output from --encoder $enc"; exit 1; }
  # an MP4 starts with an ftyp box
  [ "$(dd if="$f" bs=1 skip=4 count=4 2>/dev/null)" = ftyp ] || { echo "$f is not an MP4"; exit 1; }
  echo "ok: $enc -> $(wc -c < "$f") bytes"
done
"$bin" still examples/hello.yaml "$out/still"
[ -s "$out/still/hello.png" ] || { echo "no still"; exit 1; }
echo "ok: still"

# the intro with sound from a built-in encoder: a QuickTime file with 24-bit PCM
"$bin" intro 7 "$out/intro.mp4" --1080 --sound lofi --encoder x264
f="$out/intro.mov"
[ -s "$f" ] || { echo "no intro .mov"; exit 1; }
LC_ALL=C grep -aq lpcm "$f" || { echo "$f has no PCM sound track"; exit 1; }
[ -s "$out/intro-silent.mp4" ] || { echo "no silent intro"; exit 1; }
echo "ok: intro -> $(wc -c < "$f") bytes"
"$bin" intro 7 "$out/sound.wav" --audio-only --sound cinematic
[ "$(dd if="$out/sound.wav" bs=1 count=4 2>/dev/null)" = RIFF ] || { echo "no intro sound"; exit 1; }
echo "ok: intro sound"
"$bin" intro --at 5 "$out/intro.png" --1080
[ -s "$out/intro.png" ] || { echo "no intro still"; exit 1; }

# a recording in the frame, read by the built-in H.264 decoder (x264 output has B-frames)
"$bin" frame "$out/x264/hello.mp4" "$out/framed.mp4" 0 2 --1080 --decoder builtin --encoder openh264
[ "$(dd if="$out/framed.mp4" bs=1 skip=4 count=4 2>/dev/null)" = ftyp ] || { echo "frame output is not an MP4"; exit 1; }
echo "ok: frame -> $(wc -c < "$out/framed.mp4") bytes"
"$bin" frame --mask "$out/mask.png" --1080
[ -s "$out/mask.png" ] || { echo "no mask"; exit 1; }
echo "ok: mask"

# shell completion: every script, and real completion requests (the protocol the scripts use)
for sh in bash zsh fish powershell; do
  "$bin" completions "$sh" | grep -q MOTION_COMPLETE || { echo "no $sh completion script"; exit 1; }
done
complete_bash() { # complete_bash <index of the word> <words...>
  i=$1; shift
  MOTION_COMPLETE=bash _CLAP_COMPLETE_INDEX=$i _CLAP_COMPLETE_COMP_TYPE=9 _CLAP_COMPLETE_SPACE=false "$bin" -- motion "$@"
}
complete_bash 4 render examples/hello.yaml out "" | grep -qx hello || { echo "scene names not completed"; exit 1; }
complete_bash 3 render --format "" | grep -qx mp4 || { echo "--format not completed"; exit 1; }
complete_bash 3 intro --sound l | grep -qx lofi || { echo "--sound not completed"; exit 1; }
echo "ok: completions"
