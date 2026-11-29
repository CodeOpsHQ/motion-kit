#!/bin/sh
# CI round trip of install.sh against a locally packaged archive:
#   tools/ci-install-test.sh <dist-dir> <version> [extra install.sh options]
# Writes SHA256SUMS for the archives in <dist-dir>, installs into a temp dir, runs the installed
# binary, uninstalls, and checks it is gone.
set -eu
dist="$(cd "$1" && pwd)"; version="$2"; shift 2
root="$(cd "$(dirname "$0")/../.." && pwd)"
dir="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/motion-install-test"
rm -rf "$dir"
(cd "$dist" && if command -v sha256sum >/dev/null; then sha256sum ./*.tar.gz; else shasum -a 256 ./*.tar.gz; fi | sed 's| \./| |' > SHA256SUMS)
cat "$dist/SHA256SUMS"
MOTION_BASE_URL="$dist" sh "$root/install.sh" --version "$version" --dir "$dir" "$@"
"$dir/motion" --version
"$dir/motion" still "$root/template/examples/hello.yaml" "$dir/out"
[ -s "$dir/out/hello.png" ]
sh "$root/install.sh" --uninstall --dir "$dir"
[ ! -e "$dir/motion" ] || { echo "uninstall left $dir/motion"; exit 1; }
rm -f "$dist/SHA256SUMS"
echo "installer round trip ok"
