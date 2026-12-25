#!/usr/bin/env bash
# The prover's fuzzers on many programs (.github/workflows/hunt.yml): scripts/weekly/fuzz.sh <fuzz|fuzz_laws> <programs> <from>
# Each asks one program after another, so every core gets a part of them. Red when a program breaks what was proven, and red
# as well when not all of them were asked: the test takes a number it cannot read for its own 40, and cargo is green when it
# runs no test at all.
set -euo pipefail
cd "$(dirname "$0")/../../src"

[[ $# -eq 3 && $1 =~ ^fuzz(_laws)?$ && $2 =~ ^[1-9][0-9]*$ && $3 =~ ^(0|[1-9][0-9]*)$ ]] || {
  echo "usage: scripts/weekly/fuzz.sh <fuzz|fuzz_laws> <programs> <from>" >&2
  exit 2
}
test=$1 programs=$2 from=$3
ask=(cargo test --release --locked --quiet -p spec-lang-prove --test "$test")
"${ask[@]}" --no-run

logs=../tmp/hunt/found/$test
mkdir -p "$logs"
parts=$(nproc)
[ "$parts" -le "$programs" ] || parts=$programs
began=() sizes=() running=()
for ((part = 0; part < parts; part++)); do
  sizes[part]=$((programs * (part + 1) / parts - programs * part / parts))
  began[part]=$((from + programs * part / parts))
  FUZZ=${sizes[part]} FUZZ_FROM=${began[part]} "${ask[@]}" -- --nocapture >"$logs/$part.log" 2>&1 &
  running[part]=$!
done

red=0
for ((part = 0; part < parts; part++)); do
  code=0
  wait "${running[part]}" || code=$?
  echo "== ${sizes[part]} programs from ${began[part]}"
  # What stands there beside a line for each program: how many were proven, or the program that breaks something.
  grep -vE '  program [0-9]+$' "$logs/$part.log" || true
  if [ "$code" -ne 0 ]; then
    red=1
  elif ! grep -qE "^${sizes[part]} programs: " "$logs/$part.log"; then
    echo "$test did not ask ${sizes[part]} programs: this says nothing" >&2
    red=1
  fi
done
[ "$red" -eq 0 ] || echo "one program again, in src/: FUZZ=1 FUZZ_FROM=<its number> ${ask[*]}" >&2
exit "$red"
