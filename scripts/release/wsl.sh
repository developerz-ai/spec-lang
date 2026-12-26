#!/usr/bin/env bash
# wsl.sh: what a reader of Windows does in WSL, in a checkout whose release/ has the files of a release. spec-lang is installed there by the
# line for Linux, and first.sh goes on from it. Then the spec-lang of Windows prints a new project and a game in each language: every file has
# to be, to the byte, what the one of Linux prints, and the app has to run in WSL where it lies.
# It installs packages: for a machine of CI, as root.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=scripts/setup/tools.sh
source scripts/setup/tools.sh
for tool in curl unzip bun uv clang-format; do eval "$(how "$tool")"; done
FIRST_IN=ts scripts/release/first.sh "file://$PWD/release"
export PATH=$HOME/.local/bin:$PATH

mkdir -p tmp
work=$(mktemp -d -p tmp) # on the drive of Windows, where both can write
trap 'rm -rf "$work"' EXIT
tar -xzf release/spec-lang-x86_64-pc-windows-msvc.tar.gz -C "$work"
prints() { # <spec-lang> <folder>
  "$1" init "$work/$2/coffee" --app cli > /dev/null
  "$1" doctor "$work/$2/coffee" || true # C++ is printed with clang-format: it has to be the same version on both sides
  "$1" build "$work/$2/coffee" > /dev/null
  "$1" build pocs/platformer/src --out "$work/$2/platformer" > /dev/null
}
prints "$work/spec-lang.exe" windows
prints spec-lang linux
files=$(find "$work/linux" -type f | wc -l)
if ! diff -r "$work/windows" "$work/linux" > "$work/differ"; then
  echo "error: of $files files that both print, $(grep -c '^diff ' "$work/differ") are not the same; but for the ends of lines, $(diff -rq --strip-trailing-cr "$work/windows" "$work/linux" | wc -l):" >&2
  head -60 "$work/differ" | cat -A | cut -c1-200 >&2 # with what is not seen: a CR is ^M
  exit 1
fi
echo "the spec-lang of Windows and that of Linux print the same $files files"
(cd "$work/windows/coffee" && out/Coffee/bin/build && out/Coffee/dist/coffee buy ana) | tee "$work/said"
grep -qx 'Ana has 1' "$work/said"
