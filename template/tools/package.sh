#!/bin/sh
# Package a built motion binary for a release:
#   tools/package.sh <target> <binary> <version> <outdir>
#   tools/package.sh x86_64-unknown-linux-gnu target/release/motion v0.1.0 dist
# -> <outdir>/motion-<version>-<target>.tar.gz (.zip for Windows targets), containing a folder of
#    the same name with the binary, a short README, shell completions and all license texts.
set -eu
[ $# -eq 4 ] || { sed -n '2,6p' "$0"; exit 2; }
target="$1"; bin="$2"; version="$3"; outdir="$4"
# a bare file name means the current directory (it is also run below, not looked up on PATH)
case "$bin" in */*) ;; *) bin="./$bin" ;; esac
here="$(cd "$(dirname "$0")/.." && pwd)"      # template/
root="$(cd "$here/.." && pwd)"                 # repository root
name="motion-$version-$target"
mkdir -p "$outdir"
outdir="$(cd "$outdir" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/$name"

case "$target" in
  *windows*) exe=motion.exe ;;
  *) exe=motion ;;
esac
cp "$bin" "$work/$name/$exe"
chmod +x "$work/$name/$exe"
cp "$root/LICENSE" "$work/$name/LICENSE"
cp "$here/vendor/COPYING" "$work/$name/LICENSE-x264-GPL-2.0.txt"
cp "$here/licenses/GPL-3.0.txt" "$work/$name/LICENSE-GPL-3.0.txt"
cp "$here/licenses/openh264-BSD-2.txt" "$work/$name/LICENSE-openh264-BSD-2.txt"
cp "$here/licenses/tokyonight-Apache-2.0.txt" "$work/$name/LICENSE-tokyonight-Apache-2.0.txt"
cp "$here/licenses/syntaxes-and-themes.md" "$work/$name/LICENSES-syntaxes-and-themes.md"
cp "$here"/fonts/OFL-*.txt "$work/$name/"
# shell completion scripts, from the binary itself (every release job runs its own binary)
mkdir "$work/$name/completions"
"$bin" completions bash > "$work/$name/completions/motion.bash"
"$bin" completions zsh > "$work/$name/completions/_motion"
"$bin" completions fish > "$work/$name/completions/motion.fish"
"$bin" completions powershell > "$work/$name/completions/motion.ps1"
cat > "$work/$name/README.md" <<EOF
# motion $version ($target)

Renders CodeOps HQ motion graphics from scene files (YAML, TOML or RON) to video, PNG frames or
stills, makes the channel intro and frames screen recordings. Fonts, the logo, the intro sounds,
two H.264 encoders (x264, OpenH264) and an H.264 decoder are built in; ffmpeg is used if installed.

    $exe --help                         full manual with examples
    $exe render video.yaml out          every scene -> out/<scene>.mp4
    $exe watch video.yaml 05_ --at 6    live PNG preview while you edit
    $exe intro 12.5 --sound lofi        the channel intro with sound
    $exe frame rec.mp4 framed.mp4       a screen recording in the branded frame

Put \`$exe\` somewhere on your PATH, or use the install scripts (they also set up tab completion):
https://github.com/CodeOpsHQ/motion-kit#install

Shell completion scripts are in completions/ (bash, zsh, fish, PowerShell); see
\`$exe help completions\` for where each one goes.

Documentation, scene guide and examples: https://github.com/CodeOpsHQ/motion-kit

Licenses: MIT (LICENSE). This binary includes x264 (GPL-2.0-or-later, LICENSE-x264-GPL-2.0.txt) and
Apache-2.0 parts, and is therefore distributed under GPL-3.0-or-later as a whole
(LICENSE-GPL-3.0.txt; source: the release's source archive on GitHub). OpenH264: BSD-2-Clause (LICENSE-openh264-BSD-2.txt). Syntax colors: LICENSES-syntaxes-and-themes.md and
LICENSE-tokyonight-Apache-2.0.txt. Embedded fonts: SIL Open Font
License 1.1 (OFL-*.txt). Videos you render are yours.
EOF

cd "$work"
case "$target" in
  *windows*)
    if command -v zip >/dev/null; then
      zip -qr "$outdir/$name.zip" "$name"
    else
      # Windows runners without zip: PowerShell's Compress-Archive
      powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '$(cygpath -w "$outdir/$name.zip" 2>/dev/null || echo "$outdir/$name.zip")'"
    fi
    echo "$outdir/$name.zip" ;;
  *)
    tar czf "$outdir/$name.tar.gz" "$name"
    echo "$outdir/$name.tar.gz" ;;
esac
