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
# A copy of the program goes with the notices of what is in it, whatever way it takes.
for archive in "$release"/spec-lang-*.tar.gz; do tar -tzf "$archive" LICENSES.txt > /dev/null; done
for package in "$packages"/*.tgz; do tar -tzf "$package" | grep -E '^package/(LICENSES\.txt|spec-lang\.cjs)$' > /dev/null; done
bun "$here/homebrew.ts" "$release" > "$packages/spec-lang.rb"
# A rehearsal has no date yet, and a tag has to have one.
if [[ ${GITHUB_REF_TYPE:-} == tag ]]; then bun "$here/changelog.ts" > "$packages/notes.md"; fi
