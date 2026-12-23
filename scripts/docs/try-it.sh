#!/usr/bin/env bash
# try-it.sh [<commit>]: does what README.md says under "Try it", word for word, in an empty directory. With a commit it installs that
# one as the first line says; without, the toolchain of this checkout stands for what that line would have installed.
set -euo pipefail
cd "$(dirname "$0")/../.."
commit=${1:-}

# The commands of its first fence.
mapfile -t lines < <(awk '/^## /{on = $0 == "## Try it"} on && /^```/{if (inside) exit; inside = 1; next} on && inside' README.md)
if [[ ${#lines[@]} -lt 2 || ${lines[0]} != "cargo install "* ]]; then
  echo "error: README.md, Try it: no commands that begin with cargo install" >&2
  exit 1
fi

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
if [[ -n $commit ]]; then
  lines[0]+=" --rev $commit"
else
  mkdir "$dir/bin"
  ln -s "$(bin/toolchain)" "$dir/bin/spec-lang"
  export PATH=$dir/bin:$PATH
  lines=("${lines[@]:1}")
fi

mkdir "$dir/empty"
cd "$dir/empty"
for line in "${lines[@]}"; do
  echo "\$ $line"
  # In this shell, for a line may change the directory; `set -e` alone would let a failure before a `&&` pass.
  eval "$line" || { echo "error: README.md, Try it: this line fails" >&2; exit 1; }
done
