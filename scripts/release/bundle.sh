#!/usr/bin/env bash
# bundle.sh <release> <packages>: adds to the built files in <release> the installers, what is in them (SBOM) and their sums; writes
# into <packages> what other places get: the packages for npm, the Homebrew formula, the notes.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
release=$(cd "$1" && pwd)
mkdir -p "$2"
packages=$(cd "$2" && pwd)

cp "$here/install.sh" "$here/install.ps1" "$release/"
"$here/sbom.sh" "$release/spec-lang.cdx.json"
"$here/sums.sh" "$release"
bun "$here/npm.ts" "$release" "$packages"
bun "$here/homebrew.ts" "$release" > "$packages/spec-lang.rb"
# A rehearsal has no date yet, and a tag has to have one.
if [[ ${GITHUB_REF_TYPE:-} == tag ]]; then bun "$here/changelog.ts" > "$packages/notes.md"; fi
