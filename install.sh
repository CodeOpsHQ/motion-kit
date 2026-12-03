#!/bin/sh
# Install motion (CodeOps HQ Motion Kit) on Linux or macOS.
#
#   curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh -s -- [options]
#
# Options:
#   --version <tag>      install this release, e.g. v0.1.0 (default: the latest release)
#   --dir <path>         install directory (default: /usr/local/bin as root, else ~/.local/bin)
#   --libc <gnu|musl>    Linux build to use (default: gnu, or musl where glibc is missing/too old)
#   --no-completions     don't install shell completions (bash, zsh, fish)
#   --uninstall          remove motion (and its shell completions)
#   -h, --help           show this help
#
# The same settings can be given as environment variables: MOTION_VERSION, MOTION_INSTALL_DIR,
# MOTION_LIBC, MOTION_NO_COMPLETIONS=1. MOTION_BASE_URL replaces the download location (a URL or a
# local folder; for tests).
#
# Shell completions go where each shell finds them by itself: for bash, zsh and fish that are
# installed, in ~/.local/share and ~/.config (or /usr/local/share when run as root).
#
# The download is verified against the release's SHA256SUMS before anything is installed.

set -eu

REPO="CodeOpsHQ/motion-kit"
MIN_GLIBC="2.35" # the -gnu builds are made on Ubuntu 22.04

say() { printf '%s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
note() { printf 'note: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

usage() {
  cat <<'EOF'
Install motion (CodeOps HQ Motion Kit) on Linux or macOS.

  curl -fsSL https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.sh | sh -s -- [options]

Options:
  --version <tag>      install this release, e.g. v0.1.0 (default: the latest release)
  --dir <path>         install directory (default: /usr/local/bin as root, else ~/.local/bin)
  --libc <gnu|musl>    Linux build to use (default: gnu, or musl where glibc is missing/too old)
  --no-completions     don't install shell completions (bash, zsh, fish)
  --uninstall          remove motion (and its shell completions)
  -h, --help           show this help

Environment: MOTION_VERSION, MOTION_INSTALL_DIR, MOTION_LIBC, MOTION_NO_COMPLETIONS=1,
MOTION_BASE_URL (download location).
EOF
}

# --- downloading ---------------------------------------------------------------------------

# fetch <url-or-path> <dest>
fetch() {
  case "$1" in
    http://* | https://*)
      if have curl; then
        curl -fsSL --retry 3 -o "$2" "$1" || die "download failed: $1"
      elif have wget; then
        wget -q -O "$2" "$1" || die "download failed: $1"
      else
        die "curl or wget is required"
      fi
      ;;
    file://*) cp "${1#file://}" "$2" 2>/dev/null || die "not found: $1" ;;
    *) cp "$1" "$2" 2>/dev/null || die "not found: $1" ;;
  esac
}

# The tag of the latest release, from the redirect of /releases/latest (no API token needed).
latest_version() {
  url="https://github.com/$REPO/releases/latest"
  if have curl; then
    final=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$url") || die "could not reach GitHub ($url)"
  elif have wget; then
    final=$(wget -q --max-redirect=0 -S -O /dev/null "$url" 2>&1 | sed -n 's/^ *[Ll]ocation: *//p' | tr -d '\r' | tail -n 1)
  else
    die "curl or wget is required"
  fi
  tag=${final##*/}
  case "$tag" in
    v[0-9]*) printf '%s' "$tag" ;;
    *) die "no release found at $url (pass --version to pick one)" ;;
  esac
}

sha256_of() {
  if have sha256sum; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif have shasum; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  elif have openssl; then
    openssl dgst -sha256 "$1" | sed 's/.*= *//'
  else
    die "sha256sum, shasum or openssl is required to verify the download"
  fi
}

# --- platform detection --------------------------------------------------------------------

# glibc version (e.g. 2.39), or nothing when the system has no glibc (e.g. Alpine)
glibc_version() {
  if [ -n "${MOTION_TEST_GLIBC+x}" ]; then printf '%s' "$MOTION_TEST_GLIBC"; return; fi # tests
  v=$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc *//p')
  if [ -z "$v" ] && have ldd; then
    v=$(ldd --version 2>&1 | sed -n '1{/GNU\|GLIBC\|glibc/s/.* \([0-9][0-9]*\.[0-9][0-9]*\).*/\1/p}')
  fi
  printf '%s' "$v"
}

