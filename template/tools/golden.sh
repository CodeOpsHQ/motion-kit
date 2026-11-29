#!/bin/sh
# Regression check for the renderer: render stills of every scene at 6 moments and of the intro
# (normal and transparent) at 10 moments, then compare two such sets byte for byte. Any change that
# is not meant to alter the pictures must give 0 differences.
#
#   tools/golden.sh render <motion-binary> <dir>   # e.g. before your change: build, render to /tmp/before
#   tools/golden.sh compare <dir-a> <dir-b>        # after your change: render to /tmp/after, compare
#
# Options: SCALE=2 for 4K stills (default 1), JOBS=N parallel renders (default: CPU count).
set -eu
cd "$(dirname "$0")/.."
cmd="${1:-}"
case "$cmd" in
render)
  bin="$2"; out="$3"; mkdir -p "$out"
  jobs="${JOBS:-$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)}"
  for f in scenes/*.yaml; do
    "$bin" list "$f" | awk -v f="$f" -v o="$out" '$1 != "total" { split("0.1 0.25 0.4 0.55 0.75 0.97", fr, " "); for (i = 1; i <= 6; i++) { t = int($2 * fr[i] * 30 + 0.5) / 30; printf "%s %s %.4f %s\n", f, $1, t, o } }'
  done > "$out/jobs.txt"
  n=$(wc -l < "$out/jobs.txt")
  echo "rendering $n stills into $out ..."
  # each line is "<file> <scene> <t> <dir>": motion still renders it, renamed to <scene>@<t>.png
  # shellcheck disable=SC2016 # the inner script expands its own positional parameters
  xargs -P "$jobs" -L 1 sh -c '
    tmp="$4/tmp_$2_$3"
    "$0" still "$1" "$tmp" "$2" --at "$3" --scale "${SCALE:-1}" -j 1 >/dev/null &&
    mv "$tmp/$2.png" "$4/$2@$3.png" && rm -rf "$tmp"' "$bin" < "$out/jobs.txt" 2>/dev/null ||
    { echo "some stills failed"; exit 1; }
  for t in 0.3 1.5 2.7 3.5 4.1 4.4 5.0 5.8 6.5 13.0; do
    if ! "$bin" intro --at "$t" "$out/intro@$t.png" --scale "${SCALE:-1}" >/dev/null ||
      ! "$bin" intro --at "$t" "$out/intro-alpha@$t.png" --scale "${SCALE:-1}" --transparent >/dev/null; then
      echo "intro still at $t failed"; exit 1
    fi
  done
  echo "done: $(find "$out" -maxdepth 1 -name '*.png' | wc -l) stills"
  ;;
compare)
  a="$2"; b="$3"; total=0; diff=0
  for f in "$a"/*.png; do
    total=$((total + 1))
    cmp -s "$f" "$b/$(basename "$f")" || { diff=$((diff + 1)); echo "differs: $(basename "$f")"; }
  done
  echo "$diff of $total stills differ"
  [ "$diff" -eq 0 ]
  ;;
*)
  sed -n '2,9p' "$0"; exit 2 ;;
esac
