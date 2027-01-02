#!/usr/bin/env bash
# first.sh <url>: the first ten minutes of a stranger with a release, whose files are at the URL. It installs by the line that README.md
# has for it, or before the first release the README.md beside this script; then it does what each command says comes next: a
# mistake made and told, the first lesson, `doctor`. It says how long each took.
# It installs into the home of who runs it: for a machine of CI that has no spec-lang yet.
#
#   FIRST_IN="cpp ruby"  README.md's own first app too (scripts/docs/try-it.sh), and then the same in each of these languages
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
url=$1
# No pipe to `head`: with the line in both files it ends the grep of Alpine, and this script with it.
line=$(grep -m1 '^curl .*/install\.sh | sh$' ../../README.md || grep -m1 '^curl .*/install\.sh | sh$' README.md || true)
published=https://github.com/developerz-ai/spec-lang/releases/latest/download
[[ $line == *"$published"* ]] || { echo "error: README.md has no line that installs from $published" >&2; exit 1; }

! command -v spec-lang || { echo "error: this machine has a spec-lang already, and that one would be tried" >&2; exit 1; }

began=$SECONDS
took=()
said=$(mktemp)
# A line in this shell, for it may change the directory or the PATH; what it says goes to the log and to $said.
run() {
  local code=0 since=$SECONDS
  printf '\n\033[1m$ %s\033[0m\n' "$1"
  eval "$1" > "$said" 2>&1 || code=$?
  cat "$said"
  took+=("$(printf '%5d s  %s' $((SECONDS - since)) "$1")")
  return "$code"
}
# red <code> <line>: the same of one that has to find something.
red() {
  if run "$2"; then echo "error: nothing was found" >&2; return 1; fi
  grep -q "$1" "$said" || { echo "error: it does not say $1" >&2; return 1; }
}
tell() { printf '%s\n' '' "${took[@]}" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"; }
trap tell EXIT
export SPEC_LANG_FROM=$url
run "${line//$published/$url}"
eval "$(sed -n 's/^next: \(export PATH=.*\)$/\1/p' "$said")"

work=$(mktemp -d)
cd "$work"
run "spec-lang init shop --app cli && cd shop"
# shellcheck disable=SC2016 # those of the text
guard=$(sed -n 's/^Then take the line `\(.*\)` out of cards.slg.*/\1/p' "$said")
[ -n "$guard" ] || { echo "error: init names no line to take out" >&2; exit 1; }
run "spec-lang test"
cp cards.slg cards.kept
grep -vF "$guard" cards.kept > cards.slg
red F-LAW "spec-lang test"
took+=("$(printf '%5d s  from the install line to the first mistake told' $((SECONDS - began)))")
mv cards.kept cards.slg

cd "$work"
run "spec-lang explain 1 --write"
run "spec-lang test cup_price.slg"
sed 's/^@cases(\(.*\)2 -> 6/@cases(\12 -> 7/' cup_price.slg > changed && mv changed cup_price.slg # as the lesson says
red F-CASE "spec-lang test cup_price.slg"

cd "$work/shop"
run "spec-lang doctor" || true # red where the app of this project cannot be built
grep -q '^  ts  *bun ' "$said" || { echo "error: doctor does not say what is here" >&2; exit 1; }
! grep -q '^error' "$said" || { echo "error: doctor finds a mistake in a green project" >&2; exit 1; }
if grep -q 'not on Windows$' "$said"; then # `build` prints it all the same, and says where it runs
  run "spec-lang build"
  grep -q '^it does not run on Windows; on Linux or macOS: ' "$said" || { echo "error: build does not say where the app runs" >&2; exit 1; }
fi
[ -z "${FIRST_IN:-}" ] || run "$here/../docs/try-it.sh installed --in '$FIRST_IN'"