# version_ge 2.39 2.35 -> true
version_ge() {
  a_major=${1%%.*}; a_minor=${1#*.}; a_minor=${a_minor%%.*}
  b_major=${2%%.*}; b_minor=${2#*.}; b_minor=${b_minor%%.*}
  [ "$a_major" -gt "$b_major" ] || { [ "$a_major" -eq "$b_major" ] && [ "$a_minor" -ge "$b_minor" ]; }
}

detect_target() {
  os=${MOTION_TEST_OS:-$(uname -s)}
  cpu=${MOTION_TEST_CPU:-$(uname -m)}
  case "$cpu" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) die "no prebuilt motion for CPU '$cpu'. Build it from source: https://github.com/$REPO/blob/main/docs/building.md" ;;
  esac
  case "$os" in
    Linux)
      libc=$LIBC
      if [ -z "$libc" ]; then
        g=$(glibc_version)
        if [ -n "$g" ] && version_ge "$g" "$MIN_GLIBC"; then
          libc=gnu
        elif [ -n "$g" ]; then
          note "glibc $g is older than $MIN_GLIBC; installing the static (musl) build instead"
          libc=musl
        else
          note "no glibc found (musl system?); installing the static (musl) build"
          libc=musl
        fi
      elif [ "$libc" = gnu ]; then
        g=$(glibc_version)
        if [ -z "$g" ] || ! version_ge "$g" "$MIN_GLIBC"; then
          warn "the gnu build needs glibc >= $MIN_GLIBC (found: ${g:-none}); it may not run here"
        fi
      fi
      printf '%s' "$arch-unknown-linux-$libc"
      ;;
    Darwin) printf '%s' "$arch-apple-darwin" ;;
    MINGW* | MSYS* | CYGWIN* | Windows_NT) die "on Windows, use install.ps1: irm https://raw.githubusercontent.com/$REPO/main/install.ps1 | iex" ;;
    *) die "no prebuilt motion for '$os'. Build it from source: https://github.com/$REPO/blob/main/docs/building.md" ;;
  esac
}

default_dir() {
  if [ "$(id -u)" -eq 0 ]; then
    printf '%s' /usr/local/bin
  else
    printf '%s' "$HOME/.local/bin"
  fi
}

on_path() {
  case ":$PATH:" in
    *":$1:"*) return 0 ;;
    *) return 1 ;;
  esac
}

# --- shell completions ---------------------------------------------------------------------

# Where <shell> looks for motion's completion file (system-wide as root, else per user).
completion_path() {
  if [ "$(id -u)" = 0 ]; then
    case "$1" in
      bash) printf '%s' /usr/local/share/bash-completion/completions/motion ;;
      zsh) printf '%s' /usr/local/share/zsh/site-functions/_motion ;;
      fish) printf '%s' /usr/local/share/fish/vendor_completions.d/motion.fish ;;
    esac
  else
    data=${XDG_DATA_HOME:-$HOME/.local/share}
    case "$1" in
      bash) printf '%s' "$data/bash-completion/completions/motion" ;;
      zsh) printf '%s' "$data/zsh/site-functions/_motion" ;;
      fish) printf '%s' "${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions/motion.fish" ;;
    esac
  fi
}

# install_completions <motion binary>: for each installed shell, write `motion completions <shell>`
install_completions() {
  done_shells=""
  for sh in bash zsh fish; do
    have "$sh" || continue
    path=$(completion_path "$sh")
    mkdir -p "$(dirname "$path")" 2>/dev/null || { warn "could not create $(dirname "$path"); no $sh completions"; continue; }
    # releases before v0.2.1 have no `completions` command: then there is nothing to install
    if "$1" completions "$sh" >"$path.new" 2>/dev/null && [ -s "$path.new" ]; then
      mv -f "$path.new" "$path"
      done_shells="$done_shells $sh"
    else
      rm -f "$path.new"
    fi
  done
  [ -n "$done_shells" ] || return 0
  say "shell completions:$done_shells (open a new terminal to use them)"
  if [ "$(id -u)" != 0 ]; then
    zdir=$(dirname "$(completion_path zsh)")
    case "$done_shells" in
      *zsh*)
        if [ "${SHELL##*/}" = zsh ] && ! grep -qs "zsh/site-functions" "${ZDOTDIR:-$HOME}/.zshrc"; then
          note "for zsh, add this to ~/.zshrc before compinit (or before your plugin manager loads):"
          note "  fpath=($zdir \$fpath)"
        fi
        ;;
    esac
    case "$done_shells" in
      *bash*)
        if [ "${SHELL##*/}" = bash ] && ! has_bash_completion; then
          note "bash loads completions with the bash-completion package; without it, add to ~/.bashrc:"
          # shellcheck disable=SC2016 # printed for the user to paste, not expanded here
          note '  eval "$(motion completions bash)"'
        fi
        ;;
    esac
  fi
}

# Is the bash-completion package (which loads per-command files on demand) installed?
has_bash_completion() {
  for f in /usr/share/bash-completion/bash_completion /etc/profile.d/bash_completion.sh \
    /opt/homebrew/etc/profile.d/bash_completion.sh /usr/local/etc/profile.d/bash_completion.sh; do
    [ -f "$f" ] && return 0
  done
  return 1
}

# Remove the completion files motion's installer wrote (only files that are motion's).
uninstall_completions() {
  for sh in bash zsh fish; do
    path=$(completion_path "$sh")
    if [ -f "$path" ] && grep -q MOTION_COMPLETE "$path" 2>/dev/null; then
      rm -f "$path" && say "removed $path"
    fi
  done
}

