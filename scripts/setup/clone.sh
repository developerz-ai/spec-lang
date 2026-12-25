#!/usr/bin/env bash
# clone.sh [--tools] [--gate]: does what CONTRIBUTING.md says under "Set up", word for word, on a machine that has git and nothing
# else, by the lines that bin/setup gives for what is missing; then a first test. It says how long each took. It changes the machine:
# for a container (.github/workflows/clone.yml).
#
#   --tools           takes every line of bin/setup, and not only those there is no gate without
#   --gate            asks every leg of bin/check that can run here, at the end: an hour or more
#   SPEC_LANG_COMMIT  what is checked out after the clone; without it the clone stays as it is
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
tools='' gate=''
for flag in "$@"; do
  case "$flag" in
    --tools) tools=yes ;;
    --gate) gate=yes ;;
    *) echo "usage: clone.sh [--tools] [--gate]" >&2; exit 2 ;;
  esac
done
export DEBIAN_FRONTEND=noninteractive

took=()
# A line in this shell, for it may change the directory or the PATH; what it says goes to the log and to $said.
said=$(mktemp)
run() {
  local code=0 since=$SECONDS
  printf '\n\033[1m$ %s\033[0m\n' "$1"
  eval "$1" > >(tee "$said") 2>&1 || code=$?
  wait "$!" # for the last of what it said
  took+=("$(printf '%5d s  %s%s' $((SECONDS - since)) "$1" "$([ "$code" = 0 ] || echo "   red: $code")")")
  return "$code"
}

# What a line of bin/setup says after its colon.
brings() { sed -nE "s/^($1)  [^:]+: (.*)$/\2/p" "$said" | grep -v '^https:' || true; }

setup() {
  run bin/setup && [ -z "$tools" ] && return
  local lines
  mapfile -t lines < <(brings "✗${tools:+|!}")
  for line in "${lines[@]}"; do run "$line"; done
  run bin/setup
}

mapfile -t lines < <(awk '/^## /{on = $0 == "## Set up"} on && /^```/{if (inside) exit; inside = 1; next} on && inside {sub(/ +#.*/, ""); print}' "$here/CONTRIBUTING.md")
[[ ${lines[0]:-} == "git clone "* && ${#lines[@]} -gt 2 ]] || { echo "error: CONTRIBUTING.md, Set up: no commands that begin with git clone" >&2; exit 1; }
tell() { printf '%s\n' '' "${took[@]}" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }
trap tell EXIT

cd ~
for line in "${lines[@]}"; do
  if [ "$line" = bin/setup ]; then
    [ -z "${SPEC_LANG_COMMIT:-}" ] || git checkout --quiet "$SPEC_LANG_COMMIT"
    setup
  else
    run "$line"
  fi
done
run "$(grep -m1 -oE '^bin/test [a-z]+ [a-z]+' CLAUDE.md)"
run "play/bin/build" # README.md, Try it
run "bin/check --list"
[ -z "$gate" ] || run "bin/check --force --verbose --jobs 2"
