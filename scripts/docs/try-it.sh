#!/usr/bin/env bash
# try-it.sh [<commit>|installed] [--in "<language>.."]: does what README.md says under "Try it", word for word, in an empty directory.
# With a commit it installs that one by the line that builds it from the source; `installed` takes the spec-lang on the PATH; without
# either the toolchain of this checkout stands for what the first line installs. The app has to answer what README.md says behind its
# line, and the mistake planted as README.md tells has to be found with every line that it quotes. With --in the same app is then made
# in each of these languages, and has to give the same answer.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=scripts/lib/asked.sh
source scripts/lib/asked.sh
from='' languages=''
while [ $# -gt 0 ]; do
  case "$1" in
    --in) languages=$2; shift ;;
    *) from=$1 ;;
  esac
  shift
done

fail() { echo "error: README.md, Try it: $1" >&2; exit 1; }
# The lines of its first fence in this language.
fenced() { awk -v open="\`\`\`$1" '/^## /{on = $0 == "## Try it"} on && inside && /^```/{exit} on && inside; on && $0 == open{inside = 1}' README.md; }
# No mapfile: the bash of macOS is older.
lines=() quoted=()
while IFS= read -r line; do lines+=("$line"); done < <(fenced bash)
while IFS= read -r line; do quoted+=("$line"); done < <(fenced text)
case "${lines[0]:-}" in "cargo install "* | "curl "*) ;; *) fail "no commands that begin with an install" ;; esac
source=$(grep -m1 '^cargo install .* spec-lang-cli$' README.md) || fail "no line that installs from the source"
# shellcheck disable=SC2016 # those of the text
taken=$(sed -n '/^## Try it$/,/^## /s/.*take the line `\([^`]*\)` out of `cards.slg`.*/\1/p' README.md)
if [ -z "$taken" ] || [ "${quoted[0]:-}" != '$ spec-lang test' ]; then fail "no line to take out of cards.slg, or no answer of \`spec-lang test\`"; fi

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

# As somebody has it who runs it for the first time: nothing is kept of earlier runs.
export SPEC_LANG_CACHE=$dir/cache
mkdir "$dir/empty"
cd "$dir/empty"
for line in "${lines[@]:1}"; do run "$line"; done
answer=$(tail -1 "$said")
[ "${lines[${#lines[@]} - 1]##*# }" = "$answer" ] || fail "the app answers '$answer', which does not stand behind its line"

grep -qxF "$taken" cards.slg || fail "cards.slg has no line $taken"
grep -vxF "$taken" cards.slg > changed
mv changed cards.slg
echo '$ spec-lang test # without that line'
if spec-lang test > "$said"; then fail "nothing is found without that line"; fi
cat "$said"
for line in "${quoted[@]:1}"; do grep -qF -- "$line" "$said" || fail "the answer has no line with '$line'"; done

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
asked $((${#lines[@]} + ${#quoted[@]})) "lines of the README"
echo "README.md, Try it: done${languages:+, and the same in $languages}: $answer"
