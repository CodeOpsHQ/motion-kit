#!/bin/sh
# CI smoke test for a built motion binary:  tools/ci-smoke.sh <binary>
# Renders the quick-start scene with each built-in encoder and a still, and checks the outputs.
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
