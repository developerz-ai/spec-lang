#!/usr/bin/env bash
# try.sh <spec-lang>: the first five minutes with a binary, in an empty directory: a project, a green run, a mistake that is found, an app that is printed.
set -euo pipefail
bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"

"$bin" --version
"$bin" init shop --app cli > init.txt
cd shop
"$bin" test --deny warnings
"$bin" run cards.buy ana
"$bin" build
"$bin" edit --rename cards.join --to merge # spec-lang.lock is written too
"$bin" test --deny warnings
"$bin" edit --rename cards.merge --to join
[[ -x out/Shop/bin/build ]] || { echo "error: no app was printed" >&2; exit 1; }

grep -v '^@guard(from != to' cards.slg > mistake
mv mistake cards.slg
if "$bin" test > found.txt; then
  echo "error: a missing guard was not found" >&2
  exit 1
fi
grep -q 'F-LAW' found.txt
echo "tried: $("$bin" --version)"
