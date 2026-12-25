#!/usr/bin/env bash
# try-it.sh [<commit>|installed] [--in "<language>.."]: does what README.md says under "Try it", word for word, in an empty directory.
# With a commit it installs that one by the line that builds it from the source; `installed` takes the spec-lang on the PATH; without
# either the toolchain of this checkout stands for what the first line installs. With --in the same app is then made in each of these
# languages, and has to give the answer that the one of README.md gave.
set -euo pipefail
cd "$(dirname "$0")/../.."
from='' languages=''
while [ $# -gt 0 ]; do
  case "$1" in
    --in) languages=$2; shift ;;
    *) from=$1 ;;
  esac
  shift
done

fail() { echo "error: README.md, Try it: $1" >&2; exit 1; }
# The commands of its first fence. No mapfile: the bash of macOS is older.
lines=()
while IFS= read -r line; do lines+=("$line"); done < <(awk '/^## /{on = $0 == "## Try it"} on && /^```/{if (inside) exit; inside = 1; next} on && inside' README.md)
case "${lines[0]:-}" in "cargo install "* | "curl "*) ;; *) fail "no commands that begin with an install" ;; esac
source=$(grep -m1 '^cargo install .* spec-lang-cli$' README.md) || fail "no line that installs from the source"

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
said=$dir/said
# In this shell, for a line may change the directory; `set -e` alone would let a failure before a `&&` pass.
run() {
  local code=0
  echo "\$ $1"
  eval "$1" > "$said" 2>&1 || code=$?
  cat "$said"
  [ "$code" = 0 ] || fail "this line fails: $1"
}
case "$from" in
  '')
    mkdir "$dir/bin"
    ln -s "$(bin/toolchain)" "$dir/bin/spec-lang"
    export PATH=$dir/bin:$PATH
    ;;
  installed) ;;
  *) run "$source --rev $from" ;;
esac

mkdir "$dir/empty"
cd "$dir/empty"
for line in "${lines[@]:1}"; do run "$line"; done
answer=$(tail -1 "$said")

# `spec-lang init coffee --app cli && cd coffee`, and in the last line what the app is asked.
init=${lines[1]%%#*}
name=$(sed -n 's/^spec-lang init \([a-z]*\) .*/\1/p' <<< "$init")
asked=${lines[${#lines[@]} - 1]##*/"$name" }
if [ -z "$name" ] || [ "$asked" = "${lines[${#lines[@]} - 1]}" ]; then fail "no app is made and asked"; fi
for language in $languages; do
  cd "$dir/empty"
  run "$(sed "s/$name/$name-$language/g; s/--app cli/--app cli --target $language/" <<< "$init")"
  run "spec-lang build"
  start=$(sed -n 's/^start it: //p' "$said")
  run "$start $asked"
  [ "$(tail -1 "$said")" = "$answer" ] || fail "in $language the app answers '$(tail -1 "$said")', and the first one '$answer'"
done
echo "README.md, Try it: done${languages:+, and the same in $languages}: $answer"
