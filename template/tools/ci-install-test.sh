#!/bin/sh
# CI round trip of install.sh against a locally packaged archive:
#   tools/ci-install-test.sh <dist-dir> <version> [extra install.sh options]
# Writes SHA256SUMS for the archives in <dist-dir>, installs into a temp dir, runs the installed
# binary, checks the shell completions, uninstalls, and checks everything is gone.
set -eu
dist="$(cd "$1" && pwd)"; version="$2"; shift 2
root="$(cd "$(dirname "$0")/../.." && pwd)"
dir="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/motion-install-test"
rm -rf "$dir"
# shell completions go to XDG dirs: point them into the temp dir
export XDG_DATA_HOME="$dir/xdg-data" XDG_CONFIG_HOME="$dir/xdg-config"
(cd "$dist" && if command -v sha256sum >/dev/null; then sha256sum ./*.tar.gz; else shasum -a 256 ./*.tar.gz; fi | sed 's| \./| |' > SHA256SUMS)
cat "$dist/SHA256SUMS"
MOTION_BASE_URL="$dist" sh "$root/install.sh" --version "$version" --dir "$dir" "$@"
"$dir/motion" --version
"$dir/motion" still "$root/template/examples/hello.yaml" "$dir/out"
[ -s "$dir/out/hello.png" ]
comp_files=""
for sh in bash zsh fish; do
  command -v "$sh" >/dev/null 2>&1 || continue
  case $sh in
    bash) f="$XDG_DATA_HOME/bash-completion/completions/motion" ;;
    zsh) f="$XDG_DATA_HOME/zsh/site-functions/_motion" ;;
    fish) f="$XDG_CONFIG_HOME/fish/completions/motion.fish" ;;
  esac
  case " $* " in
    *" --no-completions "*) [ ! -e "$f" ] || { echo "--no-completions still wrote $f"; exit 1; } ;;
    *) grep -q MOTION_COMPLETE "$f" || { echo "no $sh completions at $f"; exit 1; }; comp_files="$comp_files $f"; echo "ok: $sh completions" ;;
  esac
done
sh "$root/install.sh" --uninstall --dir "$dir"
[ ! -e "$dir/motion" ] || { echo "uninstall left $dir/motion"; exit 1; }
for f in $comp_files; do
  [ ! -e "$f" ] || { echo "uninstall left $f"; exit 1; }
done
rm -f "$dist/SHA256SUMS"
echo "installer round trip ok"
