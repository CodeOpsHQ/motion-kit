#!/bin/sh
# Regenerates docs/cli.md from the program's own help text:  docs/gen-cli.sh [path/to/motion]
set -eu
M="${1:-motion}"
cd "$(dirname "$0")"
# shellcheck disable=SC2016 # backticks below are Markdown, not command substitution
{
  echo '# Command-line reference'; echo
  echo '`motion` is one program with several commands. This page is the output of `motion --help` and'
  echo '`motion help <command>` (regenerate it with `docs/gen-cli.sh`).'; echo
  echo '- [motion](#motion)'
  for c in render still watch intro frame list check elements schema completions; do echo "- [motion $c](#motion-$c)"; done; echo
  echo '## motion'; echo; echo '```text'; "$M" --help; echo '```'
  for c in render still watch intro frame list check elements schema completions; do
    echo; echo "## motion $c"; echo; echo '```text'; "$M" help "$c"; echo '```'
  done
  echo; echo '## motion elements (output)'; echo; echo '```text'; "$M" elements; echo '```'
} > cli.md
echo "wrote docs/cli.md"