# --- install / uninstall -------------------------------------------------------------------

install_motion() {
  target=$(detect_target)
  version=$VERSION
  [ -n "$version" ] || version=$(latest_version)
  case "$version" in v*) ;; *) version="v$version" ;; esac
  name="motion-$version-$target"
  base=${BASE_URL:-"https://github.com/$REPO/releases/download/$version"}

  say "installing motion $version ($target)"
  tmp=$(mktemp -d 2>/dev/null || mktemp -d -t motion)
  trap 'rm -rf "$tmp"' EXIT INT TERM

  fetch "$base/$name.tar.gz" "$tmp/$name.tar.gz"
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS"
  want=$(awk -v f="$name.tar.gz" '$2 == f || $2 == "*" f { print $1 }' "$tmp/SHA256SUMS")
  [ -n "$want" ] || die "$name.tar.gz is not listed in SHA256SUMS"
  got=$(sha256_of "$tmp/$name.tar.gz")
  [ "$got" = "$want" ] || die "checksum mismatch for $name.tar.gz (expected $want, got $got); not installing"
  say "checksum ok"

  tar xzf "$tmp/$name.tar.gz" -C "$tmp"
  [ -f "$tmp/$name/motion" ] || die "archive does not contain $name/motion"

  dir=$DIR
  [ -n "$dir" ] || dir=$(default_dir)
  mkdir -p "$dir" || die "cannot create $dir (try --dir, or run with sudo)"
  [ -w "$dir" ] || die "$dir is not writable (try --dir ~/.local/bin, or run with sudo)"
  # copy then rename, so a running motion is never left half-written
  cp "$tmp/$name/motion" "$dir/.motion.new"
  chmod 755 "$dir/.motion.new"
  mv -f "$dir/.motion.new" "$dir/motion"
  if [ "${target#*apple}" != "$target" ] && have xattr; then
    xattr -d com.apple.quarantine "$dir/motion" 2>/dev/null || true
  fi

  say "installed: $dir/motion"
  "$dir/motion" --version || die "the installed binary does not run on this system"
  [ "$COMPLETIONS" = 1 ] && install_completions "$dir/motion"
  if ! on_path "$dir"; then
    say ""
    say "$dir is not on your PATH. Add it, e.g. in ~/.bashrc or ~/.zshrc:"
    say "  export PATH=\"$dir:\$PATH\""
  fi
}

uninstall_motion() {
  if [ -n "$DIR" ]; then
    # an explicit --dir: only ever touch that directory
    path="$DIR/motion"
    [ -e "$path" ] || die "motion is not installed in $DIR"
  else
    path="$(default_dir)/motion"
    if [ ! -e "$path" ]; then
      path=$(command -v motion 2>/dev/null || true)
      [ -n "$path" ] || die "motion is not installed in $(default_dir) and not on PATH"
    fi
  fi
  case "$path" in
    */.cargo/bin/motion) die "$path was installed by cargo; remove it with: cargo uninstall codeops-motion" ;;
  esac
  case "$("$path" --version 2>/dev/null || true)" in
    motion\ *) ;;
    *) die "$path does not look like CodeOps motion; not removing it" ;;
  esac
  rm -f "$path" || die "could not remove $path (try sudo)"
  say "removed $path"
  uninstall_completions
}

main() {
  VERSION=${MOTION_VERSION:-}
  DIR=${MOTION_INSTALL_DIR:-}
  LIBC=${MOTION_LIBC:-}
  BASE_URL=${MOTION_BASE_URL:-}
  COMPLETIONS=1
  case "${MOTION_NO_COMPLETIONS:-}" in "" | 0) ;; *) COMPLETIONS=0 ;; esac
  action=install
  while [ $# -gt 0 ]; do
    case "$1" in
      --version) [ $# -ge 2 ] || die "--version needs a value"; VERSION=$2; shift 2 ;;
      --version=*) VERSION=${1#*=}; shift ;;
      --dir) [ $# -ge 2 ] || die "--dir needs a value"; DIR=$2; shift 2 ;;
      --dir=*) DIR=${1#*=}; shift ;;
      --libc) [ $# -ge 2 ] || die "--libc needs a value"; LIBC=$2; shift 2 ;;
      --libc=*) LIBC=${1#*=}; shift ;;
      --no-completions) COMPLETIONS=0; shift ;;
      --uninstall) action=uninstall; shift ;;
      -h | --help) usage; exit 0 ;;
      *) die "unknown option: $1 (see --help)" ;;
    esac
  done
  case "$LIBC" in "" | gnu | musl) ;; *) die "--libc must be gnu or musl" ;; esac
  case "$DIR" in "~"/*) DIR="$HOME/${DIR#"~/"}" ;; esac
  if [ "$action" = uninstall ]; then uninstall_motion; else install_motion; fi
}

main "$@"
